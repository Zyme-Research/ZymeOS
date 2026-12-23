//! Impress driven headless: the window made without a display, through
//! Slint's testing backend, and two `Game`s, a host and a joiner, at one
//! table over loopback, as two machines would be across a room: the lobby
//! ([278]) and a round's building ([279]).

use std::cell::RefCell;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};
use zyme_impress::host::Options;
use zyme_impress::join::HOST_GONE;
use zyme_impress::rules::Timing;
use zyme_impress::wire::{Keep, Shape, Stage, Toolset};
use zyme_io::Config;

use super::*;
use crate::game::{self, Game};

/// The window, made with no event loop and no display.
fn window() -> App {
    i_slint_backend_testing::init_no_event_loop();
    App::new().expect("window")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zyme-impress-window-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// A machine's settings: its own io.json and `~/Zyme` in `dir`.
fn config(dir: &std::path::Path) -> Config {
    Config::at(dir.join("config").join("io.json"), dir.join("Zyme"))
}

/// A game with a name, as after the first run.
fn named(dir: &std::path::Path, name: &str) -> Game {
    let mut game = Game::new(Some(config(dir)));
    game.set_name(name).expect("a name");
    game
}

/// Hosting on loopback, saying nothing on the network.
fn host(game: &mut Game) {
    host_for(game, Timing::default());
}

/// Hosting on loopback with a clock of its own.
fn host_for(game: &mut Game, timing: Timing) {
    let mut options = Options::new(game.name.as_deref().expect("named"));
    options.bind = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    options.announce = None;
    options.timing = timing;
    game.host_with(options);
}

/// Polls every game until `done` says so, or panics after ten seconds.
fn until(games: &mut [&mut Game], what: &str, done: impl Fn(&[&mut Game]) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        for game in games.iter_mut() {
            game.poll();
        }
        if done(games) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("never: {what}");
}

fn names(app: &App) -> Vec<String> {
    app.get_seats().iter().map(|seat| seat.name.to_string()).collect()
}

#[test]
fn the_window_opens_and_shows() {
    let app = window();
    app.show().expect("show");
    assert!(app.window().is_visible());
    app.hide().expect("hide");
}

/// A result row as the results screen takes it.
fn result(name: &str, winner: bool) -> ResultRow {
    ResultRow {
        image: slint::Image::default(),
        picture: slint::Image::default(),
        name: name.into(),
        mean: "4.0".into(),
        stars: 4,
        votes: 2,
        winner,
        yours: false,
    }
}

/// A table's results: `count` rows, the first `winners` of them winners.
fn results_of(app: &App, count: usize, winners: usize) {
    use slint::{ModelRc, VecModel};
    let rows: Vec<ResultRow> = (0..count).map(|at| result(&format!("player {at}"), at < winners)).collect();
    app.set_results(ModelRc::new(VecModel::from(rows)));
    app.set_winners(winners as i32);
}

#[test]
fn the_plinth_stands_on_the_alarm_hue_and_every_tied_winner_leads_the_results() {
    let app = window();
    // The alarm hue is the clock's: Theme.alarm, from the library's theme.
    assert_eq!(app.get_base_ground(), slint::Color::from_rgb_u8(0xa9, 0xff, 0x00), "the lime alarm hue");
    // However many tie, every winner is in the plinth's row, none in the
    // rest's list; with no winner the top picture stands alone ([509]).
    for (winners, plinths) in [(0, 1), (1, 1), (2, 2), (3, 3), (5, 5), (12, 12)] {
        results_of(&app, 12, winners);
        assert_eq!(app.get_plinths(), plinths, "{winners} winners");
    }
}

/// A tie stands one winner at a time on the plinth, at its full size, and
/// a row of the tied winners' thumbnails under it: a click on one, or ←
/// and → while no picture is open, switches which stands, round the ends;
/// a click on the plinth opens the one standing; with a picture open the
/// arrow keys step through the pictures, not the winners ([509]).
#[test]
fn a_tie_switches_which_winner_stands_by_its_row_or_the_arrow_keys() {
    use slint::platform::Key;
    let app = window();
    app.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    app.set_screen(Screen::Results);
    app.set_hosting(true);
    for winners in [2, 3, 5] {
        results_of(&app, 12, winners);
        app.set_shown_winner(0);
        // At 1280 × 800 a 4:3 plinth (the default shape, the rows here
        // having no picture) from (48, 130): 500 px of height less the
        // row's 60 leaves it 563 px wide, 422 high; the row is 44 px under
        // it, its thumbnails 56 × 42 px, 8 px apart.
        let (width, height) = (1280.0_f32 * 0.44, 1280.0_f32 * 0.44 * 0.75);
        let row = 130.0 + height + 44.0 + 21.0;
        let thumb = |at: usize| 48.0 + at as f32 * 64.0 + 28.0;
        for at in (0..winners).rev() {
            click(&app, thumb(at), row);
            assert_eq!(app.get_shown_winner(), at as i32, "a tie of {winners}: its thumbnail {at} stands it");
        }
        key(&app, Key::LeftArrow);
        assert_eq!(app.get_shown_winner(), winners as i32 - 1, "← from the first to the last");
        key(&app, Key::RightArrow);
        assert_eq!(app.get_shown_winner(), 0, "→ round to the first");
        key(&app, Key::RightArrow);
        assert_eq!(app.get_shown_winner(), 1);
        // The plinth opens the one standing; the arrows then step the
        // pictures and leave the winner standing; closed, they switch again.
        click(&app, 48.0 + width / 2.0, 130.0 + height / 2.0);
        assert_eq!(app.get_opened(), 1, "the plinth opens the winner standing");
        key(&app, Key::RightArrow);
        assert_eq!((app.get_opened(), app.get_shown_winner()), (2, 1), "→ steps the opened picture");
        key(&app, Key::Escape);
        assert_eq!(app.get_opened(), -1);
        key(&app, Key::RightArrow);
        assert_eq!(app.get_shown_winner(), 2 % winners as i32, "closed, → switches the winner again");
    }
    // One winner: the arrows switch nothing.
    results_of(&app, 12, 1);
    app.set_shown_winner(0);
    key(&app, Key::RightArrow);
    assert_eq!(app.get_shown_winner(), 0);
}

/// A click at `x`, `y` in the window.
fn click(app: &App, x: f32, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(x, y);
    app.window().dispatch_event(WindowEvent::PointerMoved { position });
    app.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    app.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    app.window().dispatch_event(WindowEvent::PointerExited);
}

/// A key pressed and let go.
fn key(app: &App, key: slint::platform::Key) {
    use slint::platform::WindowEvent;
    let text: slint::SharedString = key.into();
    app.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    app.window().dispatch_event(WindowEvent::KeyReleased { text });
}

/// A picture of the results opens over them on a click, on a row of the
/// list or on the plinth; ← and → and the arrow keys step through every
/// picture in rank order, the winner's too; Esc, ✕ and the scrim close it.
#[test]
fn a_picture_opens_on_a_click_and_steps_in_rank_order() {
    use slint::platform::Key;
    let app = window();
    app.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    app.set_screen(Screen::Results);
    app.set_hosting(true);
    results_of(&app, 12, 1);
    assert_eq!(app.get_opened(), -1);

    // The plinth: the winner's picture, 560 px from (48, 130).
    click(&app, 48.0 + 280.0, 130.0 + 280.0);
    assert_eq!(app.get_opened(), 0, "the plinth opens the winner's");
    key(&app, Key::Escape);
    assert_eq!(app.get_opened(), -1, "Esc closes it");

    // The list, at the right: its first row, the second place, is the
    // first point down the column that opens a picture.
    let opens = (90..800).step_by(4).map(|y| y as f32).find(|&y| {
        click(&app, 1000.0, y);
        let opened = app.get_opened();
        app.invoke_close_picture();
        opened >= 0
    });
    let first = opens.expect("a row of the list opens a picture");
    click(&app, 1000.0, first + 2.0);
    assert_eq!(app.get_opened(), 1, "the list's first row is the second place");
    app.invoke_close_picture();
    click(&app, 1000.0, first + 2.0 + 48.0);
    assert_eq!(app.get_opened(), 2, "the next row, the third");

    // The arrow keys and the ← and → keys step through, round the ends.
    key(&app, Key::RightArrow);
    assert_eq!(app.get_opened(), 3);
    for _ in 0..4 {
        key(&app, Key::LeftArrow);
    }
    assert_eq!(app.get_opened(), 11, "from the first back to the last");
    key(&app, Key::RightArrow);
    assert_eq!(app.get_opened(), 0, "and on to the winner's");
    // The opened picture is 600 px, centred: → is 24 px right of it, ←
    // 24 px left, both halfway down; the picture under them doesn't close.
    let (left, top) = ((1280.0 - 600.0) / 2.0, 45.0 + ((755.0 - 600.0 - 36.0) / 2.0_f32).max(56.0));
    click(&app, left + 600.0 + 24.0 + 20.0, top + 300.0);
    assert_eq!(app.get_opened(), 1, "→ steps on");
    click(&app, left - 24.0 - 20.0, top + 300.0);
    assert_eq!(app.get_opened(), 0, "← steps back");
    click(&app, left + 300.0, top + 300.0);
    assert_eq!(app.get_opened(), 0, "a click on the picture keeps it open");
    // ✕, at the top right.
    click(&app, 1280.0 - 16.0 - 20.0, 45.0 + 12.0 + 14.0);
    assert_eq!(app.get_opened(), -1, "✕ closes it");
    // The scrim, beside the picture.
    app.invoke_open_picture(5);
    click(&app, 40.0, 700.0);
    assert_eq!(app.get_opened(), -1, "a click on the scrim closes it");
}

#[test]
fn the_first_run_asks_a_name_and_keeps_it() {
    let dir = scratch("name");
    let mut game = Game::new(Some(config(&dir)));
    assert_eq!(game.screen(), game::Screen::Name);
    assert!(game.set_name("   ").is_err(), "a name isn't blank");
    game.set_name("  ann  ").expect("a name");
    assert_eq!(game.screen(), game::Screen::Opening);
    // The next run starts on the opening screen, the name kept.
    let again = Game::new(Some(config(&dir)));
    assert_eq!(again.name.as_deref(), Some("ann"));
    assert_eq!(again.screen(), game::Screen::Opening);
    let app = window();
    window::show(&app, &again);
    assert_eq!(app.get_screen(), Screen::Opening);
    assert_eq!(app.get_name(), "ann");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_host_and_a_joiner_by_address_share_a_lobby() {
    let (one, two) = (scratch("host"), scratch("joiner"));
    let mut ann = named(&one, "ann");
    let mut bo = named(&two, "bo");
    // Three pictures: too few to deal.
    let input = one.join("Zyme");
    fs::create_dir_all(&input).expect("input");
    for n in 0..3 {
        fs::write(input.join(format!("p{n}.png")), format!("picture {n}")).expect("picture");
    }

    host(&mut ann);
    until(&mut [&mut ann], "the host seated", |g| g[0].seated.is_some());
    assert_eq!(ann.screen(), game::Screen::Lobby);
    assert!(ann.hosting());
    assert!(!ann.can_start(), "one player can't start");
    let address = ann.seated.as_ref().and_then(|s| s.host.as_ref()).map(|h| h.local()).expect("a host");

    // With no rounds heard, by the address the host gives out.
    assert!(bo.rounds.is_empty());
    bo.join_address(&address.to_string());
    assert!(bo.joining());
    until(&mut [&mut ann, &mut bo], "both lobbies list both", |g| {
        g.iter().all(|game| game.seated.as_ref().is_some_and(|s| s.view.players.len() == 2))
    });

    let (host_app, joiner_app) = (window(), App::new().expect("window"));
    window::show(&host_app, &ann);
    window::show(&joiner_app, &bo);
    for app in [&host_app, &joiner_app] {
        assert_eq!(app.get_screen(), Screen::Lobby);
        assert_eq!(names(app), ["ann", "bo"]);
    }
    assert!(host_app.get_hosting() && host_app.get_can_start());
    assert!(!host_app.get_reachable().is_empty(), "the address to give out");
    assert_eq!(host_app.get_pictures(), "3 pictures");
    assert!(host_app.get_pictures_alarm(), "under 5 is a warning");
    assert!(!joiner_app.get_hosting());
    assert_eq!(joiner_app.get_host_name(), "ann", "Waiting for ann to start");
    let seats: Vec<_> = joiner_app.get_seats().iter().collect();
    assert!(seats[0].host && !seats[0].you && seats[1].you);

    // Start with too few pictures says why, and the lobby stays.
    ann.start();
    assert!(ann.status.contains("needs 5 pictures"), "{}", ann.status);

    // The host leaving sends the joiner back to the opening screen, saying why.
    ann.leave();
    assert_eq!(ann.screen(), game::Screen::Opening);
    until(&mut [&mut bo], "the joiner hears the host go", |g| g[0].seated.is_none());
    assert_eq!(bo.screen(), game::Screen::Opening);
    assert_eq!(bo.notice.as_deref(), Some(HOST_GONE));
    window::show(&joiner_app, &bo);
    assert_eq!(joiner_app.get_screen(), Screen::Opening);
    assert_eq!(joiner_app.get_notice(), HOST_GONE);
    let _ = fs::remove_dir_all(&one);
    let _ = fs::remove_dir_all(&two);
}

#[test]
fn a_join_nobody_answers_says_why_on_the_opening_screen() {
    let dir = scratch("nobody");
    let mut game = named(&dir, "cy");
    // A port just freed: nothing listens there.
    let free = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind").local_addr().expect("addr");
    game.join_address(&free.to_string());
    until(&mut [&mut game], "the join fails", |g| !g[0].joining());
    assert_eq!(game.screen(), game::Screen::Opening);
    assert!(game.notice.as_deref().is_some_and(|n| n.starts_with("Couldn't reach the round")), "{:?}", game.notice);
    let _ = fs::remove_dir_all(&dir);
}

/// `count` real pictures in `folder`, each its own size and colour.
fn pictures(folder: &std::path::Path, count: u8) {
    fs::create_dir_all(folder).expect("input");
    for n in 0..count {
        let pixels = image::RgbaImage::from_pixel(
            300 + u32::from(n) * 20,
            200,
            image::Rgba([n.saturating_mul(25), 90, 200, 255]),
        );
        pixels.save(folder.join(format!("p{n}.png"))).expect("picture");
    }
}

fn layers(game: &Game) -> usize {
    game.canvas.piece.doc.layers.len()
}

#[test]
fn a_round_is_built_from_the_deal_and_handed_in_on_the_host_s_clock() {
    let (one, two) = (scratch("build-host"), scratch("build-joiner"));
    let mut ann = named(&one, "ann");
    let mut bo = named(&two, "bo");
    pictures(&one.join("Zyme"), 6);
    // A short clock: long enough to place and press Done, short enough
    // that the joiner is cut off within the test.
    let compose = Duration::from_secs(4);
    host_for(&mut ann, Timing { compose, collect: Duration::from_secs(5), show: Duration::from_secs(30) });
    until(&mut [&mut ann], "the host seated", |g| g[0].seated.is_some());
    let address = ann.seated.as_ref().and_then(|s| s.host.as_ref()).map(|h| h.local()).expect("a host");
    bo.join_address(&address.to_string());
    until(&mut [&mut ann, &mut bo], "both seated", |g| {
        g.iter().all(|game| game.seated.as_ref().is_some_and(|s| s.view.players.len() == 2))
    });
    assert!(!bo.place(0), "nothing to place before a deal");

    ann.start();
    until(&mut [&mut ann, &mut bo], "both building", |g| g.iter().all(|game| game.can_build()));
    for game in [&ann, &bo] {
        assert_eq!(game.screen(), game::Screen::Building);
    }
    // The same five pictures and theme on both machines.
    let dealt = |game: &Game| {
        let view = &game.seated.as_ref().expect("seated").view;
        let names: Vec<String> = view.pictures.iter().map(|p| p.name.clone()).collect();
        (view.theme.clone(), names)
    };
    assert_eq!(dealt(&ann), dealt(&bo));
    assert_eq!(dealt(&ann).1.len(), 5);
    // Both clocks follow the host's and agree to within a second.
    until(&mut [&mut ann, &mut bo], "a clock from the host", |g| {
        g.iter().all(|game| game.seated.as_ref().is_some_and(|s| s.view.left.is_some_and(|l| l < compose)))
    });
    let left = |game: &Game| game.seated.as_ref().and_then(|s| s.view.left).expect("a clock");
    let (a, b) = (left(&ann), left(&bo));
    assert!(a.abs_diff(b) <= Duration::from_secs(1), "{a:?} against {b:?}");

    // Only the five pictures can be placed, each as often as wanted.
    assert!(ann.place(0) && ann.place(0) && ann.place(4));
    assert!(!ann.place(5), "nothing past the deal");
    assert_eq!(layers(&ann), 3);
    let dealt_names = dealt(&ann).1;
    for layer in &ann.canvas.piece.doc.layers {
        let from = layer.props.derived_from.as_deref().expect("a lineage");
        assert!(dealt_names.iter().any(|name| name == from), "{from} wasn't dealt");
    }
    assert!(ann.canvas.undo() && layers(&ann) == 2 && ann.canvas.redo() && layers(&ann) == 3);
    assert!(bo.place(1) && bo.place(2));

    // The window shows the building: the strip, the layers, the clock.
    let app = window();
    window::show(&app, &ann);
    assert_eq!(app.get_screen(), Screen::Building);
    assert_eq!(app.get_pictures_dealt().row_count(), 5);
    assert_eq!(app.get_layers().row_count(), 3);
    assert!(app.get_can_build() && !app.get_handed_in());
    assert!(!app.global::<CanvasState>().get_takes_drops(), "nothing dropped reaches the canvas");

    // Done: the picture goes in, can't be taken back, and the canvas shuts.
    ann.done();
    assert!(ann.handed_in() && !ann.can_build());
    assert!(!ann.place(1), "the canvas is shut once handed in");
    until(&mut [&mut ann, &mut bo], "the host hears ann's picture", |g| g[0].still_working() == ["bo"]);
    window::show(&app, &ann);
    assert!(app.get_handed_in() && !app.get_can_build());
    assert_eq!(app.get_working(), "bo");

    // The joiner never presses Done: the host's time's up hands it in.
    until(&mut [&mut ann, &mut bo], "bo cut off at time's up", |g| g[1].handed_in());
    assert!(bo.seated.as_ref().is_some_and(|s| s.view.left == Some(Duration::ZERO)));
    // Both pictures reached the host: the showing has two.
    until(&mut [&mut ann, &mut bo], "the showing of both pictures", |g| {
        g.iter().all(|game| {
            game.seated.as_ref().is_some_and(|s| s.view.showing.as_ref().is_some_and(|shown| shown.of == 2))
        })
    });
    assert_eq!(bo.seated.as_ref().map(|s| s.view.stage), Some(Stage::Showing));
    // Each kept its own, the whole canvas, landscape 4:3 by default.
    for (dir, who) in [(&one, "ann"), (&two, "bo")] {
        let kept: Vec<_> = fs::read_dir(dir.join("Impress")).expect("kept").flatten().map(|e| e.path()).collect();
        assert_eq!(kept.len(), 1, "{who}'s picture kept once");
        let picture = image::open(&kept[0]).expect("a png");
        assert_eq!((picture.width(), picture.height()), (2000, 1500));
    }
    let _ = fs::remove_dir_all(&one);
    let _ = fs::remove_dir_all(&two);
}

/// The canvas view as a player's pointer has it: a drag from `from` to `to`
/// in canvas pixels, through the window's own callbacks.
fn drag(app: &App, from: (f32, f32), to: (f32, f32)) {
    press_and_move(app, from, to);
    app.global::<CanvasState>().invoke_released();
}

fn press_and_move(app: &App, from: (f32, f32), to: (f32, f32)) {
    press_and_move_with(app, from, to, false);
}

/// `press_and_move`, with Ctrl/Cmd held at the press or not (`control`).
fn press_and_move_with(app: &App, from: (f32, f32), to: (f32, f32), control: bool) {
    let state = app.global::<CanvasState>();
    let (x, y, zoom) = (state.get_origin_x(), state.get_origin_y(), state.get_zoom());
    let on_screen = |at: (f32, f32)| (x + at.0 * zoom, y + at.1 * zoom);
    let (from, to) = (on_screen(from), on_screen(to));
    state.invoke_pressed(from.0, from.1, control);
    state.invoke_moved(to.0, to.1);
    // The frame the move asked for.
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
}

/// The pointer, still down, on to `to` in canvas pixels.
fn move_to(app: &App, to: (f32, f32)) {
    let state = app.global::<CanvasState>();
    let (x, y, zoom) = (state.get_origin_x(), state.get_origin_y(), state.get_zoom());
    state.invoke_moved(x + to.0 * zoom, y + to.1 * zoom);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
}

/// Gwarp taken up and the lattice's node `node` dragged from where the
/// window shows it, as a player does: what's wrong, or nothing if the
/// current picture was bent.
fn gwarp(app: &App, shared: &Rc<RefCell<Game>>, node: usize) -> Result<(), String> {
    app.invoke_command("tool.warp".into());
    let current = |game: &Game| game.canvas.piece.layer().expect("a picture").pixels().clone();
    let before = current(&shared.borrow());
    let nodes = app.global::<CanvasState>().get_nodes();
    let Some(at) = nodes.row_data(node) else { return Err(format!("{} nodes shown", nodes.row_count())) };
    drag(app, (at.x, at.y), (at.x + 60.0, at.y + 45.0));
    if current(&shared.borrow()) == before { Err("the drag did nothing".to_owned()) } else { Ok(()) }
}

/// Every Gwarp drag bends the picture ([554]): the lattice is shown where
/// the canvas has it, so a press on a node the player sees takes it. Full
/// and Promise; Minimal has no Gwarp.
#[test]
fn a_gwarp_drag_on_a_node_shown_always_bends_the_picture() {
    let (one, two) = (scratch("gwarp-host"), scratch("gwarp-joiner"));
    let app = window();
    for toolset in [Toolset::Full, Toolset::Promise] {
        let mut ann = named(&one, "ann");
        let mut bo = named(&two, "bo");
        pictures(&one.join("Zyme"), 6);
        ann.set_toolset(toolset);
        table_of_two(&mut ann, &mut bo);
        ann.start();
        until(&mut [&mut ann, &mut bo], "both building", |g| g.iter().all(|game| game.can_build()));
        let shared = Rc::new(RefCell::new(ann));
        window::wire(&app, &shared);
        app.global::<CanvasState>().invoke_view_resized(1000.0, 700.0);
        window::show(&app, &shared.borrow());

        let bounds = || shared.borrow().canvas.piece.layer_rect();
        let centre = || {
            let rect = bounds();
            ((rect.x0 + rect.x1) as f32 / 2.0, (rect.y0 + rect.y1) as f32 / 2.0)
        };
        let move_it = |by: (f32, f32)| {
            app.invoke_command("tool.move".into());
            let (x, y) = centre();
            drag(&app, (x, y), (x + by.0, y + by.1));
        };
        // What a player does before taking Gwarp up.
        let befores: [(&str, &dyn Fn()); 9] = [
            ("placed", &|| app.invoke_place(0)),
            ("warped already", &|| ()),
            ("moved", &|| move_it((150.0, 90.0))),
            ("scaled", &|| {
                app.invoke_command("tool.move".into());
                let rect = bounds();
                let corner = (rect.x1 as f32, rect.y1 as f32);
                drag(&app, corner, (corner.0 - 120.0, corner.1 - 70.0));
            }),
            ("turned", &|| {
                app.invoke_command("tool.move".into());
                let rect = bounds();
                let outside = (rect.x1 as f32 + 40.0, rect.y1 as f32 + 40.0);
                drag(&app, outside, (outside.0 - 90.0, outside.1 + 60.0));
            }),
            ("selected", &|| {
                app.invoke_command("select.kind.marquee".into());
                let (x, y) = centre();
                drag(&app, (x - 60.0, y - 40.0), (x + 60.0, y + 40.0));
            }),
            ("flipped", &|| app.invoke_command("layer.flip-h".into())),
            ("under another", &|| {
                app.invoke_place(1);
                move_it((-200.0, 60.0));
            }),
            ("the other picked", &|| app.invoke_pick_layer(1, false)),
        ];
        let mut wrong = Vec::new();
        for (what, before) in befores {
            let was = (layers(&shared.borrow()) > 0).then(&bounds);
            before();
            if ["moved", "scaled", "turned"].contains(&what) {
                assert_ne!(was, Some(bounds()), "{toolset:?}: not {what}");
            }
            // Twice, the second on the lattice the first left.
            for (time, node) in [("first", 0), ("second", 0), ("third", 15)] {
                if let Err(why) = gwarp(&app, &shared, node) {
                    wrong.push(format!("{what}, {time}: {why}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{toolset:?}: {wrong:#?}");

        // A tick of the clock while a node is held leaves the drag be.
        let at = app.global::<CanvasState>().get_nodes().row_data(5).expect("a node");
        let before = shared.borrow().canvas.piece.layer().expect("a picture").pixels().clone();
        press_and_move(&app, (at.x, at.y), (at.x + 30.0, at.y));
        shared.borrow_mut().poll();
        window::show(&app, &shared.borrow());
        assert!(shared.borrow().canvas.warping(), "the tick ended the drag");
        app.global::<CanvasState>().invoke_released();
        assert!(*shared.borrow().canvas.piece.layer().expect("a picture").pixels() != before);
        shared.borrow_mut().leave();
    }
    let _ = fs::remove_dir_all(&one);
    let _ = fs::remove_dir_all(&two);
}

/// A two-player round under way, the host's worked through the window's own
/// callbacks and ticks.
struct Played {
    app: App,
    ann: Rc<RefCell<Game>>,
    bo: Game,
    dirs: [PathBuf; 2],
}

impl Played {
    fn new(app: App, name: &str, toolset: Toolset, compose: Duration) -> Played {
        let dirs = [scratch(&format!("{name}-host")), scratch(&format!("{name}-joiner"))];
        let mut ann = named(&dirs[0], "ann");
        let mut bo = named(&dirs[1], "bo");
        pictures(&dirs[0].join("Zyme"), 10);
        ann.set_toolset(toolset);
        table_timed(&mut ann, &mut bo, Timing { compose, collect: Duration::from_secs(5), show: SHOWN });
        let ann = Rc::new(RefCell::new(ann));
        window::wire(&app, &ann);
        app.global::<CanvasState>().invoke_view_resized(1000.0, 700.0);
        let mut played = Played { app, ann, bo, dirs };
        played.start();
        played
    }

    /// The host's Start, or Next round, to everyone building.
    fn start(&mut self) {
        self.app.invoke_start_round();
        self.until("both building", |ann, bo| ann.can_build() && bo.can_build());
    }

    /// Ticks both machines, the host's window as it ticks itself.
    fn until(&mut self, what: &str, done: impl Fn(&Game, &Game) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            {
                let mut ann = self.ann.borrow_mut();
                if window::poll(&self.app, &mut ann) {
                    window::show(&self.app, &ann);
                }
            }
            self.bo.poll();
            if done(&self.ann.borrow(), &self.bo) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("never: {what}");
    }

    fn command(&self, id: &str) {
        self.app.invoke_command(id.into());
    }

    fn key(&self, key: slint::platform::Key) {
        self.app.invoke_dispatch(KeyPress { text: key.into(), ..KeyPress::default() });
    }

    /// The current picture's bounds on the canvas.
    fn bounds(&self) -> zyme_canvas::rect::Rect {
        self.ann.borrow().canvas.piece.layer_rect()
    }

    /// One picture alone on the canvas, nothing selected, Move in hand.
    fn afresh(&self) {
        self.command("select.deselect");
        self.command("tool.move");
        if self.ann.borrow().bench.toolset == Toolset::Promise {
            self.command("hand.throw");
        } else {
            while layers(&self.ann.borrow()) > 0 {
                self.command("layer.delete");
            }
        }
        self.app.invoke_place(0);
        assert!(self.app.global::<CanvasState>().get_grips(), "a picture placed has Move's handles");
    }

    /// Begins `gesture` and leaves the pointer down (a polygon's on its third corner).
    fn hold(&self, gesture: &str) {
        let rect = self.bounds();
        let (x0, y0, x1, y1) = (rect.x0 as f32, rect.y0 as f32, rect.x1 as f32, rect.y1 as f32);
        let centre = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let by = |at: (f32, f32), dx: f32, dy: f32| (at.0 + dx, at.1 + dy);
        let kind = |id: &str| self.command(&format!("select.kind.{id}"));
        match gesture {
            "move" => press_and_move(&self.app, centre, by(centre, 120.0, 80.0)),
            "scale" => press_and_move(&self.app, (x1, y1), (x1 - 120.0, y1 - 70.0)),
            "turn" => {
                // Just outside the corner, past its handle, on the screen.
                let off = 18.0 / self.app.global::<CanvasState>().get_zoom();
                press_and_move(&self.app, (x1 + off, y1 + off), (x1 - 90.0, y1 + off + 90.0));
            }
            "distort" => press_and_move_with(&self.app, (x1, y1), (x1 + 70.0, y1 + 40.0), true),
            "gwarp" => {
                self.command("tool.warp");
                press_and_move(&self.app, (x0, y0), (x0 + 70.0, y0 + 50.0));
            }
            "shape" => {
                self.command("tool.shape");
                press_and_move(&self.app, centre, by(centre, 200.0, 150.0));
            }
            "polygon" => {
                kind("polygon");
                drag(&self.app, centre, centre);
                drag(&self.app, by(centre, 200.0, 0.0), by(centre, 200.0, 0.0));
                press_and_move(&self.app, by(centre, 200.0, 90.0), by(centre, 200.0, 150.0));
            }
            "lasso" => {
                kind("lasso");
                press_and_move(&self.app, centre, by(centre, 200.0, 0.0));
                move_to(&self.app, by(centre, 200.0, 150.0));
            }
            select => {
                kind(select);
                press_and_move(&self.app, centre, by(centre, 200.0, 150.0));
            }
        }
        let ann = self.ann.borrow();
        let canvas = &ann.canvas;
        let under_way = match gesture {
            "move" => canvas.doing() == "move",
            "scale" => canvas.scaling().is_some(),
            "turn" => canvas.turning(),
            "distort" => canvas.posing() && !canvas.turning(),
            "gwarp" => canvas.warping(),
            "shape" => canvas.placing(),
            "quick" => canvas.stroking() && canvas.selection().is_some(),
            _ => canvas.stroking() && canvas.outlining(),
        };
        assert!(under_way, "{gesture} isn't under way: {}", canvas.doing());
    }

    /// The handles, frame or lattice shown that aren't the current
    /// picture's as it is now.
    fn astray(&self) -> Vec<String> {
        let state = self.app.global::<CanvasState>();
        let ann = self.ann.borrow();
        let (at, rect) = (state.get_bounds(), ann.canvas.piece.layer_rect());
        let around = (at.x0, at.y0, at.x1, at.y1) == (rect.x0 as f32, rect.y0 as f32, rect.x1 as f32, rect.y1 as f32);
        let nodes: Vec<(f32, f32)> = state.get_nodes().iter().map(|node| (node.x, node.y)).collect();
        let own = nodes == ann.canvas.nodes() && state.get_guides() == ann.canvas.guides().as_str();
        if (around || !state.get_grips()) && own { Vec::new() } else { frames(&self.app) }
    }

    fn release(&self) {
        self.app.global::<CanvasState>().invoke_released();
        // Any frame a move had asked for.
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
    }
}

impl Drop for Played {
    fn drop(&mut self) {
        for dir in &self.dirs {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

/// How long each picture is shown in a `Played` round.
const SHOWN: Duration = Duration::from_millis(300);

/// The gestures that draw a frame, handles, a mesh or an outline, in the
/// toolsets that have them.
fn gestures(toolset: Toolset) -> Vec<&'static str> {
    let mut gestures = vec!["move", "scale", "turn", "distort", "marquee", "ellipse", "lasso"];
    if toolset != Toolset::Minimal {
        gestures.extend(["polygon", "quick", "gwarp", "shape"]);
    }
    gestures
}

/// Everything the window draws over the picture, by name and place.
fn overlays(app: &App) -> Vec<String> {
    let state = app.global::<CanvasState>();
    let mut shown = Vec::new();
    if state.get_grips() {
        let at = state.get_bounds();
        shown.push(format!("handles {} {} {} {}", at.x0, at.y0, at.x1, at.y1));
    }
    let nodes: Vec<String> = state.get_nodes().iter().map(|node| format!("{:.0} {:.0}", node.x, node.y)).collect();
    if !nodes.is_empty() {
        shown.push(format!("nodes {}", nodes.join(", ")));
    }
    for (what, path) in [
        ("mesh or frame", state.get_guides()),
        ("ants", state.get_ants_even()),
        ("ants", state.get_ants_odd()),
        ("outline", state.get_outline_even()),
        ("outline", state.get_outline_odd()),
    ] {
        if !path.is_empty() {
            shown.push(format!("{what} {path}"));
        }
    }
    for (what, on) in [
        ("mirror's guide", state.get_mirror_vertical() || state.get_mirror_horizontal()),
        ("a handle held", state.get_scaling() >= 0),
        ("a turn held", state.get_turning()),
        ("a brush's size held", state.get_resizing()),
    ] {
        if on {
            shown.push(what.to_owned());
        }
    }
    shown
}

/// `overlays` without the ants of a finished selection, which stay with any
/// tool until it's deselected.
fn frames(app: &App) -> Vec<String> {
    overlays(app).into_iter().filter(|shown| !shown.starts_with("ants")).collect()
}

/// While composing ([555]): a gesture's frame, handles, mesh or outline go
/// when it ends, is cancelled, the tool changes or the picture changes.
fn no_frame_is_left_while_composing(toolset: Toolset) {
    use slint::platform::Key;
    let played = Played::new(window(), &format!("frames-{}", toolset.name()), toolset, Duration::from_secs(600));
    let app = &played.app;
    let mut wrong = Vec::new();
    let mut check = |case: String, left: Vec<String>| {
        if !left.is_empty() {
            wrong.push(format!("{case}: {left:?}"));
        }
    };
    // What's shown that `then` isn't: a frame where the picture isn't.
    let unlike = |now: Vec<String>, then: &[String]| if now == then { Vec::new() } else { now };
    for gesture in gestures(toolset) {
        let moves = matches!(gesture, "move" | "scale" | "turn" | "distort");
        // The tool changed under the pointer, let go, and changed again.
        played.afresh();
        played.hold(gesture);
        played.command("tool.erase");
        played.release();
        played.command("tool.erase");
        check(format!("{gesture}, the tool changed"), frames(app));
        played.command("select.deselect");
        check(format!("{gesture}, deselected"), overlays(app));

        // Esc under the pointer: what was there before the press.
        played.afresh();
        if gesture == "gwarp" {
            played.command("tool.warp");
        }
        let before = frames(app);
        played.hold(gesture);
        played.key(Key::Escape);
        played.release();
        if gesture == "gwarp" {
            // A warp that has bent the picture isn't backed out of: it lands.
            check(format!("{gesture}, Esc"), played.astray());
        } else if moves {
            check(format!("{gesture}, Esc"), unlike(frames(app), &before));
        } else {
            check(format!("{gesture}, Esc"), overlays(app));
        }

        // Let go: a selection's outline goes, or is closed by Enter.
        if !moves && gesture != "gwarp" {
            played.afresh();
            played.hold(gesture);
            played.release();
            if matches!(gesture, "polygon" | "shape") {
                assert!(!frames(app).is_empty(), "{gesture} waits for Enter");
                played.key(Key::Return);
            }
            check(format!("{gesture}, done"), frames(app));
            assert!(app.global::<CanvasState>().get_selected(), "{gesture} selected nothing");
        }

        // Another picture taken up: only its own frame shows, as a fresh
        // one's does.
        if moves || gesture == "gwarp" {
            let tool = if moves { "tool.move" } else { "tool.warp" };
            played.afresh();
            played.command(tool);
            let fresh = frames(app);
            played.hold(gesture);
            played.release();
            app.invoke_place(0);
            played.command(tool);
            check(format!("{gesture}, another placed"), unlike(frames(app), &fresh));
            if toolset != Toolset::Promise {
                let first = {
                    app.invoke_pick_layer(1, false);
                    frames(app)
                };
                app.invoke_pick_layer(0, false);
                check(format!("{gesture}, another picked"), unlike(frames(app), &fresh));
                app.invoke_pick_layer(1, false);
                check(format!("{gesture}, picked again"), unlike(frames(app), &first));
                // The picture back from a delete (its pose or its warp isn't
                // kept through one: the frame is its bounds again).
                played.command("layer.delete");
                played.command("edit.undo");
                app.invoke_pick_layer(1, false);
                check(format!("{gesture}, deleted and undone"), played.astray());
            }
            // The picture gone.
            if toolset == Toolset::Promise {
                played.command("hand.commit");
                check(format!("{gesture}, committed"), overlays(app));
                app.invoke_place(0);
                played.command("hand.throw");
                check(format!("{gesture}, thrown away"), overlays(app));
            } else {
                played.command("layer.delete");
                played.command("layer.delete");
                check(format!("{gesture}, every picture deleted"), overlays(app));
            }
        }
        if (moves || gesture == "gwarp") && toolset != Toolset::Promise {
            played.afresh();
            played.command(if moves { "tool.move" } else { "tool.warp" });
            let fresh = frames(app);
            played.hold(gesture);
            played.release();
            check(format!("{gesture}, let go"), played.astray());
            played.command("edit.undo");
            check(format!("{gesture}, undone"), unlike(frames(app), &fresh));
            played.command("edit.redo");
            check(format!("{gesture}, redone"), played.astray());
        }
    }
    assert!(wrong.is_empty(), "{toolset:?}: {wrong:#?}");
}

#[test]
fn no_frame_is_left_while_composing_with_full() {
    no_frame_is_left_while_composing(Toolset::Full);
}

#[test]
fn no_frame_is_left_while_composing_with_minimal() {
    no_frame_is_left_while_composing(Toolset::Minimal);
}

#[test]
fn no_frame_is_left_while_composing_with_promise() {
    no_frame_is_left_while_composing(Toolset::Promise);
}

/// Once the round leaves composing ([555]), by Done, the host's time's up
/// or leaving the table, with any gesture still under the pointer: nothing
/// is drawn over the picture, then or after the pointer's late moves, its
/// release and the view resized; nor through the showing and the results,
/// nor on the next round's canvas. What's handed in is the picture alone.
fn no_frame_outlasts_composing(toolset: Toolset) {
    let mut wrong = Vec::new();
    let mut check = |case: String, app: &App| {
        let left = overlays(app);
        if !left.is_empty() {
            wrong.push(format!("{case}: {left:?}"));
        }
    };
    let late = |played: &Played| {
        let state = played.app.global::<CanvasState>();
        state.invoke_moved(300.0, 300.0);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
        played.release();
        state.invoke_view_resized(900.0, 640.0);
        state.invoke_view_resized(1000.0, 700.0);
    };
    let name = format!("over-{}", toolset.name());
    let mut played = Played::new(window(), &name, toolset, Duration::from_secs(600));
    for gesture in gestures(toolset) {
        // Something selected too, and Full's Mirror on.
        played.afresh();
        played.command("select.all");
        played.command("image.mirror");
        played.hold(gesture);
        let before = own_pictures(&played.dirs[0]);
        // A move whose frame is still to come as Done is pressed.
        played.app.global::<CanvasState>().invoke_moved(420.0, 380.0);
        played.app.invoke_hand_in();
        assert!(played.ann.borrow().handed_in());
        check(format!("{gesture}, Done"), &played.app);
        late(&played);
        check(format!("{gesture}, after Done"), &played.app);
        let handed = zyme_format::flatten(&played.ann.borrow().canvas.piece.doc);
        // What's kept is what's sent, byte for byte.
        let kept: Vec<_> = own_pictures(&played.dirs[0]).into_iter().filter(|path| !before.contains(path)).collect();
        assert_eq!(kept.len(), 1, "{gesture}: one picture kept");
        let sent = image::open(&kept[0]).expect("a png").into_rgba8();
        assert!(sent == handed, "{gesture}: what was handed in isn't the picture alone");
        played.bo.done();
        played.until("the showing", |ann, _| ann.screen() == game::Screen::Showing);
        check(format!("{gesture}, the showing"), &played.app);
        played.until("the results", |ann, _| ann.screen() == game::Screen::Results);
        check(format!("{gesture}, the results"), &played.app);
        played.start();
        check(format!("{gesture}, the next round"), &played.app);
    }
    // Leaving the table mid-gesture.
    played.afresh();
    played.hold("scale");
    played.app.invoke_leave();
    {
        let mut ann = played.ann.borrow_mut();
        window::poll(&played.app, &mut ann);
    }
    check("left the table".to_owned(), &played.app);
    late(&played);
    check("after leaving the table".to_owned(), &played.app);
    drop(played);

    // The host's clock runs out on a gesture; one of each kind of overlay.
    let cut_off: &[&str] =
        if toolset == Toolset::Minimal { &["turn", "lasso"] } else { &["gwarp", "shape", "polygon"] };
    for gesture in cut_off {
        let mut played =
            Played::new(App::new().expect("window"), &format!("{name}-clock"), toolset, Duration::from_secs(3));
        played.afresh();
        played.hold(gesture);
        played.until("time's up", |ann, _| ann.handed_in());
        check(format!("{gesture}, time's up"), &played.app);
        late(&played);
        check(format!("{gesture}, after time's up"), &played.app);
    }
    assert!(wrong.is_empty(), "{toolset:?}: {wrong:#?}");
}

#[test]
fn no_frame_outlasts_composing_with_full() {
    no_frame_outlasts_composing(Toolset::Full);
}

#[test]
fn no_frame_outlasts_composing_with_minimal() {
    no_frame_outlasts_composing(Toolset::Minimal);
}

#[test]
fn no_frame_outlasts_composing_with_promise() {
    no_frame_outlasts_composing(Toolset::Promise);
}

/// The element labelled `label` that shows, in the middle.
fn labelled(app: &App, label: &str) -> slint::LogicalPosition {
    let found = i_slint_backend_testing::ElementHandle::find_by_accessible_label(app, label)
        .find(|element| element.size().width > 0.0)
        .unwrap_or_else(|| panic!("{label} shows"));
    let (at, size) = (found.absolute_position(), found.size());
    slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

/// LAYERS' rows on screen, top first: where each is, and its size.
fn rows(app: &App) -> Vec<(slint::LogicalPosition, slint::LogicalSize)> {
    i_slint_backend_testing::ElementHandle::find_by_element_id(app, "ZLayers::row-touch")
        .map(|row| (row.absolute_position(), row.size()))
        .collect()
}

/// A row carried to another by the pointer.
fn carry(app: &App, from: usize, to: usize) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let on = |row: usize| {
        let (at, size) = rows(app)[row];
        slint::LogicalPosition::new(at.x + 120.0, at.y + size.height / 2.0)
    };
    let (start, end) = (on(from), on(to));
    let send = |event| app.window().dispatch_event(event);
    send(WindowEvent::PointerMoved { position: start });
    send(WindowEvent::PointerPressed { position: start, button: PointerEventButton::Left });
    for step in 1..=10 {
        let position = slint::LogicalPosition::new(start.x, start.y + (end.y - start.y) * step as f32 / 10.0);
        send(WindowEvent::PointerMoved { position });
    }
    send(WindowEvent::PointerReleased { position: end, button: PointerEventButton::Left });
}

impl Played {
    /// Mod and a letter, with Shift or not.
    fn with_mod(&self, letter: &str, shift: bool) {
        // The canvas keeps Shift itself, from its own key events.
        self.ann.borrow_mut().canvas.shift.set(shift);
        self.app.invoke_dispatch(KeyPress { text: letter.into(), command: true, shift, ..KeyPress::default() });
        self.ann.borrow_mut().canvas.shift.set(false);
    }

    /// The layers' names, bottom first.
    fn stack(&self) -> Vec<String> {
        self.ann.borrow().canvas.piece.doc.layers.iter().map(|layer| layer.props.name.clone()).collect()
    }

    /// `ask` of the current layer.
    fn current<T>(&self, ask: impl Fn(&zyme_format::Layer) -> T) -> T {
        ask(self.ann.borrow().canvas.piece.layer().expect("a layer"))
    }
}

/// LAYERS is Z's panel ([556]), worked by the pointer: a row carried up the
/// stack, an eye, a blend mode and the opacity, each one step for Ctrl+Z and
/// Ctrl+Shift+Z.
#[test]
fn full_s_layers_panel_reorders_hides_blends_and_fades() {
    let played = Played::new(window(), "layers-full", Toolset::Full, Duration::from_secs(300));
    let app = &played.app;
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    for at in 0..3 {
        app.invoke_place(at);
    }
    let before = played.stack();
    assert_eq!((before.len(), rows(app).len()), (3, 3));
    // The bottom layer's row, the last, to the top.
    carry(app, 2, 0);
    let after = [before[1].clone(), before[2].clone(), before[0].clone()];
    assert_eq!(played.stack(), after);
    assert_eq!(app.get_drag_row(), -1);
    played.with_mod("z", false);
    assert_eq!(played.stack(), before);
    played.with_mod("z", true);
    assert_eq!(played.stack(), after);
    // The top row's eye.
    let shown = || played.ann.borrow().canvas.piece.doc.layers[2].props.visible;
    let (at, size) = rows(app)[0];
    click(app, at.x + 14.0, at.y + size.height / 2.0);
    assert!(!shown());
    played.with_mod("z", false);
    assert!(shown());
    // Its blend mode, M for Multiply, and its opacity.
    click(app, at.x + 120.0, at.y + size.height / 2.0);
    let multiply = labelled(app, "M");
    click(app, multiply.x, multiply.y);
    let blend = || played.current(|layer| layer.props.blend);
    assert_eq!(blend(), zyme_format::Blend::Multiply);
    assert_eq!(app.get_blend(), 1);
    let slider = i_slint_backend_testing::ElementHandle::find_by_element_type_name(app, "ZBlend").next();
    let blending = slider.expect("the blend and the opacity");
    let (at, size) = (blending.absolute_position(), blending.size());
    click(app, at.x + size.width / 2.0, at.y + size.height - 12.0);
    let opacity = || played.current(|layer| layer.props.opacity);
    let faded = opacity();
    assert!(faded > 0.2 && faded < 0.8, "{faded}");
    played.with_mod("z", false);
    assert_eq!((opacity(), blend()), (1.0, zyme_format::Blend::Multiply));
    played.with_mod("z", false);
    assert_eq!(blend(), zyme_format::Blend::Normal);
    played.with_mod("z", true);
    played.with_mod("z", true);
    assert_eq!((opacity(), blend()), (faded, zyme_format::Blend::Multiply));
}

/// Minimal has the same panel with what it has: the rows, carried, and no
/// eyes, blend or opacity.
#[test]
fn minimal_s_layers_panel_reorders_and_no_more() {
    let played = Played::new(window(), "layers-minimal", Toolset::Minimal, Duration::from_secs(300));
    let app = &played.app;
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    app.invoke_place(0);
    app.invoke_place(1);
    let before = played.stack();
    carry(app, 1, 0);
    assert_eq!(played.stack(), [before[1].clone(), before[0].clone()]);
    played.with_mod("z", false);
    assert_eq!(played.stack(), before);
    assert_eq!(app.get_blend(), -1, "no blend or opacity");
    let (at, size) = rows(app)[0];
    click(app, at.x + 14.0, at.y + size.height / 2.0);
    app.invoke_toggle_layer(0);
    app.invoke_layer_renamed(0, "renamed".into());
    app.invoke_blend_chosen(1);
    assert!(played.current(|layer| layer.props.visible && layer.props.blend == zyme_format::Blend::Normal));
    assert_eq!(played.stack(), before);
}

/// A mask added with M, painted with the Brush as in Z, and each taken back
/// and put again with Ctrl+Z and Ctrl+Shift+Z.
#[test]
fn a_mask_is_painted_and_undone() {
    let played = Played::new(window(), "mask", Toolset::Full, Duration::from_secs(300));
    let app = &played.app;
    app.invoke_place(0);
    let mask = || played.current(|layer| layer.mask.as_ref().map(|mask| mask.pixels().clone()));
    app.invoke_dispatch(KeyPress { text: "m".into(), ..KeyPress::default() });
    let blank = mask().expect("a mask");
    assert_eq!(app.get_tool_name(), "Brush");
    assert!(app.get_layers().row_data(0).is_some_and(|row| row.has_mask && row.on_mask));
    let rect = played.bounds();
    let centre = ((rect.x0 + rect.x1) as f32 / 2.0, (rect.y0 + rect.y1) as f32 / 2.0);
    let pixels = played.current(|layer| layer.pixels().clone());
    drag(app, centre, (centre.0 + 150.0, centre.1));
    let painted = mask().expect("a mask");
    assert!(painted != blank, "the stroke is in the mask");
    assert!(played.current(|layer| *layer.pixels() == pixels), "and not in the picture");
    played.with_mod("z", false);
    assert!(mask() == Some(blank));
    played.with_mod("z", false);
    assert!(mask().is_none());
    played.with_mod("z", true);
    played.with_mod("z", true);
    assert!(mask() == Some(painted));
}

/// ADJUST's sliders, in the toolsets with Z's panel: a drag is live and one
/// undo step, and an adjustment layer's settings are the same section's.
#[test]
fn an_adjustment_is_applied_and_undone() {
    let mut played = Played::new(window(), "adjust", Toolset::Full, Duration::from_secs(300));
    let hue = |played: &Played| played.current(|layer| layer.props.adjust.hue);
    let push = |played: &Played, value: f32| {
        played.app.set_adjust_hue(value);
        played.app.invoke_adjust_changed();
    };
    played.app.invoke_place(0);
    push(&played, 30.0);
    push(&played, 60.0);
    assert_eq!(hue(&played), 60.0);
    played.app.invoke_adjust_released();
    played.with_mod("z", false);
    assert_eq!((hue(&played), played.app.get_adjust_hue()), (0.0, 0.0));
    played.with_mod("z", true);
    assert_eq!((hue(&played), played.app.get_adjust_hue()), (60.0, 60.0));
    // A Hue/Saturation layer over it.
    played.command("adjustment.hsv");
    assert_eq!(played.app.get_effect_title(), "Hue/Saturation");
    played.app.set_effect_a(-40.0);
    played.app.invoke_adjust_changed();
    played.app.invoke_adjust_released();
    let set = |played: &Played| played.ann.borrow().canvas.effect();
    let hsv = |hue| Some(zyme_format::Effect::Hsv { hue, saturation: 0.0, lightness: 0.0 });
    assert_eq!(set(&played), hsv(-40.0));
    played.with_mod("z", false);
    assert_eq!(set(&played), hsv(0.0));
    // Handed in, neither the panel nor a key changes anything.
    played.app.invoke_hand_in();
    played.until("handed in", |ann, _| !ann.can_build());
    let app = &played.app;
    app.set_effect_a(90.0);
    app.invoke_adjust_changed();
    app.invoke_layer_moved(0, 1);
    app.invoke_toggle_layer(0);
    app.invoke_thumb_chosen(0, true, false);
    played.with_mod("z", false);
    assert_eq!((set(&played), layers(&played.ann.borrow())), (hsv(0.0), 2));
    assert!(played.ann.borrow().canvas.piece.doc.layers.iter().all(|layer| layer.props.visible));
}

/// What a command asks of the window: Ctrl+U gives ADJUST the keys, Rename
/// opens the row's name, Feather… its sheet; and F10 opens the menus.
#[test]
fn the_menus_open_z_s_sheets() {
    let played = Played::new(window(), "asks", Toolset::Full, Duration::from_secs(300));
    let app = &played.app;
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    app.invoke_place(0);
    played.with_mod("u", false);
    assert!(app.get_adjust_focused());
    played.command("layer.rename");
    assert_eq!(app.get_renaming(), 0);
    app.set_renaming(-1);
    app.invoke_layer_renamed(0, "sky".into());
    assert_eq!(played.stack(), ["sky"]);
    played.command("select.feather");
    assert!(!app.get_feather_open(), "nothing is selected");
    played.command("select.all");
    played.command("select.feather");
    assert!(app.get_feather_open());
    app.set_feather(20.0);
    app.invoke_feather_accepted();
    assert_eq!(played.ann.borrow().canvas.feather, 20.0);
    app.set_feather_open(false);
    played.key(slint::platform::Key::F10);
    assert_eq!(app.get_open_menu(), 0);
}

/// At the window's least width, in both looks, the theme
/// has room to be read, the tool's options are in reach, and the clock and Done are whole and on screen.
fn the_round_s_bar_shows_at_the_minimum_size(toolset: Toolset) {
    use i_slint_backend_testing::ElementHandle;
    use zyme_app::look::{self, Look};
    let played = Played::new(window(), &format!("least-{toolset:?}"), toolset, Duration::from_secs(300));
    let app = &played.app;
    app.invoke_place(0);
    for each in [Look::Original, Look::TightBevel] {
        look::show(app, each);
        // The longest state of the bar and the options.
        for id in ["tool.move", "select.kind.quick", "select.kind.lasso", "select.all"] {
            played.command(id);
            let least = zyme_app::testing::minimum_size(app);
            app.window().set_size(least);
            assert!(least.width <= 1000.0, "{toolset:?} {each:?} {id}: {least:?}");
            for (id, room) in [
                ("App::theme-line", 160.0),
                ("App::tool-options", 200.0),
                ("App::clock-line", 30.0),
                ("App::done-button", 40.0),
            ] {
                let shown = ElementHandle::find_by_element_id(app, id).next().expect("on the bars");
                let (at, size) = (shown.absolute_position(), shown.size());
                assert!(size.width >= room, "{toolset:?} {each:?}: {id} is {} wide", size.width);
                assert!(at.x >= 0.0 && at.x + size.width <= least.width, "{toolset:?} {each:?}: {id} is off");
            }
            // The options begin where the bar does, not past its edge.
            let left = |id: &str| {
                ElementHandle::find_by_element_id(app, id).next().expect("on the options bar").absolute_position().x
            };
            assert!((left("App::option-row") - left("App::tool-options")).abs() < 0.5, "{toolset:?} {each:?}");
            whole(app, if each == Look::Original { "Done" } else { "DONE" }, "the round's bar");
        }
    }
    look::show(app, Look::Original);
}

#[test]
fn the_round_s_bar_shows_at_the_minimum_size_with_full() {
    the_round_s_bar_shows_at_the_minimum_size(Toolset::Full);
}

#[test]
fn the_round_s_bar_shows_at_the_minimum_size_with_promise() {
    the_round_s_bar_shows_at_the_minimum_size(Toolset::Promise);
}

#[test]
fn the_round_s_bar_shows_at_the_minimum_size_with_minimal() {
    the_round_s_bar_shows_at_the_minimum_size(Toolset::Minimal);
}

/// What a game shows of the picture on show: its round, its place and its
/// bytes as the host sent them.
fn on_show(game: &Game) -> Option<(u32, u32, Vec<u8>)> {
    let seated = game.seated.as_ref()?;
    let shown = game.shown.as_ref()?;
    let png = seated.view.showing.as_ref()?.png.to_vec();
    Some((shown.round, shown.picture, png))
}

/// The results as a game ranks them: name, mean and the winner's mark.
fn ranked(game: &Game) -> Vec<(String, Option<f32>, bool)> {
    game.results.iter().map(|p| (p.row.name.clone(), p.row.mean, p.row.winner)).collect()
}

fn wins(game: &Game) -> Vec<(String, u32)> {
    let players = &game.seated.as_ref().expect("seated").view.players;
    players.iter().map(|s| (s.name.clone(), s.wins)).collect()
}

fn kept(dir: &std::path::Path) -> usize {
    fs::read_dir(dir.join("Impress")).map_or(0, |files| files.count())
}

/// One round's showing on every machine: each picture, the same on every
/// screen at once, is rated by everyone but its maker, whose stars are
/// refused before they're sent. `stars` names each maker's stars. Returns
/// the order each machine saw.
fn show_and_rate(
    app: &App,
    games: &mut [&mut Game],
    names: &[&str],
    round: u32,
    stars: impl Fn(&str) -> u8,
) -> Vec<Vec<u8>> {
    let mut order = Vec::new();
    let mut picture = 0;
    loop {
        until(games, "every screen shows the same picture", |g| {
            g.iter().all(|game| {
                game.screen() == game::Screen::Showing
                    && on_show(game).is_some_and(|(r, p, _)| r == round && p == picture)
            })
        });
        let shown: Vec<Vec<u8>> = games.iter().map(|g| on_show(g).expect("on show").2).collect();
        assert!(shown.iter().all(|png| *png == shown[0]), "picture {picture} the same on every screen");
        order.push(shown[0].clone());
        let makers: Vec<usize> =
            (0..games.len()).filter(|&at| games[at].shown.as_ref().is_some_and(|s| s.yours)).collect();
        assert_eq!(makers.len(), 1, "one maker, told only them");
        let maker = makers[0];
        // A self-vote is impossible: no stars on the window, and none sent.
        window::show(app, games[maker]);
        assert!(app.get_show_yours() && !app.get_can_rate());
        assert!(!games[maker].rate(5), "never your own");
        for (at, game) in games.iter_mut().enumerate().filter(|(at, _)| *at != maker) {
            assert!(game.can_rate(), "{} can rate", names[at]);
            assert!(game.rate(stars(names[maker])));
        }
        window::show(app, games[(maker + 1) % games.len()]);
        assert!(!app.get_show_yours() && app.get_stars() > 0, "the stars given show");
        picture += 1;
        if picture == games[0].shown.as_ref().expect("on show").of {
            return order;
        }
    }
}

/// Places one dealt picture on each canvas, each machine its own, and
/// presses Done everywhere.
fn build_and_hand_in(games: &mut [&mut Game]) {
    until(games, "every machine building", |g| g.iter().all(|game| game.can_build()));
    for (at, game) in games.iter_mut().enumerate() {
        assert!(game.place(at));
        game.done();
        assert!(game.handed_in());
    }
}

/// A host and a joiner seated at one table over loopback.
fn table_of_two(ann: &mut Game, bo: &mut Game) {
    let long = Duration::from_secs(60);
    table_timed(ann, bo, Timing { compose: long, collect: Duration::from_secs(5), show: long });
}

/// `table_of_two`, with a clock of its own.
fn table_timed(ann: &mut Game, bo: &mut Game, timing: Timing) {
    host_for(ann, timing);
    until(&mut [&mut *ann], "the host seated", |g| g[0].seated.is_some());
    let address = ann.seated.as_ref().and_then(|s| s.host.as_ref()).map(|h| h.local()).expect("a host");
    bo.join_address(&address.to_string());
    until(&mut [ann, bo], "both seated", |g| {
        g.iter().all(|game| game.seated.as_ref().is_some_and(|s| s.view.players.len() == 2))
    });
}

fn theme_of(game: &Game) -> Option<String> {
    game.seated.as_ref().and_then(|s| s.view.theme.clone())
}

/// Starts the host's next round and plays it to the results, both handing
/// in and each rating the other's.
fn play_a_round(app: &App, ann: &mut Game, bo: &mut Game, round: u32) {
    ann.start();
    let mut games = [ann, bo];
    until(&mut games, "the round dealt", |g| {
        g.iter().all(|game| game.can_build() && game.seated.as_ref().is_some_and(|s| s.view.round == round))
    });
    build_and_hand_in(&mut games);
    show_and_rate(app, &mut games, &["ann", "bo"], round, |_| 3);
    until(&mut games, "the results", |g| {
        g.iter().all(|game| {
            game.screen() == game::Screen::Results && game.seated.as_ref().is_some_and(|s| s.view.round == round)
        })
    });
}

#[test]
fn a_round_hosted_with_prompts_off_shows_no_theme_on_any_machine() {
    let (one, two) = (scratch("off-host"), scratch("off-joiner"));
    let mut ann = named(&one, "ann");
    let mut bo = named(&two, "bo");
    pictures(&one.join("Zyme"), 10);
    // On until switched off; the switch is kept in impress.json, beside
    // the name.
    assert!(ann.prompts);
    ann.set_prompts(false);
    let again = Game::new(Some(config(&one)));
    assert!(!again.prompts, "remembered");
    assert_eq!(again.name.as_deref(), Some("ann"));
    // The joiner's own switch is on: only the host's matters.
    assert!(bo.prompts);
    table_of_two(&mut ann, &mut bo);

    ann.start();
    until(&mut [&mut ann, &mut bo], "both building", |g| g.iter().all(|game| game.can_build()));
    let app = window();
    for game in [&ann, &bo] {
        assert_eq!(theme_of(game), None);
        // The building's theme place is empty, with no words in it.
        window::show(&app, game);
        assert_eq!(app.get_screen(), Screen::Building);
        assert_eq!(app.get_theme(), "");
        // And the lobby line a waiting player reads.
        let line = window::round_line(game);
        assert!(line.starts_with("Round 1 · ") && !line.contains('“'), "{line}");
    }
    // The showing: still none.
    let mut games = [&mut ann, &mut bo];
    build_and_hand_in(&mut games);
    until(&mut games, "the showing", |g| g.iter().all(|game| game.screen() == game::Screen::Showing));
    for game in &games {
        window::show(&app, game);
        assert_eq!(app.get_screen(), Screen::Showing);
        assert_eq!(app.get_theme(), "");
    }
    show_and_rate(&app, &mut games, &["ann", "bo"], 1, |_| 3);
    until(&mut games, "the results", |g| g.iter().all(|game| game.screen() == game::Screen::Results));

    // Switched back on between rounds: the next round has a theme again.
    ann.set_prompts(true);
    play_a_round(&app, &mut ann, &mut bo, 2);
    let theme = theme_of(&ann).expect("a theme");
    assert!(zyme_impress::themes::THEMES.contains(&theme.as_str()), "{theme}");
    assert_eq!(theme_of(&bo), Some(theme));
    for dir in [&one, &two] {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn the_host_s_prompts_file_is_the_list_a_round_draws_from() {
    let (one, two) = (scratch("file-host"), scratch("file-joiner"));
    let mut ann = named(&one, "ann");
    let mut bo = named(&two, "bo");
    pictures(&one.join("Zyme"), 15);
    // Settings' item makes the file the first time, holding the 40
    // built-ins, beside impress.json.
    let file = ann.prompts_file().expect("a prompts file");
    assert_eq!(file, one.join("config").join("impress-prompts.txt"));
    let made = fs::read_to_string(&file).expect("made");
    assert_eq!(made.lines().collect::<Vec<_>>(), zyme_impress::themes::THEMES);
    // The joiner's file says something else: it's never read.
    fs::write(bo.prompts_file().expect("bo's file"), "bo's own\n").expect("write");
    table_of_two(&mut ann, &mut bo);
    let app = window();

    // A prompt written into the file is drawn, and sent to every player.
    fs::write(&file, "\n  wet paint  \n\n").expect("write");
    assert_eq!(ann.prompts_file().as_deref(), Some(file.as_path()), "opened again, not made over");
    play_a_round(&app, &mut ann, &mut bo, 1);
    assert_eq!(theme_of(&ann).as_deref(), Some("wet paint"));
    assert_eq!(theme_of(&bo).as_deref(), Some("wet paint"));

    // Two prompts: the next round's is never the one before's.
    fs::write(&file, "wet paint\nthe last bus\n").expect("write");
    play_a_round(&app, &mut ann, &mut bo, 2);
    assert_eq!(theme_of(&ann).as_deref(), Some("the last bus"));
    assert_eq!(theme_of(&bo).as_deref(), Some("the last bus"));

    // An empty file falls back to the built-ins.
    fs::write(&file, "").expect("write");
    play_a_round(&app, &mut ann, &mut bo, 3);
    let theme = theme_of(&bo).expect("a theme");
    assert!(zyme_impress::themes::THEMES.contains(&theme.as_str()), "{theme}");
    assert_eq!(theme_of(&ann), Some(theme));
    for dir in [&one, &two] {
        let _ = fs::remove_dir_all(dir);
    }
}

fn dealt_names(game: &Game) -> Vec<String> {
    game.seated.as_ref().expect("seated").view.pictures.iter().map(|p| p.name.clone()).collect()
}

#[test]
fn three_machines_play_two_rounds_end_to_end() {
    let dirs = [scratch("three-ann"), scratch("three-bo"), scratch("three-cy")];
    let names = ["ann", "bo", "cy"];
    let [mut ann, mut bo, mut cy] = [0, 1, 2].map(|at| named(&dirs[at], names[at]));
    // Ten pictures: two rounds' worth, none dealt twice.
    pictures(&dirs[0].join("Zyme"), 10);
    // Everyone presses Done and everyone rates, so nothing waits on the
    // clocks; they're long enough never to cut a step short.
    let long = Duration::from_secs(60);
    host_for(&mut ann, Timing { compose: long, collect: Duration::from_secs(5), show: long });
    until(&mut [&mut ann], "the host seated", |g| g[0].seated.is_some());
    let address = ann.seated.as_ref().and_then(|s| s.host.as_ref()).map(|h| h.local()).expect("a host");
    // One at a time: two joins at once are seated in whichever order the
    // host hears them, and the tally below follows the seats.
    bo.join_address(&address.to_string());
    until(&mut [&mut ann, &mut bo], "bo seated", |g| {
        g.iter().all(|game| game.seated.as_ref().is_some_and(|s| s.view.players.len() == 2))
    });
    cy.join_address(&address.to_string());
    let mut games = [&mut ann, &mut bo, &mut cy];
    until(&mut games, "all three seated", |g| {
        g.iter().all(|game| game.seated.as_ref().is_some_and(|s| s.view.players.len() == 3))
    });

    // Round 1: ann's picture gets 5 from each, bo's 3, cy's 1.
    games[0].start();
    build_and_hand_in(&mut games);
    let first = dealt_names(games[0]);
    let theme = games[0].seated.as_ref().and_then(|s| s.view.theme.clone());
    let app = window();
    let order = show_and_rate(&app, &mut games, &names, 1, |maker| match maker {
        "ann" => 5,
        "bo" => 3,
        _ => 1,
    });
    assert_eq!(order.len(), 3);
    until(&mut games, "the results on every screen", |g| g.iter().all(|game| game.screen() == game::Screen::Results));
    let results = ranked(games[0]);
    assert!(games.iter().all(|game| ranked(game) == results), "the same results on every screen");
    assert_eq!(
        results,
        [("ann".to_owned(), Some(5.0), true), ("bo".to_owned(), Some(3.0), false), ("cy".to_owned(), Some(1.0), false)]
    );
    // The results screen: highest first, the winner and yours marked.
    window::show(&app, games[1]);
    assert_eq!(app.get_screen(), Screen::Results);
    let rows: Vec<ResultRow> = app.get_results().iter().collect();
    assert_eq!((rows[0].name.as_str(), rows[0].winner, rows[0].mean.as_str()), ("ann", true, "5.0"));
    assert!(rows[1].yours && !rows[0].yours, "bo's own marked as bo's");
    assert!(!app.get_hosting() && !app.get_can_end(), "only the host goes on or ends");
    assert!(app.get_results_note().contains("kept in"), "{}", app.get_results_note());
    // Plinth: ann's on the one plinth, her name beside it, the rest in the
    // list; "that's you!" on her machine alone.
    assert_eq!((app.get_winners(), app.get_plinths(), app.get_winner_names().as_str()), (1, 1, "ann"));
    assert_eq!(app.get_winner_votes(), "from 2 votes");
    assert!(!app.get_you_won());
    assert_eq!(app.get_tally_line(), "3 AT THE TABLE · WINS: ann 1");
    assert!(rows[0].picture.size().width > rows[0].image.size().width, "the plinth's picture is the larger");
    window::show(&app, games[0]);
    assert!(app.get_you_won());
    // The winner's picture kept by the others; ann's own was kept already.
    assert_eq!([kept(&dirs[0]), kept(&dirs[1]), kept(&dirs[2])], [1, 2, 2]);
    // The tally, on every machine.
    for game in &games {
        assert_eq!(wins(game), [("ann".to_owned(), 1), ("bo".to_owned(), 0), ("cy".to_owned(), 0)]);
    }

    // Next round: only the host can. 5 new pictures and a new theme.
    games[1].start();
    assert!(!games[1].can_start());
    assert!(games[0].can_start() && games[0].can_end());
    games[0].start();
    build_and_hand_in(&mut games);
    let second = dealt_names(games[0]);
    assert!(games.iter().all(|game| dealt_names(game) == second));
    assert!(second.iter().all(|name| !first.contains(name)), "5 different pictures: {first:?} then {second:?}");
    assert_ne!(games[0].seated.as_ref().and_then(|s| s.view.theme.clone()), theme, "a new theme");
    // Round 2: bo's wins.
    show_and_rate(&app, &mut games, &names, 2, |maker| if maker == "bo" { 4 } else { 2 });
    until(&mut games, "the second results", |g| {
        g.iter().all(|game| {
            game.screen() == game::Screen::Results && game.seated.as_ref().is_some_and(|s| s.view.round == 2)
        })
    });
    let results = ranked(games[2]);
    assert!(games.iter().all(|game| ranked(game) == results));
    assert_eq!(results[0], ("bo".to_owned(), Some(4.0), true));
    assert_eq!(results.iter().filter(|r| r.2).count(), 1);

    // End: every machine back in the lobby, the wins showing.
    games[0].end_game();
    until(&mut games, "every machine in the lobby", |g| g.iter().all(|game| game.screen() == game::Screen::Lobby));
    window::show(&app, games[2]);
    assert!(app.get_played());
    let seats: Vec<(String, i32)> = app.get_seats().iter().map(|s| (s.name.to_string(), s.wins)).collect();
    assert_eq!(seats, [("ann".to_owned(), 1), ("bo".to_owned(), 1), ("cy".to_owned(), 0)]);
    for dir in &dirs {
        let _ = fs::remove_dir_all(dir);
    }
}

/// The tool bar as a window shows it, by its buttons' names.
fn bar(app: &App) -> Vec<String> {
    app.get_tool_buttons().iter().map(|button| button.label.to_string()).collect()
}

#[test]
fn the_host_picks_the_toolset_and_every_machine_builds_with_it() {
    let (one, two) = (scratch("toolset-host"), scratch("toolset-joiner"));
    let mut ann = named(&one, "ann");
    let mut bo = named(&two, "bo");
    pictures(&one.join("Zyme"), 15);
    // Full until the host chooses another. The joiner's own choice is for
    // the rounds it hosts: it never matters here.
    assert_eq!(ann.toolset, Toolset::Full);
    bo.set_toolset(Toolset::Minimal);
    table_of_two(&mut ann, &mut bo);
    let app = window();
    window::show(&app, &ann);
    let offered: Vec<String> = app.get_toolsets().iter().map(|name| name.to_string()).collect();
    assert_eq!(offered, ["Full", "Promise", "Minimal"], "the host's lobby offers the three");
    assert_eq!(app.get_toolset(), 0);

    // Each round's toolset, what its screen says, how many buttons its
    // tool bar and menus its menu bar have, and whether it takes Full's
    // Add mask, Promise's Image ▸ Blur… and undo.
    let rounds = [
        (Toolset::Full, "FULL TOOLS", 8, 4, [true, false, true]),
        (Toolset::Promise, "PROMISE TOOLS", 8, 3, [false, true, false]),
        (Toolset::Minimal, "MINIMAL TOOLS", 5, 3, [false, false, true]),
    ];
    for (round, (toolset, says, tools, menus, takes)) in (1u32..).zip(rounds) {
        ann.set_toolset(toolset);
        ann.start();
        let mut games = [&mut ann, &mut bo];
        until(&mut games, "the round dealt", |g| {
            g.iter().all(|game| game.can_build() && game.seated.as_ref().is_some_and(|s| s.view.round == round))
        });
        // The mode reached the joiner with the deal, and both build with it.
        for game in games.iter_mut() {
            assert_eq!(game.seated.as_ref().and_then(|s| s.view.toolset), Some(toolset));
            assert_eq!(game.bench.toolset, toolset);
            window::show(&app, game);
            assert_eq!(app.get_round_toolset(), says, "the screen says the round's toolset");
            assert_eq!(bar(&app).len(), tools, "{toolset:?}: {:?}", bar(&app));
            assert_eq!(app.get_menus().row_count(), menus);
            assert_eq!(app.get_layer_chips(), toolset == Toolset::Full);
            // The mode's own commands work; the other modes' are refused.
            assert!(game.place(0));
            for (id, taken) in ["mask.add", "effect.blur", "edit.undo"].into_iter().zip(takes) {
                assert_eq!(game.command(id), taken, "{toolset:?} asked for {id}");
            }
            // Whatever it left open (Promise's sheet) is closed again.
            game.command("effect.cancel");
        }
        assert_eq!(bar(&app)[0], "Move  V");
        build_and_hand_in(&mut games);
        show_and_rate(&app, &mut games, &["ann", "bo"], round, |_| 4);
        until(&mut games, "the results", |g| {
            g.iter().all(|game| {
                game.screen() == game::Screen::Results && game.seated.as_ref().is_some_and(|s| s.view.round == round)
            })
        });
        assert_eq!(ranked(&ann).len(), 2, "the {toolset:?} round ran to its results");
    }
    // Each kept its three pictures, the whole canvas, whatever the tools.
    for dir in [&one, &two] {
        let kept: Vec<_> = fs::read_dir(dir.join("Impress")).expect("kept").flatten().map(|e| e.path()).collect();
        let own = kept.iter().filter(|path| !path.to_string_lossy().contains("impress-win-"));
        for path in own {
            let picture = image::open(path).expect("a png");
            assert_eq!((picture.width(), picture.height()), Shape::default().size());
        }
    }
    // The host's choice is remembered in impress.json, the joiner's its own.
    assert_eq!(Game::new(Some(config(&one))).toolset, Toolset::Minimal);
    assert_eq!(Game::new(Some(config(&two))).toolset, Toolset::Minimal);
    ann.set_toolset(Toolset::Promise);
    assert_eq!(Game::new(Some(config(&one))).toolset, Toolset::Promise);
    window::show(&app, &ann);
    assert_eq!(app.get_toolset(), 1, "the chooser shows the one chosen");
    let _ = fs::remove_dir_all(&one);
    let _ = fs::remove_dir_all(&two);
}

/// The host picks the canvas's shape ([508]): it reaches the joiner with
/// the deal, both machines build a canvas that size, the building and the
/// lobby line name it, and every picture handed in has its shape.
#[test]
fn the_host_picks_the_canvas_shape_and_every_hand_in_has_it() {
    let (one, two) = (scratch("shape-host"), scratch("shape-joiner"));
    let mut ann = named(&one, "ann");
    let mut bo = named(&two, "bo");
    pictures(&one.join("Zyme"), 15);
    assert_eq!(ann.shape, Shape::Landscape, "landscape 4:3 until the host chooses another");
    // The joiner's own choice is for the rounds it hosts.
    bo.set_shape(Shape::Square);
    table_of_two(&mut ann, &mut bo);
    let app = window();
    window::show(&app, &ann);
    let offered: Vec<String> = app.get_shapes().iter().map(|name| name.to_string()).collect();
    assert_eq!(offered, ["Landscape 4:3", "Portrait 3:4", "Square 1:1"]);
    assert_eq!(app.get_shape(), 0);

    // Each round's shape, what the building says and the size handed in.
    let rounds = [
        (Shape::Landscape, "4:3", "landscape 4:3", (2000, 1500)),
        (Shape::Portrait, "3:4", "portrait 3:4", (1500, 2000)),
        (Shape::Square, "1:1", "square 1:1", (2000, 2000)),
    ];
    for (round, (shape, says, line_says, size)) in (1u32..).zip(rounds) {
        ann.set_shape(shape);
        ann.start();
        let mut games = [&mut ann, &mut bo];
        until(&mut games, "the round dealt", |g| {
            g.iter().all(|game| game.can_build() && game.seated.as_ref().is_some_and(|s| s.view.round == round))
        });
        for game in games.iter() {
            assert_eq!(game.seated.as_ref().and_then(|s| s.view.canvas), Some(shape), "with the deal");
            assert_eq!(game.canvas.piece.size(), size, "{shape:?}: every machine's canvas");
            window::show(&app, game);
            assert_eq!(app.get_round_shape(), says);
            let line = window::round_line(game);
            assert!(line.contains(&format!("Full tools · {line_says} · saves")), "{line}");
        }
        let before = [own_pictures(&one), own_pictures(&two)];
        build_and_hand_in(&mut games);
        // A dealt picture lands centred, at most 65% of the canvas.
        for game in games.iter() {
            let placed = game.canvas.piece.doc.layers.last().expect("a picture placed");
            let (w, h) = placed.pixels().dimensions();
            assert!(w <= (size.0 as f32 * 0.65).round() as u32 && h <= (size.1 as f32 * 0.65).round() as u32);
            let centre = (placed.props.x + w as i32 / 2, placed.props.y + h as i32 / 2);
            let want = (size.0 as i32 / 2, size.1 as i32 / 2);
            assert!((centre.0 - want.0).abs() <= 1 && (centre.1 - want.1).abs() <= 1, "{shape:?}: {centre:?}");
        }
        show_and_rate(&app, &mut games, &["ann", "bo"], round, |_| 4);
        until(&mut games, "the results", |g| {
            g.iter().all(|game| {
                game.screen() == game::Screen::Results && game.seated.as_ref().is_some_and(|s| s.view.round == round)
            })
        });
        // Every picture handed in, as each machine kept its own, has the
        // round's shape.
        for (dir, had) in [&one, &two].into_iter().zip(&before) {
            let new: Vec<PathBuf> = own_pictures(dir).into_iter().filter(|path| !had.contains(path)).collect();
            assert_eq!(new.len(), 1, "{shape:?}: one picture handed in, {new:?}");
            let picture = image::open(&new[0]).expect("a png");
            assert_eq!((picture.width(), picture.height()), size, "{shape:?}: {}", new[0].display());
        }
        // The results keep each picture's shape: their thumbnails too.
        for placed in &ann.results {
            let thumb = placed.thumb.as_ref().expect("a thumbnail");
            let (w, h) = (thumb.width() as f32, thumb.height() as f32);
            let want = size.0 as f32 / size.1 as f32;
            assert!((w / h - want).abs() < 0.02, "{shape:?}: thumbnail {w} × {h}");
        }
    }
    // The host's choice is remembered in impress.json, the joiner's its own.
    assert_eq!(Game::new(Some(config(&one))).shape, Shape::Square);
    assert_eq!(Game::new(Some(config(&two))).shape, Shape::Square);
    ann.set_shape(Shape::Portrait);
    assert_eq!(Game::new(Some(config(&one))).shape, Shape::Portrait);
    window::show(&app, &ann);
    assert_eq!(app.get_shape(), 1, "the chooser shows the one chosen");
    let _ = fs::remove_dir_all(&one);
    let _ = fs::remove_dir_all(&two);
}

/// The pictures this machine handed in and kept: its own, not a winner
/// kept from another.
fn own_pictures(dir: &std::path::Path) -> Vec<PathBuf> {
    let Ok(files) = fs::read_dir(dir.join("Impress")) else { return Vec::new() };
    files.flatten().map(|e| e.path()).filter(|path| !path.to_string_lossy().contains("impress-win-")).collect()
}

/// The host picks which pictures are saved ([506]): it reaches the joiner
/// with the deal, the building and the lobby line name it, the results' base
/// and note follow it, and each folder holds what it says.
#[test]
fn the_host_picks_which_pictures_are_saved() {
    let (one, two) = (scratch("keep-host"), scratch("keep-joiner"));
    let mut ann = named(&one, "ann");
    let mut bo = named(&two, "bo");
    pictures(&one.join("Zyme"), 15);
    assert_eq!(ann.keep, Keep::Winner, "your own and the winner until the host chooses another");
    // The joiner's own choice is for the rounds it hosts.
    bo.set_keep(Keep::All);
    table_of_two(&mut ann, &mut bo);
    let app = window();
    window::show(&app, &ann);
    let offered: Vec<String> = app.get_keeps().iter().map(|name| name.to_string()).collect();
    assert_eq!(offered, ["Only your own", "Your own and the winner", "Every composition"]);
    assert_eq!(app.get_keep(), 1);

    // Each round's choice, what the building says, whether the base says
    // the winner is saved everywhere, and the pictures each folder gains:
    // ann wins every round.
    let rounds = [
        (Keep::Own, "SAVES YOUR OWN", false, [1, 1]),
        (Keep::Winner, "SAVES YOURS + THE WINNER", true, [1, 2]),
        (Keep::All, "SAVES EVERY ONE", true, [2, 2]),
    ];
    let mut had = [0, 0];
    for (round, (keep, says, everywhere, gained)) in (1u32..).zip(rounds) {
        ann.set_keep(keep);
        ann.start();
        let mut games = [&mut ann, &mut bo];
        until(&mut games, "the round dealt", |g| {
            g.iter().all(|game| game.can_build() && game.seated.as_ref().is_some_and(|s| s.view.round == round))
        });
        for game in games.iter() {
            assert_eq!(game.round_keep(), keep, "the choice reached every machine with the deal");
            window::show(&app, game);
            assert_eq!(app.get_round_keep(), says);
            let line = window::round_line(game);
            assert!(line.contains(&says.to_lowercase()), "{line}");
        }
        build_and_hand_in(&mut games);
        show_and_rate(&app, &mut games, &["ann", "bo"], round, |maker| if maker == "ann" { 5 } else { 1 });
        until(&mut games, "the results", |g| {
            g.iter().all(|game| {
                game.screen() == game::Screen::Results && game.seated.as_ref().is_some_and(|s| s.view.round == round)
            })
        });
        window::show(&app, games[1]);
        assert_eq!(app.get_winner_saved(), everywhere, "{keep:?}");
        let note = app.get_results_note().to_string();
        match keep {
            Keep::Own => assert_eq!(note, "Only your own picture was kept, as you handed it in."),
            Keep::Winner => assert!(note.starts_with("The winning picture is kept in"), "{note}"),
            Keep::All => assert!(note.starts_with("Every picture of the round is kept in"), "{note}"),
        }
        let now = [kept(&one), kept(&two)];
        assert_eq!([now[0] - had[0], now[1] - had[1]], gained, "{keep:?}");
        had = now;
    }
    // bo's folder names ann's picture, saved under `all`, as the winner's.
    let names: Vec<String> = fs::read_dir(two.join("Impress"))
        .expect("kept")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.iter().filter(|n| n.starts_with("impress-win-")).count(), 2, "{names:?}");
    // The host's choice is remembered in impress.json, the joiner's its own.
    assert_eq!(Game::new(Some(config(&one))).keep, Keep::All);
    ann.set_keep(Keep::Own);
    assert_eq!(Game::new(Some(config(&one))).keep, Keep::Own);
    assert_eq!(Game::new(Some(config(&two))).keep, Keep::All);
    let _ = fs::remove_dir_all(&one);
    let _ = fs::remove_dir_all(&two);
}

/// Asks that nothing is cut off at the window's minimum size, saying which
/// screen it was, and that the window has no maximum: a layout left empty
/// (the screens' own, while the building is up) would cap it at its minimum.
#[track_caller]
fn fits(app: &App, what: &str) {
    use i_slint_core::item_tree::ItemTreeRc;
    use i_slint_core::layout::Orientation;
    use i_slint_core::window::WindowInner;
    let outside = zyme_app::testing::outside_at_minimum(app);
    let size = zyme_app::testing::minimum_size(app);
    assert!(outside.is_empty(), "{what}, at {} x {}, cuts off {outside:#?}", size.width, size.height);
    zyme_app::testing::assert_fits_at_minimum(app);
    let tree = WindowInner::from_pub(app.window()).component();
    let tree = ItemTreeRc::borrow_pin(&tree);
    for orientation in [Orientation::Horizontal, Orientation::Vertical] {
        let most = tree.as_ref().layout_info(orientation).max;
        assert!(most > 100_000.0, "{what}: the window is capped at {most} ({orientation:?})");
    }
}

/// The same with the settings panel open over the screen, then closed.
#[track_caller]
fn fits_with_settings(app: &App, what: &str) {
    fits(app, what);
    app.set_settings_open(true);
    fits(app, &format!("{what}, Settings open"));
    app.set_settings_open(false);
}

/// Asks that every text in the window showing `name` shows it whole: never
/// elided, as wide as its one line or, wrapping, as wide as its longest
/// word and as tall as its lines ([509]). At least one must show it.
#[track_caller]
fn whole(app: &App, name: &str, what: &str) {
    use i_slint_core::item_tree::ItemRc;
    use i_slint_core::items::{ComplexText, Item, SimpleText, TextOverflow, TextWrap};
    use i_slint_core::layout::Orientation;
    use i_slint_core::window::WindowInner;
    use std::ops::ControlFlow;
    let inner = WindowInner::from_pub(app.window());
    let adapter = inner.window_adapter();
    let root = ItemRc::new_root(inner.component());
    let mut seen = 0;
    root.visit_descendants(|item| {
        if !item.is_visible() {
            return ControlFlow::<()>::Continue(());
        }
        let size = item.geometry().size;
        let found = if let Some(text) = item.downcast::<ComplexText>() {
            let text = text.as_pin_ref();
            text.text().contains(name).then(|| {
                let info = |o: Orientation, cross: f32| text.layout_info(o, cross, &adapter, item);
                (
                    text.overflow(),
                    text.wrap(),
                    info(Orientation::Horizontal, -1.0),
                    info(Orientation::Vertical, size.width),
                )
            })
        } else if let Some(text) = item.downcast::<SimpleText>() {
            let text = text.as_pin_ref();
            text.text().contains(name).then(|| {
                let info = |o: Orientation, cross: f32| text.layout_info(o, cross, &adapter, item);
                (
                    TextOverflow::Clip,
                    TextWrap::NoWrap,
                    info(Orientation::Horizontal, -1.0),
                    info(Orientation::Vertical, size.width),
                )
            })
        } else {
            None
        };
        if let Some((overflow, wrap, across, down)) = found {
            seen += 1;
            assert!(overflow != TextOverflow::Elide, "{what}: {name:?} is set to elide");
            let least = if wrap == TextWrap::NoWrap { across.preferred } else { across.min };
            assert!(size.width + 0.5 >= least, "{what}: {name:?} is {} wide, needs {least}", size.width);
            assert!(
                size.height + 0.5 >= down.preferred,
                "{what}: {name:?} is {} high, needs {}",
                size.height,
                down.preferred
            );
        }
        ControlFlow::Continue(())
    });
    assert!(seen > 0, "{what}: nothing shows {name:?}");
}

/// `whole` for each of `names` at 1280 × 800 and at the window's least, in
/// both looks; the window left at 1280 × 800 in the look it had.
#[track_caller]
fn whole_everywhere(app: &App, names: &[&str], what: &str) {
    use zyme_app::look::{self, Look};
    let had = look::shown(app);
    for each in [Look::Original, Look::TightBevel] {
        look::show(app, each);
        for least in [false, true] {
            let size =
                if least { zyme_app::testing::minimum_size(app) } else { slint::LogicalSize::new(1280.0, 800.0) };
            app.window().set_size(size);
            for name in names {
                whole(app, name, &format!("{what}, {each:?} at {} x {}", size.width, size.height));
            }
        }
    }
    look::show(app, had);
    app.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15), on every screen: the name, the opening (with
/// more rounds than it holds), the lobby (hosting and joined, with more
/// seats than it holds), the building in each of the three toolsets with
/// every tool in hand, the showing and the results, each with Settings open
/// too.
#[test]
fn nothing_is_cut_off_at_the_minimum_size_on_any_screen() {
    use slint::{ModelRc, VecModel};
    let (one, two) = (scratch("minimum-host"), scratch("minimum-joiner"));
    let long = "a player with a very long name that runs on and on";
    let app = window();

    // The name, before there is one, and a name refused.
    let mut fresh = Game::new(Some(config(&scratch("minimum-fresh"))));
    window::show(&app, &fresh);
    assert_eq!(app.get_screen(), Screen::Name);
    fits_with_settings(&app, "the name");
    assert!(fresh.set_name("   ").is_err());
    app.set_notice("A name can't be blank, nor longer than the table has room to show it in".into());
    fits(&app, "the name refused");

    // The opening: nothing heard, a notice, then more rounds than it holds.
    let mut ann = named(&one, long);
    let mut bo = named(&two, "bo");
    window::show(&app, &ann);
    assert_eq!(app.get_screen(), Screen::Opening);
    fits_with_settings(&app, "the opening");
    app.set_notice("Nobody answered at 192.168.1.20:47277: is a round hosted there, on this network?".into());
    let rounds: Vec<RoundRow> = (0..30)
        .map(|index| RoundRow {
            host: format!("{long} {index}").into(),
            players: 12,
            open: index % 2 == 0,
            address: "192.168.100.200:47277".into(),
        })
        .collect();
    app.set_rounds(ModelRc::new(VecModel::from(rounds)));
    fits_with_settings(&app, "the opening with thirty rounds");
    whole_everywhere(&app, &[&format!("{long} 0")], "the opening's rounds");
    app.set_deaf("This machine can't hear rounds on its network: join by address instead.".into());
    fits(&app, "the opening, deaf");

    // The lobby: the host's, short of pictures, then with them; the
    // joiner's; and more seats than it holds.
    table_of_two(&mut ann, &mut bo);
    window::show(&app, &ann);
    assert_eq!(app.get_screen(), Screen::Lobby);
    assert!(app.get_hosting());
    app.set_pictures_alarm(true);
    fits_with_settings(&app, "the host's lobby, short of pictures");
    pictures(&one.join("Zyme"), 15);
    ann.count_pictures();
    window::show(&app, &ann);
    fits(&app, "the host's lobby");
    window::show(&app, &bo);
    assert!(!app.get_hosting());
    fits_with_settings(&app, "the joiner's lobby");
    let seats: Vec<SeatRow> = (0..30)
        .map(|index| SeatRow {
            name: format!("{long} {index}").into(),
            you: index == 1,
            host: index == 0,
            waiting: index > 20,
            wins: index,
        })
        .collect();
    app.set_seats(ModelRc::new(VecModel::from(seats)));
    app.set_played(true);
    app.set_round_line("Round 3 is on: you play from the next one, and watch this one's showing.".into());
    fits(&app, "a lobby of thirty");
    // Its names whole, as long as a name can be ([509]).
    let longest = "W".repeat(zyme_impress::rules::MAX_NAME);
    let seats: Vec<SeatRow> = [longest.as_str(), "bo xxxxxxxxxxxxxxxxxxxxx"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| SeatRow { name: name.into(), you: index == 1, host: index == 0, waiting: false, wins: 3 })
        .collect();
    app.set_seats(ModelRc::new(VecModel::from(seats)));
    whole_everywhere(&app, &[longest.as_str(), "bo xxxxxxxxxxxxxxxxxxxxx"], "the lobby's seats");
    app.set_played(false);
    app.set_round_line("".into());

    // A round in each toolset: the building with every tool in hand and
    // every choice of the ones that open a list, a picture placed, the
    // picture handed in; then the showing and the results.
    for (round, toolset) in (1u32..).zip([Toolset::Full, Toolset::Promise, Toolset::Minimal]) {
        ann.set_toolset(toolset);
        ann.start();
        let mut games = [&mut ann, &mut bo];
        until(&mut games, "the round dealt", |g| {
            g.iter().all(|game| game.can_build() && game.seated.as_ref().is_some_and(|s| s.view.round == round))
        });
        let game = &mut *games[0];
        window::show(&app, game);
        assert_eq!(app.get_screen(), Screen::Building);
        fits_with_settings(&app, &format!("{toolset:?}: the building, dealt"));
        assert!(game.place(0));
        assert!(game.place(1));
        window::show(&app, game);
        fits(&app, &format!("{toolset:?}: two pictures placed"));
        let tools: Vec<ButtonRow> = app.get_tool_buttons().iter().collect();
        for tool in tools {
            game.command(&tool.id);
            window::show(&app, game);
            fits(&app, &format!("{toolset:?}: {}", tool.id));
            // The choices of the options that drop a list.
            let ids: Vec<String> = app
                .get_option_rows()
                .iter()
                .flat_map(|option| option.choices.iter().map(|choice| choice.id.to_string()).collect::<Vec<_>>())
                .collect();
            for id in ids {
                game.command(&id);
                window::show(&app, game);
                fits(&app, &format!("{toolset:?}: {id}"));
            }
        }
        // What opens more: everything selected, a mask, Promise's sheet.
        for id in ["select.all", "edit.select-all", "mask.add", "effect.blur"] {
            if game.command(id) {
                window::show(&app, game);
                fits(&app, &format!("{toolset:?}: after {id}"));
            }
        }
        game.command("effect.cancel");
        for at in 0..5 {
            game.place(at);
        }
        window::show(&app, game);
        fits_with_settings(&app, &format!("{toolset:?}: seven layers"));

        build_and_hand_in(&mut games);
        window::show(&app, games[0]);
        assert!(app.get_handed_in());
        fits(&app, &format!("{toolset:?}: handed in"));

        // The showing: the maker's screen and the other's, before and after
        // its stars.
        until(&mut games, "the showing", |g| g.iter().all(|game| game.screen() == game::Screen::Showing));
        for game in games.iter() {
            window::show(&app, game);
            assert_eq!(app.get_screen(), Screen::Showing);
            fits_with_settings(&app, &format!("{toolset:?}: the showing, yours: {}", app.get_show_yours()));
        }
        app.set_show_waiting(true);
        app.set_show_yours(false);
        fits(&app, &format!("{toolset:?}: the showing, watching"));
        app.set_show_readable(false);
        fits(&app, &format!("{toolset:?}: the showing, unreadable"));
        show_and_rate(&app, &mut games, &[long, "bo"], round, |_| 4);
        fits(&app, &format!("{toolset:?}: the showing, rated"));

        // The results: the host's and the joiner's, then more than it holds.
        until(&mut games, "the results", |g| {
            g.iter().all(|game| {
                game.screen() == game::Screen::Results && game.seated.as_ref().is_some_and(|s| s.view.round == round)
            })
        });
        for game in games.iter() {
            window::show(&app, game);
            assert_eq!(app.get_screen(), Screen::Results);
            fits_with_settings(&app, &format!("{toolset:?}: the results, hosting: {}", app.get_hosting()));
        }
        // A full table: 12 players, the most a round seats, one winner,
        // then a tie of two, of three and of more; long names and a long
        // foot and note; and a picture opened over it.
        assert_eq!(zyme_impress::rules::MAX_PLAYERS, 12);
        let rows: Vec<ResultRow> = (0..12)
            .map(|index| ResultRow { yours: index == 4, ..result(&format!("{long} {index}"), index == 0) })
            .collect();
        app.set_results(ModelRc::new(VecModel::from(rows)));
        app.set_winners(1);
        app.set_winner_names(long.into());
        app.set_you_won(true);
        let wins: Vec<String> = (0..12).map(|index| format!("{long} {index} {index}")).collect();
        app.set_tally_line(format!("12 AT THE TABLE · WINS: {}", wins.join(", ")).into());
        app.set_results_note(
            "The winning picture is kept in ~/a folder with a very long name/that runs on and on/Impress.".into(),
        );
        fits_with_settings(&app, &format!("{toolset:?}: results for twelve"));
        for winners in [2, 3, 5, 12] {
            results_of(&app, 12, winners);
            app.set_winner_names(format!("{long}, {long} and {long}").into());
            for standing in [0, winners as i32 - 1] {
                app.set_shown_winner(standing);
                fits(&app, &format!("{toolset:?}: results for twelve, {winners} tied, the {standing} standing"));
            }
        }
        // Names as long as a name can be (`rules::MAX_NAME`), whole: a tie
        // of three, of five and a single winner, in the plinth's side, the
        // rest's list and the foot's wins ([509]).
        let least = zyme_app::testing::minimum_size(&app);
        let max = zyme_impress::rules::MAX_NAME;
        let names: Vec<String> =
            (0..12).map(|at| format!("{at:02} {}", ["w", "x", "m"][at % 3].repeat(max - 3))).collect();
        let unbroken = "W".repeat(max);
        for (winners, of) in [(3, "a tie of three"), (5, "a tie of five"), (1, "a single winner")] {
            let mut rows: Vec<ResultRow> = names
                .iter()
                .enumerate()
                .map(|(at, name)| ResultRow { yours: at == 6, ..result(name, at < winners) })
                .collect();
            rows[winners].name = unbroken.as_str().into();
            let winning: Vec<&str> = names.iter().take(winners).map(String::as_str).collect();
            let together = crate::showing::names_together(&winning);
            app.set_results(ModelRc::new(VecModel::from(rows)));
            app.set_winners(winners as i32);
            app.set_winner_names(together.as_str().into());
            let wins: Vec<String> = names.iter().map(|name| format!("{name} 1")).collect();
            app.set_tally_line(format!("12 AT THE TABLE · WINS: {}", wins.join(", ")).into());
            app.set_shown_winner(0);
            fits(&app, &format!("{toolset:?}: results with long names, {of}"));
            let now = zyme_app::testing::minimum_size(&app);
            assert_eq!(now.width, least.width, "{toolset:?}: long names, {of}, widen the window's least");
            assert!(now.height <= least.height + 120.0, "{toolset:?}: long names, {of}: {} high", now.height);
            let rest: Vec<&str> = [unbroken.as_str()]
                .into_iter()
                .chain(names[winners + 1..winners + 4].iter().map(String::as_str))
                .collect();
            whole_everywhere(&app, &[&[together.as_str()], &rest[..]].concat(), &format!("{toolset:?}: {of}"));
            whole_everywhere(&app, &[wins[11].as_str()], &format!("{toolset:?}: {of}, the wins"));
        }
        app.invoke_open_picture(3);
        assert_eq!(app.get_opened(), 3);
        fits(&app, &format!("{toolset:?}: results for twelve, a picture opened"));
        app.invoke_close_picture();
    }
    for dir in [&one, &two] {
        let _ = fs::remove_dir_all(dir);
    }
}

/// Bright pictures for the render below, each its own hue, size and
/// shapes, so a deal and a hand-in look like pictures.
fn bright_pictures(folder: &std::path::Path, count: u32) {
    fs::create_dir_all(folder).expect("input");
    for n in 0..count {
        let (w, h) = (640 + n * 40, 480 + (n % 3) * 80);
        let hue = n as f32 * 0.17;
        let pixels = image::RgbaImage::from_fn(w, h, |x, y| {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let ring = (((u - 0.5).hypot(v - 0.5) * 18.0 + hue * 6.0).sin() * 0.5 + 0.5) * 0.35;
            let channel = |shift: f32| {
                let t = ((hue + shift + u * 0.6 + v * 0.3) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                ((t * 0.65 + ring) * 255.0).min(255.0) as u8
            };
            image::Rgba([channel(0.0), channel(0.33), channel(0.66), 255])
        });
        pixels.save(folder.join(format!("picture-{n:02}.png"))).expect("picture");
    }
}

/// Renders every screen of Impress on Qt (`QT_QPA_PLATFORM=offscreen`) to
/// `$ZYME_IMPRESS_SHOT/NN-<screen>.png` at 1280 × 800, to lay the pages out
/// for design work, in Original or, with `ZYME_IMPRESS_LOOK=bevel`, Tight bevel. Three machines over loopback, the host's window shot.
/// Run alone, by hand, as the testing backend draws nothing:
/// `ZYME_IMPRESS_SHOT=/tmp/impress QT_QPA_PLATFORM=offscreen cargo test -p zyme-impress -- --ignored --exact window_tests::every_screen_rendered`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn every_screen_rendered() {
    use slint::{LogicalSize, ModelRc, VecModel};
    use std::cell::RefCell;
    use std::rc::Rc;

    let Ok(out) = std::env::var("ZYME_IMPRESS_SHOT") else { return };
    let out = PathBuf::from(out);
    fs::create_dir_all(&out).expect("out");
    zyme_app::init("zyme-impress").expect("Qt");
    let app = App::new().expect("window");
    zyme_app::theme::follow_file(&app, None, |app, ground| app.global::<Theme>().set_ground(ground));
    // `ZYME_IMPRESS_LOOK=bevel`: Tight bevel, its frame, rail and title bar,
    // as Settings' switch puts it ([354]); Original otherwise.
    if std::env::var("ZYME_IMPRESS_LOOK").is_ok_and(|look| look == "bevel") {
        zyme_app::look::show(&app, zyme_app::look::Look::TightBevel);
        zyme_app::title_bar::show(&app, true);
    }
    app.window().set_size(LogicalSize::new(1280.0, 800.0));
    app.show().expect("show");
    app.window().dispatch_event(slint::platform::WindowEvent::WindowActiveChanged(true));

    let shot = |name: &str| {
        for _ in 0..4 {
            slint::platform::update_timers_and_animations();
            std::thread::sleep(Duration::from_millis(60));
        }
        let pixels = app.window().take_snapshot().expect("snapshot");
        image::save_buffer(
            out.join(format!("{name}.png")),
            pixels.as_bytes(),
            pixels.width(),
            pixels.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("png");
    };

    // The name, on first run.
    let fresh = Game::new(Some(config(&scratch("render-fresh"))));
    window::show(&app, &fresh);
    shot("01-name");
    app.set_notice("A name can't be blank, nor longer than the table has room to show it in".into());
    shot("02-name-refused");
    app.set_notice("".into());

    let (one, two, three) = (scratch("render-host"), scratch("render-bo"), scratch("render-cy"));
    let shared = Rc::new(RefCell::new(named(&one, "ann")));
    let mut bo = named(&two, "bo");
    let mut cy = named(&three, "cy");
    window::wire(&app, &shared);

    // The opening: nothing heard, rounds heard, a join refused.
    window::show(&app, &shared.borrow());
    shot("03-opening");
    let rounds: Vec<RoundRow> = [("dana", 3, true), ("eli", 7, true), ("the studio", 12, false)]
        .into_iter()
        .map(|(host, players, open)| RoundRow {
            host: host.into(),
            players,
            open,
            address: "192.168.1.20:47277".into(),
        })
        .collect();
    app.set_rounds(ModelRc::new(VecModel::from(rounds)));
    shot("04-opening-rounds-heard");
    app.set_notice("Nobody answered at 192.168.1.20:47277: is a round hosted there, on this network?".into());
    shot("05-opening-notice");
    app.set_notice("".into());
    app.set_settings_open(true);
    shot("06-settings");
    app.set_settings_open(false);

    // The lobby: the host's, short of pictures, then with them; the joiner's.
    {
        let mut ann = shared.borrow_mut();
        let long = Duration::from_secs(600);
        host_for(&mut ann, Timing { compose: long, collect: Duration::from_secs(5), show: long });
        until(&mut [&mut ann], "the host seated", |g| g[0].seated.is_some());
        let address = ann.seated.as_ref().and_then(|s| s.host.as_ref()).map(|h| h.local()).expect("a host");
        bo.join_address(&address.to_string());
        cy.join_address(&address.to_string());
        until(&mut [&mut ann, &mut bo, &mut cy], "all seated", |g| {
            g.iter().all(|game| game.seated.as_ref().is_some_and(|s| s.view.players.len() == 3))
        });
        ann.count_pictures();
    }
    window::show(&app, &shared.borrow());
    shot("07-lobby-host-short-of-pictures");
    bright_pictures(&one.join("Zyme"), 12);
    shared.borrow_mut().count_pictures();
    window::show(&app, &shared.borrow());
    shot("08-lobby-host");
    window::show(&app, &bo);
    shot("09-lobby-joiner");

    // A round in each toolset: dealt, then three pictures placed.
    let mut rows: Vec<ResultRow> = Vec::new();
    for (round, (toolset, slug)) in
        (1u32..).zip([(Toolset::Full, "full"), (Toolset::Promise, "promise"), (Toolset::Minimal, "minimal")])
    {
        {
            let mut ann = shared.borrow_mut();
            ann.set_toolset(toolset);
            ann.start();
            until(&mut [&mut ann, &mut bo, &mut cy], "the round dealt", |g| {
                g.iter().all(|game| game.can_build() && game.seated.as_ref().is_some_and(|s| s.view.round == round))
            });
            ann.take_fresh();
        }
        window::show(&app, &shared.borrow());
        // The canvas fits itself when its view's size changes (a window
        // manager's resize, in a session): a nudge of the window does it.
        for width in [1281.0, 1280.0] {
            app.window().set_size(LogicalSize::new(width, 800.0));
            let _ = app.window().take_snapshot();
            slint::platform::update_timers_and_animations();
        }
        window::show_canvas(&app, &mut shared.borrow_mut());
        shot(&format!("{}-building-{slug}-dealt", 10 + (round - 1) * 2));
        {
            let mut ann = shared.borrow_mut();
            for at in [0, 2, 4] {
                ann.place(at);
            }
        }
        window::show(&app, &shared.borrow());
        // The canvas fits itself when its view's size changes (a window
        // manager's resize, in a session): a nudge of the window does it.
        for width in [1281.0, 1280.0] {
            app.window().set_size(LogicalSize::new(width, 800.0));
            let _ = app.window().take_snapshot();
            slint::platform::update_timers_and_animations();
        }
        window::show_canvas(&app, &mut shared.borrow_mut());
        shot(&format!("{}-building-{slug}-placed", 11 + (round - 1) * 2));
        // With more going on, then at the window's least size.
        for id in ["mask.add", "tool.blur", "adjustment.hsv", "select.kind.magnetic", "select.all"] {
            shared.borrow_mut().command(id);
        }
        window::show(&app, &shared.borrow());
        window::show_canvas(&app, &mut shared.borrow_mut());
        shot(&format!("{}-building-{slug}-busy", 11 + (round - 1) * 2));
        if toolset == Toolset::Full {
            // What opens over it: a menu, a row's name on hover, Dynamics.
            let layer = labelled(&app, "Layer");
            click(&app, layer.x, layer.y);
            shot("11-building-full-menu");
            app.window()
                .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: slint::platform::Key::Escape.into() });
            app.invoke_command("tool.erase".into());
            app.invoke_command("select.deselect".into());
            shot("11-building-full-erase");
            let dynamics = labelled(&app, "Dynamics ▾");
            click(&app, dynamics.x, dynamics.y);
            let (row, _) = self::rows(&app)[1];
            let position = slint::LogicalPosition::new(row.x + 120.0, row.y + 10.0);
            app.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
            shot("11-building-full-dynamics");
            click(&app, 500.0, 600.0);
        }
        app.window().set_size(zyme_app::testing::minimum_size(&app));
        shot(&format!("{}-building-{slug}-least", 11 + (round - 1) * 2));
        app.window().set_size(LogicalSize::new(1280.0, 800.0));
        {
            let mut ann = shared.borrow_mut();
            ann.done();
        }
        window::show(&app, &shared.borrow());
        if round == 1 {
            shot("16-building-handed-in");
        }
        for (at, game) in [&mut bo, &mut cy].into_iter().enumerate() {
            game.place(at + 1);
            game.done();
        }
        // The showing: shot on the host's screen, its own and another's,
        // before and after the stars.
        let mut picture = 0;
        let mut shown_kinds: Vec<&str> = Vec::new();
        loop {
            {
                let mut ann = shared.borrow_mut();
                until(&mut [&mut ann, &mut bo, &mut cy], "the same picture everywhere", |g| {
                    g.iter().all(|game| {
                        game.screen() == game::Screen::Showing
                            && on_show(game).is_some_and(|(r, p, _)| r == round && p == picture)
                    })
                });
                ann.take_shown_fresh();
            }
            window::show(&app, &shared.borrow());
            window::show_shown_picture(&app, &shared.borrow());
            let yours = shared.borrow().shown.as_ref().is_some_and(|s| s.yours);
            // The first of each kind, named the same whatever the order.
            let kind = if yours { "19-showing-yours" } else { "17-showing-to-rate" };
            if round == 1 && !shown_kinds.contains(&kind) {
                shown_kinds.push(kind);
                shot(kind);
            }
            // Round 1, one clear winner: ann's picture 5 stars from each,
            // bo's 3, cy's 2. Round 2, a tie: ann's and bo's 4, cy's 2.
            {
                let mut games = [&mut *shared.borrow_mut(), &mut bo, &mut cy];
                let maker =
                    games.iter().position(|game| game.shown.as_ref().is_some_and(|s| s.yours)).expect("a maker");
                let stars = if round == 2 { [4, 4, 2] } else { [5, 3, 2] }[maker];
                for game in &mut games {
                    if game.can_rate() {
                        game.rate(stars);
                    }
                }
            }
            window::show(&app, &shared.borrow());
            if round == 1 && !yours && !shown_kinds.contains(&"18-showing-rated") {
                shown_kinds.push("18-showing-rated");
                shot("18-showing-rated");
            }
            picture += 1;
            if picture == shared.borrow().shown.as_ref().expect("on show").of {
                break;
            }
        }
        {
            let mut ann = shared.borrow_mut();
            until(&mut [&mut ann, &mut bo, &mut cy], "the results", |g| {
                g.iter().all(|game| {
                    game.screen() == game::Screen::Results
                        && game.seated.as_ref().is_some_and(|s| s.view.round == round)
                })
            });
        }
        if round == 1 {
            window::show(&app, &shared.borrow());
            shot("20-results-host");
            window::show(&app, &bo);
            shot("21-results-joiner");
            window::show(&app, &shared.borrow());
            rows = app.get_results().iter().collect();
            app.invoke_open_picture(1);
            shot("22-results-picture-opened");
            app.invoke_close_picture();
        }
        if round == 2 {
            window::show(&app, &shared.borrow());
            shot("23-results-tie-host");
            window::show(&app, &bo);
            shot("24-results-tie-joiner");
        }
        let mut ann = shared.borrow_mut();
        ann.end_game();
        until(&mut [&mut ann, &mut bo, &mut cy], "back in the lobby", |g| {
            g.iter().all(|game| game.screen() == game::Screen::Lobby)
        });
    }
    window::show(&app, &shared.borrow());
    shot("25-lobby-after-rounds");

    // A full table's results, 12 at it (the round's three pictures over
    // again): one winner, then three tied; at 1280 × 800 and at the
    // window's least size, with a picture opened.
    let names = ["ann", "bo", "cy", "dana", "eli", "fern", "gus", "hal", "ivo", "jun", "kit", "lou"];
    let table = |winners: usize| -> Vec<ResultRow> {
        (0..12)
            .map(|at| {
                let from = &rows[at % rows.len()];
                let mean = 4.8 - at as f32 * 0.3;
                let mean = if at < winners { 4.8 } else { mean };
                ResultRow {
                    name: names[at].into(),
                    mean: format!("{mean:.1}").into(),
                    stars: mean.round() as i32,
                    votes: 11,
                    winner: at < winners,
                    yours: at == 0,
                    ..from.clone()
                }
            })
            .collect()
    };
    app.set_screen(Screen::Results);
    app.set_results(ModelRc::new(VecModel::from(table(1))));
    app.set_winners(1);
    app.set_winner_names("ann".into());
    app.set_winner_votes("from 11 votes".into());
    app.set_you_won(true);
    app.set_tally_line("12 AT THE TABLE · WINS: ann 2, bo 1".into());
    shot("26-results-twelve");
    app.set_results(ModelRc::new(VecModel::from(table(3))));
    app.set_winners(3);
    app.set_winner_names("ann, bo and cy".into());
    app.set_winner_votes("each from 11 votes".into());
    shot("27-results-twelve-tie-of-three");
    app.set_results(ModelRc::new(VecModel::from(table(1))));
    app.set_winners(1);
    app.set_winner_names("ann".into());
    app.set_winner_votes("from 11 votes".into());
    let least = zyme_app::testing::minimum_size(&app);
    app.window().set_size(least);
    shot("28-results-twelve-minimum");
    app.invoke_open_picture(4);
    shot("29-results-twelve-opened-minimum");
    app.invoke_close_picture();
    app.window().set_size(LogicalSize::new(1280.0, 800.0));

    // Ties of 2, 3 and 5, the second winner standing for the last, then
    // names as long as a name can be (`rules::MAX_NAME`): a tie of three
    // and a single winner; each at 1280 × 800 and at the window's least.
    let long: Vec<String> = ["ann", "bo", "cy"]
        .iter()
        .map(|name| format!("{name} {}", "x".repeat(zyme_impress::rules::MAX_NAME - name.len() - 1)))
        .collect();
    let mut shots = 30;
    for (winners, named) in [(2, false), (3, false), (5, false), (3, true), (1, true)] {
        let mut rows = table(winners);
        if named {
            for (row, name) in rows.iter_mut().zip(&long) {
                row.name = name.as_str().into();
            }
        }
        let names: Vec<&str> = rows.iter().take(winners).map(|row| row.name.as_str()).collect();
        app.set_winner_names(crate::showing::names_together(&names).into());
        app.set_results(ModelRc::new(VecModel::from(rows)));
        app.set_winners(winners as i32);
        app.set_winner_votes(if winners > 1 { "each from 11 votes" } else { "from 11 votes" }.into());
        app.set_shown_winner(if winners > 1 { 1 } else { 0 });
        let what = if named { format!("long-names-{winners}") } else { format!("tie-of-{winners}") };
        shot(&format!("{shots}-results-{what}"));
        app.window().set_size(zyme_app::testing::minimum_size(&app));
        shot(&format!("{}-results-{what}-minimum", shots + 1));
        app.window().set_size(LogicalSize::new(1280.0, 800.0));
        shots += 2;
    }
    for dir in [&one, &two, &three] {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn a_rewire_made_elsewhere_is_seen_without_a_restart() {
    let dir = scratch("rewire");
    let mut game = named(&dir, "ann");
    let folder = dir.join("elsewhere-with-a-longer-name");
    fs::create_dir_all(&folder).expect("folder");
    for n in 0..3 {
        fs::write(folder.join(format!("p{n}.png")), format!("picture {n}")).expect("picture");
    }
    game.count_pictures();
    assert_eq!(game.pictures, Some(0), "the default input is empty");
    // Files' menus or Nodes point Impress's input somewhere else.
    config(&dir)
        .change(|entries| {
            entries.get_mut(zyme_impress::SLUG).expect("joined").input = Some(folder.clone());
        })
        .expect("rewired");
    game.count_pictures();
    assert_eq!(game.pictures, Some(3), "the new input is read without a restart");
    let _ = fs::remove_dir_all(&dir);
}
