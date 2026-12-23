//! Impress's window ([278]): a [`Game`] on screen. The rounds heard come
//! from a thread of their own (a [`Finder`] blocks while it listens); the
//! join and the table's events are picked up on a tick, so the window never
//! waits on the network. The building's canvas ([279]) is Z's, put on
//! screen by `canvas_glue!` as Z and Promise put theirs, and its tools,
//! buttons, dials and menus are whatever the round's toolset has ([290],
//! `bench`): the window draws those lists and hands back a command's id or
//! a dial's value. The showing and the results ([280]) are drawn from
//! `showing`.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use std::hash::{DefaultHasher, Hash, Hasher};

use slint::{ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use zyme_impress::find::{Finder, Round};
use zyme_impress::wire::{Keep, Shape, Stage, Toolset};
use zyme_io::{AppIo, Config};

use crate::bench;
use crate::building::{self, Action};
use crate::game::{self, Game};
use crate::showing;
use crate::{
    App, Bounds, ButtonRow, CanvasState, DialRow, KeyPress, LayerRow, Loose, Node, PictureTile, ResultRow, RoundRow,
    Screen, SeatRow, Theme, ZFlyoutItem, ZMenuBarMenu, ZMenuItem,
};

// `redraw`, `show_camera`, `show_grips`, `ask_frame`, `wire_canvas` and the
// rest, against this app's `App` and its `Game` (whose `canvas` they reach).
zyme_canvas::canvas_glue!(App, Game);

/// How often the join and the table are looked at: often enough that a
/// player list or a clock never lags.
const TICK: Duration = Duration::from_millis(100);

/// How long the finder listens before it hands the list over: the list
/// refreshes twice a second (a beacon comes once a second, and a round not
/// heard for 5 s leaves it).
const LISTEN: Duration = Duration::from_millis(500);

/// How many ticks between looks at `io.json` (a second, as every app
/// follows it) and between counts of the input folder (two seconds, while
/// the host's lobby shows it).
const IO_TICKS: u32 = 10;
const COUNT_TICKS: u32 = 20;

/// The finder, on a thread: each list of rounds heard, or why none can be.
fn find() -> Receiver<Result<Vec<Round>, String>> {
    let (send, heard) = mpsc::channel();
    thread::spawn(move || {
        let mut finder = match Finder::listen() {
            Ok(finder) => finder,
            Err(e) => {
                // Only one program on a machine can hear the beacons (std
                // can't share the port): most likely another Impress window.
                let _ = send.send(Err(format!(
                    "Rounds can't be heard here ({e}): another Impress on this machine is listening. Join by address."
                )));
                return;
            }
        };
        while send.send(Ok(finder.listen_for(LISTEN).to_vec())).is_ok() {}
    });
    heard
}

/// A path for the window, with ~ for Home.
pub(crate) fn pretty(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// Where the round is, for the lobby, once one has started: for a player
/// waiting for the next round (who watches the showing, then comes back
/// here if they joined after it).
pub fn round_line(game: &Game) -> String {
    let Some(seated) = &game.seated else { return String::new() };
    let view = &seated.view;
    let theme = view.theme.as_deref().map(|t| format!(" · “{t}”")).unwrap_or_default();
    // The round's toolset, its canvas's shape and the pictures it saves,
    // once dealt here: in the order the building's top bar says them.
    let rules = match (view.toolset, view.canvas, view.keep) {
        (Some(toolset), Some(canvas), Some(keep)) => {
            format!(" · {} tools · {} · {}", toolset.name(), canvas.name().to_lowercase(), keep.said().to_lowercase())
        }
        _ => String::new(),
    };
    let round = format!("Round {}{theme}{rules}", view.round);
    match view.stage {
        Stage::Lobby => String::new(),
        Stage::Compose => {
            let left = view.left.unwrap_or_default().as_secs();
            format!("{round} · {}:{:02} left to make a picture", left / 60, left % 60)
        }
        Stage::Collect => format!("{round} · time's up: the pictures are coming in"),
        Stage::Showing => format!("{round} · the pictures are being shown"),
        Stage::Results => format!("{round} · the stars are counted"),
    }
}

/// Puts the game on screen.
pub fn show(app: &App, game: &Game) {
    app.set_screen(match game.screen() {
        game::Screen::Name => Screen::Name,
        game::Screen::Opening => Screen::Opening,
        game::Screen::Lobby => Screen::Lobby,
        game::Screen::Building => Screen::Building,
        game::Screen::Showing => Screen::Showing,
        game::Screen::Results => Screen::Results,
    });
    app.set_status(game.status.as_str().into());
    app.set_name(game.name.as_deref().unwrap_or_default().into());
    app.set_notice(game.notice.as_deref().unwrap_or_default().into());
    app.set_joining(game.joining());
    app.set_deaf(game.deaf.as_deref().unwrap_or_default().into());
    let rounds: Vec<RoundRow> = game
        .rounds
        .iter()
        .map(|round| RoundRow {
            host: round.host.as_str().into(),
            players: i32::try_from(round.players).unwrap_or(i32::MAX),
            open: round.open,
            address: round.addr.to_string().into(),
        })
        .collect();
    app.set_rounds(ModelRc::new(VecModel::from(rounds)));
    show_lobby(app, game);
    show_building(app, game);
    show_showing(app, game);
    show_results(app, game);
    show_folders(app, game);
}

/// The showing's line and stars: which picture of how many, its time
/// left, whether it's yours, and the stars you gave it. The picture itself
/// is put up once, as it comes (`show_shown_picture`).
fn show_showing(app: &App, game: &Game) {
    let Some(shown) = &game.shown else { return };
    app.set_show_index(i32::try_from(shown.picture + 1).unwrap_or(i32::MAX));
    app.set_show_of(i32::try_from(shown.of).unwrap_or(i32::MAX));
    app.set_show_yours(shown.yours);
    app.set_show_readable(shown.pixels.is_some());
    app.set_stars(shown.stars.map_or(0, i32::from));
    app.set_can_rate(game.can_rate());
    app.set_show_waiting(game.seated.as_ref().is_some_and(|s| s.view.waiting()));
    show_left(app, game);
}

/// The time the picture on show has left: every tick while it shows.
fn show_left(app: &App, game: &Game) {
    app.set_show_left(game.show_left().map(building::clock).unwrap_or_default().into());
}

/// The picture on show, full-window: once as it comes, not on every
/// change (it's the whole canvas, 2000 px on its long side).
pub fn show_shown_picture(app: &App, game: &Game) {
    let image = game.shown.as_ref().and_then(|shown| shown.pixels.as_ref()).map(picture).unwrap_or_default();
    app.set_show_image(image);
}

/// The results as Plinth ([502]), highest first, each with its maker, its
/// mean and its marks, the winners leading; their names set together and
/// their votes; the table's wins; where the winner was kept.
fn show_results(app: &App, game: &Game) {
    let Some(seated) = &game.seated else { return };
    let you = seated.view.you;
    show_result_rows(app, game, you);
    let winners: Vec<&showing::Placed> = game.results.iter().filter(|placed| placed.row.winner).collect();
    app.set_winners(i32::try_from(winners.len()).unwrap_or(i32::MAX));
    let names: Vec<&str> = winners.iter().map(|placed| placed.row.name.as_str()).collect();
    app.set_winner_names(if names.is_empty() { "nobody".to_owned() } else { showing::names_together(&names) }.into());
    let votes: Vec<u32> = winners.iter().map(|placed| placed.row.votes).collect();
    app.set_winner_votes(showing::winner_votes(&votes).into());
    app.set_you_won(game.you_won());
    app.set_tally_line(showing::tally_line(&seated.view.players).into());
    let keep = game.round_keep();
    app.set_winner_saved(keep != Keep::Own);
    let note = match (&game.winner_kept, game.you_won()) {
        // Only your own: nothing else was kept, whoever won.
        _ if keep == Keep::Own => "Only your own picture was kept, as you handed it in.".to_owned(),
        (Some(folder), _) if keep == Keep::All => {
            format!("Every picture of the round is kept in {}, yours as you handed it in.", pretty(folder))
        }
        (Some(folder), true) => {
            format!("You won, in a tie: the others' winning pictures are kept in {}.", pretty(folder))
        }
        (Some(folder), false) => format!("The winning picture is kept in {}.", pretty(folder)),
        (None, true) => "Yours won: it was kept as you handed it in.".to_owned(),
        (None, false) if game.results.iter().all(|p| !p.row.winner) => {
            "Nobody gave any stars, so nobody won.".to_owned()
        }
        (None, false) => String::new(),
    };
    app.set_results_note(note.into());
    app.set_can_end(game.can_end());
}

/// The results' rows, put up only when they changed: each carries its
/// picture larger for the plinth and the opened picture, too much to copy
/// on every tick. New results close an opened picture and stand a tie's
/// first winner.
fn show_result_rows(app: &App, game: &Game, you: zyme_impress::wire::PlayerId) {
    let mut hasher = DefaultHasher::new();
    you.hash(&mut hasher);
    for placed in &game.results {
        let row = &placed.row;
        (row.picture, row.by, &row.name, row.mean.map(f32::to_bits), row.votes, row.winner).hash(&mut hasher);
        (placed.thumb.is_some(), placed.picture.is_some()).hash(&mut hasher);
    }
    let stamp = (hasher.finish() & 0x7fff_ffff) as i32;
    if app.get_results_stamp() == stamp {
        return;
    }
    app.set_results_stamp(stamp);
    app.set_opened(-1);
    app.set_shown_winner(0);
    let rows: Vec<ResultRow> = game
        .results
        .iter()
        .map(|placed| ResultRow {
            image: placed.thumb.as_ref().map(picture).unwrap_or_default(),
            picture: placed.picture.as_ref().map(picture).unwrap_or_default(),
            name: placed.row.name.as_str().into(),
            mean: showing::mean(placed.row.mean).into(),
            stars: i32::from(showing::stars(placed.row.mean)),
            votes: i32::try_from(placed.row.votes).unwrap_or(i32::MAX),
            winner: placed.row.winner,
            yours: placed.row.by == you,
        })
        .collect();
    app.set_results(ModelRc::new(VecModel::from(rows)));
}

/// A thumbnail for the strip.
fn picture(pixels: &image::RgbaImage) -> slint::Image {
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height());
    slint::Image::from_rgba8(buffer)
}

/// `rows` into the list the window has, a row at a time where it differs:
/// a list of the same length keeps its elements, so a slider being dragged
/// isn't remade under the pointer.
fn sync<T: Clone + PartialEq + 'static>(shown: ModelRc<T>, rows: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if shown.row_count() != rows.len() {
        set(ModelRc::new(VecModel::from(rows)));
        return;
    }
    for (at, row) in rows.into_iter().enumerate() {
        if shown.row_data(at).as_ref() != Some(&row) {
            shown.set_row_data(at, row);
        }
    }
}

/// The toolset's buttons as the window takes them.
fn buttons(buttons: Vec<bench::Button>) -> Vec<ButtonRow> {
    buttons
        .into_iter()
        .map(|button| {
            let choices: Vec<ZFlyoutItem> = button
                .choices
                .into_iter()
                .map(|choice| ZFlyoutItem {
                    id: choice.id.into(),
                    glyph: choice.glyph.into(),
                    name: choice.name.into(),
                    key: SharedString::new(),
                    active: choice.active,
                })
                .collect();
            let choices = if choices.is_empty() { ModelRc::default() } else { ModelRc::new(VecModel::from(choices)) };
            ButtonRow {
                id: button.id.into(),
                label: button.label.into(),
                hint: button.hint.into(),
                active: button.active,
                choices,
                key: button.key.into(),
                name: button.name.into(),
            }
        })
        .collect()
}

/// The toolset's dials as the window takes them.
fn dials(dials: Vec<bench::Dial>) -> Vec<DialRow> {
    dials
        .into_iter()
        .map(|dial| DialRow {
            id: dial.id.into(),
            label: dial.label.into(),
            value: dial.value,
            low: dial.min,
            high: dial.max,
            jog: dial.jog,
        })
        .collect()
}

/// The building's menu bar, remade only when what it says changed (a menu
/// remade while it's open would lose its place).
fn show_menus(app: &App, game: &Game) {
    let menus = game.menus();
    let mut hasher = DefaultHasher::new();
    menus.hash(&mut hasher);
    let stamp = (hasher.finish() & 0x7fff_ffff) as i32;
    if app.get_menus_stamp() == stamp {
        return;
    }
    app.set_menus_stamp(stamp);
    let menus: Vec<ZMenuBarMenu> = menus
        .into_iter()
        .map(|menu| {
            let items: Vec<ZMenuItem> = menu
                .items
                .into_iter()
                .map(|item| ZMenuItem {
                    id: item.id.into(),
                    label: item.label.into(),
                    shortcut: item.shortcut.into(),
                    enabled: true,
                    separator: item.id.is_empty(),
                    checkable: item.checked.is_some(),
                    checked: item.checked == Some(true),
                    submenu: ModelRc::default(),
                })
                .collect();
            ZMenuBarMenu { title: menu.title.into(), items: ModelRc::new(VecModel::from(items)) }
        })
        .collect();
    app.set_menus(ModelRc::new(VecModel::from(menus)));
}

/// The building's panels: the round, its toolset, the theme, the clock,
/// the strip, the layers, the toolset's tools, buttons, dials and menus,
/// and who is still working. The canvas itself is `show_canvas`'s.
fn show_building(app: &App, game: &Game) {
    let Some(seated) = &game.seated else { return };
    let view = &seated.view;
    app.set_round(i32::try_from(view.round).unwrap_or(i32::MAX));
    app.set_theme(view.theme.as_deref().unwrap_or_default().into());
    let left = view.left.unwrap_or_default();
    app.set_clock(building::clock(left).into());
    app.set_clock_alarm(left <= Duration::from_secs(building::ALARM_SECS));
    let tiles: Vec<PictureTile> = game.building.as_ref().map_or_else(Vec::new, |b| {
        b.pictures
            .iter()
            .map(|dealt| PictureTile {
                image: dealt.thumb.as_ref().map(picture).unwrap_or_default(),
                name: dealt.name.as_str().into(),
                readable: dealt.pixels.is_some(),
            })
            .collect()
    });
    app.set_pictures_dealt(ModelRc::new(VecModel::from(tiles)));
    let layers: Vec<LayerRow> = game
        .layer_rows()
        .into_iter()
        .map(|row| LayerRow {
            name: row.name.into(),
            current: row.current,
            selected: row.selected,
            visible: row.visible,
            mask: row.mask,
            on_mask: row.on_mask,
        })
        .collect();
    sync(app.get_layers(), layers, |rows| app.set_layers(rows));
    let toolset = game.bench.toolset;
    app.set_round_toolset(format!("{} TOOLS", toolset.name().to_uppercase()).into());
    app.set_round_shape(view.canvas.unwrap_or_default().ratio().into());
    app.set_round_keep(view.keep.unwrap_or_default().said().into());
    app.set_layer_chips(toolset == Toolset::Full);
    sync(app.get_tool_buttons(), buttons(game.tool_buttons()), |rows| app.set_tool_buttons(rows));
    sync(app.get_option_buttons(), buttons(game.option_buttons()), |rows| app.set_option_buttons(rows));
    sync(app.get_layer_buttons(), buttons(game.layer_buttons()), |rows| app.set_layer_buttons(rows));
    sync(app.get_tool_dials(), dials(game.tool_dials()), |rows| app.set_tool_dials(rows));
    sync(app.get_layer_dials(), dials(game.layer_dials()), |rows| app.set_layer_dials(rows));
    app.set_layer_title(game.layer_title().into());
    show_menus(app, game);
    app.set_can_build(game.can_build());
    app.set_handed_in(game.handed_in());
    app.set_working(game.still_working().join(", ").into());
}

/// The canvas drawn afresh, with its lattice, its handles, its camera and
/// its tool. Gwarp takes only a press on a node, so its lattice has to show
/// as soon as it's in hand, and where the picture is now ([554]).
pub fn show_canvas(app: &App, game: &mut Game) {
    redraw(app, &mut game.canvas);
    show_camera(app, &mut game.canvas);
    show_lattice(app, &game.canvas);
    show_grips(app, &game.canvas);
    show_tool(app, &game.canvas);
    show_size(app, &game.canvas);
    // Mirror's guide, while Full's Mirror is on.
    let (vertical, horizontal) = game.canvas.mirror_guide();
    let state = app.global::<CanvasState>();
    state.set_mirror_vertical(vertical);
    state.set_mirror_horizontal(horizontal);
}

fn show_lobby(app: &App, game: &Game) {
    let seats: Vec<SeatRow> = game.seated.as_ref().map_or_else(Vec::new, |seated| {
        seated
            .view
            .players
            .iter()
            .enumerate()
            .map(|(at, seat)| SeatRow {
                name: seat.name.as_str().into(),
                you: seat.id == seated.view.you,
                // Seat 0 is the host's own player (`Game::host_name`).
                host: at == 0,
                waiting: seat.waiting,
                wins: i32::try_from(seat.wins).unwrap_or(i32::MAX),
            })
            .collect()
    });
    app.set_seats(ModelRc::new(VecModel::from(seats)));
    // The tally shows between rounds, once one has been played.
    app.set_played(game.seated.as_ref().is_some_and(|s| s.view.round > 0));
    app.set_hosting(game.hosting());
    app.set_host_name(game.host_name().unwrap_or_default().into());
    let reachable = game.seated.as_ref().and_then(|s| s.host.as_ref()).map(|host| host.reachable().to_string());
    app.set_reachable(reachable.unwrap_or_default().into());
    let input = game.io.as_ref().and_then(AppIo::input);
    app.set_deals_from(input.map_or_else(|| "no input folder".to_owned(), |input| pretty(&input.folder)).into());
    app.set_pictures(
        match game.pictures {
            Some(1) => "1 picture".to_owned(),
            Some(n) => format!("{n} pictures"),
            None => "no pictures".to_owned(),
        }
        .into(),
    );
    app.set_pictures_alarm(game.short_of_pictures());
    app.set_can_start(game.can_start());
    app.set_round_line(round_line(game).into());
}

/// The settings panel's folders, the theme prompt, and the host's toolset,
/// canvas shape and pictures saved (the lobby's choosers too).
fn show_folders(app: &App, game: &Game) {
    app.set_prompts_on(game.prompts);
    if app.get_toolsets().row_count() == 0 {
        let names: Vec<SharedString> = Toolset::ALL.iter().map(|toolset| toolset.name().into()).collect();
        app.set_toolsets(ModelRc::new(VecModel::from(names)));
    }
    app.set_toolset(Toolset::ALL.iter().position(|&each| each == game.toolset).map_or(0, |at| at as i32));
    app.set_toolset_line(game.toolset.line().into());
    if app.get_keeps().row_count() == 0 {
        let names: Vec<SharedString> = Keep::ALL.iter().map(|keep| keep.name().into()).collect();
        app.set_keeps(ModelRc::new(VecModel::from(names)));
    }
    app.set_keep(Keep::ALL.iter().position(|&each| each == game.keep).map_or(0, |at| at as i32));
    app.set_keep_line(game.keep.line().into());
    if app.get_shapes().row_count() == 0 {
        let names: Vec<SharedString> = Shape::ALL.iter().map(|shape| shape.name().into()).collect();
        app.set_shapes(ModelRc::new(VecModel::from(names)));
    }
    app.set_shape(Shape::ALL.iter().position(|&each| each == game.shape).map_or(0, |at| at as i32));
    app.set_shape_line(game.shape.line().into());
    let Some(io) = &game.io else {
        app.set_input_folder("no home folder".into());
        app.set_output_folder("no home folder".into());
        return;
    };
    let folders = io.folders();
    // An input or output unlinked in Nodes reads as not set, and Choose…
    // sets it again.
    app.set_input_folder(folders.input.as_deref().map_or_else(|| "not set".to_owned(), pretty).into());
    app.set_input_note(match io.input() {
        Some(zyme_io::Input { folder, missing: true }) => zyme_io::missing_notice(&pretty(&folder)).into(),
        None if io.takes_input() => "Not set: a round hosted here has nothing to deal.".into(),
        _ => SharedString::new(),
    });
    app.set_output_folder(folders.output.as_deref().map_or_else(|| "not set".to_owned(), pretty).into());
    let (alarm, note) = match &folders.output {
        Some(output) if output.is_dir() => (false, "Your picture is kept here each round, as it's handed in."),
        Some(_) => (true, "Missing: it's made again when a picture is kept."),
        None => (true, "Not set: your picture is kept in the home folder."),
    };
    app.set_output_alarm(alarm);
    app.set_output_note(note.into());
}

type Shared = Rc<RefCell<Game>>;

/// Wires a callback with nothing to say that changes the game, then shows it,
/// the canvas too where it was shut (Done, or leaving the table).
fn on(app: &App, shared: &Shared, act: fn(&mut Game)) -> impl Fn() + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move || {
        let Some(app) = weak.upgrade() else { return };
        let Ok(mut game) = shared.try_borrow_mut() else { return };
        act(&mut game);
        if game.take_fresh() {
            show_canvas(&app, &mut game);
        }
        show(&app, &game);
    }
}

/// Wires a callback that changes the game, then shows it.
fn change<T: 'static>(app: &App, shared: &Shared, act: fn(&mut Game, T)) -> impl Fn(T) + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move |value| {
        let Some(app) = weak.upgrade() else { return };
        let Ok(mut game) = shared.try_borrow_mut() else { return };
        act(&mut game, value);
        show(&app, &game);
    }
}

/// Wires a callback that works the canvas: only while it can be built on,
/// then the canvas and the game shown.
fn build<T: 'static>(app: &App, shared: &Shared, act: fn(&mut Game, T) -> bool) -> impl Fn(T) + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move |value| {
        let Some(app) = weak.upgrade() else { return };
        let Ok(mut game) = shared.try_borrow_mut() else { return };
        if !game.can_build() {
            return;
        }
        if act(&mut game, value) {
            show_canvas(&app, &mut game);
        }
        show(&app, &game);
    }
}

/// A key's action on the building screen. True if it changed the canvas.
fn act(game: &mut Game, action: Action) -> bool {
    match action {
        Action::Canvas(key) => {
            let done = game.canvas.key(key);
            game.settle();
            done
        }
        Action::Command(id) => game.command(id),
    }
}

/// Wires the building: the canvas's presses and keys, the strip, the
/// toolset's commands and dials, the layers and Done.
fn wire_building(app: &App, shared: &Shared) {
    let state = app.global::<CanvasState>();
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        state.on_pressed(move |x, y, control| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            if !game.can_build() {
                return;
            }
            game.press(x, y, control);
            show_canvas(&app, &mut game);
            show(&app, &game);
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        state.on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            // A press ends even if the clock ran out under it; the canvas
            // is then shut, and stays as it was left.
            game.canvas.pointer_up();
            if game.can_build() {
                game.settle();
            }
            show_canvas(&app, &mut game);
            show(&app, &game);
        });
    }
    {
        // Move's double-click picks the layer under it (Z's, [129]).
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        state.on_double_clicked(move |x, y| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            if game.can_build() && game.canvas.double_click(x, y) {
                show_canvas(&app, &mut game);
                show(&app, &game);
            }
        });
    }
    // The view's own callbacks: a drag's move, zoom, its size, the
    // navigation keys going up, focus loss, Shift and Alt held. No drops:
    // `takes-drops` stays off, so nothing but the five pictures lands.
    wire_canvas(app, shared);
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_dispatch(move |press| {
            let Some(app) = weak.upgrade() else { return false };
            let Ok(mut game) = shared.try_borrow_mut() else { return false };
            if !game.can_build() {
                return false;
            }
            let mut press = key_press(press);
            // Shift is the canvas's own, never Slint's.
            press.shift = game.canvas.shift.held();
            let canvas = &game.canvas;
            let context = building::Context {
                toolset: game.bench.toolset,
                pressing: canvas.pressing(),
                sized: canvas.tool().sized(),
                tracing: canvas.tracing(),
                anchoring: canvas.anchoring(),
                placed: canvas.placed(),
                selected: canvas.selection().is_some(),
                on_mask: canvas.piece.on_mask(),
                sheet: game.bench.sheet.is_some(),
                pushing: game.pushing(),
            };
            let Some(action) = building::dispatch(&press, &context) else { return false };
            if act(&mut game, action) {
                show_canvas(&app, &mut game);
            } else {
                show_camera(&app, &mut game.canvas);
            }
            show(&app, &game);
            true
        });
    }
    app.on_place(build(app, shared, |game, index: i32| usize::try_from(index).is_ok_and(|index| game.place(index))));
    // A tool, a button or a menu item, by its id: the toolset's to take or
    // refuse (`bench::has`). The canvas is drawn afresh either way, since a
    // command that can't act may still have let a drag land.
    app.on_command(build(app, shared, |game, id: SharedString| {
        game.command(&id);
        true
    }));
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_dial(move |id, value| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            if game.can_build() && game.dial(&id, value) {
                show_canvas(&app, &mut game);
            }
            show(&app, &game);
        });
    }
    app.on_dial_released(build(app, shared, |game, id: SharedString| game.dial_released(&id)));
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_pick_layer(move |row, command| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            if game.can_build() && usize::try_from(row).is_ok_and(|row| game.pick_row(row, command)) {
                show_canvas(&app, &mut game);
            }
            show(&app, &game);
        });
    }
    app.on_toggle_layer(build(app, shared, |game, row: i32| {
        usize::try_from(row).is_ok_and(|row| game.toggle_row(row))
    }));
    app.on_target_layer(build(app, shared, |game, row: i32| {
        usize::try_from(row).is_ok_and(|row| game.target_row(row))
    }));
    app.on_hand_in(on(app, shared, Game::done));
}

/// Asks for a folder and sets it as the input (`input`) or the output, in
/// `io.json` at once.
fn choose_folder(app: &App, shared: &Shared, input: bool) {
    let title = if input { "Impress deals from" } else { "Impress keeps your pictures in" };
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    let _ = slint::spawn_local(async move {
        let chosen = zyme_app::pick_folder(title).await;
        let (Some(app), Some(folder)) = (weak.upgrade(), chosen) else { return };
        let mut game = shared.borrow_mut();
        let Some(io) = &mut game.io else { return };
        let set = if input { io.set_input(folder) } else { io.set_output(folder) };
        if let Err(e) = set {
            game.status = format!("Couldn't change the settings: {e}");
        }
        game.count_pictures();
        show(&app, &game);
    });
}

/// Wires the window to `game`.
pub fn wire(app: &App, shared: &Shared) {
    app.on_name_chosen(change(app, shared, |game, typed: SharedString| match game.set_name(&typed) {
        Ok(()) => game.notice = None,
        Err(why) => game.notice = Some(why),
    }));
    app.on_host(on(app, shared, Game::host));
    app.on_join_round(change(app, shared, |game, index: i32| {
        if let Ok(index) = usize::try_from(index) {
            game.join_round(index);
        }
    }));
    app.on_join_address(change(app, shared, |game, typed: SharedString| game.join_address(&typed)));
    app.on_start_round(on(app, shared, Game::start));
    app.on_end_game(on(app, shared, Game::end_game));
    app.on_rate(change(app, shared, |game, stars: i32| {
        if let Ok(stars) = u8::try_from(stars) {
            game.rate(stars);
        }
    }));
    {
        // The keys 1 to 5 on the showing.
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_rate_key(move |key| {
            let Some(app) = weak.upgrade() else { return false };
            let Ok(mut game) = shared.try_borrow_mut() else { return false };
            let Some(stars) = showing::stars_of(&key) else { return false };
            game.rate(stars);
            show(&app, &game);
            true
        });
    }
    app.on_leave(on(app, shared, Game::leave));
    wire_building(app, shared);
    app.on_toggle_prompts(on(app, shared, |game| game.set_prompts(!game.prompts)));
    app.on_choose_toolset(change(app, shared, |game, index: i32| {
        if let Some(&toolset) = usize::try_from(index).ok().and_then(|index| Toolset::ALL.get(index)) {
            game.set_toolset(toolset);
        }
    }));
    app.on_choose_shape(change(app, shared, |game, index: i32| {
        if let Some(&shape) = usize::try_from(index).ok().and_then(|index| Shape::ALL.get(index)) {
            game.set_shape(shape);
        }
    }));
    app.on_choose_keep(change(app, shared, |game, index: i32| {
        if let Some(&keep) = usize::try_from(index).ok().and_then(|index| Keep::ALL.get(index)) {
            game.set_keep(keep);
        }
    }));
    // The prompts file, handed to its default app (Write, as any text file
    // opened from Files: `zyme_filing::opener`).
    app.on_open_prompts(on(app, shared, |game| {
        if let Some(file) = game.prompts_file() {
            match zyme_filing::opener::open(&file) {
                Ok(()) => game.status.clear(),
                Err(e) => game.status = format!("Couldn't open {}: {e}", pretty(&file)),
            }
        }
    }));
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_choose_input(move || {
            if let Some(app) = weak.upgrade() {
                choose_folder(&app, &shared, true);
            }
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_choose_output(move || {
            if let Some(app) = weak.upgrade() {
                choose_folder(&app, &shared, false);
            }
        });
    }
}

/// What the table said since the last tick, with the canvas and the picture
/// on show drawn afresh where it changed them. True if anything changed: the
/// rest is `show`'s.
pub fn poll(app: &App, game: &mut Game) -> bool {
    let changed = game.poll();
    // A deal clears the canvas, and the round's end shuts it: drawn afresh.
    if game.take_fresh() {
        show_canvas(app, game);
    }
    // A picture came to show: up full-window, once.
    if game.take_shown_fresh() {
        show_shown_picture(app, game);
    }
    changed
}

/// Opens the window and runs it until it's closed.
pub fn run() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));

    let mut game = Game::new(Config::open());
    if game.io.is_none() {
        game.status = "No home folder: nothing to deal from, and no name kept.".to_owned();
    }
    let shared = Rc::new(RefCell::new(game));
    show(&app, &shared.borrow());
    wire(&app, &shared);

    let heard = find();
    let tick = slint::Timer::default();
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(&shared));
        let mut ticks = 0u32;
        tick.start(slint::TimerMode::Repeated, TICK, move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            ticks = ticks.wrapping_add(1);
            let mut changed = poll(&app, &mut game);
            if game.screen() == game::Screen::Showing {
                show_left(&app, &game);
            }
            // Only the newest list matters.
            while let Ok(rounds) = heard.try_recv() {
                changed |= match rounds {
                    Ok(rounds) => game.heard(rounds),
                    Err(why) => {
                        game.deaf = Some(why);
                        true
                    }
                };
            }
            // A change made elsewhere (Files' menus, Nodes, `zyme-io`)
            // shows within a second.
            if ticks.is_multiple_of(IO_TICKS) && game.io.as_mut().is_some_and(AppIo::refresh) {
                game.count_pictures();
                changed = true;
            }
            if ticks.is_multiple_of(COUNT_TICKS) && game.hosting() {
                changed |= game.count_pictures();
            }
            if changed {
                show(&app, &game);
            }
        });
    }
    app.run()
}
