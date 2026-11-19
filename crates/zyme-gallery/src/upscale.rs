//! The render scale ([309]): the room drawn into a smaller texture and
//! stretched over the view, for a level whose scale is below 1.
//!
//! It is the host's, not the renderer's: the renderer already draws into
//! whatever view and size it is handed, so it is handed a smaller one and
//! knows nothing of it. One more pass then copies that texture over the real
//! target with a linear filter. The HUD is drawn afterwards at the window's
//! own size, so its text stays sharp. At scale 1 there is no [`Upscale`] at
//! all and the frame takes the path it always took.

use gallery_core::Scene;
use gallery_render::{FrameInfo, Renderer};

const SHADER: &str = "
struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One triangle that covers the view: (-1,-1), (3,-1), (-1,3).
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    var out: VsOut;
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

@group(0) @binding(0) var room_sampler: sampler;
@group(0) @binding(1) var room: texture_2d<f32>;

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(room, room_sampler, in.uv);
}
";

/// The smaller texture the room is drawn into, at one size.
struct Inner {
    width: u32,
    height: u32,
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

/// Draws the room at a fraction of the target's size and stretches it over.
pub struct Upscale {
    scale: f32,
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    inner: Option<Inner>,
}

/// A side of the target, scaled: at least one pixel.
pub fn scaled(side: u32, scale: f32) -> u32 {
    ((side as f32 * scale).round() as u32).max(1)
}

impl Upscale {
    /// For targets of `format`. `None` when `scale` is 1 or more (or not a
    /// number): the room is then drawn straight into the target.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, scale: f32) -> Option<Self> {
        if scale.is_nan() || scale >= 1.0 || scale <= 0.0 {
            return None;
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("upscale"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("upscale"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("upscale"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("upscale"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("upscale"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Some(Self {
            scale,
            format,
            pipeline,
            layout,
            sampler,
            inner: None,
        })
    }

    /// The smaller texture for a `width` × `height` target, made again when
    /// the target's size changes.
    fn inner(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let (width, height) = (scaled(width, self.scale), scaled(height, self.scale));
        if self
            .inner
            .as_ref()
            .is_some_and(|inner| inner.width != width || inner.height != height)
        {
            self.inner = None;
        }
        let (format, layout, sampler) = (self.format, &self.layout, &self.sampler);
        self.inner.get_or_insert_with(|| {
            let view = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("scaled room"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("upscale"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                ],
            });
            Inner {
                width,
                height,
                view,
                bind,
            }
        });
    }

    /// Draw `scene` small, then stretch it over `target` (`width` × `height`).
    fn render(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        renderer: &mut Renderer,
        target: &wgpu::TextureView,
        (width, height): (u32, u32),
        scene: &Scene<'_>,
    ) -> FrameInfo {
        self.inner(device, width, height);
        let Some(inner) = self.inner.as_ref() else {
            return renderer.render(target, width, height, scene);
        };
        let info = renderer.render(&inner.view, inner.width, inner.height, scene);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("upscale"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("upscale"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &inner.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        info
    }
}

/// Draw `scene` into `target` (`size` pixels): straight in with no
/// [`Upscale`], which is the frame as it always was, else small and
/// stretched.
pub fn render(
    upscale: Option<&mut Upscale>,
    gpu: (&wgpu::Device, &wgpu::Queue),
    renderer: &mut Renderer,
    target: &wgpu::TextureView,
    size: (u32, u32),
    scene: &Scene<'_>,
) -> FrameInfo {
    match upscale {
        Some(upscale) => upscale.render(gpu, renderer, target, size, scene),
        None => renderer.render(target, size.0, size.1, scene),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scaled_side_rounds_and_never_reaches_zero() {
        assert_eq!(scaled(1920, 0.5), 960);
        assert_eq!(scaled(1080, 0.75), 810);
        assert_eq!(scaled(1281, 0.5), 641);
        assert_eq!(scaled(1, 0.5), 1);
        assert_eq!(scaled(0, 0.5), 1);
    }
}
