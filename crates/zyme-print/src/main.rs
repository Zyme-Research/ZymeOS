//! `zyme-print`: a small print centre (`apps/print.md`). Choose a printer
//! CUPS can see, a sheet, place and size one picture on it, and print it;
//! or, in Scan mode, choose a scanner SANE can see and scan a page into a
//! PNG.
//!
//! ```text
//! zyme-print            open the window
//! zyme-print <picture>  open it with the picture on the sheet
//! ```
//!
//! The window is [`studio::Studio`] on screen. Every call to CUPS
//! ([`cups`]) runs on a thread of its own, its answer coming back to the UI
//! thread, so a slow network printer never holds the window. Print renders
//! the sheet as shown into a one-page PDF ([`pdf`]) and hands it to `lp`;
//! the status line then follows the job every two seconds until it leaves
//! the queue.
//!
//! Scan mode is [`desk::Desk`] on screen, SANE asked through `scanimage`
//! ([`sane`]) the same way, each call on a thread of its own. SANE is
//! asked nothing until Scan is first chosen.

mod cups;
mod desk;
mod layout;
mod pdf;
mod sane;
mod scanning;
mod studio;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use futures_channel::oneshot;
use image::RgbaImage;
use slint::{ComponentHandle, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};

use crate::cups::System;
use crate::desk::Desk;
use crate::layout::{Orientation, Units};
use crate::scanning::Desked;
use crate::studio::{Picture, Studio};

slint::include_modules!();

/// The app's slug: its settings file is `print.json` beside io.json.
const SLUG: &str = "print";

/// What Open image… offers: the rasters Files and the thumbnailer read, and
/// a `.zyme` piece, flattened.
const OPENS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "zyme"];

/// How often a job in the queue is asked after.
const FOLLOW: Duration = Duration::from_secs(2);

/// The longest side of the picture shown on the sheet; the whole picture
/// is kept for printing.
const SHOWN: u32 = 2048;

/// What a key leaves for the window to do. Print's keys, in Print mode
/// only.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    OpenImage,
    Print,
    Nothing,
}

/// The keys: Mod + O opens a picture, Mod + P prints.
fn key(text: &str, command: bool, shift: bool) -> Then {
    match (text.to_lowercase().as_str(), command, shift) {
        ("o", true, false) => Then::OpenImage,
        ("p", true, false) => Then::Print,
        _ => Then::Nothing,
    }
}

const USAGE: &str = "usage: zyme-print            open the window
       zyme-print <picture>  open it with the picture on the sheet";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let start = match args.as_slice() {
        [] => None,
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [path] if !path.starts_with('-') => Some(PathBuf::from(path)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(start) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-print: {err}");
            ExitCode::FAILURE
        }
    }
}

/// Reads a picture: a raster, or a `.zyme` piece flattened.
fn read(path: &Path) -> Result<RgbaImage, String> {
    if zyme_io::is_piece(path) {
        return zyme_format::load(path).map(|doc| zyme_format::flatten(&doc)).map_err(|e| e.to_string());
    }
    image::open(path).map(|image| image.to_rgba8()).map_err(|e| e.to_string())
}

/// A picture for the window, no larger than [`SHOWN`] on its longest side.
fn shown(pixels: &RgbaImage) -> slint::Image {
    let small;
    let longest = pixels.width().max(pixels.height());
    let pixels = if longest > SHOWN {
        let scaled = |side: u32| (u64::from(side) * u64::from(SHOWN) / u64::from(longest)).max(1) as u32;
        small = image::imageops::thumbnail(pixels, scaled(pixels.width()), scaled(pixels.height()));
        &small
    } else {
        pixels
    };
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height());
    slint::Image::from_rgba8(buffer)
}

/// Where the last printer used is kept: `print.json` beside io.json.
fn settings_file() -> Option<PathBuf> {
    zyme_io::Config::open().and_then(|config| zyme_io::settings::beside(config.file(), SLUG))
}

/// The printer (`"printer"`) or scanner (`"scanner"`) last used.
fn remembered(file: Option<&Path>, key: &str) -> Option<String> {
    let settings = zyme_io::settings::read(file?)?;
    settings.get(key)?.as_str().map(str::to_owned)
}

fn remember(file: Option<&Path>, key: &str, name: &str) {
    if let Some(file) = file
        && let Err(e) = zyme_io::settings::store(file, key, Some(zyme_io::settings::Value::from(name)))
    {
        eprintln!("zyme-print: couldn't keep the {key} used: {e}");
    }
}

/// What to say under the printer list: why it's empty, or nothing.
fn printers_note(studio: &Studio) -> String {
    if let Some(e) = &studio.list_error {
        return e.clone();
    }
    if studio.listing && studio.printers.is_empty() {
        return "Looking for printers…".to_owned();
    }
    if studio.printers.is_empty() {
        return "No printers found. Check that the printer is on, and on the same network as this machine \
                or plugged in by USB, then Refresh."
            .to_owned();
    }
    String::new()
}

/// Puts the studio on screen, all but the picture's pixels.
fn show(app: &App, studio: &Studio) {
    let sheet = studio.sheet();
    app.set_sheet_width(sheet.width as f32);
    app.set_sheet_height(sheet.height as f32);
    app.set_margin(sheet.margin as f32);
    app.set_has_picture(studio.picture.is_some());
    app.set_place_x(studio.place.x as f32);
    app.set_place_y(studio.place.y as f32);
    app.set_place_width(studio.place.width as f32);
    app.set_place_height(studio.place.height as f32);

    let rows: Vec<PrinterRow> = studio
        .printers
        .iter()
        .map(|printer| PrinterRow {
            name: printer.name.as_str().into(),
            state: printer.state.words().into(),
            ready: printer.state.ready(),
        })
        .collect();
    let index = studio.printer.as_ref().and_then(|name| studio.printers.iter().position(|p| &p.name == name));
    app.set_printers(ModelRc::new(VecModel::from(rows)));
    app.set_printer_index(index.map_or(-1, |index| index as i32));
    app.set_listing(studio.listing);
    app.set_printers_note(printers_note(studio).into());

    let paper = studio.paper();
    app.set_paper_label(format!("{} · {}", paper.label, layout::paper_size(paper, studio.units)).into());
    let papers: Vec<ZMenuItem> = studio
        .papers
        .iter()
        .map(|p| ZMenuItem {
            id: p.name.as_str().into(),
            label: p.label.as_str().into(),
            shortcut: layout::paper_size(p, studio.units).into(),
            enabled: true,
            checkable: true,
            checked: p.name == paper.name,
            ..ZMenuItem::default()
        })
        .collect();
    app.set_papers(ModelRc::new(VecModel::from(papers)));
    app.set_landscape(studio.orientation == Orientation::Landscape);
    app.set_millimetres(studio.units == Units::Millimetres);

    if let Some(picture) = &studio.picture {
        let ppi = layout::ppi(picture.size(), &studio.place);
        app.set_size_text(layout::size(&studio.place, studio.units).into());
        app.set_density_text(layout::density(ppi, studio.units).into());
        app.set_soft(layout::soft(ppi));
    }

    app.set_colour_offered(studio.caps.colour);
    app.set_colour(studio.colour);
    app.set_copies(studio.copies as i32);
    let (qualities, quality) = match &studio.caps.quality {
        Some(quality) => (
            quality.choices.iter().map(|choice| SharedString::from(quality.label(choice))).collect::<Vec<_>>(),
            studio.quality.as_ref().and_then(|chosen| quality.choices.iter().position(|c| c == chosen)),
        ),
        None => (Vec::new(), None),
    };
    app.set_qualities(ModelRc::new(VecModel::from(qualities)));
    app.set_quality_index(quality.map_or(-1, |index| index as i32));
    app.set_can_print(studio.can_print());
    app.set_can_cancel(studio.following().is_some() && !studio.sent.as_ref().is_some_and(|sent| sent.cancelling));
    app.set_status(studio.status.as_str().into());
    let printer = studio.printer.as_deref().unwrap_or("no printer");
    let turned = if studio.orientation == Orientation::Landscape { "landscape" } else { "portrait" };
    app.set_place_text(format!("{printer} · {} {turned}", paper.label).into());
}

type Shared = Rc<RefCell<Studio>>;

/// Runs `work` on a thread of its own, then `then` on the UI thread with
/// its answer.
fn on_thread<T: Send + 'static>(
    app: &App,
    work: impl FnOnce() -> T + Send + 'static,
    then: impl FnOnce(&App, T) + 'static,
) {
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(work());
    });
    let weak = app.as_weak();
    let _ = slint::spawn_local(async move {
        let Ok(answer) = receive.await else { return };
        let Some(app) = weak.upgrade() else { return };
        then(&app, answer);
    });
}

/// Runs `work` on a thread of its own, then `then` on the UI thread with
/// its answer, and shows the studio.
fn background<T: Send + 'static>(
    app: &App,
    shared: &Shared,
    work: impl FnOnce() -> T + Send + 'static,
    then: impl FnOnce(&App, &Shared, T) + 'static,
) {
    let shared = Rc::clone(shared);
    on_thread(app, work, move |app, answer| {
        then(app, &shared, answer);
        show(app, &shared.borrow());
    });
}

/// Asks CUPS for its printers, then what the chosen one offers.
fn refresh(app: &App, shared: &Shared) {
    {
        let mut studio = shared.borrow_mut();
        if studio.listing {
            return;
        }
        studio.listing = true;
        show(app, &studio);
    }
    background(
        app,
        shared,
        || cups::printers(&System),
        |app, shared, listed| {
            let ask = shared.borrow_mut().listed(listed);
            if let Some(printer) = ask {
                ask_printer(app, shared, printer);
            }
        },
    );
}

/// Asks what `printer` offers.
fn ask_printer(app: &App, shared: &Shared, printer: String) {
    show(app, &shared.borrow());
    background(
        app,
        shared,
        {
            let printer = printer.clone();
            move || cups::ask(&System, &printer)
        },
        move |_, shared, caps| shared.borrow_mut().asked(&printer, caps),
    );
}

/// Reads a picture on a thread, then puts it on the sheet at Fit.
fn load(app: &App, shared: &Shared, path: PathBuf) {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    shared.borrow_mut().status = format!("Opening {name}…");
    show(app, &shared.borrow());
    background(
        app,
        shared,
        move || read(&path),
        move |app, shared, read| {
            let mut studio = shared.borrow_mut();
            match read {
                Ok(pixels) => {
                    app.set_picture(shown(&pixels));
                    studio.take(Picture { name, pixels: Arc::new(pixels) });
                }
                Err(e) => studio.status = format!("Couldn't open {name}: {e}"),
            }
        },
    );
}

/// Open image…: Files' picker, then onto the sheet.
fn open(app: &App, shared: &Shared) {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    let _ = slint::spawn_local(async move {
        let picked = zyme_app::pick_file("Open a picture to print", "Images", &OPENS).await;
        let (Some(app), Some(path)) = (weak.upgrade(), picked) else { return };
        load(&app, &shared, path);
    });
}

/// A name for each page written, unique in this process.
static PAGES: AtomicU32 = AtomicU32::new(0);

/// Print: the sheet rendered into a PDF on a thread and handed to `lp`,
/// then the file removed (`lp` has copied it into CUPS's spool by then).
fn print(app: &App, shared: &Shared) {
    let file = std::env::temp_dir().join(format!(
        "zyme-print-{}-{}.pdf",
        std::process::id(),
        PAGES.fetch_add(1, Ordering::Relaxed)
    ));
    let (order, pixels, place, sheet, dpi, grey) = {
        let mut studio = shared.borrow_mut();
        let Some(order) = studio.send(file.clone()) else { return };
        let Some(picture) = &studio.picture else { return };
        let pixels = Arc::clone(&picture.pixels);
        (order, pixels, studio.place, studio.sheet(), studio.caps.dpi, studio.grey())
    };
    show(app, &shared.borrow());
    background(
        app,
        shared,
        move || {
            let placed = pdf::place(&pixels, &place, &sheet, dpi, grey);
            let page = pdf::write(pdf::page_size(&sheet), placed.as_ref());
            std::fs::write(&order.file, page).map_err(|e| format!("couldn't write the page: {e}"))?;
            let sent = cups::submit(&System, &order);
            let _ = std::fs::remove_file(&order.file);
            sent
        },
        |_, shared, sent| {
            let mut studio = shared.borrow_mut();
            if sent.is_ok()
                && let Some(printer) = studio.printer.clone()
            {
                remember(settings_file().as_deref(), "printer", &printer);
                studio.remembered = Some(printer);
            }
            studio.sent(sent);
        },
    );
}

/// Cancel: the job taken out of the queue.
fn cancel(app: &App, shared: &Shared) {
    let Some(id) = shared.borrow_mut().cancel() else { return };
    show(app, &shared.borrow());
    background(app, shared, move || cups::cancel(&System, &id), |_, shared, done| shared.borrow_mut().cancelled(done));
}

/// Asks where the job is, unless an ask is already out.
fn follow(app: &App, shared: &Shared) {
    let (printer, id) = {
        let mut studio = shared.borrow_mut();
        if studio.polling {
            return;
        }
        let Some((printer, id)) = studio.following().map(|(p, i)| (p.to_owned(), i.to_owned())) else { return };
        studio.polling = true;
        (printer, id)
    };
    background(
        app,
        shared,
        move || cups::follow(&System, &printer, &id),
        |_, shared, job| shared.borrow_mut().heard(job),
    );
}

/// Wires a callback that only needs the window and the studio.
fn on(app: &App, shared: &Shared, act: fn(&App, &Shared)) -> impl Fn() + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move || {
        if let Some(app) = weak.upgrade() {
            act(&app, &shared);
        }
    }
}

/// Wires a callback that changes the studio, then shows it.
fn change<T: 'static>(app: &App, shared: &Shared, act: fn(&mut Studio, T)) -> impl Fn(T) + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move |value| {
        let Some(app) = weak.upgrade() else { return };
        let mut studio = shared.borrow_mut();
        act(&mut studio, value);
        show(&app, &studio);
    }
}

/// Wires a callback with no value that changes the studio, then shows it.
fn alter(app: &App, shared: &Shared, act: fn(&mut Studio)) -> impl Fn() + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move || {
        let Some(app) = weak.upgrade() else { return };
        let mut studio = shared.borrow_mut();
        act(&mut studio);
        show(&app, &studio);
    }
}

/// Wires every callback to the studio. CUPS is asked for nothing here:
/// [`run`] does that once the window is up, so the tests never reach it.
fn wire(app: &App, shared: &Shared) {
    app.set_mod_name(if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" }.into());
    app.on_open_image(on(app, shared, open));
    app.on_refresh(on(app, shared, refresh));
    app.on_print(on(app, shared, print));
    app.on_cancel(on(app, shared, cancel));
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_printer_chosen(move |index| {
            let Some(app) = weak.upgrade() else { return };
            let ask = usize::try_from(index).ok().and_then(|index| shared.borrow_mut().choose(index));
            match ask {
                Some(printer) => ask_printer(&app, &shared, printer),
                None => show(&app, &shared.borrow()),
            }
        });
    }
    app.on_paper_chosen(change(app, shared, |studio, name: SharedString| studio.set_paper(&name)));
    app.on_orientation_chosen(change(app, shared, |studio, index: i32| {
        studio.set_orientation(if index == 1 { Orientation::Landscape } else { Orientation::Portrait });
    }));
    app.on_units_chosen(change(app, shared, |studio, index: i32| {
        studio.units = if index == 1 { Units::Millimetres } else { Units::Inches };
    }));
    app.on_fit(alter(app, shared, Studio::fit));
    app.on_fill(alter(app, shared, Studio::fill));
    app.on_actual(alter(app, shared, Studio::actual));
    app.on_centre(alter(app, shared, Studio::centre));
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_grab(move |x, y, reach| {
            let Some(app) = weak.upgrade() else { return };
            let mut studio = shared.borrow_mut();
            studio.grab(f64::from(x), f64::from(y), f64::from(reach));
            show(&app, &studio);
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_drag(move |dx, dy| {
            let Some(app) = weak.upgrade() else { return };
            let mut studio = shared.borrow_mut();
            studio.drag(f64::from(dx), f64::from(dy));
            show(&app, &studio);
        });
    }
    app.on_release(alter(app, shared, Studio::release));
    app.on_colour_chosen(change(app, shared, |studio, colour: bool| studio.colour = colour));
    app.on_copies_changed(change(app, shared, |studio, copies: i32| studio.set_copies(i64::from(copies))));
    app.on_quality_chosen(change(app, shared, |studio, index: i32| {
        let chosen = studio.caps.quality.as_ref().zip(usize::try_from(index).ok()).and_then(|(q, i)| q.choices.get(i));
        if let Some(choice) = chosen.cloned() {
            studio.quality = Some(choice);
        }
    }));
    app.on_carries_files(|data| data.has_file_paths());
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_files_dropped(move |data| {
            let Some(app) = weak.upgrade() else { return };
            // One picture a page: the first file dropped.
            let first = data.file_paths().ok().and_then(|mut paths| paths.next().map(Path::to_owned));
            if let Some(path) = first {
                load(&app, &shared, path);
            }
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_dispatch(move |text, command, shift| {
            let Some(app) = weak.upgrade() else { return false };
            if app.get_scan_mode() {
                return false;
            }
            match key(&text, command, shift) {
                Then::OpenImage => open(&app, &shared),
                Then::Print => print(&app, &shared),
                Then::Nothing => return false,
            }
            true
        });
    }
    show(app, &shared.borrow());
}

fn run(start: Option<PathBuf>) -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));

    let settings = settings_file();
    let shared: Shared = Rc::new(RefCell::new(Studio::new(remembered(settings.as_deref(), "printer"))));
    wire(&app, &shared);
    let desk: Desked =
        Rc::new(RefCell::new(Desk::new(remembered(settings.as_deref(), "scanner"), scanning::scan_folder())));
    scanning::wire(&app, &desk, &shared);
    refresh(&app, &shared);
    if let Some(path) = start {
        load(&app, &shared, path);
    }

    // A page in the queue is followed until it leaves it.
    let tick = slint::Timer::default();
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        tick.start(slint::TimerMode::Repeated, FOLLOW, move || {
            if let Some(app) = weak.upgrade() {
                follow(&app, &shared);
            }
        });
    }

    app.run()
}

#[cfg(test)]
mod tests;
