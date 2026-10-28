//! Renders a recipe into a mask on the GPU: one compute pass per step
//! (`steps.wgsl`), each reading the previous result and writing a new buffer,
//! then one read back. The designer's own wgpu device, separate from Slint's:
//! a 512 × 512 mask is a 1 MB copy, and it keeps the UI toolkit out of this.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use wgpu::util::DeviceExt;

use crate::recipe::{Mode, NoiseKind, Op, Recipe, Source};

const ENTRIES: [&str; 10] =
    ["noise", "shape", "levels", "threshold", "blur", "invert", "warp", "combine", "copy", "vignette"];

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    pipelines: HashMap<&'static str, wgpu::ComputePipeline>,
    /// Bound where a pass has no `src` or `aux`, so every pass shares one layout.
    unused: wgpu::Buffer,
    images: HashMap<(PathBuf, u32, u32), Vec<f32>>,
}

/// What a pass gets in its uniform block (`Params` in `steps.wgsl`).
#[derive(Default)]
struct Params {
    seed: u32,
    mode: u32,
    p: [f32; 4],
}

/// A finished render: the mask in 0..1, row by row, and anything that went
/// wrong without stopping it (an unreadable image renders black).
pub struct Render {
    pub mask: Vec<f32>,
    pub warnings: Vec<String>,
}

impl Renderer {
    pub fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .map_err(|e| format!("no GPU adapter: {e}"))?;
        if !adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS) {
            return Err(format!("{} can't run compute shaders", adapter.get_info().name));
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("brush designer"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| format!("no GPU device: {e}"))?;

        let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("step"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                storage(1, true),
                storage(2, true),
                storage(3, false),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("step"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::include_wgsl!("steps.wgsl"));
        let pipelines = ENTRIES
            .into_iter()
            .map(|entry| {
                let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&pipeline_layout),
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                });
                (entry, pipeline)
            })
            .collect();
        let unused = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("unused"),
            size: 16,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        Ok(Renderer { device, queue, layout, pipelines, unused, images: HashMap::new() })
    }

    /// Renders `recipe`. `bundle` is the brush's directory, for image sources
    /// saved relative to it.
    pub fn render(&mut self, recipe: &Recipe, bundle: Option<&Path>) -> Render {
        let (width, height) = (recipe.width, recipe.height);
        let mut warnings = Vec::new();
        let mut encoder = self.device.create_command_encoder(&Default::default());

        let mut mask = self.source(&mut encoder, &recipe.source, (width, height), bundle, &mut warnings);
        for op in &recipe.steps {
            mask = match op {
                Op::Levels { black, white, gamma } => {
                    let params = Params { p: [*black, *white, *gamma, 0.0], ..Default::default() };
                    self.pass(&mut encoder, "levels", (width, height), params, Some(&mask), None)
                }
                Op::Threshold { level, softness } => {
                    let params = Params { p: [*level, *softness, 0.0, 0.0], ..Default::default() };
                    self.pass(&mut encoder, "threshold", (width, height), params, Some(&mask), None)
                }
                Op::Blur { radius } => {
                    let along = |mode| Params { mode, p: [*radius, 0.0, 0.0, 0.0], ..Default::default() };
                    let x = self.pass(&mut encoder, "blur", (width, height), along(0), Some(&mask), None);
                    self.pass(&mut encoder, "blur", (width, height), along(1), Some(&x), None)
                }
                Op::Invert => self.pass(&mut encoder, "invert", (width, height), Params::default(), Some(&mask), None),
                Op::Warp { amount, scale, seed } => {
                    let params = Params { seed: *seed, p: [*amount, *scale, 0.0, 0.0], ..Default::default() };
                    self.pass(&mut encoder, "warp", (width, height), params, Some(&mask), None)
                }
                Op::Combine { mode, source } => {
                    let other = self.source(&mut encoder, source, (width, height), bundle, &mut warnings);
                    let mode = match mode {
                        Mode::Multiply => 0,
                        Mode::Screen => 1,
                        Mode::Min => 2,
                        Mode::Max => 3,
                    };
                    let params = Params { mode, ..Default::default() };
                    self.pass(&mut encoder, "combine", (width, height), params, Some(&mask), Some(&other))
                }
            };
        }

        let size = mask.size();
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_buffer_to_buffer(&mask, 0, &readback, 0, size);
        self.queue.submit([encoder.finish()]);

        let (done, mapped) = mpsc::channel();
        readback.map_async(wgpu::MapMode::Read, .., move |result| {
            // The receiver is waiting just below; if it's gone there's nobody to tell.
            let _ = done.send(result);
        });
        let mapped = self
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())
            .and_then(|_| mapped.recv().map_err(|e| e.to_string()))
            .and_then(|result| result.map_err(|e| e.to_string()));
        let mask = match mapped.and_then(|()| readback.get_mapped_range(..).map_err(|e| e.to_string())) {
            Ok(view) => view.as_chunks::<4>().0.iter().map(|&bytes| f32::from_le_bytes(bytes)).collect(),
            Err(e) => {
                warnings.push(format!("GPU read back failed: {e}"));
                vec![0.0; (width * height) as usize]
            }
        };
        Render { mask, warnings }
    }

    fn source(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        source: &Source,
        size: (u32, u32),
        bundle: Option<&Path>,
        warnings: &mut Vec<String>,
    ) -> wgpu::Buffer {
        let (mask, vignette) = match source {
            Source::Noise { noise, scale, octaves, seed, vignette } => {
                let mode = match noise {
                    NoiseKind::Value => 0,
                    NoiseKind::Perlin => 1,
                };
                let params = Params { seed: *seed, mode, p: [*scale, *octaves as f32, 0.0, 0.0] };
                (self.pass(encoder, "noise", size, params, None, None), *vignette)
            }
            Source::Shape { size: diameter, aspect, falloff } => {
                let params = Params { p: [*diameter, *aspect, *falloff, 0.0], ..Default::default() };
                // A shape has its own falloff, so no vignette.
                (self.pass(encoder, "shape", size, params, None, None), 0.0)
            }
            Source::Image { file, vignette } => {
                let pixels = self.image(file, size, bundle).unwrap_or_else(|why| {
                    warnings.push(why);
                    vec![0.0; (size.0 * size.1) as usize]
                });
                let bytes: Vec<u8> = pixels.iter().flat_map(|v| v.to_le_bytes()).collect();
                // Copied into a pass's own buffer, like every other source.
                let upload = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("image"),
                    contents: &bytes,
                    usage: wgpu::BufferUsages::STORAGE,
                });
                (self.pass(encoder, "copy", size, Params::default(), Some(&upload), None), *vignette)
            }
        };
        if vignette <= 0.0 {
            return mask;
        }
        let params = Params { p: [vignette, 0.0, 0.0, 0.0], ..Default::default() };
        self.pass(encoder, "vignette", size, params, Some(&mask), None)
    }

    /// An image as greyscale in 0..1, cropped to fill the mask. Cached, since
    /// the recipe re-renders on every change.
    fn image(&mut self, file: &str, (width, height): (u32, u32), bundle: Option<&Path>) -> Result<Vec<f32>, String> {
        if file.is_empty() {
            return Err("choose an image for the image source".to_owned());
        }
        let path = match bundle {
            Some(dir) if Path::new(file).is_relative() => dir.join(file),
            _ => PathBuf::from(file),
        };
        let key = (path, width, height);
        if let Some(pixels) = self.images.get(&key) {
            return Ok(pixels.to_vec());
        }
        let image = image::open(&key.0).map_err(|e| format!("can't read {}: {e}", key.0.display()))?;
        let pixels = image.resize_to_fill(width, height, image::imageops::FilterType::Triangle).to_luma32f().into_raw();
        self.images.insert(key, pixels.to_vec());
        Ok(pixels)
    }

    fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        entry: &str,
        (width, height): (u32, u32),
        params: Params,
        src: Option<&wgpu::Buffer>,
        aux: Option<&wgpu::Buffer>,
    ) -> wgpu::Buffer {
        let dst = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(entry),
            size: u64::from(width) * u64::from(height) * 4,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let words = [width, height, params.seed, params.mode].map(u32::to_le_bytes);
        let floats = params.p.map(f32::to_le_bytes);
        let uniform = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(entry),
            contents: &[words, floats].concat().concat(),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(entry),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: src.unwrap_or(&self.unused).as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: aux.unwrap_or(&self.unused).as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: dst.as_entire_binding() },
            ],
        });
        let mut pass =
            encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some(entry), timestamp_writes: None });
        pass.set_pipeline(&self.pipelines[entry]);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
        drop(pass);
        dst
    }
}
