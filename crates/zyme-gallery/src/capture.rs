//! Rendering with no window: draw into a texture and read the pixels back.
//! Used for the parity screenshots, and it is the "host cannot share a GPU
//! surface" path whose cost the benchmark measures.

use crate::gpu::{self, GpuError};

/// A device with an off-screen colour target and a read-back buffer.
pub struct Offscreen {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
    pub width: u32,
    pub height: u32,
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    buffer: wgpu::Buffer,
    padded_row: u32,
}

/// The format of the off-screen target: plain RGBA8, sRGB-encoded by the
/// shaders, as a WebGL canvas is.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Offscreen {
    pub fn new(width: u32, height: u32) -> Result<Self, GpuError> {
        let instance = gpu::instance(None);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..wgpu::RequestAdapterOptions::default()
        }))
        .map_err(|err| GpuError::new("no adapter", err))?;
        let adapter_info = adapter.get_info();
        let (device, queue) = pollster::block_on(gpu::request_device(&adapter))?;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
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
            label: Some("readback"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Ok(Self {
            device,
            queue,
            adapter_info,
            width,
            height,
            texture,
            view,
            buffer,
            padded_row,
        })
    }

    /// Copy the target to the CPU: tightly packed RGBA8 rows, top first, into
    /// `out`. Blocks until the GPU has finished the frame.
    pub fn read_into(&self, out: &mut Vec<u8>) -> Result<(), GpuError> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);

        let slice = self.buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            // The receiver only goes away if this function already returned.
            let _ = tx.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|err| GpuError::new("poll failed", err))?;
        rx.recv()
            .map_err(|err| GpuError::new("read-back never completed", err))?
            .map_err(|err| GpuError::new("read-back failed", err))?;

        out.clear();
        {
            let data = slice
                .get_mapped_range()
                .map_err(|err| GpuError::new("read-back range", err))?;
            let row = self.width as usize * 4;
            for chunk in data.chunks_exact(self.padded_row as usize) {
                out.extend_from_slice(&chunk[..row]);
            }
        }
        self.buffer.unmap();
        Ok(())
    }
}
