//! [440]: at the window's minimum size, a card's tools show whole above
//! the dock, with no scrolling, for every built card at its tallest.

use zyme_deck::deck::Session;
use zyme_deck::registry::BUILT;

use super::*;

/// The deck cards: their round is a choice or a page, never a brush.
const DECK_CARDS: [&str; 3] = ["searcher", "skim", "delay"];

/// A window from `window` with `id` in hand at its tallest: dealt first from
/// a deck of it and two reveal cards after, the opening's two placed, a
/// grid's pictures taken, and a mask brush's Erase in hand, so the brush
/// block shows. A deck card is drawn until it's in hand (Skim's top card
/// turned, Delay's token held). None if the deck never dealt it, or, for
/// Skim, never with a card left on top to turn: the seeds are tried in
/// turn until one does.
fn at_its_tallest(window: fn() -> App, id: &str) -> Option<(App, Rc<RefCell<Studio>>, Scratch)> {
    if id != "skim" {
        return dealt_at_its_tallest(window(), id, 440);
    }
    (440..480).filter_map(|seed| dealt_at_its_tallest(window(), id, seed)).find(|(app, _, _)| app.get_top_shown())
}

fn dealt_at_its_tallest(app: App, id: &str, seed: u64) -> Option<(App, Rc<RefCell<Studio>>, Scratch)> {
    let kit = kit();
    let (app, studio, scratch) = table_in(app, seed, &format!("room-{id}-{seed}"), kit);
    let lines: Vec<Line> =
        [(id, 1), ("blur", 1), ("dust", 1)].iter().map(|&(id, copies)| Line { id: id.to_owned(), copies }).collect();
    let work = {
        let mut s = studio.borrow_mut();
        s.session = Session::new(&lines, seed);
        s.start()
    };
    perform(&app, &studio, work);
    show(&app, &studio.borrow());
    place_both(&app);
    for _ in 0..8 {
        if studio.borrow().dealt().is_some_and(|card| card.id == id) {
            break;
        }
        app.invoke_deck_pressed();
    }
    if !studio.borrow().dealt().is_some_and(|card| card.id == id) {
        return None;
    }
    while app.get_grid_open() {
        app.invoke_tile_clicked(0);
        if !app.get_grid_ready() {
            app.invoke_tile_clicked(1);
        }
        app.invoke_grid_confirmed();
    }
    erase_in_hand(&app);
    turn_the_top_card(&app);
    Some((app, studio, scratch))
}

/// Skim's top card turned where Skim is in hand, so its face lies in the
/// panel ([456]).
fn turn_the_top_card(app: &App) {
    if let Some(turn) = app.get_controls().iter().position(|row| row.label == "Turn the top card") {
        app.invoke_control_chosen(turn as i32, 0);
    }
}

/// Erase in hand where the panel has a mask brush's mode row.
fn erase_in_hand(app: &App) {
    let masked = app.get_controls().iter().any(|row| row.kind == 2 && row.icons.iter().any(|icon| icon == "erase"));
    if masked {
        app.invoke_dispatch(KeyPress { text: "e".into(), ..KeyPress::default() });
    }
}

/// The room the tools have at the minimum size, and what they need.
/// The dock takes its small form as the window's height changes, so the
/// change is run before the panel is read.
fn room_at_minimum(app: &App) -> (f32, f32) {
    app.window().set_size(zyme_app::testing::minimum_size(app));
    slint::platform::update_timers_and_animations();
    assert_eq!(zyme_app::testing::minimum_size(app).height, 700.0, "the window's minimum height");
    (app.get_tools_room(), app.get_tools_height())
}

/// Done when (#765): every built card's tools, and the placement's with
/// its brush, fit above the dock at the window's minimum size, so the
/// tallest sets the answer; nothing is cut off there either.
#[test]
fn every_card_s_tools_fit_above_the_dock_at_the_minimum_size() {
    let (app, _studio, _scratch) = table_of(&[("blur", 1)], 440, "room-placement");
    place_both(&app);
    erase_in_hand(&app);
    assert_eq!(app.get_phase_title(), "PLACEMENT");
    let (room, needs) = room_at_minimum(&app);
    assert!(room >= needs, "the placement's tools need {needs} px and have {room}");
    zyme_app::testing::assert_fits_at_minimum(&app);
    for id in BUILT {
        let Some((app, _studio, _scratch)) = at_its_tallest(window, id) else {
            assert!(DECK_CARDS.contains(&id) && id != "skim", "{id} is dealt");
            continue;
        };
        let (room, needs) = room_at_minimum(&app);
        assert!(room >= needs, "{id}'s tools need {needs} px and have {room}");
        zyme_app::testing::assert_fits_at_minimum(&app);
        // Skim's turned card lies in the panel, the face giving way ([456]).
        if id == "skim" {
            let rows: Vec<String> = app.get_controls().iter().map(|row| row.label.to_string()).collect();
            assert!(app.get_top_shown(), "Skim's top card is turned: {rows:?} {}", app.get_deck_hint());
            println!("skim: {} px of room for its face and name at the minimum", app.get_turned_room());
        }
    }
}

/// The same on Qt, with its fonts: each card's need and room printed, and
/// the placement and a Blur round saved at the minimum size.
/// `ZYME_LOOK_SHOT=… QT_QPA_PLATFORM=offscreen cargo test -p zyme-deck -- --ignored tools_rendered_at_the_minimum_size --nocapture`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn tools_rendered_at_the_minimum_size() {
    let Ok(dir) = std::env::var("ZYME_LOOK_SHOT") else { return };
    zyme_app::init("zyme-deck").expect("Qt");
    let save_at = |app: &App, name: &str| {
        app.show().expect("show");
        for _ in 0..3 {
            slint::platform::update_timers_and_animations();
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let shot = app.window().take_snapshot().expect("snapshot");
        image::save_buffer(
            format!("{dir}/room-440-{name}.png"),
            shot.as_bytes(),
            shot.width(),
            shot.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("png");
        app.hide().expect("hide");
    };
    for id in std::iter::once("placement").chain(BUILT) {
        let dealt = if id == "placement" {
            let (app, studio, scratch) = table_in(App::new().expect("window"), 440, "room-placement", kit());
            place_both(&app);
            erase_in_hand(&app);
            Some((app, studio, scratch))
        } else {
            at_its_tallest(|| App::new().expect("window"), id)
        };
        let Some((app, _studio, _scratch)) = dealt else {
            println!("{id}: not dealt");
            continue;
        };
        // Skim's turned card in the panel at the window's own size too.
        if id == "skim" {
            app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
            save_at(&app, "skim-full");
        }
        let (room, needs) = room_at_minimum(&app);
        let minimum = zyme_app::testing::minimum_size(&app);
        println!("{id}: needs {needs}, room {room}, minimum {} × {}", minimum.width, minimum.height);
        if ["placement", "blur", "fracture", "skim"].contains(&id) {
            save_at(&app, id);
        }
    }
}
