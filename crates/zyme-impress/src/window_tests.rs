//! Impress driven headless: the window made without a display, through
//! Slint's testing backend, and two `Game`s, a host and a joiner, at one
//! table over loopback, as two machines would be across a room: the lobby
//! ([278]) and a round's building ([279]).

use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};
use zyme_impress::host::Options;
use zyme_impress::join::HOST_GONE;
use zyme_impress::rules::Timing;
use zyme_impress::wire::Stage;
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
        let pixels = image::RgbaImage::from_pixel(300 + u32::from(n) * 20, 200, image::Rgba([n * 40, 90, 200, 255]));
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
    // Each kept its own, the whole square canvas.
    for (dir, who) in [(&one, "ann"), (&two, "bo")] {
        let kept: Vec<_> = fs::read_dir(dir.join("Impress")).expect("kept").flatten().map(|e| e.path()).collect();
        assert_eq!(kept.len(), 1, "{who}'s picture kept once");
        let picture = image::open(&kept[0]).expect("a png");
        assert_eq!((picture.width(), picture.height()), (building::SIDE, building::SIDE));
    }
    let _ = fs::remove_dir_all(&one);
    let _ = fs::remove_dir_all(&two);
}
