//! One-shot commands with no window: render a frame to a PNG, and compare
//! two images.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gallery_core::{Camera, Hint, Input, MemoryStore, PictureSource, Scene, StateStore};
use gallery_render::Renderer;
use glam::{Quat, Vec3};

use crate::args::{Args, Pose};
use crate::assets;
use crate::capture::{self, Offscreen};
use crate::exhibition::{self, Visit};
use crate::folder::FolderSource;
use crate::frame::Frame;
use crate::menu::{self, Menu};
use crate::overlay::{Hud, Overlay};
use crate::palette::Style;
use crate::perf::PerfHud;
use crate::quality;
use crate::session::Session;
use crate::store::FileStateStore;
use crate::upscale::{self, Upscale};

/// One simulated frame, seconds.
const STEP: f32 = 1.0 / 60.0;

/// Render one frame from a fixed camera into a PNG, with no window: the
/// empty room, or with a folder the room once every thumbnail and nearby
/// full-tier texture has arrived.
pub fn screenshot(out: &Path, pose: Pose, args: &Args) -> Result<(), String> {
    let size = args.size;
    let target = Offscreen::new(size.0, size.1).map_err(|err| err.to_string())?;
    eprintln!(
        "[gpu] {} — {:?} ({})",
        target.adapter_info.name, target.adapter_info.backend, target.adapter_info.driver_info
    );
    let (_, level) = quality::for_command(args.quality, &target.adapter_info);
    let bundle = quality::bundle(level).with_samples(args.msaa);
    let source = args.folder.as_ref().map(|folder| {
        Arc::new(FolderSource::new(
            folder.clone(),
            args.cache.clone(),
            bundle.full_edge,
        )) as Arc<dyn PictureSource>
    });
    // The room unless --space names another; arranging with a state file,
    // the space that file last showed.
    let space = args.space.unwrap_or_default();
    // A `.gal` is drawn as a visit to it, in its own space ([534]); its
    // folder goes when the shot is taken.
    let visit = args
        .exhibition
        .as_ref()
        .map(|file| Visit::open(file, &exhibition::visits(&args.cache)))
        .transpose()?;
    let mut session = match (source, &visit) {
        (_, Some(visit)) => Session::visit(&visit.exhibition, visit.source(bundle.full_edge)),
        (source, None) => match source {
            Some(source) if args.view_only => Session::view_only(source, space),
            Some(source) => {
                // Nothing is read from or written to disk unless a state file
                // was named.
                let store: Box<dyn StateStore> = match &args.state {
                    Some(path) => Box::new(FileStateStore::new(path.clone())),
                    None => Box::new(MemoryStore::default()),
                };
                Session::arrange(source, store, 1, args.space)
            }
            None => Session::empty(space),
        },
    };
    let mut renderer = Renderer::with_options(
        &target.device,
        &target.queue,
        capture::FORMAT,
        session.gallery.level(),
        &assets::LEVEL_MAPS,
        bundle.options(),
    )
    .map_err(|err| err.to_string())?;
    session.attach(&mut renderer);
    let camera = Camera {
        position: Vec3::new(pose.x, pose.y, pose.z),
        rotation: Quat::from_rotation_y(pose.yaw) * Quat::from_rotation_x(pose.pitch),
    };

    if args.folder.is_some() || visit.is_some() {
        session
            .gallery
            .place_player(camera.position, pose.yaw, pose.pitch);
        // Run the room until the textures stop arriving (or 60 s pass).
        let deadline = Instant::now() + Duration::from_secs(60);
        let mut quiet = 0;
        while quiet < 90 && Instant::now() < deadline {
            let busy = !session
                .frame(&Input::default(), STEP, &mut renderer)
                .is_empty();
            let (thumbs, _) = renderer.picture_texture_counts();
            quiet = if busy || thumbs < session.gallery.canvases().len() {
                0
            } else {
                quiet + 1
            };
            std::thread::sleep(Duration::from_millis(2));
        }
        let (thumbs, fulls) = renderer.picture_texture_counts();
        eprintln!(
            "[gallery] {} canvases, {thumbs} thumbnails, {fulls} full textures, {:.1} MB of textures ({:.1} MB pictures)",
            session.gallery.canvases().len(),
            renderer.texture_bytes() as f64 / 1e6,
            renderer.picture_texture_bytes() as f64 / 1e6,
        );
    }

    let captured = Input {
        captured: true,
        ..Input::default()
    };
    if args.carry && !session.gallery.canvases().is_empty() {
        // Let the piles settle, stand beside the first canvas looking down at
        // it, click, then carry it to the pose.
        for _ in 0..600 {
            session.gallery.frame(&captured, STEP);
        }
        let at = session
            .gallery
            .canvases()
            .first()
            .map_or(camera.position, |c| c.position);
        // Beside it, not on it (the capsule would pin the canvas), and on the
        // far side from the pose, looking back toward it: the canvas is then
        // carried ahead of the player instead of having to pass through them.
        let away = (at - camera.position) * Vec3::new(1.0, 0.0, 1.0);
        let away = away.try_normalize().unwrap_or(Vec3::NEG_Z);
        let over = Vec3::new(at.x, 1.52, at.z) + away * 1.2;
        session
            .gallery
            .place_player(over, away.x.atan2(away.z), -(1.5_f32).atan2(1.2));
        for _ in 0..3 {
            session.gallery.frame(&captured, STEP);
        }
        let click = Input {
            interact: true,
            ..captured
        };
        session.gallery.frame(&click, STEP);
        // Move to the pose in short hops: a canvas left more than 1.4 m
        // behind for 0.6 s is let go, and it follows at 12 m/s at most.
        let hops = (over.distance(camera.position) / 3.0).ceil().max(1.0) as u32;
        for hop in 0..=hops {
            let eye = over.lerp(camera.position, hop as f32 / hops as f32);
            session.gallery.place_player(eye, pose.yaw, pose.pitch);
            for _ in 0..30 {
                session.gallery.frame(&captured, STEP);
            }
        }
        for _ in 0..90 {
            session.gallery.frame(&captured, STEP);
        }
        session.exchange(&mut renderer);
        eprintln!(
            "[gallery] carrying {:?}; hint: {:?}",
            session.gallery.held(),
            session.gallery.hint().map(Hint::text)
        );
        if args.hang {
            session.gallery.frame(&click, STEP);
            let grow = Input {
                scroll: -150.0,
                ..captured
            };
            session.gallery.frame(&captured, STEP);
            session.gallery.frame(&grow, STEP);
            for _ in 0..30 {
                session.gallery.frame(&captured, STEP);
            }
            session.exchange(&mut renderer);
            let hung = session.gallery.canvases().iter().filter(|c| c.hung).count();
            eprintln!(
                "[gallery] {hung} hung; hint: {:?}",
                session.gallery.hint().map(Hint::text)
            );
        }
    }

    // Carrying, the camera is wherever the player stands; otherwise it is the
    // exact pose asked for.
    let scene = if args.carry {
        session.gallery.scene()
    } else {
        Scene {
            camera,
            ..session.gallery.scene()
        }
    };
    let mut upscale = Upscale::new(&target.device, capture::FORMAT, bundle.scale);
    let info = upscale::render(
        upscale.as_mut(),
        (&target.device, &target.queue),
        &mut renderer,
        &target.view,
        size,
        &scene,
    );
    let shown = args.shown;
    if args.hud || shown.frame.is_some() || shown.card || shown.menu {
        let mut perf = PerfHud::default();
        perf.toggle();
        perf.update(16.67, 1, info, renderer.resources());
        let look = shown.frame.unwrap_or_default();
        let style = Style::fixed(look);
        let free = shown.card || shown.menu;
        let frame = shown.frame.map(|look| Frame {
            look,
            palette: style.palette,
            title: crate::zyme::TITLE.to_owned(),
            active: true,
            maximised: false,
            hover: None,
            rail_state: format!("{} pictures", session.gallery.canvases().len()),
            rail_place: "quality high".to_owned(),
        });
        let menu = shown.menu.then(|| {
            // Open a third of the way in, on Quality, Medium under the
            // pointer; on a visit, closed, its description heading it.
            let mut menu = Menu::open(
                ((size.0 / 3) as f32, (size.1 / 4) as f32),
                menu::items(
                    false,
                    args.quality
                        .unwrap_or(zyme_settings::gallery::Quality::Auto),
                    session.gallery.space(),
                    visit.is_some(),
                ),
            )
            .with_note(
                visit
                    .as_ref()
                    .map(|visit| visit.exhibition.description.as_str()),
            );
            if visit.is_none() {
                menu.highlight = Some(2);
                menu.sub = Some(2);
                menu.sub_highlight = Some(2);
            }
            menu
        });
        Overlay::new(&target.device, capture::FORMAT).draw(
            &target.device,
            &target.queue,
            &target.view,
            Hud {
                captured: !free,
                hint: (!free)
                    .then(|| session.gallery.hint().map(Hint::text))
                    .flatten(),
                perf: args.hud.then(|| perf.text().map(str::to_owned)).flatten(),
                look,
                palette: style.palette,
                frame,
                menu,
                visiting: visit.is_some(),
                ..Hud::plain(!free, size.0, size.1, 1.0)
            },
        );
    }
    if args.state.is_some() {
        session.close(&mut renderer);
    }
    let mut pixels = Vec::new();
    target
        .read_into(&mut pixels)
        .map_err(|err| err.to_string())?;
    image::save_buffer(
        out,
        &pixels,
        size.0,
        size.1,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|err| format!("could not write {}: {err}", out.display()))
}

/// Print how far apart two same-sized images are, per 8-bit channel.
pub fn compare(a: &Path, b: &Path) -> Result<(), String> {
    let load = |path: &Path| {
        image::open(path)
            .map(image::DynamicImage::into_rgb8)
            .map_err(|err| format!("could not read {}: {err}", path.display()))
    };
    let (a, b) = (load(a)?, load(b)?);
    if a.dimensions() != b.dimensions() {
        return Err(format!(
            "sizes differ: {:?} and {:?}",
            a.dimensions(),
            b.dimensions()
        ));
    }
    let mut sum = 0_u64;
    let mut max = 0_u8;
    let mut within = [0_u64; 3];
    for (x, y) in a.as_raw().iter().zip(b.as_raw()) {
        let d = x.abs_diff(*y);
        sum += u64::from(d);
        max = max.max(d);
        for (count, limit) in within.iter_mut().zip([1, 4, 16]) {
            *count += u64::from(d <= limit);
        }
    }
    let n = a.as_raw().len() as f64;
    let pct = |count: u64| 100.0 * count as f64 / n;
    println!(
        "mean abs diff {:.3} / 255, max {max}; channels within 1: {:.2} %, within 4: {:.2} %, within 16: {:.2} %",
        sum as f64 / n,
        pct(within[0]),
        pct(within[1]),
        pct(within[2]),
    );
    Ok(())
}
