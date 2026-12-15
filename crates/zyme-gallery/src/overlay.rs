//! The heads-up display and Gallery's chrome, drawn by the binary on top of
//! the frame the renderer produced ([383]): the crosshair, the hint line,
//! the start card, the F3 numbers, the window's own frame and title bar
//! (`frame`) and Gallery's menu (`menu`), in Inter and JetBrains Mono
//! from the coverage atlas (`atlas`), in the desktop's colours and look.
//!
//! Everything is quads (`paint`), laid out again only when what is shown
//! changes, and drawn in one render pass over the room with one pipeline,
//! one texture and one vertex buffer. Nothing of Slint is between the room
//! and the screen.

use bytemuck::{Pod, Zeroable};
use zyme_settings::theme::Look;

use crate::atlas::{self, Atlas, Face, Fonts, Shape, TextStyle};
use crate::frame::Frame;
use crate::menu::Menu;
use crate::paint::{Painter, Quad};
use crate::palette::{Palette, Rgba, with_alpha};
use crate::sheet::Sheet;

/// Crosshair: a 6 px dot, `rgba(255, 255, 255, 0.75)`.
const CROSSHAIR: Rgba = [1.0, 1.0, 1.0, 0.75];
/// The words over the room: white, whatever the theme (the room is its own
/// light).
const ROOM_TEXT: Rgba = [1.0, 1.0, 1.0, 0.8];
/// The start card's backdrop over the room: `rgba(11, 13, 16, 0.72)`.
const BACKDROP: Rgba = [11.0 / 255.0, 13.0 / 255.0, 16.0 / 255.0, 0.72];
/// The F3 numbers' plate.
const PLATE: Rgba = [11.0 / 255.0, 13.0 / 255.0, 16.0 / 255.0, 0.6];

/// The start card's words.
pub const CARD_TITLE: &str = "Gallery";
pub const CARD_LEAD: &str = "Click to look around · WASD to move · Space to jump";
pub const CARD_BODY: [&str; 2] = [
    "Click a canvas to pick it up · aim at a wall and click to hang it",
    "click a hung piece to take it down · scroll to resize",
];
/// The card's lines during a visit to an exhibition ([534]).
pub const VISIT_BODY: [&str; 2] = [
    "An exhibition: look around, nothing can be moved",
    "Esc, then Leave exhibition, takes you back to your own room",
];
pub const CARD_KEYS: &str = "Esc menu   F3 frame times";

/// The design system's type scale (`Theme.text-*`, `core/app-feel.md`).
const TEXT_XS: f32 = 11.0;
const TEXT_BASE: f32 = 13.0;
const TEXT_MD: f32 = 14.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
}

/// What the overlay shows this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Hud {
    /// The pointer is captured: crosshair and hint show, the card hides.
    pub captured: bool,
    pub hint: Option<&'static str>,
    pub perf: Option<String>,
    pub width: u32,
    pub height: u32,
    /// Window scale factor; logical sizes are multiplied by it.
    pub scale: f32,
    pub look: Look,
    pub palette: Palette,
    /// Gallery's own frame and bar, while it draws them.
    pub frame: Option<Frame>,
    /// Gallery's menu, while open.
    pub menu: Option<Menu>,
    /// The Save exhibition sheet, while open ([534]).
    pub sheet: Option<Sheet>,
    /// A line to say what just happened (an exhibition saved, or why it
    /// couldn't be opened), shown for a few seconds ([534]).
    pub notice: Option<String>,
    /// Visiting an exhibition: the card says it can't be changed ([534]).
    pub visiting: bool,
}

impl Hud {
    /// A bare HUD: no frame, no menu, the default colours.
    pub fn plain(captured: bool, width: u32, height: u32, scale: f32) -> Hud {
        Hud {
            captured,
            hint: None,
            perf: None,
            width,
            height,
            scale,
            look: Look::Original,
            palette: Palette::default(),
            frame: None,
            menu: None,
            sheet: None,
            notice: None,
            visiting: false,
        }
    }
}

/// A run of lines in one style, top-left at `(x, y)`; returns its height.
fn lines(
    painter: &mut Painter<'_>,
    style: TextStyle,
    text: &str,
    x: f32,
    y: f32,
    colour: Rgba,
) -> f32 {
    let (ascent, descent, line) = atlas::metrics(painter.fonts, style);
    let mut top = y;
    for (index, row) in text.lines().enumerate() {
        if index > 0 {
            top += line.round();
        }
        painter.text(style, row, x, top + ascent, colour);
    }
    top + (ascent + descent).round() - y
}

/// One line's height in `style`.
fn line_height(painter: &Painter<'_>, style: TextStyle) -> f32 {
    let (ascent, descent, _) = atlas::metrics(painter.fonts, style);
    (ascent + descent).round()
}

fn lines_size(painter: &Painter<'_>, style: TextStyle, text: &str) -> (f32, f32) {
    let (ascent, descent, line) = atlas::metrics(painter.fonts, style);
    let rows = text.lines().count().max(1) as f32;
    let width = text
        .lines()
        .map(|row| painter.width(style, row))
        .fold(0.0, f32::max);
    (
        width.ceil(),
        (ascent + descent).round() + (rows - 1.0) * line.round(),
    )
}

/// The start card, centred in `body`: the experiment's card ([370]), in the
/// window's own ground and type.
fn card(painter: &mut Painter<'_>, hud: &Hud, body: [f32; 4]) {
    let p = hud.palette;
    let px = |v: f32| (v * hud.scale).round();
    let bevel = hud.look.bevel();
    let s = hud.scale;
    let lead = TextStyle::new(Face::Sans, TEXT_MD * s);
    let prose = TextStyle::new(Face::Sans, TEXT_BASE * s);
    let small = TextStyle::new(Face::Sans, TEXT_XS * s);
    let header = if bevel {
        TextStyle::new(Face::Mono, 9.0 * s).tracked(0.72 * s)
    } else {
        TextStyle::new(Face::Sans, TEXT_XS * s).tracked(0.064 * TEXT_XS * s)
    };
    let title = CARD_TITLE.to_uppercase();
    let body_text = if hud.visiting { VISIT_BODY } else { CARD_BODY }.join("\n");
    let header_size = (
        painter.width(header, &title) + px(16.0),
        if bevel {
            px(14.0)
        } else {
            line_height(painter, header)
        },
    );
    let lead_size = lines_size(painter, lead, CARD_LEAD);
    let body_size = lines_size(painter, prose, &body_text);
    let keys_size = lines_size(painter, small, CARD_KEYS);
    let keys_box = if bevel {
        (keys_size.0 + px(16.0), keys_size.1 + px(10.0))
    } else {
        keys_size
    };
    let (pad, gap) = (px(20.0), px(10.0));
    let inner = header_size
        .0
        .max(lead_size.0)
        .max(body_size.0)
        .max(keys_box.0);
    let width = (inner + 2.0 * pad).min(body[2] - body[0]);
    let height = header_size.1 + lead_size.1 + body_size.1 + keys_box.1 + 3.0 * gap + 2.0 * pad;
    let x = (body[0] + (body[2] - body[0] - width) / 2.0).round();
    let y = (body[1] + (body[3] - body[1] - height) / 2.0).round();
    let rect = [x, y, x + width, y + height];
    let radius = if bevel { 3.0 } else { 0.0 };
    if bevel {
        painter.shadow(rect, 16.0, p.scrim);
    }
    painter.rounded(rect, radius, &Painter::flat(p.ground));
    painter.rounded_border(rect, radius, if bevel { p.outline } else { p.line });
    let (left, mut top) = (x + pad, y + pad);
    if bevel {
        // ZSectionHeader under Tight bevel: a 14px channel, its words in
        // 9px mono caps.
        let channel = [left, top, left + header_size.0, top + header_size.1];
        painter.rounded(channel, 3.0, &Painter::flat(p.channel));
        painter.rect(
            channel[0] + px(2.0),
            top,
            channel[2] - px(2.0),
            top + painter.hairline(),
            p.inset,
        );
        let baseline = painter.centre_line(header, channel[1], channel[3]);
        painter.text(header, &title, left + px(8.0), baseline, p.ink);
    } else {
        lines(painter, header, &title, left, top, p.muted);
    }
    top += header_size.1 + gap;
    top += lines(painter, lead, CARD_LEAD, left, top, p.ink) + gap;
    top += lines(painter, prose, &body_text, left, top, p.muted) + gap;
    if bevel {
        let channel = [left, top, left + keys_box.0, top + keys_box.1];
        painter.rounded(channel, 3.0, &Painter::flat(p.channel));
        painter.rect(
            channel[0] + px(2.0),
            top,
            channel[2] - px(2.0),
            top + painter.hairline(),
            p.inset,
        );
        lines(
            painter,
            small,
            CARD_KEYS,
            left + px(8.0),
            top + px(5.0),
            p.muted,
        );
    } else {
        lines(painter, small, CARD_KEYS, left, top, p.muted);
    }
}

/// Lay the overlay out as quads.
fn build(painter: &mut Painter<'_>, hud: &Hud) {
    let (w, h) = (hud.width.max(1) as f32, hud.height.max(1) as f32);
    let s = hud.scale;
    let px = |v: f32| (v * s).round();
    let body = hud
        .frame
        .as_ref()
        .map_or([0.0, 0.0, w, h], |frame| frame.body(w, h, s));

    if hud.captured {
        // The dot at the window's centre, where the room aims.
        let d = px(6.0);
        let (cx, cy) = ((w / 2.0).round(), (h / 2.0).round());
        painter.shape(
            Shape::Dot(6),
            cx - (d / 2.0).round(),
            cy - (d / 2.0).round(),
            CROSSHAIR,
        );
        if let Some(hint) = hud.hint {
            // 36px above the room's foot, Inter at the base size.
            let style = TextStyle::new(Face::Sans, TEXT_BASE * s);
            let (width, height) = lines_size(painter, style, hint);
            let x = (body[0] + (body[2] - body[0] - width) / 2.0).round();
            lines(
                painter,
                style,
                hint,
                x,
                body[3] - px(36.0) - height,
                ROOM_TEXT,
            );
        }
    } else {
        painter.rect(body[0], body[1], body[2], body[3], BACKDROP);
        card(painter, hud, body);
    }

    if let Some(perf) = &hud.perf {
        // Top left of the room, in the mono face on a plate.
        let style = TextStyle::new(Face::Mono, TEXT_XS * s);
        let (width, height) = lines_size(painter, style, perf);
        let (x, y) = (body[0] + px(12.0), body[1] + px(12.0));
        let radius = if hud.look.bevel() { 3.0 } else { 0.0 };
        painter.rounded(
            [x, y, x + width + px(16.0), y + height + px(12.0)],
            radius,
            &Painter::flat(PLATE),
        );
        lines(
            painter,
            style,
            perf,
            x + px(8.0),
            y + px(6.0),
            with_alpha(ROOM_TEXT, 1.0),
        );
    }

    if let Some(frame) = &hud.frame {
        frame.paint(painter, w, h);
    }
    if let Some(notice) = &hud.notice {
        // Top centre of the room, Inter at the base size on a plate.
        let style = TextStyle::new(Face::Sans, TEXT_BASE * s);
        let text = atlas::elide(painter.fonts, style, notice, body[2] - body[0] - px(48.0));
        let (width, height) = lines_size(painter, style, &text);
        let x = (body[0] + (body[2] - body[0] - width) / 2.0).round();
        let y = body[1] + px(16.0);
        let radius = if hud.look.bevel() { 3.0 } else { 0.0 };
        painter.rounded(
            [x - px(10.0), y, x + width + px(10.0), y + height + px(12.0)],
            radius,
            &Painter::flat(PLATE),
        );
        lines(
            painter,
            style,
            &text,
            x,
            y + px(6.0),
            with_alpha(ROOM_TEXT, 1.0),
        );
    }
    if let Some(menu) = &hud.menu {
        menu.paint(painter, hud.look, &hud.palette, w, h);
    }
    if let Some(sheet) = &hud.sheet {
        painter.rect(body[0], body[1], body[2], body[3], BACKDROP);
        sheet.paint(painter, hud.look, &hud.palette, w, h);
    }
}

/// The quads for `hud`, with the atlas holding what they sample.
pub fn quads(fonts: &Fonts, atlas: &mut Atlas, hud: &Hud) -> Vec<Quad> {
    for _ in 0..2 {
        let mut painter = Painter {
            fonts,
            atlas,
            quads: Vec::new(),
            scale: hud.scale,
        };
        build(&mut painter, hud);
        let quads = painter.quads;
        // Cleared part way: what was placed before is gone, so again.
        if !std::mem::take(&mut atlas.full) {
            return quads;
        }
    }
    Vec::new()
}

const SHADER: &str = "
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var nearest: sampler;

@vertex
fn vs_main(@location(0) position: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>) -> VsOut {
    var out: VsOut;
    out.clip = vec4<f32>(position, 0.0, 1.0);
    out.uv = uv;
    out.color = color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let coverage = textureSampleLevel(atlas, nearest, in.uv, 0.0).r;
    return vec4<f32>(in.color.rgb, in.color.a * coverage);
}
";

/// The overlay's GPU state.
pub struct Overlay {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    texture: wgpu::Texture,
    buffer: wgpu::Buffer,
    capacity: u64,
    vertex_count: u32,
    shown: Option<Hud>,
    fonts: Fonts,
    atlas: Atlas,
}

fn vertex_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hud"),
        size: capacity * size_of::<Vertex>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// `quads` as triangles in clip space for a `width` × `height` target.
fn vertices(quads: &[Quad], width: f32, height: f32) -> Vec<Vertex> {
    let size = atlas::SIZE as f32;
    let mut out = Vec::with_capacity(quads.len() * 6);
    for quad in quads {
        let [x0, y0, x1, y1] = quad.rect;
        let [u0, v0, u1, v1] = quad.uv;
        let corner = |x: f32, y: f32, u: f32, v: f32, color: Rgba| Vertex {
            position: [x / width * 2.0 - 1.0, 1.0 - y / height * 2.0],
            uv: [u / size, v / size],
            color,
        };
        let a = corner(x0, y0, u0, v0, quad.top);
        let b = corner(x1, y0, u1, v0, quad.top);
        let c = corner(x0, y1, u0, v1, quad.bottom);
        let d = corner(x1, y1, u1, v1, quad.bottom);
        out.extend([a, c, b, b, c, d]);
    }
    out
}

impl Overlay {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hud atlas"),
            size: wgpu::Extent3d {
                width: atlas::SIZE,
                height: atlas::SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("hud atlas"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..wgpu::SamplerDescriptor::default()
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hud"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hud"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hud"),
            bind_group_layouts: &[Some(&bind_layout)],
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
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4],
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
            bind_group,
            texture,
            buffer: vertex_buffer(device, capacity),
            capacity,
            vertex_count: 0,
            shown: None,
            fonts: Fonts::new(),
            atlas: Atlas::new(),
        }
    }

    /// The faces the overlay sets text in, for laying a menu out to hit it.
    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    /// Sends the atlas rows changed since the last upload.
    fn upload(&mut self, queue: &wgpu::Queue) {
        let Some((y0, y1)) = self.atlas.dirty.take() else {
            return;
        };
        let start = (y0 * atlas::SIZE) as usize;
        let end = (y1.min(atlas::SIZE) * atlas::SIZE) as usize;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &self.atlas.pixels[start..end],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(atlas::SIZE),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: atlas::SIZE,
                height: y1.min(atlas::SIZE) - y0,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Draw the overlay over what is already in `view`.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        hud: Hud,
    ) {
        if self.shown.as_ref() != Some(&hud) {
            let quads = quads(&self.fonts, &mut self.atlas, &hud);
            let vertices = vertices(&quads, hud.width.max(1) as f32, hud.height.max(1) as f32);
            if vertices.len() as u64 > self.capacity {
                self.capacity = (vertices.len() as u64).next_power_of_two();
                self.buffer = vertex_buffer(device, self.capacity);
            }
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&vertices));
            self.vertex_count = vertices.len() as u32;
            self.upload(queue);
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
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.buffer.slice(..));
            pass.draw(0..self.vertex_count, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint;

    /// `hud` drawn on the CPU over a mid-grey room.
    fn render(hud: &Hud) -> Vec<u8> {
        let fonts = Fonts::new();
        let mut atlas = Atlas::new();
        let quads = quads(&fonts, &mut atlas, hud);
        let mut pixels = [128, 128, 128, 255].repeat((hud.width * hud.height) as usize);
        paint::rasterise(&quads, &atlas, &mut pixels, hud.width, hud.height);
        pixels
    }

    /// The bounding box of pixels that differ from the grey room.
    fn inked(pixels: &[u8], width: u32) -> Option<[u32; 4]> {
        let mut bounds: Option<[u32; 4]> = None;
        for (index, px) in pixels.as_chunks::<4>().0.iter().enumerate() {
            if px[..3] != [128, 128, 128] {
                let (x, y) = (index as u32 % width, index as u32 / width);
                let b = bounds.get_or_insert([x, y, x, y]);
                *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
        bounds
    }

    #[test]
    fn captured_shows_a_six_pixel_crosshair_at_the_centre() {
        let hud = Hud::plain(true, 320, 180, 1.0);
        let bounds = inked(&render(&hud), 320).expect("a dot");
        assert_eq!(bounds, [157, 87, 162, 92]);
    }

    #[test]
    fn the_hint_sits_centred_above_the_rooms_foot() {
        let hud = Hud {
            hint: Some("Click to pick it up"),
            ..Hud::plain(true, 640, 360, 1.0)
        };
        let pixels = render(&hud);
        // Below the crosshair only the hint is drawn.
        let lower: Vec<u8> = pixels[(200 * 640 * 4) as usize..].to_vec();
        let [x0, _, x1, y1] = inked(&lower, 640).expect("the hint");
        assert!(((x0 + x1) as i32 - 640).abs() <= 3, "centred: {x0}..{x1}");
        let foot = 200 + y1;
        assert!(
            (360 - 36 - 6..=360 - 36).contains(&foot),
            "its descent near 36px up: {foot}"
        );
    }

    #[test]
    fn not_captured_shows_the_card_and_no_crosshair() {
        let hud = Hud::plain(false, 960, 540, 1.0);
        let pixels = render(&hud);
        // The backdrop darkens the whole room; the card is the ground.
        let at = |x: u32, y: u32| {
            &pixels[((y * 960 + x) * 4) as usize..((y * 960 + x) * 4 + 3) as usize]
        };
        assert!(at(5, 5)[0] < 60, "the backdrop");
        assert_eq!(at(480, 230), &[0x1a, 0x1a, 0x1a], "the card's ground");
    }

    #[test]
    fn the_perf_text_sits_in_the_rooms_top_left() {
        let hud = Hud {
            perf: Some("frame   1.00 ms".into()),
            ..Hud::plain(true, 640, 360, 1.0)
        };
        let pixels = render(&hud);
        let top: Vec<u8> = pixels[..(100 * 640 * 4) as usize].to_vec();
        let [x0, y0, ..] = inked(&top, 640).expect("the plate");
        assert_eq!((x0, y0), (12, 12));
    }
}
