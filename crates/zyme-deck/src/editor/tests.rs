//! The deck editor's rules, with no window: the cap and the floor, the
//! stepper, the house deck, the saved decks in `deck.json`, and what Use
//! this deck hands the next session.

use std::fs;
use std::path::PathBuf;

use super::*;

/// A folder of its own under the temp dir, gone at the end, and Deck's
/// settings file in it.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!("zyme-deck-editor-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("scratch");
        Scratch(root)
    }

    fn settings(&self) -> PathBuf {
        self.0.join("deck.json")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn row(id: &str) -> usize {
    cards::DESIGNS.iter().position(|design| design.id == id).expect("a design")
}

fn copies(editor: &Editor, id: &str) -> u32 {
    editor.rows()[row(id)].copies
}

#[test]
fn it_opens_on_the_house_deck_and_using_it_unchanged_is_the_house_deck() {
    let editor = Editor::new(&Chosen::default(), Vec::new(), Vec::new());
    assert_eq!(editor.total(), 13);
    assert!(editor.legal());
    assert_eq!(editor.count_line(), "13 of 20 cards · minimum 12");
    assert_eq!(editor.count_note(), "");
    assert_eq!(editor.name, "", "the house deck's name isn't one to save under");
    // Nothing edited: the house deck, no spec, as Zyme Draw's null.
    assert_eq!(editor.chosen(), Some(Chosen::default()));
    assert_eq!(Chosen::default().line(), "House deck · 13 cards");
    assert_eq!(Chosen::default().lines(), registry::deck());
}

#[test]
fn the_pool_is_every_design_and_only_built_cards_can_be_added() {
    let mut editor = Editor::new(&Chosen::default(), Vec::new(), Vec::new());
    let rows = editor.rows();
    assert_eq!(rows.len(), cards::DESIGNS.len());
    assert_eq!(
        rows.iter().map(|row| row.id).collect::<Vec<_>>(),
        cards::DESIGNS.iter().map(|d| d.id).collect::<Vec<_>>()
    );
    let cure = &rows[row("cure")];
    assert!(cure.unavailable && !cure.can_add && cure.copies == 0);
    assert!(rows[row("skim")].deck_card && !rows[row("blur")].deck_card);
    editor.step(row("cure"), true);
    assert_eq!(copies(&editor, "cure"), 0, "a card Deck can't deal is never added");
    for _ in 0..5 {
        editor.step(row("ghost"), true);
    }
    assert_eq!(copies(&editor, "ghost"), MAX_COPIES);
    assert!(!editor.rows()[row("ghost")].can_add);
    for _ in 0..5 {
        editor.step(row("hue"), false);
    }
    assert_eq!(copies(&editor, "hue"), 0);
    assert!(!editor.rows()[row("hue")].can_remove);
}

#[test]
fn a_deck_outside_the_floor_and_the_cap_cant_be_saved_or_used() {
    let mut editor = Editor::new(&Chosen::default(), Vec::new(), Vec::new());
    editor.name = "lean".into();
    editor.step(row("ghost"), false);
    editor.step(row("stain"), false);
    assert_eq!(editor.total(), 11);
    assert!(!editor.legal() && !editor.can_save());
    assert_eq!(editor.count_note(), "Too few. Add cards to reach the minimum.");
    assert_eq!(editor.chosen(), None);
    for id in ["ghost", "stain", "hue", "searcher", "delay", "stamp", "blur", "dust", "skim"] {
        for _ in 0..3 {
            editor.step(row(id), true);
        }
    }
    assert_eq!(editor.total(), 27);
    assert_eq!(editor.count_note(), "Over the cap. Remove cards.");
    assert_eq!(editor.chosen(), None);
    let scratch = Scratch::new("illegal");
    editor.save(Some(&scratch.settings()));
    assert!(editor.decks.is_empty() && !scratch.settings().exists(), "nothing is saved");
    editor.house();
    assert_eq!(editor.total(), 13, "House deck is a starting point");
    assert_eq!(editor.name, "lean", "and keeps the name");
}

#[test]
fn a_deck_is_saved_loaded_replaced_and_deleted_in_the_settings_file() {
    let scratch = Scratch::new("saved");
    let file = scratch.settings();
    // Something else in the file stays.
    settings::store(&file, "faces", Some(Value::from("kept"))).expect("faces");
    let mut editor = Editor::new(&Chosen::default(), saved(Some(&file)), Vec::new());
    assert!(editor.decks.is_empty());
    editor.step(row("blur"), true);
    editor.name = "  soft  ".into();
    assert!(editor.can_save());
    editor.save(Some(&file));
    assert_eq!(editor.save_error, None);
    assert_eq!(editor.decks.len(), 1);
    assert_eq!(editor.decks[0].label(), "soft (14)");
    // Read back as the next run of Deck reads it.
    assert_eq!(saved(Some(&file)), editor.decks);
    assert_eq!(settings::read(&file).and_then(|s| s.get("faces").cloned()), Some(Value::from("kept")));

    // Saved again under the same name: replaced, not doubled.
    editor.step(row("dust"), true);
    editor.save(Some(&file));
    assert_eq!(saved(Some(&file)).len(), 1);
    assert_eq!(saved(Some(&file))[0].label(), "soft (15)");

    // A second deck, then the first loaded: its counts and its name.
    editor.house();
    editor.name = "house twin".into();
    editor.save(Some(&file));
    assert_eq!(editor.decks.iter().map(|deck| deck.name.as_str()).collect::<Vec<_>>(), ["soft", "house twin"]);
    editor.load(0);
    assert_eq!((editor.name.as_str(), editor.total(), copies(&editor, "dust")), ("soft", 15, 3));

    editor.delete(0, Some(&file));
    assert_eq!(saved(Some(&file)).iter().map(|deck| deck.name.as_str()).collect::<Vec<_>>(), ["house twin"]);
}

#[test]
fn a_save_with_nowhere_to_go_says_so() {
    let mut editor = Editor::new(&Chosen::default(), Vec::new(), Vec::new());
    editor.name = "anything".into();
    editor.save(None);
    assert_eq!(editor.save_error.as_deref(), Some("Could not save: there is no settings file"));
    assert!(editor.decks.is_empty());
}

#[test]
fn a_save_with_the_list_full_is_refused_and_says_so() {
    let scratch = Scratch::new("full");
    let file = scratch.settings();
    let mut editor = Editor::new(&Chosen::default(), Vec::new(), Vec::new());
    for at in 0..MOST_DECKS {
        editor.name = format!("deck {at}");
        editor.save(Some(&file));
    }
    assert_eq!((editor.decks.len(), editor.save_error.as_deref()), (MOST_DECKS, None));

    // A new name: refused and said, nothing stored or dropped, the deck
    // still in the room.
    editor.step(row("blur"), true);
    editor.name = "one more".into();
    editor.save(Some(&file));
    assert_eq!(editor.save_error.as_deref(), Some(FULL));
    let stored = saved(Some(&file));
    assert_eq!(stored.len(), MOST_DECKS);
    assert!(stored.iter().all(|deck| deck.name != "one more"));
    assert_eq!(stored[0].name, "deck 0", "no saved deck is dropped to make room");
    assert_eq!((editor.name.as_str(), editor.total()), ("one more", 14));

    // A name already saved still replaces its deck, the list no longer.
    editor.name = "deck 7".into();
    editor.save(Some(&file));
    assert_eq!(editor.save_error, None);
    let stored = saved(Some(&file));
    assert_eq!(stored.len(), MOST_DECKS);
    assert_eq!(stored.last().map(Saved::label).as_deref(), Some("deck 7 (14)"));

    // One deleted, the new deck goes in.
    editor.delete(0, Some(&file));
    editor.name = "one more".into();
    editor.save(Some(&file));
    assert_eq!(editor.save_error, None);
    assert_eq!(saved(Some(&file)).last().map(|deck| deck.name.as_str()), Some("one more"));
}

#[test]
fn the_stored_list_is_cleaned_as_zyme_draws_server_cleans_it() {
    let scratch = Scratch::new("clean");
    let file = scratch.settings();
    let long = "x".repeat(80);
    let raw = format!(
        r#"{{"decks": [
            {{"name": "  {long}  ", "cards": [{{"id": "blur", "copies": 12}}, {{"id": "dust", "copies": 0}}]}},
            {{"name": "", "cards": [{{"id": "blur", "copies": 2}}]}},
            {{"name": "empty", "cards": []}},
            {{"name": "odd", "cards": [{{"id": "rack", "copies": 2}}, {{"id": 4, "copies": 1}}]}}
        ]}}"#
    );
    fs::write(&file, raw).expect("file");
    let decks = saved(Some(&file));
    assert_eq!(decks.len(), 2);
    assert_eq!(decks[0].name.len(), 60);
    assert_eq!(decks[0].cards, [Line { id: "blur".into(), copies: 9 }]);
    // An id the pool doesn't know is kept; the rules drop it.
    assert_eq!(decks[1].cards, [Line { id: "rack".into(), copies: 2 }]);
}

#[test]
fn use_this_deck_hands_on_the_deck_built_under_its_name() {
    let mut editor = Editor::new(&Chosen::default(), Vec::new(), Vec::new());
    editor.step(row("hue"), true);
    let chosen = editor.chosen().expect("legal");
    assert_eq!(chosen.name, CUSTOM_DECK);
    assert_eq!(chosen.line(), "Custom deck · 14 cards");
    let spec = chosen.spec.clone().expect("a spec");
    // In the pool's order, Zyme Draw's.
    assert_eq!(
        spec.iter().map(|line| line.id.as_str()).collect::<Vec<_>>(),
        ["ghost", "stain", "stamp", "dust", "blur", "hue", "searcher", "skim", "delay"]
    );
    assert!(chosen.unbuilt().is_empty());
    editor.name = "warm".into();
    let named = editor.chosen().expect("legal");
    assert_eq!(named.name, "warm");
    // Opened again on it: its counts and its name.
    let again = Editor::new(&named, Vec::new(), Vec::new());
    assert_eq!((again.name.as_str(), again.total(), copies(&again, "hue")), ("warm", 14, 2));
    // Stepped back to the house deck's counts: the house deck again.
    let mut back = again;
    back.step(row("hue"), false);
    assert_eq!(back.chosen(), Some(Chosen::default()));
}

#[test]
fn a_deck_holding_an_unbuilt_card_is_turned_back_with_a_notice() {
    let held = Saved {
        name: "from elsewhere".into(),
        cards: vec![Line { id: "cure".into(), copies: 2 }, Line { id: "blur".into(), copies: 3 }],
    };
    let chosen = Chosen { name: held.name.clone(), spec: Some(held.cards.clone()) };
    assert_eq!(chosen.unbuilt(), ["cure"]);
    let mut editor = Editor::new(&chosen, vec![held], chosen.unbuilt());
    assert_eq!(copies(&editor, "cure"), 2, "loaded as it was saved");
    assert_eq!(editor.notice(), "This deck holds Cure, which this machine can't run. Take it out, then use the deck.");
    editor.step(row("cure"), false);
    editor.step(row("cure"), false);
    assert_eq!(editor.notice(), "", "it clears once the card is out");
}
