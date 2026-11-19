//! Drawing, the part that needs a GPU (and so has no tests): the cells, all
//! in one instanced draw of a rectangle each, their pictures in one texture
//! array and their outlines in a small table the fragment shader measures
//! against; then the panel's rectangles over them. Not multisampled: the
//! cells' edges are antialiased by the shader, from the distance it lights
//! the rim by.

use crate::mesh::{Globals, Placed, Scene, TABLE_ROWS, TABLE_WIDTH, Table};
use crate::panel;
use crate::pictures::LAYER;

/// The most texture layers kept: 256 pictures of 256 × 256, 64 MB.
const LAYERS: u32 = 256;

const OVERLAY_SHADER: &str = "
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_main(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>) -> VsOut {
    var out: VsOut;
    out.clip = vec4<f32>(position, 0.0, 1.0);
    out.color = color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}
";

/// A vertex buffer that grows to what it's given.
struct Growing {
    buffer: wgpu::Buffer,
    capacity: u64,
    label: &'static str,
}

impl Growing {
    fn new(device: &wgpu::Device, label: &'static str, capacity: u64) -> Self {
        Growing { buffer: Self::buffer(device, label, capacity), capacity, label }
    }

    fn buffer(device: &wgpu::Device, label: &'static str, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8]) {
        if bytes.len() as u64 > self.capacity {
            self.capacity = (bytes.len() as u64).next_power_of_two();
            self.buffer = Self::buffer(device, self.label, self.capacity);
        }
        queue.write_buffer(&self.buffer, 0, bytes);
    }
}

pub struct Renderer {
    cells: wgpu::RenderPipeline,
    overlay: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pictures: wgpu::Texture,
    layers: u32,
    /// The tile's cells, a row each, and how many rows are filled.
    table: wgpu::Texture,
    rows: u32,
    placed: Growing,
    overlay_vertices: Growing,
}

/// What a pipeline draws, and how it lands on what's already there.
struct Drawn<'a> {
    label: &'a str,
    topology: wgpu::PrimitiveTopology,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    blend: wgpu::BlendState,
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    drawn: Drawn,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(drawn.label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: drawn.buffers,
        },
        primitive: wgpu::PrimitiveState { topology: drawn.topology, ..wgpu::PrimitiveState::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(drawn.blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        // Thumbnails are sRGB bytes. On a plain target they go through
        // untouched (the emboss is added to the encoded colour); on an sRGB
        // one the GPU decodes and encodes again round the same arithmetic.
        let picture_format =
            if format.is_srgb() { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
        let layers = device.limits().max_texture_array_layers.min(LAYERS);
        let pictures = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pictures"),
            size: wgpu::Extent3d { width: LAYER, height: LAYER, depth_or_array_layers: layers },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: picture_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let pictures_view = pictures.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..wgpu::TextureViewDescriptor::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pictures"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        // Whole floats, read a texel at a time and never filtered.
        let table = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cells"),
            size: wgpu::Extent3d { width: TABLE_WIDTH, height: TABLE_ROWS, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let table_view = table.create_view(&wgpu::TextureViewDescriptor::default());
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cells"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cells"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&pictures_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&table_view) },
            ],
        });

        let cells_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cells"),
            source: wgpu::ShaderSource::Wgsl(include_str!("cells.wgsl").into()),
        });
        let cells_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cells"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        // A cell adds its share of each pixel to what's there: cells never
        // overlap, so where two meet in a pixel their shares sum, over the
        // black the frame is cleared to.
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let cells = pipeline(
            device,
            &cells_shader,
            &cells_layout,
            format,
            Drawn {
                label: "cells",
                // The rectangle: four corners from the vertex's number.
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Placed>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4, 1 => Float32x2, 2 => Float32, 3 => Sint32, 4 => Uint32x2
                    ],
                })],
                blend: wgpu::BlendState { color: add, alpha: wgpu::BlendComponent::REPLACE },
            },
        );

        let overlay_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay"),
            source: wgpu::ShaderSource::Wgsl(OVERLAY_SHADER.into()),
        });
        let overlay_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let overlay = pipeline(
            device,
            &overlay_shader,
            &overlay_layout,
            format,
            Drawn {
                label: "overlay",
                topology: wgpu::PrimitiveTopology::TriangleList,
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<panel::Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
                })],
                blend: wgpu::BlendState::ALPHA_BLENDING,
            },
        );

        Renderer {
            cells,
            overlay,
            globals,
            bind,
            pictures,
            layers,
            table,
            rows: 0,
            placed: Growing::new(device, "placed", 16 * 1024),
            overlay_vertices: Growing::new(device, "overlay", 64 * 1024),
        }
    }

    /// How many pictures the texture array holds.
    pub fn layers(&self) -> u32 {
        self.layers
    }

    /// A new tile: its cells' rows replace the last one's. Nothing else of
    /// the tile is on the GPU, so a change of roundness or gap is this write.
    pub fn set_cells(&mut self, queue: &wgpu::Queue, table: &Table) {
        self.rows = table.rows.min(TABLE_ROWS);
        if self.rows == 0 {
            return;
        }
        let texel = size_of::<[f32; 4]>() as u32;
        queue.write_texture(
            self.table.as_image_copy(),
            bytemuck::cast_slice(&table.texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(TABLE_WIDTH * texel),
                rows_per_image: Some(self.rows),
            },
            wgpu::Extent3d { width: TABLE_WIDTH, height: self.rows, depth_or_array_layers: 1 },
        );
    }

    /// Puts a picture's pixels ([`LAYER`] square) in `layer`.
    pub fn upload(&self, queue: &wgpu::Queue, layer: u32, pixels: &image::RgbaImage) {
        if pixels.dimensions() != (LAYER, LAYER) || layer >= self.layers {
            return;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.pictures,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                aspect: wgpu::TextureAspect::All,
            },
            pixels.as_raw(),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(LAYER * 4), rows_per_image: Some(LAYER) },
            wgpu::Extent3d { width: LAYER, height: LAYER, depth_or_array_layers: 1 },
        );
    }

    /// One frame into `view` (the window's surface, or a texture).
    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, view: &wgpu::TextureView, scene: &Scene) {
        let Scene { globals, placed, overlay } = scene;
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(globals));
        self.placed.write(device, queue, bytemuck::cast_slice(placed));
        self.overlay_vertices.write(device, queue, bytemuck::cast_slice(overlay));

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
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
            if self.rows > 0 && !placed.is_empty() {
                pass.set_pipeline(&self.cells);
                pass.set_bind_group(0, &self.bind, &[]);
                pass.set_vertex_buffer(0, self.placed.buffer.slice(..));
                pass.draw(0..4, 0..placed.len() as u32);
            }
            if !overlay.is_empty() {
                pass.set_pipeline(&self.overlay);
                pass.set_vertex_buffer(0, self.overlay_vertices.buffer.slice(..));
                pass.draw(0..overlay.len() as u32, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
    }
}
