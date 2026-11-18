//! The heads-up display, drawn by the binary on top of the frame the renderer
//! produced: the crosshair, the contextual hint line, the click-to-play
//! overlay and the F3 numbers (`src/main.js`, `src/style.css`, `src/perf.js`).
//!
//! Everything is flat coloured rectangles in window pixels; text is laid out
//! from the built-in bitmap face. Geometry is rebuilt only when what is shown
//! changes.

use bytemuck::{Pod, Zeroable};

use crate::font;

/// Crosshair: a 6 px dot, `rgba(255, 255, 255, 0.75)`.
const CROSSHAIR: [f32; 4] = [1.0, 1.0, 1.0, 0.75];
/// Hint line and perf text: `rgba(255, 255, 255, 0.6)`.
const TEXT: [f32; 4] = [1.0, 1.0, 1.0, 0.6];
/// Click-to-play backdrop: `rgba(11, 13, 16, 0.72)`.
const BACKDROP: [f32; 4] = [11.0 / 255.0, 13.0 / 255.0, 16.0 / 255.0, 0.72];
/// Click-to-play text: `#e8ecf1`, the body lines at 75 % opacity.
const TITLE: [f32; 4] = [232.0 / 255.0, 236.0 / 255.0, 241.0 / 255.0, 1.0];
const BODY: [f32; 4] = [232.0 / 255.0, 236.0 / 255.0, 241.0 / 255.0, 0.75];

const OVERLAY_TITLE: &str = "zymeGallery";
const OVERLAY_LINES: [&str; 3] = [
    "Click to play · WASD to move · Mouse to look · Space to jump",
    "Click a canvas to pick it up · aim at a wall & click to hang it · click a hung piece to take it down",
    "Press Esc to release the mouse",
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 2],
    color: [f32; 4],
}

/// What the HUD shows this frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hud {
    /// The pointer is captured: crosshair and hint show, the overlay hides.
    pub captured: bool,
    pub hint: Option<&'static str>,
    pub perf: Option<String>,
    pub width: u32,
    pub height: u32,
    /// Window scale factor; CSS pixel sizes are multiplied by it.
    pub scale: f32,
}

const SHADER: &str = "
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

/// Builds rectangles in window pixels and converts them to clip space.
struct Canvas2d {
    vertices: Vec<Vertex>,
    width: f32,
    height: f32,
}

impl Canvas2d {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        let to_clip =
            |px: f32, py: f32| [px / self.width * 2.0 - 1.0, 1.0 - py / self.height * 2.0];
        let (a, b, c, d) = (
            to_clip(x, y),
            to_clip(x + w, y),
            to_clip(x, y + h),
            to_clip(x + w, y + h),
        );
        for position in [a, c, b, b, c, d] {
            self.vertices.push(Vertex { position, color });
        }
    }

    /// Text with its top-left corner at `(x, y)`, `size` window pixels per
    /// font pixel.
    fn text(&mut self, text: &str, x: f32, y: f32, size: f32, color: [f32; 4]) {
        font::layout(text, |fx, fy, run| {
            self.rect(
                x + fx as f32 * size,
                y + fy as f32 * size,
                run as f32 * size,
                size,
                color,
            );
        });
    }

    /// One line of text centred on `centre_x`.
    fn centred(&mut self, text: &str, centre_x: f32, y: f32, size: f32, color: [f32; 4]) {
        let width = font::text_width(text) as f32 * size;
        self.text(text, (centre_x - width / 2.0).round(), y, size, color);
    }
}

/// Lay the HUD out as triangles in clip space.
fn build(hud: &Hud) -> Vec<Vertex> {
    let mut canvas = Canvas2d {
        vertices: Vec::new(),
        width: hud.width.max(1) as f32,
        height: hud.height.max(1) as f32,
    };
    let (w, h) = (canvas.width, canvas.height);
    // Whole window pixels per font pixel, so glyph edges stay crisp.
    let unit = hud.scale.round().max(1.0);
    let glyph_h = font::GLYPH_H as f32;

    if hud.captured {
        // A 6 px dot: rows 2, 4, 6, 6, 4, 2 wide.
        let (cx, cy) = ((w / 2.0).round(), (h / 2.0).round());
        for (row, half) in [1.0, 2.0, 3.0, 3.0, 2.0, 1.0].into_iter().enumerate() {
            canvas.rect(
                cx - half * unit,
                cy + (row as f32 - 3.0) * unit,
                half * 2.0 * unit,
                unit,
                CROSSHAIR,
            );
        }
        if let Some(hint) = hud.hint {
            // bottom: 2.25rem, font-size 0.8rem.
            let size = unit * 2.0;
            let y = h - 36.0 * hud.scale - glyph_h * size;
            canvas.centred(hint, w / 2.0, y.round(), size, TEXT);
        }
    } else {
        canvas.rect(0.0, 0.0, w, h, BACKDROP);
        let title_size = unit * 4.0;
        let body_size = unit * 2.0;
        // Shrink the body if the longest line would not fit the window.
        let longest = OVERLAY_LINES
            .iter()
            .map(|line| font::text_width(line))
            .max()
            .unwrap_or(1) as f32;
        let body_size = if longest * body_size > w * 0.96 {
            (body_size / 2.0).max(1.0)
        } else {
            body_size
        };
        let gap = 12.0 * hud.scale;
        let total = glyph_h * title_size + (glyph_h * body_size + gap) * OVERLAY_LINES.len() as f32;
        let mut y = ((h - total) / 2.0).round();
        canvas.centred(OVERLAY_TITLE, w / 2.0, y, title_size, TITLE);
        y += glyph_h * title_size + gap;
        for line in OVERLAY_LINES {
            canvas.centred(line, w / 2.0, y, body_size, BODY);
            y += glyph_h * body_size + gap;
        }
    }

    if let Some(perf) = &hud.perf {
        // top / left: 0.75rem.
        let margin = (12.0 * hud.scale).round();
        canvas.text(perf, margin, margin, unit * 2.0, TEXT);
    }
    canvas.vertices
}

/// The HUD's GPU state.
pub struct Overlay {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    capacity: u64,
    vertex_count: u32,
    shown: Option<Hud>,
}

fn vertex_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hud"),
        size: capacity * size_of::<Vertex>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Overlay {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hud"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hud"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
                })],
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
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let capacity = 4096;
        Self {
            pipeline,
            buffer: vertex_buffer(device, capacity),
            capacity,
            vertex_count: 0,
            shown: None,
        }
    }

    /// Draw the HUD over what is already in `view`.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        hud: Hud,
    ) {
        if self.shown.as_ref() != Some(&hud) {
            let vertices = build(&hud);
            if vertices.len() as u64 > self.capacity {
                self.capacity = (vertices.len() as u64).next_power_of_two();
                self.buffer = vertex_buffer(device, self.capacity);
            }
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&vertices));
            self.vertex_count = vertices.len() as u32;
            self.shown = Some(hud);
        }
        if self.vertex_count == 0 {
            return;
        }
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("hud") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.buffer.slice(..));
            pass.draw(0..self.vertex_count, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hud(captured: bool) -> Hud {
        Hud {
            captured,
            hint: None,
            perf: None,
            width: 1280,
            height: 720,
            scale: 1.0,
        }
    }

    fn bounds(vertices: &[Vertex]) -> ([f32; 2], [f32; 2]) {
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for v in vertices {
            for axis in 0..2 {
                lo[axis] = lo[axis].min(v.position[axis]);
                hi[axis] = hi[axis].max(v.position[axis]);
            }
        }
        (lo, hi)
    }

    #[test]
    fn captured_shows_a_six_pixel_crosshair_at_the_centre() {
        let vertices = build(&hud(true));
        assert_eq!(vertices.len(), 6 * 6);
        let (lo, hi) = bounds(&vertices);
        // 6 px of 1280 × 720, centred, in clip space.
        assert!((hi[0] - lo[0] - 6.0 / 640.0).abs() < 1e-6);
        assert!((hi[1] - lo[1] - 6.0 / 360.0).abs() < 1e-6);
        assert!((hi[0] + lo[0]).abs() < 1e-6 && (hi[1] + lo[1]).abs() < 1e-6);
        assert!(vertices.iter().all(|v| v.color == CROSSHAIR));
    }

    #[test]
    fn the_hint_sits_centred_near_the_bottom() {
        let with_hint = Hud {
            hint: Some("click to hang"),
            ..hud(true)
        };
        let vertices = build(&with_hint);
        let text: Vec<Vertex> = vertices.into_iter().filter(|v| v.color == TEXT).collect();
        assert!(!text.is_empty());
        let (lo, hi) = bounds(&text);
        assert!((hi[0] + lo[0]).abs() < 4.0 / 640.0, "not centred");
        // Baseline 36 px above the bottom edge, 14 px tall.
        assert!((lo[1] - (-1.0 + 36.0 / 360.0)).abs() < 1e-5);
        assert!((hi[1] - lo[1] - 14.0 / 360.0).abs() < 1e-5);
    }

    #[test]
    fn not_captured_shows_the_click_to_play_overlay_and_no_crosshair() {
        let vertices = build(&hud(false));
        // The backdrop covers the whole window.
        let (lo, hi) = bounds(&vertices[..6]);
        assert_eq!((lo, hi), ([-1.0, -1.0], [1.0, 1.0]));
        assert!(vertices[..6].iter().all(|v| v.color == BACKDROP));
        assert!(vertices.iter().any(|v| v.color == TITLE));
        assert!(vertices.iter().any(|v| v.color == BODY));
        assert!(!vertices.iter().any(|v| v.color == CROSSHAIR));
        // Nothing is laid out outside the window.
        let (lo, hi) = bounds(&vertices);
        assert!(lo[0] >= -1.0 && hi[0] <= 1.0 && lo[1] >= -1.0 && hi[1] <= 1.0);
    }

    #[test]
    fn the_perf_text_sits_in_the_top_left_corner() {
        let with_perf = Hud {
            perf: Some("frame 1".into()),
            ..hud(true)
        };
        let text: Vec<Vertex> = build(&with_perf)
            .into_iter()
            .filter(|v| v.color == TEXT)
            .collect();
        let (lo, hi) = bounds(&text);
        assert!((lo[0] - (-1.0 + 12.0 / 640.0)).abs() < 1e-5);
        assert!((hi[1] - (1.0 - 12.0 / 360.0)).abs() < 1e-5);
    }
}
