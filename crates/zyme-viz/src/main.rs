//! Viz: a reference board (`apps/viz.md`). Pictures gathered on one board
//! with no edge and arranged while you work, in a window of its own beside
//! Z.
//!
//! `zyme-viz [BOARD.zyme]` opens a board, or starts an empty one; any other
//! `.zyme` opens as one picture, flattened and cropped to its canvas, on a
//! new untitled board (`incoming::read_board`). Pictures
//! come in dropped from Files, the desktop or another program (where
//! they're let go), pasted (Mod + V at the cursor, the board's right-click
//! Paste where it was clicked; a picture copied in Files or on the desktop
//! as much as one copied elsewhere, and Paste greys with nothing to take,
//! [250]) and through File ▸ Import…; they're moved, scaled, turned, flipped, reordered and removed,
//! each one undo step ([`board`]). A board saves as a `.zyme` piece: each
//! picture a layer of its original pixels with its place and transform, so
//! it opens again exactly as it was left, at full resolution.
//!
//! File ▸ Board settings… sets the board's background colour and its grid
//! ([`look`]), live, each change an undo step, saved with the board.
//!
//! Each picture is drawn by Slint as an image of its own, placed, scaled,
//! turned and flipped on screen (the nearest smaller level of its pixels,
//! `board::Source::image`): nothing is composited, however wide the board.

mod board;
mod camera;
mod incoming;
mod keys;
mod look;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use board::{Board, Held, Incoming};
use futures_channel::oneshot;
use incoming::Opened;
use keys::{Action, Context};
use look::{Grid, Look};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use zyme_canvas::Arrange;
use zyme_canvas::keys::{self as canvas_keys, HeldKey, Modifier};
use zyme_filing::clipboard::Clipboard;
use zyme_io::{AppIo, Config};

slint::include_modules!();

/// Viz's entry in `io.json`: no input, `~/Viz` for its boards.
const SLUG: &str = "viz";

/// What File ▸ Import… offers.
const IMPORTS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "zyme"];

/// A board not saved yet is offered under this name.
const UNTITLED: &str = "board";

/// Everything Viz knows, beside the board.
struct Viz {
    board: Board,
    /// Where the board was opened from or last saved to.
    path: Option<PathBuf>,
    status: String,
    sheet: bool,
    /// The Board settings panel is open.
    settings: bool,
    /// New, or Open, was asked for on an unsaved board: once more goes on.
    confirm: Option<&'static str>,
    shift: HeldKey,
    alt: HeldKey,
    /// Space is held: a drag pans.
    space: bool,
    /// Asking Files' picker or the save dialog: one at a time.
    asking: bool,
    io: Option<AppIo>,
    /// Files' clipboard, shared by every Zyme process.
    clipboard: Clipboard,
    /// Pictures are read on threads of their own; without (in tests),
    /// in place.
    threads: bool,
    /// Where the board was last right-clicked, in the view: where its
    /// menu's Paste lands ([250]).
    menu_point: (f32, f32),
    /// The window's models, kept so a change updates their rows.
    pictures: Rc<VecModel<Shown>>,
    edges: Rc<VecModel<Edge>>,
    handles: Rc<VecModel<Node>>,
    /// The camera and the grid the window's grid was last drawn for: it's
    /// made again only when one changes.
    grid_drawn: RefCell<Option<(camera::Camera, Grid)>>,
}

impl Viz {
    fn new(io: Option<AppIo>, clipboard: Clipboard, threads: bool) -> Self {
        Viz {
            board: Board::default(),
            path: None,
            status: String::new(),
            sheet: false,
            settings: false,
            confirm: None,
            shift: HeldKey::default(),
            alt: HeldKey::default(),
            space: false,
            asking: false,
            io,
            clipboard,
            threads,
            menu_point: (0.0, 0.0),
            pictures: Rc::new(VecModel::default()),
            edges: Rc::new(VecModel::default()),
            handles: Rc::new(VecModel::default()),
            grid_drawn: RefCell::new(None),
        }
    }

    /// The board's file name, or "" before it's saved.
    fn name(&self) -> String {
        self.path
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Pictures read for the board landing at `at`, with how many files
    /// couldn't be: the status says how it went (`what` is the verb, "Dropped").
    fn landed(&mut self, (pictures, skipped): (Vec<Incoming>, usize), at: board::Point, what: &str) {
        let landed = self.board.add(pictures, at);
        let files = if skipped == 1 { "1 file".to_owned() } else { format!("{skipped} files") };
        self.status = match (landed, skipped) {
            (0, 0) if what == "Pasted" => "Nothing to paste: the clipboard holds no pictures.".to_owned(),
            (0, 0) => String::new(),
            (0, _) => format!("Nothing added: Viz can't open the {files}."),
            (_, 0) => String::new(),
            (_, _) => format!("{what} {landed}; skipped {files} Viz can't open."),
        };
    }

    /// New or Open on an unsaved board: the first only warns. True when it
    /// may go on.
    fn may_leave(&mut self, what: &'static str) -> bool {
        if self.board.unsaved && self.confirm != Some(what) {
            self.confirm = Some(what);
            self.status = format!("This board isn't saved. {what} again to leave it.");
            return false;
        }
        self.confirm = None;
        true
    }

    /// New: an empty board, not saved anywhere.
    fn new_board(&mut self) -> bool {
        if !self.may_leave("New") {
            return false;
        }
        self.board.clear();
        self.path = None;
        self.status = String::new();
        true
    }

    /// A `.zyme` read from `path` (or why it couldn't be): a board opens as
    /// itself, any other piece as one picture on a new untitled board, so
    /// saving never writes over the piece.
    fn opened(&mut self, path: PathBuf, read: Result<Opened, String>) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match read {
            Ok(Opened::Board(doc)) => {
                self.board.open(doc);
                self.status = format!("Opened {name}.");
                self.path = Some(path);
            }
            Ok(Opened::Piece(picture)) => {
                self.board.open_piece(picture);
                self.status = format!("Opened {name} as one picture on a new board.");
                self.path = None;
            }
            Err(e) => self.status = format!("Couldn't open {}: {e}", path.display()),
        }
    }

    /// Writes the board to `to` (a whole new bundle, Save As and a first
    /// save) or in place where it was (`None`); it belongs to `to` after.
    fn save(&mut self, to: Option<PathBuf>) -> bool {
        let written = match (to, &self.path) {
            (Some(to), _) => {
                let path = zyme_canvas::piece::zyme_path(&to);
                self.board.with_document(|doc| zyme_format::save_as(&path, doc)).map(|()| path)
            }
            (None, Some(path)) => {
                let path = path.clone();
                self.board.with_document(|doc| zyme_format::save(&path, doc)).map(|()| path)
            }
            (None, None) => return false,
        };
        match written {
            Ok(path) => {
                self.board.unsaved = false;
                self.status = format!("Saved {}.", path.file_name().unwrap_or_default().to_string_lossy());
                self.path = Some(path);
                true
            }
            Err(e) => {
                self.status = format!("Couldn't save: {e}");
                false
            }
        }
    }

    /// The background typed or picked in the Board settings panel, as
    /// `#rrggbb` (or `#rgb`): live, one undo step. False for text that
    /// isn't a colour yet, or the colour it is already.
    fn set_background(&mut self, text: &str) -> bool {
        let Some(rgb) = look::parse_hex(text) else { return false };
        self.confirm = None;
        let look = Look { background: Some(rgb), ..self.board.look() };
        self.board.set_look(look)
    }

    /// The grid chosen in the Board settings panel: 0 none, 1 dots, 2
    /// lines.
    fn set_grid(&mut self, index: i32) -> bool {
        let Some(grid) = Grid::from_index(index) else { return false };
        self.confirm = None;
        let look = Look { grid: Some(grid), ..self.board.look() };
        self.board.set_look(look)
    }

    /// Where the save dialog opens: where it is, or a new name in Viz's
    /// output folder.
    fn suggested(&mut self) -> PathBuf {
        if let Some(path) = &self.path {
            return path.clone();
        }
        if let Some(io) = &mut self.io {
            io.refresh();
        }
        let name = format!("{UNTITLED}.{}", zyme_format::EXTENSION);
        self.io.as_ref().map_or_else(|| PathBuf::from(&name), |io| io.output().join(&name))
    }

    /// Does what a key or a menu item asks that the board alone can do;
    /// `Then::Window` for what needs the window (a picker, a paste).
    fn act(&mut self, action: Action) -> Then {
        if !matches!(action, Action::Swallow | Action::Hand) {
            self.confirm = None;
        }
        let shown = |changed: bool| if changed { Then::Show } else { Then::Nothing };
        match action {
            Action::Swallow => Then::Nothing,
            Action::OpenSheet => {
                self.sheet = true;
                Then::Show
            }
            Action::CloseSheet => {
                self.sheet = false;
                Then::Show
            }
            Action::OpenSettings => {
                self.settings = true;
                Then::Show
            }
            Action::CloseSettings => {
                self.settings = false;
                Then::Show
            }
            Action::Cancel => shown(self.board.cancel()),
            Action::Deselect => shown(self.board.deselect()),
            Action::Hand => {
                self.space = true;
                Then::Show
            }
            Action::Fit => {
                self.board.fit();
                Then::Show
            }
            Action::Undo => shown(self.board.undo()),
            Action::Redo => shown(self.board.redo()),
            Action::Delete => shown(self.board.delete()),
            Action::SelectAll => shown(self.board.select_all()),
            Action::Flip(across) => shown(self.board.flip(across)),
            Action::Arrange(arrange) => shown(self.board.arrange(arrange)),
            Action::Paste | Action::Open | Action::Import | Action::Save | Action::SaveAs => Then::Window(action),
        }
    }
}

/// What an action leaves for the window.
#[derive(Debug, PartialEq)]
enum Then {
    Show,
    Nothing,
    /// One that needs the window: a picker, the clipboard, a save.
    Window(Action),
}

/// A menu item's action, by its id (the menu bar's and the right-click
/// menu's are the same).
fn menu_action(id: &str) -> Option<Action> {
    Some(match id {
        "file.open" => Action::Open,
        "file.import" => Action::Import,
        "file.save" => Action::Save,
        "file.save-as" => Action::SaveAs,
        "file.board-settings" => Action::OpenSettings,
        "edit.undo" => Action::Undo,
        "edit.redo" => Action::Redo,
        "edit.paste" => Action::Paste,
        "edit.delete" => Action::Delete,
        "edit.select-all" => Action::SelectAll,
        "edit.keys" => Action::OpenSheet,
        "arrange.front" => Action::Arrange(Arrange::Top),
        "arrange.forward" => Action::Arrange(Arrange::Up),
        "arrange.backward" => Action::Arrange(Arrange::Down),
        "arrange.back" => Action::Arrange(Arrange::Bottom),
        "arrange.flip-h" => Action::Flip(true),
        "arrange.flip-v" => Action::Flip(false),
        _ => return None,
    })
}

/// Puts the rows of `rows` in `model`, row by row where the count is the
/// same, so Slint keeps the elements it made for them.
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    if model.row_count() != rows.len() {
        model.set_vec(rows);
        return;
    }
    for (i, row) in rows.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
    }
}

/// Puts Viz on screen: the pictures in the view, the selection's edges and
/// handles, the band, the cursor, and the bars.
fn present(app: &App, viz: &Viz) {
    let board = &viz.board;
    let camera = &board.camera;
    let (view_w, view_h) = camera.view();
    let zoom = camera.zoom();
    let scale = app.window().scale_factor();
    let mut shown = Vec::new();
    let mut edges = Vec::new();
    for (_, picture) in board.shown() {
        // Off screen, it isn't drawn.
        let corners = picture.corners().map(|point| camera.to_screen(point));
        let (x0, x1) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
        let (y0, y1) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
        let selected = board.selected.contains(&picture.id);
        if x1 < 0.0 || y1 < 0.0 || x0 > view_w || y0 > view_h {
            continue;
        }
        let (w, h) = picture.size();
        let (sx, sy) = picture.transform.scales();
        let (width, height) = (w as f32 * sx as f32 * zoom, h as f32 * sy as f32 * zoom);
        let (cx, cy) = camera.to_screen(picture.centre());
        let (x, y) = (cx - width / 2.0, cy - height / 2.0);
        let transform = picture.transform;
        // Slint scales after it turns, so a single flip turns it the other
        // way round: the same picture.
        let rotation = if transform.flip_x != transform.flip_y { -transform.rotation } else { transform.rotation };
        shown.push(Shown {
            image: picture.source.image(width * scale),
            x,
            y,
            width,
            height,
            rotation,
            flip_x: transform.flip_x,
            flip_y: transform.flip_y,
            opacity: Board::opacity(picture),
            pixelated: zoom * sx.max(sy) as f32 * scale > 1.0,
        });
        if selected {
            edges.push(Edge { x, y, width, height, rotation: transform.rotation });
        }
    }
    let mut handles = Vec::new();
    if let Some((frame, single)) = board.frame() {
        let frame = frame.map(|point| camera.to_screen(point));
        if !single {
            let (x0, y0) = frame[0];
            let (x1, y1) = frame[2];
            edges.push(Edge { x: x0, y: y0, width: x1 - x0, height: y1 - y0, rotation: 0.0 });
        }
        handles.extend(frame.map(|(x, y)| Node { x, y }));
    }
    sync(&viz.pictures, shown);
    sync(&viz.edges, edges);
    sync(&viz.handles, handles);
    match board.band() {
        Some([from, to]) => {
            let ((ax, ay), (bx, by)) = (camera.to_screen(from), camera.to_screen(to));
            let band =
                Edge { x: ax.min(bx), y: ay.min(by), width: (ax - bx).abs(), height: (ay - by).abs(), rotation: 0.0 };
            app.set_band(band);
            app.set_band_shown(true);
        }
        None => app.set_band_shown(false),
    }
    app.set_empty(board.pictures.is_empty());
    app.set_name(viz.name().into());
    app.set_unsaved(board.unsaved);
    app.set_status(viz.status.clone().into());
    app.set_zoom(format!("{}%", camera.percent()).into());
    app.set_can_undo(board.can_undo());
    app.set_can_redo(board.can_redo());
    app.set_has_selection(board.has_selection());
    app.set_keys_open(viz.sheet);
    let look = board.look();
    let pasteboard = app.global::<Theme>().get_pasteboard();
    let background = look.background([pasteboard.red(), pasteboard.green(), pasteboard.blue()]);
    let [r, g, b] = background;
    app.set_board_colour(slint::Color::from_rgb_u8(r, g, b));
    app.set_background_hex(look::hex(background).into());
    // A colour chosen that's none of the swatches: the picker's swatch lit.
    app.set_background_own(look.background.is_some_and(|rgb| !look::SWATCHES.contains(&rgb)));
    app.set_grid(look.grid().index());
    let [r, g, b, a] = look::grid_colour(background, look.grid());
    app.set_grid_colour(slint::Color::from_argb_u8(a, r, g, b));
    let drawn = (camera.clone(), look.grid());
    if viz.grid_drawn.borrow().as_ref() != Some(&drawn) {
        app.set_grid_commands(look::path(camera, look.grid()).into());
        viz.grid_drawn.replace(Some(drawn));
    }
    app.set_settings_open(viz.settings);
    let at = (app.get_pointer_x(), app.get_pointer_y());
    app.set_cursor(board.cursor(at, viz.space).index());
}

/// The theme's ground on the window, and the board presented again: one
/// without a background of its own is the theme's pasteboard, which
/// `present` reads from the window.
fn themed(app: &App, viz: &Viz, ground: slint::Color) {
    app.global::<Theme>().set_ground(ground);
    present(app, viz);
}

/// Runs `read` on a thread of its own (in place without threads), then
/// lands what it read at `at` on the board.
fn read_then_land(
    app: &App,
    viz: &Rc<RefCell<Viz>>,
    at: board::Point,
    what: &'static str,
    read: impl FnOnce() -> (Vec<Incoming>, usize) + Send + 'static,
) {
    if !viz.borrow().threads {
        viz.borrow_mut().landed(read(), at, what);
        present(app, &viz.borrow());
        return;
    }
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(read());
    });
    let (weak, viz) = (app.as_weak(), Rc::clone(viz));
    let _ = slint::spawn_local(async move {
        let read = receive.await.unwrap_or_default();
        let Some(app) = weak.upgrade() else { return };
        viz.borrow_mut().landed(read, at, what);
        present(&app, &viz.borrow());
    });
}

/// Mod + V: what the clipboard holds, at the view's point `here` (the
/// board's right-click, [250]), else at the cursor if it's over the board,
/// else the middle of the view.
fn paste(app: &App, viz: &Rc<RefCell<Viz>>, here: Option<(f32, f32)>) {
    let (at, clipboard, system) = {
        let v = viz.borrow();
        let at = if let Some(point) = here {
            v.board.camera.to_board(point)
        } else if app.get_pointer_in() {
            v.board.camera.to_board((app.get_pointer_x(), app.get_pointer_y()))
        } else {
            v.board.camera.middle()
        };
        // Tests read only Files' clipboard, never the desktop's.
        (at, v.clipboard.clone(), v.threads)
    };
    read_then_land(app, viz, at, "Pasted", move || incoming::read_clipboard(&clipboard, system));
}

/// A menu opening ([250]): Paste is on when a clipboard Viz reads holds
/// something to paste. Files' clipboard is read now; the system's, only
/// when that holds no pictures, on a thread (it may have to be fetched
/// from another program), Paste catching up when it answers.
fn paste_check(app: &App, viz: &Rc<RefCell<Viz>>) {
    let (clipboard, system) = {
        let v = viz.borrow();
        (v.clipboard.clone(), v.threads)
    };
    let files = !clipboard.pictures().is_empty();
    if files || !system {
        app.set_can_paste(files);
        return;
    }
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(incoming::system_pastable());
    });
    let weak = app.as_weak();
    let _ = slint::spawn_local(async move {
        let pastable = receive.await.unwrap_or(false);
        if let Some(app) = weak.upgrade() {
            app.set_can_paste(pastable);
        }
    });
}

/// Files dropped at the view's point (`x`, `y`): read, then landed there.
fn drop_files(app: &App, viz: &Rc<RefCell<Viz>>, x: f32, y: f32, paths: Vec<PathBuf>) {
    let at = viz.borrow().board.camera.to_board((x, y));
    read_then_land(app, viz, at, "Dropped", move || incoming::read_files(&paths));
}

/// File ▸ Import…: a picture from Files' picker, in the middle of the view.
fn import(app: &App, viz: &Rc<RefCell<Viz>>) {
    if std::mem::replace(&mut viz.borrow_mut().asking, true) {
        return;
    }
    let (weak, viz) = (app.as_weak(), Rc::clone(viz));
    let _ = slint::spawn_local(async move {
        let picked = zyme_app::pick_file("Import a picture", "Pictures", &IMPORTS).await;
        let Some(app) = weak.upgrade() else { return };
        viz.borrow_mut().asking = false;
        if let Some(path) = picked {
            let at = viz.borrow().board.camera.middle();
            read_then_land(&app, &viz, at, "Imported", move || incoming::read_files(&[path]));
        }
    });
}

/// Reads the board (or piece) at `path` on a thread of its own (in place without
/// threads), then shows it.
fn open_path(app: &App, viz: &Rc<RefCell<Viz>>, path: PathBuf) {
    let read = incoming::read_board;
    if !viz.borrow().threads {
        let doc = read(&path);
        viz.borrow_mut().opened(path, doc);
        present(app, &viz.borrow());
        return;
    }
    let (send, receive) = oneshot::channel();
    let reading = path.clone();
    std::thread::spawn(move || {
        let _ = send.send(read(&reading));
    });
    let (weak, viz) = (app.as_weak(), Rc::clone(viz));
    let _ = slint::spawn_local(async move {
        let doc = receive.await.unwrap_or_else(|_| Err("the reader stopped".to_owned()));
        let Some(app) = weak.upgrade() else { return };
        viz.borrow_mut().opened(path, doc);
        present(&app, &viz.borrow());
    });
}

/// File ▸ Open…: a board from Files' picker, after asking twice on an
/// unsaved one.
fn open(app: &App, viz: &Rc<RefCell<Viz>>) {
    {
        let mut v = viz.borrow_mut();
        if v.asking || !v.may_leave("Open") {
            drop(v);
            present(app, &viz.borrow());
            return;
        }
        v.asking = true;
    }
    let (weak, viz) = (app.as_weak(), Rc::clone(viz));
    let _ = slint::spawn_local(async move {
        let picked = zyme_app::pick_file("Open a board", "Zyme pieces", &[zyme_format::EXTENSION]).await;
        let Some(app) = weak.upgrade() else { return };
        viz.borrow_mut().asking = false;
        if let Some(path) = picked {
            open_path(&app, &viz, path);
        }
    });
}

/// Save saves in place once the board has somewhere to go, and asks where
/// the first time, offering `board.zyme` in Viz's output folder. Save As
/// (`ask`) always asks, offering where it is now.
fn save(app: &App, viz: &Rc<RefCell<Viz>>, ask: bool) {
    let suggested = {
        let mut v = viz.borrow_mut();
        if v.asking {
            return;
        }
        if v.path.is_some() && !ask {
            v.save(None);
            drop(v);
            present(app, &viz.borrow());
            return;
        }
        v.asking = true;
        v.suggested()
    };
    let title = if ask { "Save the board as" } else { "Save the board" };
    let (weak, viz) = (app.as_weak(), Rc::clone(viz));
    let _ = slint::spawn_local(async move {
        let chosen = zyme_app::save_file(title, &suggested).await;
        let Some(app) = weak.upgrade() else { return };
        let mut v = viz.borrow_mut();
        v.asking = false;
        if let Some(path) = chosen {
            v.save(Some(path));
        }
        drop(v);
        present(&app, &viz.borrow());
    });
}

/// Does `action`, the window's part too.
fn perform(app: &App, viz: &Rc<RefCell<Viz>>, action: Action) {
    let then = viz.borrow_mut().act(action);
    match then {
        Then::Show => present(app, &viz.borrow()),
        Then::Nothing => {}
        Then::Window(Action::Paste) => paste(app, viz, None),
        Then::Window(Action::Open) => open(app, viz),
        Then::Window(Action::Import) => import(app, viz),
        Then::Window(Action::Save) => save(app, viz, false),
        Then::Window(Action::SaveAs) => save(app, viz, true),
        Then::Window(_) => {}
    }
}

/// Hooks the window's callbacks to Viz, each showing what changed.
fn wire(app: &App, viz: &Rc<RefCell<Viz>>) {
    {
        let v = viz.borrow();
        app.set_pictures(ModelRc::from(Rc::clone(&v.pictures)));
        app.set_edges(ModelRc::from(Rc::clone(&v.edges)));
        app.set_handles(ModelRc::from(Rc::clone(&v.handles)));
        let rows: Vec<KeyRow> = keys::sheet_rows()
            .into_iter()
            .map(|(keys, what)| KeyRow { keys: keys.into(), what: what.into() })
            .collect();
        app.set_key_rows(ModelRc::new(VecModel::from(rows)));
        let swatches: Vec<Swatch> = look::SWATCHES
            .into_iter()
            .map(|rgb @ [r, g, b]| Swatch { colour: slint::Color::from_rgb_u8(r, g, b), hex: look::hex(rgb).into() })
            .collect();
        app.set_swatches(ModelRc::new(VecModel::from(swatches)));
    }
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_background_chosen(move |text| {
        let Some(app) = weak.upgrade() else { return };
        if shared.borrow_mut().set_background(&text) {
            present(&app, &shared.borrow());
        }
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_settings_closed(move || {
        let Some(app) = weak.upgrade() else { return };
        perform(&app, &shared, Action::CloseSettings);
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_grid_chosen(move |index| {
        let Some(app) = weak.upgrade() else { return };
        if shared.borrow_mut().set_grid(index) {
            present(&app, &shared.borrow());
        }
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_view_resized(move |width, height| {
        let Some(app) = weak.upgrade() else { return };
        let mut v = shared.borrow_mut();
        let first = v.board.camera.view() == (0.0, 0.0);
        v.board.camera.set_view(width, height);
        if first {
            v.board.fit();
        }
        drop(v);
        present(&app, &shared.borrow());
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_wheel(move |x, y, delta| {
        let Some(app) = weak.upgrade() else { return };
        shared.borrow_mut().board.camera.wheel((x, y), delta);
        present(&app, &shared.borrow());
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_pressed(move |x, y, command, middle| {
        let Some(app) = weak.upgrade() else { return };
        let mut v = shared.borrow_mut();
        let held = Held { shift: v.shift.held(), command };
        let hand = v.space || middle;
        v.confirm = None;
        v.board.press((x, y), held, hand);
        drop(v);
        present(&app, &shared.borrow());
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_pointer(move |x, y| {
        let Some(app) = weak.upgrade() else { return };
        let mut v = shared.borrow_mut();
        let shift = v.shift.held();
        let dragged = v.board.pressing() && v.board.drag((x, y), shift);
        let cursor = v.board.cursor((x, y), v.space).index();
        drop(v);
        if dragged {
            present(&app, &shared.borrow());
        } else {
            app.set_cursor(cursor);
        }
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_released(move || {
        let Some(app) = weak.upgrade() else { return };
        if shared.borrow_mut().board.release() {
            present(&app, &shared.borrow());
        }
    });
    let shared = Rc::clone(viz);
    app.on_modifier_key(move |text, down| {
        let Some((key, held)) = canvas_keys::modifier_key(&text, down) else { return };
        let mut v = shared.borrow_mut();
        match key {
            Modifier::Shift => v.shift.set(held),
            Modifier::Alt => v.alt.set(held),
        }
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_space_up(move || {
        let Some(app) = weak.upgrade() else { return };
        shared.borrow_mut().space = false;
        present(&app, &shared.borrow());
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_keys_lost(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut v = shared.borrow_mut();
        v.space = false;
        v.shift.lost();
        v.alt.lost();
        drop(v);
        present(&app, &shared.borrow());
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_dispatch(move |press| {
        let Some(app) = weak.upgrade() else { return false };
        // A click closes the Keys sheet in the window.
        shared.borrow_mut().sheet = app.get_keys_open();
        let action = {
            let v = shared.borrow();
            let press = canvas_keys::KeyPress {
                text: press.text.into(),
                command: press.command,
                shift: v.shift.held(),
                alt: press.alt,
                repeat: press.repeat,
                typing: press.typing,
            };
            keys::dispatch(&press, Context { sheet: v.sheet, pressing: v.board.pressing(), settings: v.settings })
        };
        let Some(action) = action else { return false };
        perform(&app, &shared, action);
        true
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_menu_chosen(move |id| {
        let Some(app) = weak.upgrade() else { return };
        if id == "file.new" {
            shared.borrow_mut().new_board();
            present(&app, &shared.borrow());
            return;
        }
        // The right-click menu's Paste ([250]): where it was clicked.
        if id == "edit.paste-here" {
            let here = shared.borrow().menu_point;
            paste(&app, &shared, Some(here));
            return;
        }
        if let Some(action) = menu_action(&id) {
            perform(&app, &shared, action);
        }
    });
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_paste_check(move || {
        if let Some(app) = weak.upgrade() {
            paste_check(&app, &shared);
        }
    });
    let shared = Rc::clone(viz);
    app.on_board_pointed(move |x, y| shared.borrow_mut().menu_point = (x, y));
    app.on_carries_files(|data| data.has_file_paths());
    let (weak, shared) = (app.as_weak(), Rc::clone(viz));
    app.on_files_dropped(move |x, y, data| {
        let Some(app) = weak.upgrade() else { return };
        let paths: Vec<PathBuf> =
            data.file_paths().map(|paths| paths.map(Path::to_owned).collect()).unwrap_or_default();
        if !paths.is_empty() {
            drop_files(&app, &shared, x, y, paths);
        }
    });
    let shared = Rc::clone(viz);
    canvas_keys::follow_winit_modifiers(app.window(), move |shift, alt| {
        let mut v = shared.borrow_mut();
        v.shift.set(shift);
        v.alt.set(alt);
    });
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let board = args.next().map(PathBuf::from);
    if board.as_deref().is_some_and(|arg| arg.to_str().is_some_and(|arg| arg.starts_with('-'))) || args.next().is_some()
    {
        eprintln!("usage: zyme-viz [BOARD.zyme]");
        return ExitCode::FAILURE;
    }
    match run(board) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-viz: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(board: Option<PathBuf>) -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // Joining adds Viz's entry at the defaults the first time, and makes
    // its output folder.
    let (io, error) = match Config::open() {
        Some(config) => {
            let (io, error) = config.join(SLUG, false);
            (Some(io), error.map(|e| format!("Settings: {e}")))
        }
        None => (None, None),
    };
    let viz = Rc::new(RefCell::new(Viz::new(io, Clipboard::user(), true)));
    viz.borrow_mut().status = error.unwrap_or_default();
    wire(&app, &viz);
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    let following = Rc::clone(&viz);
    zyme_app::theme::follow(&app, move |app, ground| themed(app, &following.borrow(), ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    if let Some(path) = board {
        open_path(&app, &viz, std::path::absolute(&path).unwrap_or(path));
    }
    present(&app, &viz.borrow());
    app.run()
}

#[cfg(test)]
mod tests;
