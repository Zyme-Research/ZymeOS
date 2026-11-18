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
