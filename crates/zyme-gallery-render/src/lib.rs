//! zymeGallery renderer: draws a [`gallery_core::Scene`] with wgpu into a
//! `wgpu::TextureView` it is handed.
//!
//! It never creates a window or a surface, so the host decides how frames
//! reach the screen. It uses nothing outside wgpu's downlevel defaults (no
//! compute, no storage buffers, no base-instance draws), so it runs on the
//! OpenGL ES 3 backend as well as Vulkan.

pub mod lighting;
pub mod mesh;
pub mod pictures;
pub mod textures;
pub mod weave;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use std::sync::Arc;

use gallery_core::scene::{BACKGROUND_SRGB, GHOST_COLOR_SRGB, GHOST_OPACITY};
use gallery_core::{CanvasKey, Event, Level, PictureSource, Scene};

use lighting::{Lights, PANEL_COLOR, hex_to_linear, panel_uniform};
use mesh::{Mesh, Vertex};
use pictures::{Bound, Pictures};
use textures::{GpuTexture, Pixels, TextureError};

/// MSAA sample count (`antialias: true` in the JS renderer).
pub const SAMPLE_COUNT: u32 = 4;

/// What a host may choose about how the room is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOptions {
    /// Samples per pixel: 4 (the JavaScript's antialiasing, the default) or 1
    /// (none). One sample is for a software rasteriser, where 4× costs about
    /// a third of the frame; lighting and materials are the same either way.
    pub samples: u32,
    /// Anisotropy of every mipmapped texture: [`ANISOTROPY`] by default, 1
    /// for none. Held to 1..=16, which is what a sampler takes.
    pub anisotropy: u16,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            samples: SAMPLE_COUNT,
            anisotropy: ANISOTROPY,
        }
    }
}
/// Anisotropy of every mipmapped texture (`FLOOR_ANISOTROPY`, `WALL_ANISOTROPY`
/// and the canvas textures all sit at 4).
pub const ANISOTROPY: u16 = 4;
/// Plaster base white `#ebe8e1` the colour map is blended toward.
pub const PLASTER_BASE: [u8; 3] = [0xeb, 0xe8, 0xe1];
/// How much of the plaster colour map survives the blend.
pub const PLASTER_INFLUENCE: f32 = 0.2;
/// The plaster normal map's `normalScale`.
pub const PLASTER_BUMP: f32 = 0.45;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

/// The seven level maps as encoded image bytes (the JPEGs under
/// `public/textures/`). The renderer never touches the disk; the host hands
/// these over.
#[derive(Debug, Clone, Copy)]
pub struct LevelMaps<'a> {
    pub floor_color: &'a [u8],
    pub floor_normal: &'a [u8],
    pub floor_roughness: &'a [u8],
    pub floor_ao: &'a [u8],
    pub wall_color: &'a [u8],
    pub wall_normal: &'a [u8],
    pub wall_roughness: &'a [u8],
}

/// What one frame cost, for an overlay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameInfo {
    pub draw_calls: u32,
    pub triangles: u32,
}

/// What the renderer holds, for an overlay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResourceInfo {
    /// Render pipelines (three's "programs").
    pub pipelines: u32,
    /// Textures on the GPU.
    pub textures: u32,
    /// Meshes on the GPU (three's "geometries").
    pub meshes: u32,
    /// Bytes of texture memory, mip chains included.
    pub texture_bytes: u64,
}

/// Pipelines: the lit level and the unlit shader in three states.
const PIPELINE_COUNT: u32 = 4;
/// Static textures: seven level maps, the weave and a white texel.
const STATIC_TEXTURE_COUNT: u32 = 9;
/// Meshes: floor, walls, panels and the canvas box.
const MESH_COUNT: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    sky: [f32; 4],
    ground: [f32; 4],
    ambient: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    params: [f32; 4],
}

/// Per-instance data of the unlit pipeline: a model matrix, a tint (linear
/// RGB multiplier, opacity) and whether the panels' bounce shades it (x: 1
/// for a canvas, 0 for the emissive panels and the ghost).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct Instance {
    model: [[f32; 4]; 4],
    tint: [f32; 4],
    shade: [f32; 4],
}

impl Instance {
    fn new(model: Mat4, rgb: Vec3, opacity: f32, shaded: bool) -> Self {
        Self {
            model: model.to_cols_array_2d(),
            tint: rgb.extend(opacity).to_array(),
            shade: [if shaded { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
        }
    }
}

struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
}

impl GpuMesh {
    fn new(device: &wgpu::Device, label: &str, mesh: &Mesh) -> Self {
        Self {
            vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            index_count: mesh.indices.len() as u32,
        }
    }

    fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, info: &mut FrameInfo) {
        self.bind(pass);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        info.draw_calls += 1;
        info.triangles += self.index_count / 3;
    }
}

struct Targets {
    width: u32,
    height: u32,
    /// The multisampled colour target, when multisampling.
    color: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
}

/// One lit level batch: its mesh and its four maps.
struct LitBatch {
    mesh: GpuMesh,
    bind: wgpu::BindGroup,
}

/// The renderer. One per device and target format.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    samples: u32,
    targets: Option<Targets>,
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    /// The ceiling panels for the bounce, rewritten with the level.
    panels_uniform: wgpu::Buffer,
    lights: Lights,
    level_pipeline: wgpu::RenderPipeline,
    floor: LitBatch,
    walls: LitBatch,
    unlit: UnlitPipelines,
    white_bind: wgpu::BindGroup,
    panels: GpuMesh,
    panel_instance: wgpu::Buffer,
    /// Unit box: indices `0..30` are the five weave faces, `30..36` the front.
    canvas_box: GpuMesh,
    weave_bind: wgpu::BindGroup,
    /// One [`Instance`] per canvas, rewritten every frame.
    instances: wgpu::Buffer,
    instance_capacity: usize,
    instance_scratch: Vec<Instance>,
    pictures: Option<Pictures>,
    /// Bytes of the static textures (level maps, weave, white).
    static_texture_bytes: u64,
}

/// Indices of the weave faces and of the picture face in the canvas box.
const WEAVE_INDICES: std::ops::Range<u32> = 0..30;
const FRONT_INDICES: std::ops::Range<u32> = 30..36;
/// Instances the canvas buffer starts with room for.
const INITIAL_INSTANCES: usize = 256;

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("canvas instances"),
        size: (capacity * size_of::<Instance>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// A 1 × 1 × 1 `BoxGeometry` with its indices reordered as
/// `mergeCanvasGroups` does: the five weave faces first, the +Z face last.
fn canvas_box_mesh() -> Mesh {
    let mut mesh = mesh::box_mesh(Vec3::ZERO, Vec3::ONE, &[glam::Vec2::ONE; 6]);
    let front = mesh::FRONT_FACE * 6;
    let picture: Vec<u32> = mesh.indices.drain(front..front + 6).collect();
    mesh.indices.extend(picture);
    mesh
}

/// The unlit pipeline and what its bind groups are made from.
struct UnlitPipelines {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Opaque, back faces culled: canvases.
    opaque: wgpu::RenderPipeline,
    /// Opaque, double sided: ceiling panels.
    double_sided: wgpu::RenderPipeline,
    /// Alpha blended, double sided, no depth write: the placement ghost.
    blended: wgpu::RenderPipeline,
}

// Location 11, the bounce, after the instance attributes (5 to 10), which
// share the unlit pipeline's locations.
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3, 4 => Float32x3,
    11 => Float32
];
const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4,
    10 => Float32x4
];

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX_ATTRIBUTES,
    }
}

fn instance_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: size_of::<Instance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &INSTANCE_ATTRIBUTES,
    }
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// Trilinear, anisotropy 4 unless the host chose otherwise. `repeat` for the
/// tiling level maps, clamped for pictures.
fn sampler(device: &wgpu::Device, repeat: bool, anisotropy: u16) -> wgpu::Sampler {
    let mode = if repeat {
        wgpu::AddressMode::Repeat
    } else {
        wgpu::AddressMode::ClampToEdge
    };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(if repeat { "repeat" } else { "clamp" }),
        address_mode_u: mode,
        address_mode_v: mode,
        address_mode_w: mode,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: anisotropy.clamp(1, 16),
        ..wgpu::SamplerDescriptor::default()
    })
}

struct PipelineState {
    label: &'static str,
    cull: Option<wgpu::Face>,
    blend: Option<wgpu::BlendState>,
    depth_write: bool,
}

fn pipeline(
    device: &wgpu::Device,
    (format, samples): (wgpu::TextureFormat, u32),
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    state: &PipelineState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(state.label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: state.cull,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(state.depth_write),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..wgpu::MultisampleState::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: state.blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Decode one level map and upload it with a full mip chain.
fn level_map(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    bytes: &[u8],
    srgb: bool,
    edit: impl FnOnce(&mut Pixels),
) -> Result<GpuTexture, TextureError> {
    let mut pixels =
        Pixels::decode(bytes).map_err(|err| TextureError(format!("{label}: {err}")))?;
    edit(&mut pixels);
    textures::upload(
        device,
        queue,
        label,
        &textures::mip_chain(pixels, srgb),
        srgb,
    )
}

impl Renderer {
    /// Build every static resource for `level`. `format` is the format of the
    /// views later handed to [`Renderer::render`]: with a plain format the
    /// shaders encode sRGB themselves (blending and the MSAA resolve then act
    /// on encoded values, exactly as three.js does on a WebGL canvas); with an
    /// `*Srgb` format the GPU encodes.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        level: &Level,
        maps: &LevelMaps<'_>,
    ) -> Result<Self, TextureError> {
        Self::with_options(device, queue, format, level, maps, RenderOptions::default())
    }

    /// [`Renderer::new`] with choices other than the defaults.
    pub fn with_options(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        level: &Level,
        maps: &LevelMaps<'_>,
        options: RenderOptions,
    ) -> Result<Self, TextureError> {
        // Anything but 4 means "no multisampling".
        let samples = if options.samples == SAMPLE_COUNT {
            SAMPLE_COUNT
        } else {
            1
        };
        let target = (format, samples);
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // The ceiling panels for the bounce: fixed for the level's life, and
        // rewritten when the space changes ([`Renderer::set_level`]).
        let panels_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ceiling panels"),
            contents: bytemuck::cast_slice(&panel_uniform(&level.ceiling_panels())),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                uniform_entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT),
            ],
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: panels_uniform.as_entire_binding(),
                },
            ],
        });

        // --- Lit level pipeline ------------------------------------------
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                sampler_entry(1),
                texture_entry(2),
                texture_entry(3),
                texture_entry(4),
                texture_entry(5),
            ],
        });
        let level_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("level"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("shaders/bounce.wgsl"),
                    include_str!("shaders/level.wgsl")
                )
                .into(),
            ),
        });
        let level_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("level"),
            bind_group_layouts: &[Some(&globals_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        let level_pipeline = pipeline(
            device,
            target,
            &level_layout,
            &level_shader,
            &[Some(vertex_layout())],
            &PipelineState {
                label: "level",
                cull: Some(wgpu::Face::Back),
                blend: None,
                depth_write: true,
            },
        );

        let repeat = sampler(device, true, options.anisotropy);
        let white = textures::upload(
            device,
            queue,
            "white",
            &[Pixels::solid(1, 1, [255; 4])],
            false,
        )?;
        let none = |_: &mut Pixels| {};
        let floor_color = level_map(device, queue, "floor colour", maps.floor_color, true, none)?;
        let floor_normal = level_map(
            device,
            queue,
            "floor normal",
            maps.floor_normal,
            false,
            none,
        )?;
        let floor_rough = level_map(
            device,
            queue,
            "floor roughness",
            maps.floor_roughness,
            false,
            none,
        )?;
        let floor_ao = level_map(device, queue, "floor ao", maps.floor_ao, false, none)?;
        let wall_color = level_map(device, queue, "wall colour", maps.wall_color, true, |p| {
            textures::blend_toward(p, PLASTER_BASE, PLASTER_INFLUENCE);
        })?;
        let wall_normal = level_map(device, queue, "wall normal", maps.wall_normal, false, none)?;
        let wall_rough = level_map(
            device,
            queue,
            "wall roughness",
            maps.wall_roughness,
            false,
            none,
        )?;
        let texture_bytes: u64 = [
            &white,
            &floor_color,
            &floor_normal,
            &floor_rough,
            &floor_ao,
            &wall_color,
            &wall_normal,
            &wall_rough,
        ]
        .iter()
        .map(|t| t.bytes)
        .sum();

        let material = |label: &str, params: [f32; 4], maps: [&GpuTexture; 4]| {
            let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &material_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&repeat),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&maps[0].view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&maps[1].view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&maps[2].view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&maps[3].view),
                    },
                ],
            })
        };
        // Wood: normalScale 1, aoMapIntensity 1. Plaster: normalScale 0.45 and
        // no AO map (a white texel makes the occlusion term 1).
        let floor_bind = material(
            "wood floor",
            [1.0, 1.0, 0.0, 0.0],
            [&floor_color, &floor_normal, &floor_rough, &floor_ao],
        );
        let wall_bind = material(
            "plaster wall",
            [PLASTER_BUMP, 1.0, 0.0, 0.0],
            [&wall_color, &wall_normal, &wall_rough, &white],
        );

        // --- Unlit pipeline ----------------------------------------------
        let unlit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("unlit"),
            entries: &[sampler_entry(0), texture_entry(1)],
        });
        let unlit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("unlit"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("shaders/bounce.wgsl"),
                    include_str!("shaders/unlit.wgsl")
                )
                .into(),
            ),
        });
        let unlit_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("unlit"),
                bind_group_layouts: &[Some(&globals_layout), Some(&unlit_layout)],
                immediate_size: 0,
            });
        let unlit_buffers = [Some(vertex_layout()), Some(instance_layout())];
        let unlit_variant = |state: PipelineState| {
            pipeline(
                device,
                target,
                &unlit_pipeline_layout,
                &unlit_shader,
                &unlit_buffers,
                &state,
            )
        };
        let unlit = UnlitPipelines {
            opaque: unlit_variant(PipelineState {
                label: "unlit",
                cull: Some(wgpu::Face::Back),
                blend: None,
                depth_write: true,
            }),
            double_sided: unlit_variant(PipelineState {
                label: "unlit double sided",
                cull: None,
                blend: None,
                depth_write: true,
            }),
            blended: unlit_variant(PipelineState {
                label: "unlit blended",
                cull: None,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                depth_write: false,
            }),
            sampler: sampler(device, false, options.anisotropy),
            layout: unlit_layout,
        };
        let white_bind = unlit.bind(device, "white", &white.view);
        let weave = textures::upload(
            device,
            queue,
            "canvas weave",
            &textures::mip_chain(weave::weave_pixels(), true),
            true,
        )?;
        let weave_bind = unlit.bind(device, "canvas weave", &weave.view);
        let texture_bytes: u64 = texture_bytes + weave.bytes;

        let meshes = mesh::level_meshes(level);
        let panel_instance = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("panel instance"),
            contents: bytemuck::bytes_of(&Instance::new(
                Mat4::IDENTITY,
                hex_to_linear(PANEL_COLOR),
                1.0,
                false,
            )),
            usage: wgpu::BufferUsages::VERTEX,
        });

        Ok(Self {
            device: device.clone(),
            queue: queue.clone(),
            format,
            samples,
            targets: None,
            globals,
            globals_bind,
            panels_uniform,
            lights: Lights::gallery(),
            level_pipeline,
            floor: LitBatch {
                mesh: GpuMesh::new(device, "level-floor", &meshes.floor),
                bind: floor_bind,
            },
            walls: LitBatch {
                mesh: GpuMesh::new(device, "level-walls", &meshes.walls),
                bind: wall_bind,
            },
            unlit,
            white_bind,
            panels: GpuMesh::new(device, "ceiling-panels", &meshes.panels),
            panel_instance,
            canvas_box: GpuMesh::new(device, "canvas box", &canvas_box_mesh()),
            weave_bind,
            instances: instance_buffer(device, INITIAL_INSTANCES),
            instance_capacity: INITIAL_INSTANCES,
            instance_scratch: Vec::new(),
            pictures: None,
            static_texture_bytes: texture_bytes,
        })
    }

    /// Draw another level from the next frame on ([532], a switch of
    /// space): its floor, walls and panels, and its panels' bounce. The
    /// maps, pipelines and pictures stay.
    pub fn set_level(&mut self, level: &Level) {
        let meshes = mesh::level_meshes(level);
        self.floor.mesh = GpuMesh::new(&self.device, "level-floor", &meshes.floor);
        self.walls.mesh = GpuMesh::new(&self.device, "level-walls", &meshes.walls);
        self.panels = GpuMesh::new(&self.device, "ceiling-panels", &meshes.panels);
        self.queue.write_buffer(
            &self.panels_uniform,
            0,
            bytemuck::cast_slice(&panel_uniform(&level.ceiling_panels())),
        );
    }

    /// Where picture bytes come from. Starts the decode workers. Call once,
    /// before the first [`Event::PictureAdded`] is applied.
    pub fn set_picture_source(&mut self, source: &Arc<dyn PictureSource>) {
        self.pictures = Some(Pictures::new(source));
    }

    /// React to the events `gallery-core` raised this frame: load thumbnails
    /// for new canvases, start, upload and free full-tier textures. Then
    /// collect whatever the decode workers finished. Events the renderer has
    /// no part in are ignored.
    pub fn apply_events(&mut self, events: &[Event]) {
        let Some(pictures) = self.pictures.as_mut() else {
            return;
        };
        let (device, queue, unlit) = (&self.device, &self.queue, &self.unlit);
        let mut upload = |label: &str, chain: &[textures::Pixels]| match textures::upload(
            device, queue, label, chain, true,
        ) {
            Ok(texture) => {
                let bind = unlit.bind(device, label, &texture.view);
                Some(Bound::new(bind, texture))
            }
            Err(err) => {
                log::warn!("could not upload {label}: {err}");
                None
            }
        };
        for event in events {
            pictures.apply(event, &mut upload);
        }
        pictures.receive(&mut upload);
    }

    /// Full-tier loads that finished since the last call, as `(key, ok)`.
    /// The host passes each to `Gallery::full_decoded`.
    pub fn take_finished_loads(&mut self) -> Vec<(CanvasKey, bool)> {
        self.pictures
            .as_mut()
            .map(|pictures| pictures.take_finished().collect())
            .unwrap_or_default()
    }

    /// What the renderer currently holds.
    pub fn resources(&self) -> ResourceInfo {
        let (thumbs, fulls) = self.picture_texture_counts();
        ResourceInfo {
            pipelines: PIPELINE_COUNT,
            textures: STATIC_TEXTURE_COUNT + (thumbs + fulls) as u32,
            meshes: MESH_COUNT,
            texture_bytes: self.texture_bytes(),
        }
    }

    /// Bytes of texture memory currently held: RGBA8, mip chains included.
    pub fn texture_bytes(&self) -> u64 {
        self.static_texture_bytes + self.picture_texture_bytes()
    }

    /// Bytes of texture memory held by pictures alone.
    pub fn picture_texture_bytes(&self) -> u64 {
        self.pictures.as_ref().map_or(0, Pictures::bytes)
    }

    /// Thumbnails and full-tier textures currently on the GPU.
    pub fn picture_texture_counts(&self) -> (usize, usize) {
        self.pictures.as_ref().map_or((0, 0), Pictures::counts)
    }

    fn targets(&mut self, width: u32, height: u32) -> &Targets {
        let stale = self
            .targets
            .as_ref()
            .is_none_or(|t| t.width != width || t.height != height);
        if stale {
            self.targets = None;
        }
        let (device, format, samples) = (&self.device, self.format, self.samples);
        self.targets.get_or_insert_with(|| {
            let make = |label, format| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: samples,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    })
                    .create_view(&wgpu::TextureViewDescriptor::default())
            };
            Targets {
                width,
                height,
                // With one sample the scene is drawn straight into the view
                // it was handed; only the depth buffer is the renderer's own.
                color: (samples > 1).then(|| make("msaa-color", format)),
                depth: make("depth", DEPTH_FORMAT),
            }
        })
    }

    /// Draw `scene` into `target`, which is `width` × `height` pixels in the
    /// format given to [`Renderer::new`]. Submits its own command buffer.
    pub fn render(
        &mut self,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        scene: &Scene<'_>,
    ) -> FrameInfo {
        let (width, height) = (width.max(1), height.max(1));
        let aspect = width as f32 / height as f32;
        let view_proj: Mat4 = scene.camera.projection(aspect) * scene.camera.view();
        let encode = if self.format.is_srgb() { 0.0 } else { 1.0 };
        let lights = &self.lights;
        let globals = Globals {
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos: scene.camera.position.extend(1.0).to_array(),
            sky: lights.sky.extend(0.0).to_array(),
            ground: lights.ground.extend(0.0).to_array(),
            ambient: lights.ambient.extend(0.0).to_array(),
            sun_dir: lights.sun_dir.extend(0.0).to_array(),
            sun_color: lights.sun_color.extend(0.0).to_array(),
            params: [encode, 0.0, 0.0, 0.0],
        };
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));

        // One instance per canvas: the unit box scaled to its size.
        self.instance_scratch.clear();
        self.instance_scratch
            .extend(scene.canvases.iter().map(|canvas| {
                Instance::new(
                    Mat4::from_scale_rotation_translation(
                        canvas.size,
                        canvas.rotation,
                        canvas.position,
                    ),
                    Vec3::ONE,
                    1.0,
                    true,
                )
            }));
        // The placement ghost rides in the same buffer, after the canvases.
        if let Some(ghost) = &scene.ghost {
            let [r, g, b] = GHOST_COLOR_SRGB.map(srgb_to_linear);
            self.instance_scratch.push(Instance::new(
                Mat4::from_scale_rotation_translation(ghost.size, ghost.rotation, ghost.position),
                Vec3::new(r, g, b),
                GHOST_OPACITY,
                false,
            ));
        }
        if self.instance_scratch.len() > self.instance_capacity {
            self.instance_capacity = self.instance_scratch.len().next_power_of_two();
            self.instances = instance_buffer(&self.device, self.instance_capacity);
        }
        if !self.instance_scratch.is_empty() {
            self.queue.write_buffer(
                &self.instances,
                0,
                bytemuck::cast_slice(&self.instance_scratch),
            );
        }

        let mut info = FrameInfo::default();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        {
            let clear = clear_color(self.format);
            self.targets(width, height);
            let Some(targets) = self.targets.as_ref() else {
                return info;
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: targets.color.as_ref().unwrap_or(target),
                    depth_slice: None,
                    resolve_target: targets.color.as_ref().map(|_| target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        // Multisampled: only the resolve is kept. Otherwise
                        // this attachment is the picture itself.
                        store: if targets.color.is_some() {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.globals_bind, &[]);

            // The panels first: they hang just under the ceiling, so the
            // lit ceiling behind them then fails the depth test instead of
            // being shaded and drawn over ([532]: the hall's lantern is a
            // large part of the frame, and a software rasteriser pays for
            // every fragment it shades).
            pass.set_pipeline(&self.unlit.double_sided);
            pass.set_bind_group(1, &self.white_bind, &[]);
            pass.set_vertex_buffer(1, self.panel_instance.slice(..));
            self.panels.draw(&mut pass, &mut info);

            pass.set_pipeline(&self.level_pipeline);
            for batch in [&self.walls, &self.floor] {
                pass.set_bind_group(1, &batch.bind, &[]);
                batch.mesh.draw(&mut pass, &mut info);
            }

            let count = scene.canvases.len() as u32;
            if count > 0 {
                let stride = size_of::<Instance>() as wgpu::BufferAddress;
                pass.set_pipeline(&self.unlit.opaque);
                self.canvas_box.bind(&mut pass);
                // The five weave faces of every canvas in one instanced draw.
                pass.set_bind_group(1, &self.weave_bind, &[]);
                pass.set_vertex_buffer(1, self.instances.slice(..u64::from(count) * stride));
                pass.draw_indexed(WEAVE_INDICES, 0, 0..count);
                info.draw_calls += 1;
                info.triangles += WEAVE_INDICES.len() as u32 / 3 * count;
                // Each picture face with its own texture. The instance is
                // selected by where the buffer slice starts, never by a base
                // instance, which OpenGL ES 3.0 does not have.
                for (index, canvas) in scene.canvases.iter().enumerate() {
                    let bind = self
                        .pictures
                        .as_ref()
                        .and_then(|pictures| pictures.front(canvas.key, canvas.tier))
                        .unwrap_or(&self.weave_bind);
                    let start = index as wgpu::BufferAddress * stride;
                    pass.set_bind_group(1, bind, &[]);
                    pass.set_vertex_buffer(1, self.instances.slice(start..start + stride));
                    pass.draw_indexed(FRONT_INDICES, 0, 0..1);
                    info.draw_calls += 1;
                    info.triangles += FRONT_INDICES.len() as u32 / 3;
                }
            }

            // The ghost last, over the world: translucent, both sides, no
            // depth write (three: transparent, DoubleSide, renderOrder 999).
            if scene.ghost.is_some() {
                let stride = size_of::<Instance>() as wgpu::BufferAddress;
                let start = wgpu::BufferAddress::from(count) * stride;
                pass.set_pipeline(&self.unlit.blended);
                self.canvas_box.bind(&mut pass);
                pass.set_bind_group(1, &self.white_bind, &[]);
                pass.set_vertex_buffer(1, self.instances.slice(start..start + stride));
                pass.draw_indexed(0..self.canvas_box.index_count, 0, 0..1);
                info.draw_calls += 1;
                info.triangles += self.canvas_box.index_count / 3;
            }
        }
        self.queue.submit([encoder.finish()]);
        info
    }
}

impl UnlitPipelines {
    fn bind(
        &self,
        device: &wgpu::Device,
        label: &str,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
            ],
        })
    }
}

/// sRGB transfer function, byte → linear.
pub fn srgb_to_linear(byte: u8) -> f32 {
    let c = f32::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear → sRGB byte, rounded.
pub fn linear_to_srgb_byte(linear: f32) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let encoded = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

/// The background as a clear value for `format`: linear for an sRGB target
/// (the GPU encodes), already-encoded for a plain one.
fn clear_color(format: wgpu::TextureFormat) -> wgpu::Color {
    let [r, g, b] = BACKGROUND_SRGB;
    let channel = |byte: u8| {
        if format.is_srgb() {
            f64::from(srgb_to_linear(byte))
        } else {
            f64::from(byte) / 255.0
        }
    };
    wgpu::Color {
        r: channel(r),
        g: channel(g),
        b: channel(b),
        a: 1.0,
    }
}
