//! `zyme-orb --screenshot OUT.png [FOLDER]`: one frame of the orb as the
//! window would first show it, drawn with no window into a texture and
//! written as a PNG. For looking at a change to the look without a display
//! (and for a picture of a preset); Gallery has the same.

use std::path::{Path, PathBuf};

use crate::bench;
use crate::gpu;
use crate::look::{Control, Saved};
use crate::mesh::{self, Layers};
use crate::orb::{Key, Orb};
use crate::pictures;
use crate::render::Renderer;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Draws `pictures` at the bench's size, with the panel open if `panel` and
/// the controls in `set` set, and writes the frame to `out`.
pub fn screenshot(out: &Path, pictures: &[PathBuf], panel: bool, set: &[(Control, f32)]) -> Result<(), String> {
    let (width, height) = bench::SIZE;
    let instance = gpu::instance(None);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .map_err(|err| format!("no adapter: {err}"))?;
    let (device, queue) = pollster::block_on(gpu::request_device(&adapter)).map_err(|err| err.to_string())?;

    // The source's look, whatever was last shown, but for what `--set` asks;
    // every picture in view is made here, on this thread, before the frame.
    let (saved, mut look) = Saved::open(None);
    for &(control, value) in set {
        look.set(control, value);
    }
    let mut orb = Orb::new(pictures.len(), saved, look, (width as f32, height as f32), 1.0);
    if panel {
        orb.key(Key::Tab, false, false);
    }
    let mut renderer = Renderer::new(&device, FORMAT);
    renderer.set_cells(&queue, &mesh::table(&orb.tile));
    let mut layers = Layers::new(renderer.layers());
    layers.begin();
    for instance in &orb.instances {
        let Some(picture) = orb.picture(instance) else { continue };
        if layers.layer(picture).is_none()
            && let Some(pixels) = pictures.get(picture).and_then(|path| pictures::thumbnail(path))
            && let Some(layer) = layers.place(picture)
        {
            renderer.upload(&queue, layer, &pixels);
        }
    }
    let scene = mesh::scene(&orb, &mut layers, None);

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screenshot"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    renderer.draw(&device, &queue, &view, &scene);

    // Back to the CPU: rows are padded to the copy's alignment.
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_row = (width * 4).div_ceil(align) * align;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("screenshot"),
        size: u64::from(padded_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("screenshot") });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (sent, mapped) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        // The receiver only goes away if this function already returned.
        let _ = sent.send(result);
    });
    device.poll(wgpu::PollType::wait_indefinitely()).map_err(|err| format!("poll failed: {err}"))?;
    mapped.recv().map_err(|err| format!("the frame never came back: {err}"))?.map_err(|err| err.to_string())?;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    {
        let data = slice.get_mapped_range().map_err(|err| err.to_string())?;
        for row in data.chunks_exact(padded_row as usize) {
            pixels.extend_from_slice(&row[..width as usize * 4]);
        }
    }
    buffer.unmap();
    let frame = image::RgbaImage::from_raw(width, height, pixels).ok_or("the frame is the wrong size")?;
    frame.save(out).map_err(|err| format!("could not write {}: {err}", out.display()))?;
    println!("wrote {} ({width} × {height}, {} cells, {} pictures)", out.display(), scene.placed.len(), layers.count());
    Ok(())
}
