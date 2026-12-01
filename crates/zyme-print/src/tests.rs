//! Print driven headless: the window made without a display, through
//! Slint's testing backend. CUPS is never asked: the studio is filled by
//! hand, as its answers would fill it.

use image::Rgba;
use slint::{ComponentHandle, Model};

use super::*;
use crate::cups::{Capabilities, Choices, Printer, State};

thread_local! {
    /// Slint's testing backend is set once a thread.
    static BACKEND: () = i_slint_backend_testing::init_no_event_loop();
}

/// The window, made with no event loop and no display.
fn window() -> App {
    BACKEND.with(|()| ());
    App::new().expect("window")
}

/// The window wired to a studio, shown.
fn wired(studio: Studio) -> (App, Shared) {
    let app = window();
    let shared: Shared = Rc::new(RefCell::new(studio));
    wire(&app, &shared);
    (app, shared)
}

/// A studio with three printers, the first chosen, offering colour,
/// quality and photo paper, and a small picture (soft on Letter at Fit).
fn full() -> Studio {
    let mut studio = Studio::new(None);
    studio.listed(Ok((
        vec![
            Printer { name: "Canon_Color_imageCLASS".to_owned(), state: State::Ready },
            Printer { name: "Office".to_owned(), state: State::Printing },
            Printer { name: "Old_Laser".to_owned(), state: State::Stopped("Media empty".to_owned()) },
        ],
        None,
    )));
    studio.asked(
        "Canon_Color_imageCLASS",
        Ok(Capabilities {
            papers: ["Letter", "A4", "Legal", "4x6", "5x7"].iter().map(|s| (*s).to_owned()).collect(),
            colour: true,
            quality: Some(Choices {
                key: "print-quality".to_owned(),
                choices: vec!["3".to_owned(), "4".to_owned(), "5".to_owned()],
                default: Some("4".to_owned()),
            }),
            dpi: 600.0,
        }),
    );
    studio.take(Picture {
        name: "harbour.png".to_owned(),
        pixels: Arc::new(RgbaImage::from_pixel(600, 400, Rgba([40, 80, 120, 255]))),
    });
    studio
}

#[test]
fn the_window_opens_and_shows() {
    let app = window();
    app.show().expect("show");
    assert!(app.window().is_visible());
    app.hide().expect("hide");
}

#[test]
fn keys_open_and_print() {
    assert_eq!(key("o", true, false), Then::OpenImage);
    assert_eq!(key("P", true, false), Then::Print);
    assert_eq!(key("p", false, false), Then::Nothing, "P alone isn't Print");
    assert_eq!(key("o", true, true), Then::Nothing);
}

#[test]
fn the_studio_is_put_on_screen() {
    let (app, _) = wired(full());
    assert_eq!(app.get_printers().row_count(), 3);
    assert_eq!(app.get_printer_index(), 0);
    assert_eq!(
        app.get_printers().row_data(2).map(|row| (row.ready, row.state)),
        Some((false, "stopped: Media empty".into()))
    );
    assert_eq!(app.get_printers_note(), "");
    assert_eq!((app.get_sheet_width(), app.get_sheet_height()), (8.5, 11.0));
    assert!(app.get_has_picture());
    assert_eq!(app.get_size_text(), "8.00 × 5.33 in");
    assert_eq!(app.get_density_text(), "75 pixels per inch");
    assert!(app.get_soft());
    assert!(app.get_colour_offered());
    assert_eq!(app.get_qualities().iter().collect::<Vec<_>>(), ["Draft", "Normal", "High"]);
    assert_eq!(app.get_quality_index(), 1);
    assert_eq!(app.get_paper_label(), "Letter · 8.50 × 11.00 in");
    let papers: Vec<_> = app.get_papers().iter().map(|item| (item.label, item.checked)).collect();
    assert_eq!(papers.first(), Some(&("Letter".into(), true)));
    assert_eq!(papers.len(), 5);
    assert!(app.get_can_print());
    assert!(!app.get_can_cancel());
}

#[test]
fn the_controls_change_the_sheet_and_the_picture() {
    let (app, shared) = wired(full());
    app.invoke_units_chosen(1);
    assert_eq!(app.get_size_text(), "203 × 135 mm");
    app.invoke_orientation_chosen(1);
    assert_eq!((app.get_sheet_width(), app.get_sheet_height()), (11.0, 8.5));
    app.invoke_paper_chosen("4x6".into());
    assert_eq!((app.get_sheet_width(), app.get_sheet_height()), (6.0, 4.0));
    app.invoke_actual();
    assert_eq!(app.get_size_text(), "51 × 34 mm");
    assert_eq!(app.get_density_text(), "11.8 pixels per mm");
    assert!(!app.get_soft());
    // A drag from the picture's middle moves it by as much.
    let before = shared.borrow().place;
    let (cx, cy) = before.centre();
    app.invoke_grab(cx as f32, cy as f32, 0.05);
    app.invoke_drag(0.5, 0.25);
    app.invoke_release();
    let after = shared.borrow().place;
    assert!((after.x - before.x - 0.5).abs() < 1e-6 && (after.y - before.y - 0.25).abs() < 1e-6);
    app.invoke_copies_changed(120);
    assert_eq!(app.get_copies(), 99);
    app.invoke_colour_chosen(false);
    assert!(shared.borrow().grey());
    app.invoke_quality_chosen(2);
    assert_eq!(shared.borrow().quality.as_deref(), Some("5"));
}

#[test]
fn with_no_printers_the_window_says_what_to_check() {
    let mut studio = Studio::new(None);
    studio.listed(Ok((Vec::new(), None)));
    let (app, _) = wired(studio);
    assert!(app.get_printers_note().starts_with("No printers found. Check that the printer is on"));
    assert!(!app.get_can_print());
    assert!(!app.get_has_picture());
}

/// The window wired in both modes: Print's studio and Scan's desk.
fn wired_both(studio: Studio, desk: Desk) -> (App, Shared, Desked) {
    let (app, shared) = wired(studio);
    let desk: Desked = Rc::new(RefCell::new(desk));
    scanning::wire(&app, &desk, &shared);
    (app, shared, desk)
}

/// A desk as SANE's stand-in answers would leave it: the fixture's three
/// scanners, the eSCL one chosen and asked, a scan kept.
fn scanned() -> Desk {
    use crate::sane::{offers, scanners, tests as fixtures};
    let mut desk = Desk::new(None, PathBuf::from("/srv/scans"));
    desk.listed(Ok(scanners(fixtures::LIST)));
    desk.asked("airscan:e0:Canon MF743C", Ok(offers(fixtures::ESCL)));
    desk.start(false, PathBuf::from("/srv/scans/.part"));
    desk.done(Ok(Some(PathBuf::from("/srv/scans/scan-20261201-101500.png"))));
    desk
}

#[test]
fn print_opens_on_print_and_scan_shows_the_scanners_and_their_choices() {
    let (app, _, desk) = wired_both(full(), scanned());
    assert!(!app.get_scan_mode(), "it opens on Print");
    assert_eq!(app.get_scanners().row_count(), 3);
    assert_eq!(app.get_scanner_index(), 0);
    assert_eq!(
        app.get_scanners().row_data(0).map(|row| (row.name, row.state)),
        Some(("Canon MF743C".into(), "eSCL".into()))
    );
    assert!(app.get_scan_colour_offered() && app.get_sources_offered());
    assert_eq!(app.get_resolution_label(), "300 dpi");
    assert_eq!(app.get_resolutions().row_count(), 6);
    assert!(app.get_can_scan() && app.get_can_preview() && !app.get_scanning());
    assert_eq!(app.get_scan_folder(), "/srv/scans");
    assert!(app.get_has_scan_picture() && app.get_can_print_scan());
    assert_eq!(app.get_scan_status(), "Done: scan-20261201-101500.png in /srv/scans.");

    app.invoke_resolution_chosen("600".into());
    assert_eq!(app.get_resolution_label(), "600 dpi");
    app.invoke_source_chosen(1);
    assert!(app.get_feeder() && !app.get_can_preview(), "no preview from the feeder");
    app.invoke_scan_colour_chosen(false);
    assert!(!desk.borrow().colour);
    // Print mode's keys are its own.
    app.set_scan_mode(true);
    assert!(!app.invoke_dispatch("p".into(), true, false));
}

#[test]
fn with_no_scanners_scan_says_what_to_check() {
    let mut desk = Desk::new(None, PathBuf::from("/srv/scans"));
    desk.listed(Ok(Vec::new()));
    let (app, _, _) = wired_both(full(), desk);
    assert!(app.get_scanners_note().starts_with("No scanners found. Check that the scanner is on"));
    assert!(!app.get_can_scan() && !app.get_can_preview());
    // Before SANE has been asked at all, nothing is said.
    let (app, _, _) = wired_both(full(), Desk::new(None, PathBuf::new()));
    assert_eq!(app.get_scanners_note(), "");
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15), empty and with everything showing: three
/// printers, colour, quality, the soft warning, a job to cancel.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    let app = window();
    zyme_app::testing::assert_fits_at_minimum(&app);

    let mut studio = full();
    let order = studio.send(PathBuf::from("/tmp/page.pdf"));
    assert!(order.is_some());
    studio.sent(Ok("Canon_Color_imageCLASS-1".to_owned()));
    let (app, _) = wired(studio);
    assert!(app.get_can_cancel());
    zyme_app::testing::assert_fits_at_minimum(&app);

    let mut studio = Studio::new(None);
    studio.listed(Err("The printing service (CUPS) isn't running.".to_owned()));
    let (app, _) = wired(studio);
    assert_eq!(app.get_printers_note(), "The printing service (CUPS) isn't running.");
    zyme_app::testing::assert_fits_at_minimum(&app);

    // Scan mode, with every choice, a pass under way and a scan shown.
    let mut desk = scanned();
    desk.start(true, PathBuf::from("/tmp/preview.png"));
    let (app, _, _) = wired_both(full(), desk);
    app.set_scan_mode(true);
    assert!(app.get_scanning());
    zyme_app::testing::assert_fits_at_minimum(&app);

    // And with none found.
    let mut desk = Desk::new(None, PathBuf::from("/srv/scans"));
    desk.listed(Ok(Vec::new()));
    let (app, _, _) = wired_both(full(), desk);
    app.set_scan_mode(true);
    zyme_app::testing::assert_fits_at_minimum(&app);
}
