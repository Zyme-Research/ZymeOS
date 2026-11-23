//! Gallery's frame held to `AppWindow`'s ([383]). The frame's shapes exist
//! twice, in `zyme-app` (Slint) and here (the overlay's quads), and this is
//! what catches the two drifting apart.
//!
//! `testdata/app-window-{original,tight-bevel}.png` are `AppWindow` itself,
//! 480 × 320, focused, its bar on, in the Grey theme, with nothing in it,
//! as Qt draws it (`app_window_rendered`, by hand, as every Qt render in
//! the repository is: CI has no display, and the testing backend draws
//! nothing). `the_frame_matches_app_window` draws Gallery's frame at the
//! same size on the CPU (`paint::rasterise`, the overlay's quads as the GPU
//! draws them) over the same ground, and fails when the two differ beyond
//! [`TOLERANCE`] anywhere but inside the body, where the app (or the room)
//! is.
//!
//! When `AppWindow`'s frame changes, render the references again:
//! `ZYME_GALLERY_REFERENCE=write QT_QPA_PLATFORM=offscreen XDG_CONFIG_HOME=$(mktemp -d) cargo test -p zyme-gallery -- --ignored app_window_rendered`
//! (without `=write` it compares the live render instead), then make the
//! overlay match.

use std::path::PathBuf;

use zyme_settings::theme::Look;

use crate::atlas::{Atlas, Fonts};
use crate::frame::Frame;
use crate::paint::{self, Painter};
use crate::palette::Palette;

/// The size both are drawn at.
const WIDTH: u32 = 480;
const HEIGHT: u32 = 320;

/// How far apart they may be, over the pixels compared: the mean
/// difference per channel (out of 255), and the share of pixels any of
/// whose channels differ by more than 48 (on 22 November 2026: Original
/// 1.13 and 0.8%, Tight bevel 0.28 and 0.12%). Text is set by two rasterisers
/// (Qt's FreeType with its hinting, `ab_glyph` with none) and the strokes by
/// two antialiasers, so a few edge pixels differ; a shade, a measure or a
/// position that differs moves whole runs of pixels and passes either.
pub const TOLERANCE: (f64, f64) = (2.0, 0.015);

fn reference(look: Look) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(format!("app-window-{}.png", look_key(look)))
}

fn look_key(look: Look) -> &'static str {
    match look {
        Look::Original => "original",
        Look::TightBevel => "tight-bevel",
    }
}

/// The frame `AppWindow` draws in the references.
fn frame(look: Look, palette: Palette) -> Frame {
    Frame {
        look,
        palette,
        title: "Gallery".into(),
        active: true,
        maximised: false,
        hover: None,
        rail_state: String::new(),
        rail_place: String::new(),
    }
}

/// `frame` drawn on the CPU over the window's ground, RGBA8.
fn drawn(frame: &Frame) -> Vec<u8> {
    let fonts = Fonts::new();
    let mut atlas = Atlas::new();
    let mut painter = Painter {
        fonts: &fonts,
        atlas: &mut atlas,
        quads: Vec::new(),
        scale: 1.0,
    };
    frame.paint(&mut painter, WIDTH as f32, HEIGHT as f32);
    let quads = painter.quads;
    let ground = frame.palette.ground.map(|c| (c * 255.0).round() as u8);
    let mut pixels = ground.repeat((WIDTH * HEIGHT) as usize);
    paint::rasterise(&quads, &atlas, &mut pixels, WIDTH, HEIGHT);
    pixels
}

/// How far `ours` is from `theirs` (both RGBA8, `WIDTH` × `HEIGHT`) over
/// the frame: every pixel `theirs` paints opaquely (not the corners that
/// show what's behind the window) outside the body's inside.
pub fn distance(ours: &[u8], theirs: &[u8], body: [f32; 4]) -> (f64, f64) {
    let inside = |x: u32, y: u32| {
        let (x, y) = (x as f32, y as f32);
        x >= body[0] + 1.0 && x < body[2] - 1.0 && y >= body[1] + 1.0 && y < body[3] - 1.0
    };
    let (mut sum, mut far, mut count) = (0_u64, 0_u64, 0_u64);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let at = ((y * WIDTH + x) * 4) as usize;
            if inside(x, y) || theirs[at + 3] < 255 {
                continue;
            }
            let worst = (0..3)
                .map(|c| ours[at + c].abs_diff(theirs[at + c]))
                .max()
                .unwrap_or(0);
            sum += (0..3)
                .map(|c| u64::from(ours[at + c].abs_diff(theirs[at + c])))
                .sum::<u64>();
            far += u64::from(worst > 48);
            count += 1;
        }
    }
    let count = count.max(1) as f64;
    (sum as f64 / (count * 3.0), far as f64 / count)
}

fn within((mean, far): (f64, f64)) -> bool {
    mean <= TOLERANCE.0 && far <= TOLERANCE.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(look: Look) -> Vec<u8> {
        let path = reference(look);
        image::open(&path)
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()))
            .into_rgba8()
            .into_raw()
    }

    fn compare(ours: &Frame, look: Look) -> (f64, f64) {
        let body = frame(look, Palette::default()).body(WIDTH as f32, HEIGHT as f32, 1.0);
        distance(&drawn(ours), &load(look), body)
    }

    #[test]
    fn the_frame_matches_app_window() {
        for look in [Look::Original, Look::TightBevel] {
            let distance = compare(&frame(look, Palette::default()), look);
            assert!(
                within(distance),
                "Gallery's {look:?} frame is {distance:?} from AppWindow's (mean per channel, share of far pixels), \
                 more than {TOLERANCE:?}: {} (see src/likeness.rs)",
                reference(look).display()
            );
        }
    }

    #[test]
    fn a_frame_that_differs_fails() {
        // The other look, another theme, the bar a few pixels lower: each
        // is caught.
        let bevel = frame(Look::TightBevel, Palette::default());
        assert!(!within(compare(
            &frame(Look::Original, Palette::default()),
            Look::TightBevel
        )));
        let blue = Palette::from_ground(zyme_settings::theme::RESEARCH_BLUE.ground);
        assert!(!within(compare(
            &frame(Look::TightBevel, blue),
            Look::TightBevel
        )));
        let unfocused = Frame {
            active: false,
            ..bevel
        };
        assert!(
            !within(compare(&unfocused, Look::TightBevel)),
            "quieter when unfocused"
        );
        let renamed = Frame {
            title: "Gallery of everything".into(),
            ..frame(Look::Original, Palette::default())
        };
        assert!(!within(compare(&renamed, Look::Original)), "the title");
    }

    slint::slint! {
        import { AppWindow } from "../../zyme-app/ui/theme.slint";

        export component Reference inherits AppWindow {
            title: "Gallery";
            preferred-width: 480px;
            preferred-height: 320px;
            Rectangle { }
        }
    }

    /// `AppWindow` on Qt, as the references hold it; written to
    /// `testdata/` with `ZYME_GALLERY_REFERENCE=write`, else compared with
    /// Gallery's frame. By hand (see the module's comment).
    #[test]
    #[ignore = "renders on Qt, by hand"]
    fn app_window_rendered() {
        use slint::ComponentHandle;
        use slint::platform::WindowEvent;
        assert_eq!(
            std::env::var("QT_QPA_PLATFORM").as_deref(),
            Ok("offscreen"),
            "never on the real screen"
        );
        zyme_app::init("zyme-gallery").expect("Qt");
        let app = Reference::new().expect("window");
        zyme_app::title_bar::show(&app, true);
        app.window()
            .set_size(slint::LogicalSize::new(WIDTH as f32, HEIGHT as f32));
        app.show().expect("show");
        app.window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        let write = std::env::var("ZYME_GALLERY_REFERENCE").as_deref() == Ok("write");
        for (look, theirs) in [
            (Look::Original, zyme_app::look::Look::Original),
            (Look::TightBevel, zyme_app::look::Look::TightBevel),
        ] {
            zyme_app::look::show(&app, theirs);
            for _ in 0..3 {
                slint::platform::update_timers_and_animations();
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let shot = app.window().take_snapshot().expect("snapshot");
            assert_eq!((shot.width(), shot.height()), (WIDTH, HEIGHT));
            let pixels = shot.as_bytes().to_vec();
            if write {
                image::save_buffer(
                    reference(look),
                    &pixels,
                    WIDTH,
                    HEIGHT,
                    image::ExtendedColorType::Rgba8,
                )
                .expect("png");
            }
            let body = frame(look, Palette::default()).body(WIDTH as f32, HEIGHT as f32, 1.0);
            let distance = distance(&drawn(&frame(look, Palette::default())), &pixels, body);
            eprintln!("{look:?}: {distance:?} from AppWindow's");
            if !write {
                assert!(within(distance), "{look:?}: {distance:?}");
            }
        }
    }
}
