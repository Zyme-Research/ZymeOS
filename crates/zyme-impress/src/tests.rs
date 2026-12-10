//! Whole rounds between a host and its players in one process, over
//! loopback: the same sockets and threads as across a room, without a
//! window.

use std::collections::BTreeMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use zyme_io::{Config, Draw};

use crate::deal::{self, Deal, PICTURES};
use crate::find::Finder;
use crate::host::{Host, Options};
use crate::join::{Event, HOST_GONE, Player, Shown};
use crate::rules::Timing;
use crate::wire::{self, Frame, Keep, Row, Shape, Stage, ToHost, ToPlayer, Toolset};

/// The longest any test waits for something to arrive.
const PATIENCE: Duration = Duration::from_secs(10);

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zyme-impress-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// A host on loopback, saying nothing on the network.
fn host(compose: Duration) -> Host {
    let mut options = Options::new("ann");
    options.bind = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    options.announce = None;
    options.timing = Timing { compose, collect: Duration::from_secs(5), show: Duration::from_secs(30) };
    Host::open(options).expect("host")
}

/// An input folder of ten pictures, each its own bytes.
fn input(dir: &Path) -> PathBuf {
    let folder = dir.join("in");
    fs::create_dir_all(&folder).expect("input");
    for n in 0..10 {
        fs::write(folder.join(format!("p{n}.png")), format!("picture {n}")).expect("picture");
    }
    folder
}

fn dealt(draw: &mut Draw, folder: &Path) -> Deal {
    deal::deal(draw, folder, &[], "rain".to_owned()).expect("deal")
}

/// A canvas flattened: a PNG's signature, then who made it.
fn png(tag: &str) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(tag.as_bytes());
    bytes
}

fn join(host: &Host, name: &str) -> Player {
    Player::join(host.local(), name).expect("join")
}

/// The next event `want` picks, passing over the rest (the Players lists
/// and clocks in between).
fn wait<T>(player: &Player, what: &str, want: impl Fn(&Event) -> Option<T>) -> T {
    let until = Instant::now() + PATIENCE;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        if let Some(event) = player.next(left)
            && let Some(found) = want(&event)
        {
            return found;
        }
    }
    panic!("player {} heard no {what}", player.you());
}

fn deal_of(player: &Player) -> (u32, Deal) {
    wait(player, "deal", |e| match e {
        Event::Deal { round, theme, pictures, toolset, keep, canvas, .. } => Some((
            *round,
            Deal { theme: theme.clone(), pictures: pictures.clone(), toolset: *toolset, keep: *keep, canvas: *canvas },
        )),
        _ => None,
    })
}

fn show(player: &Player, picture: u32) -> Shown {
    wait(player, "showing", |e| match e {
        Event::Show(shown) if shown.picture == picture => Some(shown.clone()),
        _ => None,
    })
}

fn refusal(player: &Player) -> String {
    wait(player, "refusal", |e| match e {
        Event::Refusal(reason) => Some(reason.clone()),
        _ => None,
    })
}

fn results(player: &Player) -> Vec<Row> {
    wait(player, "results", |e| match e {
        Event::Results { rows, .. } => Some(rows.clone()),
        _ => None,
    })
}

fn players(player: &Player, want: impl Fn(&[crate::wire::Seat]) -> bool) {
    wait(player, "players", |e| match e {
        Event::Players { players, .. } if want(players) => Some(()),
        _ => None,
    });
}

/// Every picture of a showing, seen by every player in turn: each owner
/// first tries to rate their own (and is refused), then the others give the
/// stars `stars` names for the owner. Returns the order each player saw.
fn show_and_vote(table: &[(&Player, &str)], round: u32, stars: impl Fn(&str) -> u8) -> Vec<Vec<Vec<u8>>> {
    let mut seen: Vec<Vec<Vec<u8>>> = vec![Vec::new(); table.len()];
    let mut picture = 0;
    loop {
        let shows: Vec<Shown> = table.iter().map(|(p, _)| show(p, picture)).collect();
        for (at, shown) in shows.iter().enumerate() {
            seen[at].push(shown.png.to_vec());
        }
        assert!(shows.iter().filter(|s| s.yours).count() <= 1, "one maker, told only them");
        // A maker who has gone isn't at the table: their picture is anyone's
        // to rate.
        let maker = shows.iter().position(|s| s.yours).map(|at| table[at]);
        if let Some((maker, _)) = maker {
            maker.vote(round, picture, 5).expect("vote");
            assert_eq!(refusal(maker), "That's your own picture: you can't vote for it.");
        }
        let name = maker.map_or("gone", |(_, name)| name);
        for (voter, _) in table.iter().filter(|(p, _)| maker.is_none_or(|(m, _)| p.you() != m.you())) {
            voter.vote(round, picture, stars(name)).expect("vote");
        }
        picture += 1;
        if picture == shows[0].of {
            return seen;
        }
    }
}

fn winners(rows: &[Row]) -> Vec<&str> {
    let mut won: Vec<&str> = rows.iter().filter(|r| r.winner).map(|r| r.name.as_str()).collect();
    won.sort_unstable();
    won
}

fn means(rows: &[Row]) -> BTreeMap<&str, Option<f32>> {
    rows.iter().map(|r| (r.name.as_str(), r.mean)).collect()
}

#[test]
fn a_whole_round_between_a_host_and_two_joiners() {
    let dir = scratch("round");
    let folder = input(&dir);
    let host = host(Duration::from_millis(300));
    // The host's own player joins over loopback like the others.
    let (ann, bo, cy) = (join(&host, "ann"), join(&host, "bo"), join(&host, "cy"));
    let table = [(&ann, "ann"), (&bo, "bo"), (&cy, "cy")];
    let mut draw = Draw::new();

    // The deal: the same five pictures and theme to everyone.
    let first = dealt(&mut draw, &folder);
    assert_eq!(first.pictures.len(), PICTURES);
    host.start(first.clone()).expect("start");
    let mut round = 0;
    for (player, _) in table {
        let (r, got) = deal_of(player);
        assert_eq!(got, first);
        round = r;
    }
    // Each machine shows the time the host's clock says.
    let left = wait(&ann, "clock", |e| match e {
        Event::Clock { left, .. } => Some(*left),
        _ => None,
    });
    assert!(left <= Duration::from_millis(300));

    // Nobody hits Done: at time's up each hands in what's on its canvas,
    // kept in its own output folder.
    for (player, name) in table {
        wait(player, "time's up", |e| matches!(e, Event::TimeUp { .. }).then_some(()));
        let kept = player.done(round, png(name), &dir.join(name)).expect("hand in");
        assert_eq!(fs::read(&kept).expect("kept"), png(name));
        assert!(kept.file_name().is_some_and(|n| n.to_string_lossy().starts_with("impress-")));
    }

    // The showing, in one order for all; ann and bo tie on 5.
    let seen = show_and_vote(&table, round, |owner| if owner == "cy" { 1 } else { 5 });
    assert_eq!(seen[0].len(), 3);
    assert!(seen.iter().all(|order| *order == seen[0]), "one order for all");
    for (player, _) in table {
        let rows = results(player);
        assert_eq!(winners(&rows), ["ann", "bo"], "a tie shares the win");
        assert_eq!(means(&rows), BTreeMap::from([("ann", Some(5.0)), ("bo", Some(5.0)), ("cy", Some(1.0))]));
    }

    // The next round, from the results: five new pictures. Everyone hits
    // Done, so compose ends without waiting for the clock; bo wins alone.
    let second = dealt(&mut draw, &folder);
    assert!(second.pictures.iter().all(|p| !first.pictures.contains(p)), "new pictures");
    host.start(second.clone()).expect("next round");
    for (player, name) in table {
        let (r, got) = deal_of(player);
        assert_eq!(got, second);
        round = r;
        player.done(round, png(name), &dir.join(name)).expect("hand in");
    }
    assert_eq!(round, 2);
    show_and_vote(&table, round, |owner| match owner {
        "ann" => 3,
        "bo" => 5,
        _ => 1,
    });
    let (rows, pictures) = wait(&cy, "results", |e| match e {
        Event::Results { rows, pictures, .. } => Some((rows.clone(), pictures.clone())),
        _ => None,
    });
    assert_eq!(winners(&rows), ["bo"]);
    assert_eq!(means(&rows)["ann"], Some(3.0));
    // Every picture comes with the results, in their order, and the
    // winner's is kept in every other player's output folder.
    assert_eq!(pictures.len(), rows.len());
    let bo_at = rows.iter().position(|r| r.name == "bo").expect("bo's row");
    assert_eq!(pictures[bo_at].to_vec(), png("bo"));
    let kept = crate::join::keep_results(&rows, &pictures, cy.you(), Keep::Winner, &dir.join("cy")).expect("kept");
    assert_eq!(kept.len(), 1);
    assert_eq!(fs::read(&kept[0]).expect("kept"), png("bo"));
    assert!(
        crate::join::keep_results(&rows, &pictures, bo.you(), Keep::Winner, &dir.join("bo")).expect("none").is_empty()
    );

    // The tally: a tie gave ann and bo one each, then bo won alone. The
    // host ends the game and every machine goes back to the lobby with it.
    host.end_game().expect("end");
    let tally = wait(&ann, "the lobby", |e| match e {
        Event::Players { players, stage: Stage::Lobby, .. } => {
            Some(players.iter().map(|s| (s.name.clone(), s.wins)).collect::<Vec<_>>())
        }
        _ => None,
    });
    assert_eq!(tally, [("ann".to_owned(), 1), ("bo".to_owned(), 2), ("cy".to_owned(), 0)]);
}

#[test]
fn a_late_joiner_waits_for_the_next_round() {
    let dir = scratch("late");
    let folder = input(&dir);
    let host = host(Duration::from_secs(60));
    let (ann, bo) = (join(&host, "ann"), join(&host, "bo"));
    let mut draw = Draw::new();
    host.start(dealt(&mut draw, &folder)).expect("start");
    let (round, _) = deal_of(&ann);
    deal_of(&bo);

    let di = join(&host, "di");
    let late = di.you();
    players(&ann, |seats| seats.iter().any(|s| s.id == late && s.waiting));
    // No deal for di, and nothing di hands in or rates counts.
    di.done(round, png("di"), &dir.join("di")).expect("kept anyway");
    assert_eq!(refusal(&di), "You're waiting for the next round.");

    ann.done(round, png("ann"), &dir.join("ann")).expect("hand in");
    bo.done(round, png("bo"), &dir.join("bo")).expect("hand in");
    // di watches the showing, but can't rate it.
    show(&di, 0);
    di.vote(round, 0, 5).expect("send");
    assert_eq!(refusal(&di), "You're waiting for the next round.");
    show_and_vote(&[(&ann, "ann"), (&bo, "bo")], round, |_| 4);
    let rows = results(&di);
    assert_eq!(rows.len(), 2, "di handed nothing in");
    assert_eq!(winners(&rows), ["ann", "bo"]);

    // The next round deals di in.
    host.start(dealt(&mut draw, &folder)).expect("next round");
    let (next, _) = deal_of(&di);
    assert_eq!(next, round + 1);
    players(&ann, |seats| seats.len() == 3 && seats.iter().all(|s| !s.waiting));
}

#[test]
fn a_dropped_player_leaves_their_picture_and_the_round_goes_on() {
    let dir = scratch("dropped");
    let folder = input(&dir);
    let host = host(Duration::from_secs(60));
    let (ann, bo, cy) = (join(&host, "ann"), join(&host, "bo"), join(&host, "cy"));
    let mut draw = Draw::new();
    host.start(dealt(&mut draw, &folder)).expect("start");
    let (round, _) = deal_of(&ann);

    // cy hands in, then cy's machine drops.
    cy.done(round, png("cy"), &dir.join("cy")).expect("hand in");
    let gone = cy.you();
    players(&ann, |seats| seats.iter().any(|s| s.id == gone && s.done));
    drop(cy);
    players(&ann, |seats| seats.len() == 2 && seats.iter().all(|s| s.id != gone));

    // Two remain: the round goes on, and ends compose as soon as both are
    // done, a minute before the clock.
    ann.done(round, png("ann"), &dir.join("ann")).expect("hand in");
    bo.done(round, png("bo"), &dir.join("bo")).expect("hand in");
    let seen = show_and_vote(&[(&ann, "ann"), (&bo, "bo")], round, |_| 2);
    assert!(seen[0].contains(&png("cy")), "cy's picture still shows");
    let rows = results(&bo);
    assert_eq!(means(&rows), BTreeMap::from([("ann", Some(2.0)), ("bo", Some(2.0)), ("cy", Some(2.0))]));
    assert_eq!(winners(&rows), ["ann", "bo", "cy"]);

    // One more goes, and one player can't play a round.
    host.start(dealt(&mut draw, &folder)).expect("next round");
    deal_of(&ann);
    drop(bo);
    let reason = wait(&ann, "the end", |e| match e {
        Event::Ended(reason) => Some(reason.clone()),
        _ => None,
    });
    assert_eq!(reason, "Too few players are left: the round is over.");
    players(&ann, |seats| seats.len() == 1);
}

#[test]
fn a_dropped_host_ends_the_round_for_everyone() {
    let dir = scratch("host");
    let folder = input(&dir);
    let host = host(Duration::from_secs(60));
    let (ann, bo) = (join(&host, "ann"), join(&host, "bo"));
    host.start(dealt(&mut Draw::new(), &folder)).expect("start");
    let (round, _) = deal_of(&bo);
    drop(host);
    for player in [&ann, &bo] {
        let said = wait(player, "the host going", |e| match e {
            Event::HostGone(reason) => Some(reason.clone()),
            _ => None,
        });
        assert_eq!(said, HOST_GONE);
    }
    // A picture handed in now is still kept; only the sending fails.
    let _ = bo.done(round, png("bo"), &dir.join("bo"));
    assert_eq!(fs::read_dir(dir.join("bo")).expect("kept").count(), 1);
}

#[test]
fn a_round_is_heard_on_the_network_and_joined_by_it() {
    let mut finder = Finder::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)).expect("finder");
    let mut options = Options::new("ann");
    options.bind = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    options.announce = Some(finder.local_addr().expect("addr"));
    let host = Host::open(options).expect("host");
    let _ann = join(&host, "ann");
    let until = Instant::now() + PATIENCE;
    let round = loop {
        let heard = finder.listen_for(Duration::from_millis(500));
        if let Some(round) = heard.iter().find(|r| r.players == 1) {
            break round.clone();
        }
        assert!(Instant::now() < until, "no beacon heard");
    };
    assert_eq!((round.host.as_str(), round.addr, round.open), ("ann", host.local(), true));
    let bo = Player::join(round.addr, "bo").expect("join by what was heard");
    players(&bo, |seats| seats.len() == 2);
    assert_eq!(host.reachable().port(), host.addr().port());
}

#[test]
fn a_deal_needs_five_different_pictures() {
    let dir = scratch("short");
    for n in 0..4 {
        fs::write(dir.join(format!("p{n}.jpg")), [n]).expect("picture");
    }
    let err = deal::deal(&mut Draw::new(), &dir, &[], String::new()).expect_err("four");
    assert!(err.contains("needs 5 pictures"), "{err}");
    fs::write(dir.join("p4.webp"), [4]).expect("picture");
    let deal = deal::deal(&mut Draw::new(), &dir, &[], "rain".to_owned()).expect("five");
    let mut names: Vec<&str> = deal.pictures.iter().map(|p| p.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["p0.jpg", "p1.jpg", "p2.jpg", "p3.jpg", "p4.webp"]);
    assert_eq!(deal.theme, "rain");
}

#[test]
fn the_name_is_kept_in_the_apps_settings() {
    let dir = scratch("name");
    let config = Config::at(dir.join("zyme/io.json"), dir.join("Zyme"));
    assert_eq!(crate::player_name(&config), None);
    crate::keep_player_name(&config, " ann ").expect("keep");
    assert_eq!(crate::player_name(&config).as_deref(), Some("ann"));
    assert!(dir.join("zyme/impress.json").is_file());
}

#[test]
fn the_stage_is_said_with_every_list() {
    let host = host(Duration::from_secs(60));
    let ann = join(&host, "ann");
    let stage = wait(&ann, "players", |e| match e {
        Event::Players { stage, .. } => Some(*stage),
        _ => None,
    });
    assert_eq!(stage, Stage::Lobby);
    // One player can't start a round.
    let folder = input(&scratch("alone"));
    assert!(host.start(dealt(&mut Draw::new(), &folder)).is_err());
}

/// The host's toolset rides with the deal ([290]): every player hears the
/// one the host dealt with, round by round, and each plays on to results.
#[test]
fn the_host_s_toolset_reaches_every_player_with_the_deal() {
    let dir = scratch("toolset");
    let folder = input(&dir);
    let host = host(Duration::from_millis(200));
    let (ann, bo) = (join(&host, "ann"), join(&host, "bo"));
    let table = [(&ann, "ann"), (&bo, "bo")];
    let mut draw = Draw::new();
    assert_eq!(dealt(&mut draw, &folder).toolset, Toolset::Full, "Full until the host says otherwise");
    let mut views = [crate::join::View::new(ann.you()), crate::join::View::new(bo.you())];
    for toolset in [Toolset::Promise, Toolset::Minimal, Toolset::Full] {
        host.start(dealt(&mut draw, &folder).with(toolset)).expect("start");
        let mut round = 0;
        for ((player, name), view) in table.iter().zip(&mut views) {
            let event = wait(player, "deal", |e| matches!(e, Event::Deal { .. }).then(|| e.clone()));
            view.apply(&event);
            assert_eq!(view.toolset, Some(toolset), "{name} builds with the host's toolset");
            round = view.round;
        }
        for (player, name) in table {
            wait(player, "time's up", |e| matches!(e, Event::TimeUp { .. }).then_some(()));
            player.done(round, png(name), &dir.join(name)).expect("hand in");
        }
        show_and_vote(&table, round, |_| 4);
        for (player, _) in table {
            assert_eq!(results(player).len(), 2, "the {toolset:?} round ran to its results");
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_toolset_is_kept_in_the_apps_settings() {
    let dir = scratch("toolset-kept");
    let config = Config::at(dir.join("config").join("io.json"), dir.join("Zyme"));
    assert_eq!(crate::toolset(&config), Toolset::Full, "Full is the default");
    for toolset in [Toolset::Promise, Toolset::Minimal, Toolset::Full] {
        crate::keep_toolset(&config, toolset).expect("kept");
        assert_eq!(crate::toolset(&config), toolset);
    }
    // Beside the name and the prompt switch, which stay.
    crate::keep_player_name(&config, "ann").expect("kept");
    crate::keep_toolset(&config, Toolset::Promise).expect("kept");
    assert_eq!(crate::player_name(&config).as_deref(), Some("ann"));
    assert_eq!(crate::toolset(&config), Toolset::Promise);
    let _ = fs::remove_dir_all(&dir);
}

/// The file names in `folder`, sorted, each with its bytes' maker (the tag
/// after a PNG's signature, as [`png`] writes it).
fn folder_of(folder: &Path) -> Vec<(String, String)> {
    let mut kept: Vec<(String, String)> = fs::read_dir(folder)
        .map(|dir| {
            dir.flatten()
                .map(|entry| {
                    let bytes = fs::read(entry.path()).expect("kept");
                    let tag = String::from_utf8_lossy(&bytes[8..]).into_owned();
                    (entry.file_name().to_string_lossy().into_owned(), tag)
                })
                .collect()
        })
        .unwrap_or_default();
    kept.sort();
    kept
}

/// What the host chose to save rides with the deal ([506]), and each of
/// three machines keeps exactly that in its output folder: under `own` its
/// own picture alone; under `winner` its own and the winner's (bo's, so bo
/// keeps only its own); under `all` every picture once, others' named for
/// their maker.
#[test]
fn the_host_chooses_which_pictures_every_machine_saves() {
    let dir = scratch("keep");
    let folder = input(&dir);
    let host = host(Duration::from_secs(30));
    let (ann, bo, cy) = (join(&host, "ann"), join(&host, "bo"), join(&host, "cy"));
    let table = [(&ann, "ann"), (&bo, "bo"), (&cy, "cy")];
    let mut draw = Draw::new();
    assert_eq!(dealt(&mut draw, &folder).keep, Keep::Winner, "your own and the winner until the host says otherwise");
    for keep in Keep::ALL {
        let out = dir.join(keep.id());
        host.start(dealt(&mut draw, &folder).keeping(keep)).expect("start");
        let mut round = 0;
        for (player, name) in table {
            let (r, got) = deal_of(player);
            assert_eq!(got.keep, keep, "{name} hears what the round saves");
            round = r;
            player.done(round, png(name), &out.join(name)).expect("hand in");
        }
        // bo wins alone.
        show_and_vote(&table, round, |owner| if owner == "bo" { 5 } else { 2 });
        for (player, name) in table {
            let (rows, pictures) = wait(player, "results", |e| match e {
                Event::Results { rows, pictures, .. } => Some((rows.clone(), pictures.clone())),
                _ => None,
            });
            crate::join::keep_results(&rows, &pictures, player.you(), keep, &out.join(name)).expect("kept");
        }
        for (_, name) in table {
            let kept = folder_of(&out.join(name));
            let makers: Vec<&str> = kept.iter().map(|(_, maker)| maker.as_str()).collect();
            let expected: Vec<&str> = match (keep, name) {
                (Keep::Own, _) | (Keep::Winner, "bo") => vec![name],
                (Keep::Winner, _) => {
                    let mut both = vec![name, "bo"];
                    both.sort_unstable();
                    both
                }
                (Keep::All, _) => vec!["ann", "bo", "cy"],
            };
            let mut sorted = makers.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, expected, "{keep:?}: {name}'s folder holds {kept:?}");
            for (file, maker) in &kept {
                let named = if maker == name {
                    !file.starts_with("impress-win-") && !file.contains(&format!("-{maker}."))
                } else if maker == "bo" {
                    file.starts_with("impress-win-")
                } else {
                    file.starts_with("impress-") && file.ends_with(&format!("-{maker}.png"))
                };
                assert!(named, "{keep:?}: {name} kept {maker}'s as {file}");
            }
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

/// A machine on wire version 4 doesn't know the canvas's shape the deal
/// says ([508]), so it is refused at hello as any other version is.
#[test]
fn a_player_on_version_4_is_refused() {
    let host = host(Duration::from_secs(30));
    let _ann = join(&host, "ann");
    let stream = std::net::TcpStream::connect(host.local()).expect("connect");
    stream.set_read_timeout(Some(PATIENCE)).expect("timeout");
    let mut writing = stream.try_clone().expect("clone");
    wire::write(&mut writing, &Frame::bare(ToHost::Hello { name: "old".to_owned(), version: 4 })).expect("hello");
    let mut reading = std::io::BufReader::new(stream);
    let answer = wire::read::<ToPlayer>(&mut reading, wire::Limits::FROM_HOST).expect("answer").head;
    assert_eq!(answer, ToPlayer::Refused { reason: "This round is on another version of Impress.".to_owned() });
    assert_eq!(wire::VERSION, 5);
}

#[test]
fn what_is_saved_is_kept_in_the_apps_settings() {
    let dir = scratch("keep-kept");
    let config = Config::at(dir.join("config").join("io.json"), dir.join("Zyme"));
    assert_eq!(crate::saving(&config), Keep::Winner, "your own and the winner is the default");
    for keep in [Keep::Own, Keep::All, Keep::Winner, Keep::All] {
        crate::keep_saving(&config, keep).expect("kept");
        assert_eq!(crate::saving(&config), keep);
    }
    // Beside the toolset, which stays.
    crate::keep_toolset(&config, Toolset::Minimal).expect("kept");
    assert_eq!(crate::saving(&config), Keep::All);
    assert_eq!(crate::toolset(&config), Toolset::Minimal);
    // A word this version doesn't know reads as the default.
    let file = zyme_io::settings::beside(config.file(), crate::SLUG).expect("file");
    zyme_io::settings::store(&file, "keep", Some(zyme_io::settings::Value::String("some".to_owned()))).expect("odd");
    assert_eq!(crate::saving(&config), Keep::Winner);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_canvas_shape_is_kept_in_the_apps_settings() {
    let dir = scratch("shape-kept");
    let config = Config::at(dir.join("config").join("io.json"), dir.join("Zyme"));
    assert_eq!(crate::shape(&config), Shape::Landscape, "landscape 4:3 is the default");
    // An impress.json from before [508], with no `canvas`, reads as landscape.
    crate::keep_toolset(&config, Toolset::Promise).expect("kept");
    crate::keep_saving(&config, Keep::Own).expect("kept");
    assert_eq!(crate::shape(&config), Shape::Landscape);
    for shape in [Shape::Portrait, Shape::Square, Shape::Landscape, Shape::Square] {
        crate::keep_shape(&config, shape).expect("kept");
        assert_eq!(crate::shape(&config), shape);
    }
    // Beside the toolset and what is saved, which stay.
    assert_eq!((crate::toolset(&config), crate::saving(&config)), (Toolset::Promise, Keep::Own));
    // A word this version doesn't know reads as the default.
    let file = zyme_io::settings::beside(config.file(), crate::SLUG).expect("file");
    zyme_io::settings::store(&file, "canvas", Some(zyme_io::settings::Value::String("round".to_owned()))).expect("odd");
    assert_eq!(crate::shape(&config), Shape::Landscape);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_maker_s_name_is_made_safe_for_a_file_name() {
    use crate::join::file_safe;
    assert_eq!(file_safe("ann"), "ann");
    assert_eq!(file_safe("Ann Marie / 2"), "Ann-Marie-2");
    assert_eq!(file_safe("../.."), "player");
    assert_eq!(file_safe("zoë!"), "zoë");
}

/// A round of twelve over loopback, timed ([467]): found by its beacon,
/// joined at once, dealt, clocked alike on every machine, twelve pictures
/// handed in and shown to everyone, one player dropping mid-showing and one
/// joining late into the seat, and the results with every picture on every
/// machine. `rehearsal::run` checks each of those, and the clock's
/// tolerance and that the showing never waited out a picture's time.
#[test]
fn a_round_of_twelve_over_loopback() {
    let plan = crate::rehearsal::Plan::new(scratch("twelve"));
    let ran = crate::rehearsal::run(&plan);
    crate::rehearsal::clear(&plan);
    let report = ran.unwrap_or_else(|reason| panic!("the round of twelve failed: {reason}"));
    assert_eq!((report.players, report.joins.len()), (12, 12));
    assert!(report.clock_spread <= crate::rehearsal::CLOCK_TOLERANCE, "{report}");
    println!("{report}");
}
