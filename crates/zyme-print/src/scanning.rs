//! Scan mode on screen: [`Desk`] shown in the window, its controls wired,
//! and each call to `scanimage` ([`crate::sane`]) on a thread of its own,
//! as Print mode asks CUPS. SANE is asked nothing until Scan is first
//! chosen, so opening Print never looks for scanners.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::desk::{self, Desk, Shown};
use crate::sane;
use crate::{App, PAGES, PrinterRow, SLUG, Shared, ZMenuItem, load, on_thread, read, remember, settings_file, shown};

pub type Desked = Rc<RefCell<Desk>>;

/// Where scans go, as io.json has Print's output now, without writing it:
/// `~/Print` until a scan joins Print to the file.
pub fn scan_folder() -> PathBuf {
    let Some(config) = zyme_io::Config::open() else {
        return std::env::home_dir().unwrap_or_default();
    };
    config
        .read()
        .ok()
        .and_then(|mut entries| entries.remove(SLUG))
        .and_then(|folders| folders.output)
        .unwrap_or_else(|| config.default_output(SLUG))
}

/// The folder a scan is written into: Print joined to io.json (its entry
/// made at the defaults the first time) and its output folder made.
fn joined_scan_folder() -> Result<PathBuf, String> {
    let config = zyme_io::Config::open().ok_or("there's no home folder")?;
    let (io, _) = config.join(SLUG, false);
    let folder = io.export_folder();
    std::fs::create_dir_all(&folder).map_err(|e| format!("couldn't make {}: {e}", desk::shorter(&folder)))?;
    Ok(folder)
}

/// What to say under the scanner list: why it's empty, or nothing.
fn scanners_note(desk: &Desk) -> String {
    if let Some(e) = &desk.list_error {
        return e.clone();
    }
    if desk.listing && desk.scanners.is_empty() {
        return "Looking for scanners…".to_owned();
    }
    if desk.looked && desk.scanners.is_empty() {
        return "No scanners found. Check that the scanner is on, and on the same network as this machine \
                or plugged in by USB, then Refresh."
            .to_owned();
    }
    String::new()
}

/// Puts the desk on screen, all but the picture's pixels.
pub fn show_scan(app: &App, desk: &Desk) {
    let rows: Vec<PrinterRow> = desk
        .scanners
        .iter()
        .map(|scanner| PrinterRow { name: scanner.name().into(), state: scanner.kind().into(), ready: true })
        .collect();
    let index = desk.scanner.as_ref().and_then(|device| desk.scanners.iter().position(|s| &s.device == device));
    app.set_scanners(ModelRc::new(VecModel::from(rows)));
    app.set_scanner_index(index.map_or(-1, |index| index as i32));
    app.set_scanners_listing(desk.listing);
    app.set_scanners_note(scanners_note(desk).into());

    app.set_scan_colour_offered(desk.offers.colour.is_some());
    app.set_scan_colour(desk.colour);
    let resolutions: Vec<ZMenuItem> = desk
        .offers
        .resolutions
        .iter()
        .map(|dpi| ZMenuItem {
            id: dpi.to_string().into(),
            label: format!("{dpi} dpi").into(),
            enabled: true,
            checkable: true,
            checked: desk.resolution == Some(*dpi),
            ..ZMenuItem::default()
        })
        .collect();
    app.set_resolutions(ModelRc::new(VecModel::from(resolutions)));
    app.set_resolution_label(desk.resolution.map_or_else(String::new, |dpi| format!("{dpi} dpi")).into());
    app.set_sources_offered(desk.offers.sources.is_some());
    app.set_feeder(desk.feeding());
    app.set_can_preview(desk.can_preview());
    app.set_can_scan(desk.can_scan());
    app.set_scanning(desk.running.is_some());
    app.set_scan_folder(desk::shorter(&desk.folder).into());
    app.set_scan_caption(
        match &desk.shown {
            Shown::Nothing => String::new(),
            Shown::Preview(Some(dpi)) => format!("Preview · {dpi} dpi"),
            Shown::Preview(None) => "Preview".to_owned(),
            Shown::Scan(file) => desk::shorter(file),
        }
        .into(),
    );
    app.set_has_scan_picture(desk.shown != Shown::Nothing);
    app.set_can_print_scan(desk.last_scan().is_some() && desk.running.is_none());
    app.set_scan_status(desk.status.as_str().into());
    let scanner = desk.chosen().map_or("no scanner", |scanner| scanner.name());
    app.set_scan_place_text(format!("{scanner} · {}", desk::shorter(&desk.folder)).into());
}

/// Asks SANE for its scanners, then what the chosen one offers.
fn refresh(app: &App, desk: &Desked) {
    {
        let mut desk = desk.borrow_mut();
        if desk.listing {
            return;
        }
        desk.listing = true;
        show_scan(app, &desk);
    }
    let desk = Rc::clone(desk);
    on_thread(
        app,
        || sane::list(&sane::System),
        move |app, listed| {
            let ask = desk.borrow_mut().listed(listed);
            show_scan(app, &desk.borrow());
            if let Some(device) = ask {
                ask_scanner(app, &desk, device);
            }
        },
    );
}

/// Asks what `device` offers.
fn ask_scanner(app: &App, desk: &Desked, device: String) {
    show_scan(app, &desk.borrow());
    let desk = Rc::clone(desk);
    let asked = device.clone();
    on_thread(
        app,
        move || sane::ask(&sane::System, &asked),
        move |app, offers| {
            desk.borrow_mut().asked(&device, offers);
            show_scan(app, &desk.borrow());
        },
    );
}

/// Preview (into a temporary file, read and removed) or Scan (into the
/// scans' folder, kept): `scanimage` on a thread, the picture shown once
/// it's written.
fn pass(app: &App, desk: &Desked, preview: bool) {
    if !(if preview { desk.borrow().can_preview() } else { desk.borrow().can_scan() }) {
        return;
    }
    let n = PAGES.fetch_add(1, Ordering::Relaxed);
    let folder = if preview {
        None
    } else {
        match joined_scan_folder() {
            Ok(folder) => Some(folder),
            Err(e) => {
                let mut desk = desk.borrow_mut();
                desk.status = format!("Couldn't scan: {e}.");
                show_scan(app, &desk);
                return;
            }
        }
    };
    let file = match &folder {
        Some(folder) => desk::part_file(folder, n),
        None => std::env::temp_dir().join(format!("zyme-scan-{}-{n}.png", std::process::id())),
    };
    let (pass, stop) = {
        let mut desk = desk.borrow_mut();
        if let Some(folder) = &folder {
            folder.clone_into(&mut desk.folder);
        }
        let Some(started) = desk.start(preview, file) else { return };
        show_scan(app, &desk);
        started
    };
    let desk = Rc::clone(desk);
    on_thread(
        app,
        move || {
            let kept = sane::scan(&sane::System, &pass, &stop).and_then(|()| match &folder {
                Some(folder) => desk::land(&pass.file, folder, &zyme_io::stamp_now())
                    .map(Some)
                    .map_err(|e| format!("couldn't keep the scan: {e}")),
                None => Ok(None),
            });
            let done = kept.and_then(|kept| {
                let pixels = read(kept.as_deref().unwrap_or(&pass.file)).map_err(|e| format!("couldn't read it: {e}"));
                pixels.map(|pixels| (kept, pixels))
            });
            // A preview's file, or a scan's that never landed.
            let _ = std::fs::remove_file(&pass.file);
            done
        },
        move |app, done| {
            let mut desk = desk.borrow_mut();
            let used = match done {
                Ok((kept, pixels)) => {
                    app.set_scan_picture(shown(&pixels));
                    desk.done(Ok(kept))
                }
                Err(e) => desk.done(Err(e)),
            };
            if used && let Some(device) = desk.scanner.clone() {
                remember(settings_file().as_deref(), "scanner", &device);
                desk.remembered = Some(device);
            }
            show_scan(app, &desk);
        },
    );
}

/// Wires a callback that only needs the window and the desk.
fn on(app: &App, desk: &Desked, act: fn(&App, &Desked)) -> impl Fn() + 'static {
    let (weak, desk) = (app.as_weak(), Rc::clone(desk));
    move || {
        if let Some(app) = weak.upgrade() {
            act(&app, &desk);
        }
    }
}

/// Wires a callback that changes the desk, then shows it.
fn change<T: 'static>(app: &App, desk: &Desked, act: fn(&mut Desk, T)) -> impl Fn(T) + 'static {
    let (weak, desk) = (app.as_weak(), Rc::clone(desk));
    move |value| {
        let Some(app) = weak.upgrade() else { return };
        let mut desk = desk.borrow_mut();
        act(&mut desk, value);
        show_scan(&app, &desk);
    }
}

/// Wires Scan mode beside Print's ([`crate::wire`]): `shared` is Print
/// mode's studio, which Print this scan hands the scan to.
pub fn wire(app: &App, desk: &Desked, shared: &Shared) {
    {
        let (weak, desk) = (app.as_weak(), Rc::clone(desk));
        app.on_mode_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            app.set_scan_mode(index == 1);
            let first = index == 1 && !desk.borrow().looked;
            if first {
                refresh(&app, &desk);
            }
        });
    }
    app.on_scan_refresh(on(app, desk, refresh));
    {
        let (weak, desk) = (app.as_weak(), Rc::clone(desk));
        app.on_scanner_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let chosen = usize::try_from(index).ok().and_then(|index| desk.borrow_mut().choose(index));
            match chosen {
                Some(device) => ask_scanner(&app, &desk, device),
                None => show_scan(&app, &desk.borrow()),
            }
        });
    }
    app.on_scan_colour_chosen(change(app, desk, |desk, colour: bool| desk.colour = colour));
    app.on_resolution_chosen(change(app, desk, |desk, id: SharedString| {
        if let Ok(dpi) = id.parse() {
            desk.set_resolution(dpi);
        }
    }));
    app.on_source_chosen(change(app, desk, |desk, index: i32| desk.feeder = index == 1));
    app.on_preview(on(app, desk, |app, desk| pass(app, desk, true)));
    app.on_scan(on(app, desk, |app, desk| pass(app, desk, false)));
    app.on_scan_cancel(on(app, desk, |app, desk| {
        let mut desk = desk.borrow_mut();
        desk.cancel();
        show_scan(app, &desk);
    }));
    {
        let (weak, desk, shared) = (app.as_weak(), Rc::clone(desk), Rc::clone(shared));
        app.on_print_scan(move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(file) = desk.borrow().last_scan().map(Path::to_owned) else { return };
            app.set_scan_mode(false);
            load(&app, &shared, file);
        });
    }
    show_scan(app, &desk.borrow());
}
