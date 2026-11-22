//! `zyme-orb --screenshot OUT.png [FOLDER]`: the window as it first shows,
//! wall, panel and all, written as a PNG: the wall drawn by wgpu as in the
//! window, every picture in view made first, and the window's own picture
//! taken from Slint. For looking at a change to the look without using it;
//! with no display, run it with `QT_QPA_PLATFORM=offscreen`.

use std::path::{Path, PathBuf};

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::App;
use crate::look::Control;
use crate::mesh::{self, Layers};
use crate::pictures;
use crate::window::{self, Made};

/// Fills `made` as the window first shows `pictures`: the panel from the
/// orb, the wall drawn at the size Slint gives it, every picture in view
/// made here, on this thread, before the frame. Returns how many cells and
/// pictures it drew.
pub fn fill(made: &mut Made, pictures: &[PathBuf]) -> Result<(usize, usize), String> {
    let Made { app, wall, orb } = made;
    app.set_controls(ModelRc::new(VecModel::from(window::control_rows(orb))));
    let names: Vec<SharedString> = orb.preset_names().into_iter().map(SharedString::from).collect();
    app.set_presets(ModelRc::new(VecModel::from(names)));
    app.set_panel_open(orb.panel.open);
    app.set_selected(i32::try_from(orb.panel.selected).unwrap_or(-1));
    app.set_folder(orb.panel.folder.as_str().into());
    app.set_rail_steady(orb.rail_state().into());
    app.set_rail_folder(orb.rail_place().into());

    let scale = app.window().scale_factor();
    let size = (
        ((app.get_wall_width() * scale).round() as u32).max(1),
        ((app.get_wall_height() * scale).round() as u32).max(1),
    );
    orb.resize(size.0 as f32, size.1 as f32, scale);
    wall.set_cells(&mesh::table(&orb.tile));
    let mut layers = Layers::new(wall.layers());
    layers.begin();
    for instance in &orb.instances {
        let Some(picture) = orb.picture(instance) else { continue };
        if layers.layer(picture).is_none()
            && let Some(pixels) = pictures.get(picture).and_then(|path| pictures::thumbnail(path))
            && let Some(layer) = layers.place(picture)
        {
            wall.upload(layer, &pixels);
        }
    }
    let scene = mesh::scene(orb, &mut layers);
    app.set_wall(wall.draw(&scene, size).map_err(|err| err.to_string())?);
    Ok((scene.placed.len(), layers.count()))
}

/// The window, shown, as Slint draws it now.
pub fn snapshot(app: &App, out: &Path) -> Result<(), String> {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let shot = app.window().take_snapshot().map_err(|err| format!("no picture of the window: {err}"))?;
    image::save_buffer(out, shot.as_bytes(), shot.width(), shot.height(), image::ExtendedColorType::Rgba8)
        .map_err(|err| format!("could not write {}: {err}", out.display()))
}

/// Draws `pictures` in a window of `size` (logical pixels), with the panel
/// open if `panel` and the controls in `set` set, and writes it to `out`.
/// The source's look, whatever was last shown, but for what `--set` asks.
pub fn screenshot(
    out: &Path,
    pictures: &[PathBuf],
    folder: Option<&Path>,
    panel: bool,
    size: (u32, u32),
    set: &[(Control, f32)],
) -> Result<(), String> {
    let mut made = window::make(pictures.len(), folder, false, set, panel)?;
    made.app.window().set_size(slint::LogicalSize::new(size.0 as f32, size.1 as f32));
    made.app.show().map_err(|err| format!("no window: {err}"))?;
    let (cells, held) = fill(&mut made, pictures)?;
    snapshot(&made.app, out)?;
    made.app.hide().map_err(|err| format!("the window wouldn't close: {err}"))?;
    println!("wrote {} ({} × {}, {cells} cells, {held} pictures)", out.display(), size.0, size.1);
    Ok(())
}
