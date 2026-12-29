//! Impress's window ([278]): a [`Game`] on screen. The rounds heard come
//! from a thread of their own (a [`Finder`] blocks while it listens); the
//! join and the table's events are picked up on a tick, so the window never
//! waits on the network. The building's canvas ([279]) is Z's, put on
//! screen by `canvas_glue!` as Z and Promise put theirs, its LAYERS rows by
//! `layers_glue!` ([556]), and its tools, options, dials and menus are
//! whatever the round's toolset has ([290], `bench`): the window draws those
//! lists and hands back a command's id or a dial's value. The showing and the results ([280]) are drawn from
//! `showing`.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use std::hash::{DefaultHasher, Hash, Hasher};

use slint::{Color, ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use zyme_canvas::keys::MOD;
use zyme_canvas::{drag, effects, layers};
use zyme_impress::find::{Finder, Round};
use zyme_impress::wire::{Keep, Shape, Stage, Toolset};
use zyme_io::{AppIo, Config};

use crate::bench::{self, Ask, Part};
use crate::building::{self, Action};
use crate::game::{self, Game};
use crate::showing;
use crate::{
    App, Bounds, ButtonRow, CanvasState, DialRow, KeyPress, LayerRow, Loose, Node, OptionPart, OptionRow, PictureTile,
    ResultRow, RoundRow, Screen, SeatRow, Theme, ZBrush, ZFlyoutItem, ZMenuBarMenu, ZMenuItem, ZSubmenuItem,
};

// `redraw`, `show_camera`, `show_grips`, `ask_frame`, `wire_canvas` and the
// rest, against this app's `App` and its `Game` (whose `canvas` they reach).
zyme_canvas::canvas_glue!(App, Game);
// Z's brush settings and LAYERS' rows, against the same.
zyme_canvas::brush_glue!(App);
zyme_canvas::layers_glue!(App);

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

/// The toolset's tools as the window takes them.
fn buttons(buttons: Vec<bench::Button>) -> Vec<ButtonRow> {
    buttons
        .into_iter()
        .map(|button| ButtonRow {
            id: button.id.into(),
            label: button.label.into(),
            hint: button.hint.into(),
            active: button.active,
            key: button.key.into(),
            name: button.name.into(),
        })
        .collect()
}

/// The options bar's parts as the window takes them.
fn options(parts: Vec<bench::Opt>) -> Vec<OptionRow> {
    parts
        .into_iter()
        .map(|option| {
            let choices: Vec<ZFlyoutItem> = option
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
            let dial = option.dial;
            OptionRow {
                part: match option.part {
                    Part::Button => OptionPart::Button,
                    Part::Combine(_) => OptionPart::Combine,
                    Part::Greys => OptionPart::Greys,
                    Part::Slider => OptionPart::Slider,
                    Part::Dynamics => OptionPart::Dynamics,
                    Part::Says => OptionPart::Says,
                    Part::Rule => OptionPart::Rule,
                },
                id: option.id.into(),
                label: option.label.into(),
                hint: option.hint.into(),
                active: option.active,
                enabled: option.enabled,
                choices,
                how: if let Part::Combine(how) = option.part { how as i32 } else { 0 },
                value: dial.as_ref().map_or(0.0, |dial| dial.value),
                low: dial.as_ref().map_or(0.0, |dial| dial.min),
                high: dial.as_ref().map_or(1.0, |dial| dial.max),
                whole: dial.as_ref().is_some_and(|dial| !dial.share),
                curve: dial.as_ref().map_or(1.0, |dial| dial.curve),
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

/// A menu's lines as the window takes them.
fn items(items: Vec<bench::Item>) -> ModelRc<ZMenuItem> {
    let rows: Vec<ZMenuItem> = items
        .into_iter()
        .map(|item| {
            let submenu: Vec<ZSubmenuItem> = item
                .submenu
                .into_iter()
                .map(|line| ZSubmenuItem {
                    separator: line.label.is_empty(),
                    id: line.id.into(),
                    label: line.label.into(),
                    shortcut: line.shortcut.into(),
                    enabled: line.enabled,
                })
                .collect();
            ZMenuItem {
                separator: item.label.is_empty(),
                id: item.id.into(),
                label: item.label.into(),
                shortcut: item.shortcut.into(),
                enabled: item.enabled,
                checkable: item.checked.is_some(),
                checked: item.checked == Some(true),
                submenu: if submenu.is_empty() { ModelRc::default() } else { ModelRc::new(VecModel::from(submenu)) },
            }
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

/// The building's menus, remade only when what they say changed (a menu
/// remade while it's open would lose its place).
fn show_menus(app: &App, game: &Game) {
    let bar = game.menus();
    let menus = [game.canvas_items(), game.layer_items(), game.mask_items()];
    let mut hasher = DefaultHasher::new();
    (&bar, &menus).hash(&mut hasher);
    let stamp = (hasher.finish() & 0x7fff_ffff) as i32;
    if app.get_menus_stamp() == stamp {
        return;
    }
    app.set_menus_stamp(stamp);
    let bar: Vec<ZMenuBarMenu> =
        bar.into_iter().map(|menu| ZMenuBarMenu { title: menu.title.into(), items: items(menu.items) }).collect();
    app.set_menus(ModelRc::new(VecModel::from(bar)));
    let [canvas, layer, mask] = menus.map(items);
    app.set_canvas_items(canvas);
    app.set_layer_items(layer);
    app.set_mask_items(mask);
}

/// The right side: ADJUST, the current layer's blend and opacity and
/// LAYERS, as Z shows them, as far as the toolset has them; or Promise's
/// strips and picture in hand.
fn show_panel(app: &App, game: &Game) {
    let piece = &game.canvas.piece;
    let layer = piece.layer();
    let toolset = game.bench.toolset;
    let (full, promise) = (toolset == Toolset::Full, toolset == Toolset::Promise);
    app.set_stack(!promise);
    app.set_layer_chips(full);
    app.set_has_layer(layer.is_some());
    app.set_several(piece.selected().len() > 1);
    app.set_mirror_on(piece.mirror.on);
    show_layers(app, piece);
    let adjust = layer.map(|layer| layer.props.adjust).unwrap_or_default();
    app.set_adjust_hue(adjust.hue.round());
    app.set_adjust_saturation(adjust.saturation.round());
    app.set_adjust_lightness(adjust.lightness.round());
    app.set_adjust_brightness(adjust.brightness.round());
    app.set_adjust_contrast(adjust.contrast.round());
    let effect = game.canvas.effect();
    app.set_effect_kind(effects::kind(effect));
    app.set_effect_title(effect.map_or("", effects::title).into());
    let [a, b, c] = effect.map(effects::values).unwrap_or_default();
    app.set_effect_a(a);
    app.set_effect_b(b);
    app.set_effect_c(c);
    let blended = layer.filter(|_| full || game.in_hand());
    let blend = blended.and_then(|layer| layers::BLENDS.iter().position(|&each| each == layer.props.blend));
    app.set_blend(blend.map_or(-1, |at| at as i32));
    app.set_layer_opacity(blended.map_or(100.0, |layer| (layer.props.opacity * 100.0).round()));
    app.set_layer_title(game.layer_title().into());
    // The opacity is `ZBlend`'s.
    let strips = if promise { game.layer_dials() } else { Vec::new() };
    let strips = strips.into_iter().filter(|dial| dial.id != "opacity").collect();
    sync(app.get_layer_dials(), dials(strips), |rows| app.set_layer_dials(rows));
    app.set_in_hand(game.in_hand());
    let hand = layer.filter(|_| game.in_hand()).map(|layer| layer.props.name.as_str());
    app.set_hand_name(hand.unwrap_or_default().into());
}

/// The building's panels: the round, its toolset, the theme, the clock,
/// the strip, the toolset's tools, options and menus, the right side, and
/// who is still working. The canvas itself is `show_canvas`'s.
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
    let toolset = game.bench.toolset;
    app.set_round_toolset(format!("{} TOOLS", toolset.name().to_uppercase()).into());
    app.set_round_shape(view.canvas.unwrap_or_default().ratio().into());
    app.set_round_keep(view.keep.unwrap_or_default().said().into());
    let canvas = &game.canvas;
    sync(app.get_tool_buttons(), buttons(game.tool_buttons()), |rows| app.set_tool_buttons(rows));
    app.set_tool_name(bench::name(canvas.tool()).into());
    let parts = game.options();
    app.set_has_dynamics(parts.iter().any(|part| part.part == Part::Dynamics));
    sync(app.get_option_rows(), options(parts), |rows| app.set_option_rows(rows));
    app.set_option_line(game.option_line().into());
    sync(app.get_selection_rows(), options(game.selection_options()), |rows| app.set_selection_rows(rows));
    let grey = |grey| Color::from_rgb_u8(grey, grey, grey);
    app.set_fore_grey(grey(canvas.greys.fore));
    app.set_back_grey(grey(canvas.greys.back));
    show_brush(app, &canvas.settings());
    show_panel(app, game);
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

/// Does the command `id`: a tool's, an option's or a menu item's, or what a
/// key asks for. The toolset takes or refuses it (`bench::has`). One the
/// window answers (`Ask`) is answered once the game is let go, as it moves
/// the keys, which the canvas hears of.
fn command(app: &App, shared: &Shared, id: &str) {
    let ask = {
        let Ok(mut game) = shared.try_borrow_mut() else { return };
        if !game.can_build() {
            return;
        }
        let ask = game.ask(id);
        if ask.is_none() {
            game.command(id);
        }
        // Drawn afresh either way, since a command that can't act may still
        // have let a drag land.
        show_canvas(app, &mut game);
        show(app, &game);
        ask
    };
    match ask {
        Some(Ask::Adjust) => app.invoke_focus_adjust(),
        Some(Ask::Feather(radius)) => {
            app.set_feather(radius);
            app.set_feather_open(true);
        }
        Some(Ask::Rename(row)) => app.set_renaming(i32::try_from(row).unwrap_or(-1)),
        None => {}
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
                dragging: app.get_drag_row() >= 0,
                pushing: game.pushing(),
            };
            let Some(action) = building::dispatch(&press, &context) else { return false };
            match action {
                Action::Canvas(key) => {
                    let done = game.canvas.key(key);
                    game.settle();
                    if done {
                        show_canvas(&app, &mut game);
                    } else {
                        show_camera(&app, &mut game.canvas);
                    }
                    show(&app, &game);
                }
                Action::Command(id) => {
                    drop(game);
                    command(&app, &shared, id);
                }
                Action::Menus => {
                    drop(game);
                    app.invoke_open_menus();
                }
                Action::CancelDrag => app.set_drag_row(-1),
            }
            true
        });
    }
    app.on_place(build(app, shared, |game, index: i32| usize::try_from(index).is_ok_and(|index| game.place(index))));
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_command(move |id| {
            let Some(app) = weak.upgrade() else { return };
            command(&app, &shared, &id);
        });
    }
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
    app.on_blend_chosen(build(app, shared, |game, index: i32| {
        let blend = usize::try_from(index).ok().and_then(|index| layers::BLENDS.get(index));
        blend.is_some_and(|&blend| game.command(&format!("layer.blend.{}", layers::blend_name(blend))))
    }));
    {
        // ADJUST's values, all of them: read before any is set, as setting
        // one shows them all.
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_adjust_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            let values = if app.get_effect_kind() < 0 {
                vec![
                    ("adjust.hue", app.get_adjust_hue()),
                    ("adjust.saturation", app.get_adjust_saturation()),
                    ("adjust.lightness", app.get_adjust_lightness()),
                    ("adjust.brightness", app.get_adjust_brightness()),
                    ("adjust.contrast", app.get_adjust_contrast()),
                ]
            } else {
                vec![
                    ("effect.a", app.get_effect_a()),
                    ("effect.b", app.get_effect_b()),
                    ("effect.c", app.get_effect_c()),
                ]
            };
            let mut changed = false;
            if game.can_build() {
                for (id, value) in values {
                    changed |= game.dial(id, value);
                }
            }
            if changed {
                show_canvas(&app, &mut game);
            }
            show(&app, &game);
        });
    }
    let settled = build(app, shared, |game, ()| game.dial_released("adjust.hue"));
    app.on_adjust_released(move || settled(()));
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_brush_changed(move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            let mut settings = game.canvas.settings();
            read_brush(&app, &mut settings);
            if game.can_build() {
                game.dynamics(&settings);
            }
            show(&app, &game);
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_feather_accepted(move || {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            if game.can_build() {
                game.feather(app.get_feather());
                show_canvas(&app, &mut game);
            }
            show(&app, &game);
        });
    }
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
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_thumb_chosen(move |row, mask, command| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            if game.can_build() && usize::try_from(row).is_ok_and(|row| game.thumb(row, mask, command)) {
                show_canvas(&app, &mut game);
            }
            show(&app, &game);
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_layer_moved(move |from, to| {
            let (Some(app), Ok(from), Ok(to)) = (weak.upgrade(), usize::try_from(from), usize::try_from(to)) else {
                return;
            };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            if game.can_build() && game.move_row(from, to) {
                show_canvas(&app, &mut game);
            }
            show(&app, &game);
        });
    }
    {
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_layer_renamed(move |row, name| {
            let (Some(app), Ok(row)) = (weak.upgrade(), usize::try_from(row)) else { return };
            let Ok(mut game) = shared.try_borrow_mut() else { return };
            if game.can_build() {
                game.rename_row(row, &name);
            }
            show(&app, &game);
        });
    }
    {
        // An `adj` badge: that layer current, and ADJUST takes the keys.
        let (weak, shared) = (app.as_weak(), Rc::clone(shared));
        app.on_adjust_badge(move |row| {
            let Some(app) = weak.upgrade() else { return };
            app.invoke_pick_layer(row, false);
            command(&app, &shared, "layer.hsl");
        });
    }
    // A row's drag carries only this mark: nothing leaves the window.
    app.set_layer_drag_data(drag::mark());
    app.set_mod_name(MOD.into());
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
