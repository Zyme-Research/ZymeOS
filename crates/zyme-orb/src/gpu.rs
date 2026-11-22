//! The device, and the texture the wall is drawn into off-screen and read
//! back from, a frame at a time, for Slint to show (`CONTEXT.md` §4.5: Qt
//! has no wgpu surface, so GPU work runs on a device of its own and hands
//! Slint an image, the brush designer's pattern). The renderer is only ever
//! handed a texture view.

use std::fmt;

/// The wall's texture: plain bytes, so the thumbnails' sRGB bytes go through
/// untouched (`render.rs`), and the order Slint's pictures take.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Why the GPU could not be started, or a frame not read back.
#[derive(Debug)]
pub struct GpuError(String);

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GpuError {}

impl GpuError {
    pub fn new(context: &str, err: impl fmt::Display) -> Self {
        Self(format!("{context}: {err}"))
    }
}

/// An instance honouring `WGPU_BACKEND` (`vulkan`, `gl`), with no display:
/// nothing here draws to a window.
///
/// wgpu's indirect-draw validation is turned off: it builds a compute
/// pipeline at device creation, which the OpenGL backend cannot do below
/// GL 4.3 / GLES 3.1 (device creation fails outright), and nothing here draws
/// indirectly.
fn instance() -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    desc.flags.remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
    wgpu::Instance::new(desc)
}

/// Device and queue, Orb's own (Slint, on Qt, has none to share).
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
}

impl Gpu {
    /// A device restricted to wgpu's downlevel defaults: no optional
    /// features, and only the texture-size limits raised to what the adapter
    /// has, so a wall larger than 2048 px still gets a texture.
    pub fn new() -> Result<Self, GpuError> {
        let instance = instance();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..wgpu::RequestAdapterOptions::default()
        }))
        .map_err(|err| GpuError::new("no adapter", err))?;
        let adapter_info = adapter.get_info();
        eprintln!("[orb] {} — {:?} ({})", adapter_info.name, adapter_info.backend, adapter_info.driver_info);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("orb"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..wgpu::DeviceDescriptor::default()
        }))
        .map_err(|err| GpuError::new("no device", err))?;
        Ok(Gpu { device, queue, adapter_info })
    }
}

/// The texture the wall is drawn into, and the buffer it's copied to so the
/// CPU can read it.
pub struct Target {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    buffer: wgpu::Buffer,
    /// Its size in pixels.
    pub size: (u32, u32),
    /// A row of the buffer, padded to the copy's alignment.
    padded_row: u32,
}

impl Target {
    pub fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let (width, height) = (size.0.max(1), size.1.max(1));
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wall"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_row = (width * 4).div_ceil(align) * align;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("wall"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Target { texture, view, buffer, size: (width, height), padded_row }
    }

    /// What was last drawn, into `out` (`width × height × 4` bytes, RGBA,
    /// rows unpadded). Blocks until the GPU has finished the frame and the
    /// copy: so a frame's time includes the GPU's work, as the bench wants.
    pub fn read(&self, device: &wgpu::Device, queue: &wgpu::Queue, out: &mut [u8]) -> Result<(), GpuError> {
        let (width, height) = self.size;
        let row = width as usize * 4;
        if out.len() != row * height as usize {
            return Err(GpuError::new("read", "the picture is the wrong size"));
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("read") });
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        queue.submit([encoder.finish()]);
        let slice = self.buffer.slice(..);
        let (sent, mapped) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            // The receiver only goes away if this function already returned.
            let _ = sent.send(result);
        });
        device.poll(wgpu::PollType::wait_indefinitely()).map_err(|err| GpuError::new("poll", err))?;
        mapped.recv().map_err(|err| GpuError::new("read", err))?.map_err(|err| GpuError::new("read", err))?;
        {
            let data = slice.get_mapped_range().map_err(|err| GpuError::new("read", err))?;
            if self.padded_row as usize == row {
                out.copy_from_slice(&data[..out.len()]);
            } else {
                for (to, from) in out.chunks_exact_mut(row).zip(data.chunks_exact(self.padded_row as usize)) {
                    to.copy_from_slice(&from[..row]);
                }
            }
        }
        self.buffer.unmap();
        Ok(())
    }
}
