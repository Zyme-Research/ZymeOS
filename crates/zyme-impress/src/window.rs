//! Impress's window ([278]): a [`Game`] on screen. The rounds heard come
//! from a thread of their own (a [`Finder`] blocks while it listens); the
//! join and the table's events are picked up on a tick, so the window never
//! waits on the network.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use zyme_impress::find::{Finder, Round};
use zyme_impress::wire::Stage;
use zyme_io::{AppIo, Config};

use crate::game::{self, Game};
use crate::{App, RoundRow, Screen, SeatRow, Theme};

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
fn pretty(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// Where the round is, for the lobby, once one has started. The building
/// ([279]) and the showing ([280]) get screens of their own; until then the
/// lobby says it in a line.
fn round_line(game: &Game) -> String {
    let Some(seated) = &game.seated else { return String::new() };
    let view = &seated.view;
    let theme = view.theme.as_deref().map(|t| format!(" · “{t}”")).unwrap_or_default();
    let round = format!("Round {}{theme}", view.round);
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
    show_folders(app, game);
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
                host: at == 0,
                waiting: seat.waiting,
            })
            .collect()
    });
    app.set_seats(ModelRc::new(VecModel::from(seats)));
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

/// The settings panel's folders.
fn show_folders(app: &App, game: &Game) {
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
        Some(zyme_io::Input { folder, missing: Some(_) }) => {
            format!("Missing: dealing from {}", pretty(&folder)).into()
        }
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

/// Wires a callback with nothing to say that changes the game, then shows it.
fn on(app: &App, shared: &Shared, act: fn(&mut Game)) -> impl Fn() + 'static {
    let (weak, shared) = (app.as_weak(), Rc::clone(shared));
    move || {
        let Some(app) = weak.upgrade() else { return };
        let Ok(mut game) = shared.try_borrow_mut() else { return };
        act(&mut game);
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
    app.on_leave(on(app, shared, Game::leave));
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
            let mut changed = game.poll();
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
