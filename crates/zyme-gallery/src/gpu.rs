//! The device and the window surface. The binary owns these; the renderer is
//! only ever handed a texture view.

use std::fmt;
use std::sync::Arc;

use winit::window::Window;

/// Why the GPU could not be started.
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

/// A surface texture ready to draw into.
pub struct Frame {
    texture: wgpu::SurfaceTexture,
    pub view: wgpu::TextureView,
}

impl Frame {
    pub fn present(self, queue: &wgpu::Queue) {
        queue.present(self.texture);
    }
}

/// Device, queue and the window's surface.
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

/// Instance honouring `WGPU_BACKEND` (`vulkan`, `gl`). `display` is the
/// windowing system's display for the window path, `None` off-screen.
///
/// wgpu's indirect-draw validation is turned off: it builds a compute
/// pipeline at device creation, which the OpenGL backend cannot do below
/// GL 4.3 / GLES 3.1 (device creation fails outright), and nothing here draws
/// indirectly.
pub fn instance(display: Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>) -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    desc.flags
        .remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
    desc.display = display;
    wgpu::Instance::new(desc)
}

/// A device restricted to wgpu's downlevel defaults: no optional features,
/// and only the texture-size limits raised to what the adapter has, so a
/// window larger than 2048 px still gets a surface.
pub async fn request_device(
    adapter: &wgpu::Adapter,
) -> Result<(wgpu::Device, wgpu::Queue), GpuError> {
    adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("gallery"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..wgpu::DeviceDescriptor::default()
        })
        .await
        .map_err(|err| GpuError::new("no device", err))
}

impl Gpu {
    pub fn for_window(
        window: Arc<Window>,
        display: Box<dyn wgpu::wgt::WgpuHasDisplayHandle>,
        vsync: bool,
    ) -> Result<Self, GpuError> {
        let size = window.inner_size();
        let instance = instance(Some(display));
        let surface = instance
            .create_surface(window)
            .map_err(|err| GpuError::new("no surface", err))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..wgpu::RequestAdapterOptions::default()
        }))
        .map_err(|err| GpuError::new("no adapter", err))?;
        let adapter_info = adapter.get_info();
        eprintln!(
            "[gpu] {} — {:?} ({})",
            adapter_info.name, adapter_info.backend, adapter_info.driver_info
        );
        let (device, queue) = pollster::block_on(request_device(&adapter))?;

        let caps = surface.get_capabilities(&adapter);
        // A plain (non-sRGB) target: the shaders encode sRGB themselves, so
        // blending and the MSAA resolve happen on encoded values exactly as
        // they do in three.js on a WebGL canvas.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| GpuError("the surface offers no formats".into()))?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: if vsync {
                wgpu::PresentMode::AutoVsync
            } else {
                wgpu::PresentMode::AutoNoVsync
            },
            desired_maximum_frame_latency: 2,
            alpha_mode: caps
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: Vec::new(),
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        Ok(Self {
            device,
            queue,
            adapter_info,
            surface,
            config,
        })
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// The next surface texture, or `None` if this frame should be skipped.
    pub fn acquire(&mut self) -> Option<Frame> {
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return None;
            }
            _ => return None,
        };
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        Some(Frame { texture, view })
    }
}
