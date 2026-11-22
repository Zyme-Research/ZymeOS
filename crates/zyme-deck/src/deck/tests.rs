//! The rules played with no window: sessions from seeds, and each card's
//! promise checked against the deck itself (which only these tests read).

use super::*;
use crate::text;

fn mod_card(id: &'static str) -> Card {
    Card { id, kind: Kind::Mod, variant: 1 }
}

fn coda() -> Card {
    Card { id: CODA, kind: Kind::Coda, variant: 1 }
}

fn grid() -> Vec<String> {
    (1..=OPENING_GRID).map(|n| format!("p{n}")).collect()
}

/// A house session past its opening pick (`stash`: one placed and one
/// stashed, or both placed), its placement ended.
fn picked(seed: u64, stash: bool) -> Session {
    let mut session = Session::house(seed);
    assert!(session.apply(Action::SetGrid(grid())));
    let (placed, stashed) =
        if stash { (vec!["p1".into()], vec!["p2".into()]) } else { (vec!["p1".into(), "p2".into()], vec![]) };
    assert!(session.apply(Action::ConfirmPick { placed, stashed }));
    assert!(session.apply(Action::EndPlacement));
    session
}

/// A working session whose deck is exactly `deck`, nothing stashed.
fn working(deck: Vec<Card>) -> Session {
    let mut session = picked(1, false);
    session.deck = deck;
    session
}

fn ids(deck: &[Card]) -> Vec<&'static str> {
    deck.iter().map(|card| card.id).collect()
}

/// Deal and commit one ordinary round.
fn round(session: &mut Session) -> Card {
    assert!(session.apply(Action::Deal));
    let card = session.current().expect("a card in hand");
    assert!(session.apply(Action::Commit));
    card
}

#[test]
fn the_house_deck_is_twenty_cards_and_the_pool_isnt_in_it() {
    let session = Session::house(7);
    assert_eq!(session.deck.len(), 20);
    assert!(session.deck.iter().all(|card| card.kind == Kind::Mod && cards::design(card.id).unwrap().copies > 0));
    let blur = session.remaining().into_iter().find(|count| count.id == "blur").unwrap();
    assert_eq!((blur.name, blur.count), ("Blur", 2));
    // Copies carry their own variant, for their own faces.
    let mut skims: Vec<u32> = session.deck.iter().filter(|card| card.id == "skim").map(|card| card.variant).collect();
    skims.sort_unstable();
    assert_eq!(skims, [1, 2]);
}

#[test]
fn a_seed_deals_the_same_deck_and_another_seed_a_different_one() {
    assert_eq!(Session::house(42).deck, Session::house(42).deck);
    assert_ne!(Session::house(42).deck, Session::house(43).deck);
}

#[test]
fn a_spec_drops_unknown_cards_and_falls_back_to_the_house_deck() {
    let line = |id: &str, copies| Line { id: id.into(), copies };
    let session = Session::new(&[line("etch", 3), line("rack", 2), line("blur", 0)], 1);
    assert_eq!(ids(&session.deck), ["etch"; 3]);
    assert_eq!(Session::new(&[line("rack", 2)], 1).deck.len(), 20);
    assert_eq!(Session::new(&[], 1).deck.len(), 20);
}

#[test]
fn the_pick_is_two_pictures_from_the_grid() {
    let mut session = Session::house(1);
    let pick = |placed: &[&str], stashed: &[&str]| Action::ConfirmPick {
        placed: placed.iter().map(|p| p.to_string()).collect(),
        stashed: stashed.iter().map(|p| p.to_string()).collect(),
    };
    session.apply(Action::SetGrid(grid()));
    assert!(!session.apply(pick(&["p1"], &[])), "one picture");
    assert!(!session.apply(pick(&["p1", "p2", "p3"], &[])), "three");
    assert!(!session.apply(pick(&[], &["p1", "p2"])), "two stashed");
    assert!(!session.apply(pick(&["p1"], &["elsewhere"])), "not in the grid");
    assert_eq!(session.phase(), Phase::OpeningPick);
    assert!(session.apply(pick(&["p1"], &["p2"])));
    assert_eq!(
        (session.phase(), session.to_place(), session.stash()),
        (Phase::Placement, &["p1".into()][..], &["p2".into()][..])
    );
    assert!(!session.apply(Action::SetGrid(grid())), "the grid is gone once picked");
}

#[test]
fn stashing_shuffles_stash_return_in_and_placing_both_doesnt() {
    let stashing = picked(3, true);
    assert_eq!(stashing.deck.iter().filter(|card| card.kind == Kind::Stash).count(), 1);
    assert!(stashing.remaining().iter().any(|count| count.id == STASH_RETURN), "set-knowledge is free");
    assert!(stashing.findable().iter().all(|count| count.id != STASH_RETURN), "but Searcher can't take it");
    let placing = picked(3, false);
    assert!(placing.deck.iter().all(|card| card.kind == Kind::Mod));
}

#[test]
fn stash_return_is_its_own_beat_and_costs_no_round() {
    let mut session = picked(1, true);
    session.deck = vec![Card { id: STASH_RETURN, kind: Kind::Stash, variant: 1 }, mod_card("blur")];
    assert!(session.apply(Action::Deal));
    assert_eq!(session.phase(), Phase::StashReturnNotice);
    assert_eq!(session.to_place(), ["p2"]);
    assert!(!session.apply(Action::Commit), "no round to commit");
    assert!(session.apply(Action::AckStashReturn));
    assert_eq!((session.phase(), session.current()), (Phase::StashReturn, None));
    assert!(session.apply(Action::EndPlacement));
    assert!(session.stash_returned() && session.stash().is_empty());
    assert_eq!(session.rounds_dealt(), 0);
    assert_eq!(round(&mut session).id, "blur");
    assert_eq!(session.rounds_dealt(), 1);
}

#[test]
fn the_stash_comes_home_early_late_or_never() {
    // Over many seeds, played to the end, all three happen.
    let (mut first, mut later, mut never) = (false, false, false);
    for seed in 0..300 {
        let mut session = picked(seed, true);
        let mut rounds_before = None;
        while session.phase() != Phase::Complete {
            match session.phase() {
                Phase::StashReturnNotice => {
                    rounds_before = Some(session.rounds_dealt());
                    session.apply(Action::AckStashReturn);
                }
                Phase::StashReturn => {
                    session.apply(Action::EndPlacement);
                }
                Phase::Working => {
                    session.apply(Action::Deal);
                    session.apply(Action::Commit);
                }
                Phase::CodaChoice => {
                    session.apply(Action::AcceptCoda);
                }
                phase => unreachable!("{phase:?} after the pick"),
            }
        }
        match rounds_before {
            Some(0) => first = true,
            Some(_) => later = true,
            None => never = true,
        }
    }
    assert!(first && later && never, "first {first}, later {later}, never {never}");
}

#[test]
fn the_codas_go_in_after_act_two_and_the_first_one_dealt_ends_the_piece() {
    // No Delay among them, so the Coda ends it at once.
    let mut session = working(["blur", "dust", "hue", "cure", "steep", "ghost", "stain"].map(mod_card).to_vec());
    assert_eq!(session.progress().as_deref(), Some("Act I · round 1 of 4"));
    for _ in 0..ACT_ONE_ROUNDS {
        round(&mut session);
    }
    assert_eq!(session.progress().as_deref(), Some("Act II · round 1 of 2"));
    round(&mut session);
    assert!(!session.codas_shuffled());
    assert!(session.deck.iter().all(|card| card.kind != Kind::Coda));
    round(&mut session);
    assert!(session.codas_shuffled());
    assert_eq!(session.progress().as_deref(), Some("late: the Coda is in the deck"));
    assert_eq!(session.deck.iter().filter(|card| card.kind == Kind::Coda).count(), CODAS);
    assert!(session.remaining().iter().all(|count| count.id != CODA), "the Coda never shows in what remains");

    session.deck.insert(0, coda());
    assert!(session.apply(Action::Deal));
    assert_eq!(session.phase(), Phase::Complete);
    assert_eq!(session.history().last(), Some(&Event::Coda));
    assert_eq!(session.spent().last().map(|spent| spent.id), Some(CODA));
    assert!(!session.apply(Action::Deal) && !session.apply(Action::Commit));
}

#[test]
fn a_deck_with_no_round_left_arms_the_codas_early() {
    let mut session = working(vec![mod_card("blur")]);
    round(&mut session);
    assert!(session.codas_shuffled());
    assert_eq!(ids(&session.deck), [CODA; CODAS]);
}

#[test]
fn nothing_deals_while_a_card_is_in_hand_and_nothing_commits_without_one() {
    let mut session = working(vec![mod_card("blur"), mod_card("dust")]);
    assert!(!session.apply(Action::Commit));
    assert!(session.apply(Action::Deal));
    assert!(!session.apply(Action::Deal));
    assert!(session.apply(Action::Commit));
}

#[test]
fn delay_makes_the_next_coda_a_choice_once() {
    let mut session = working(vec![mod_card("delay"), coda(), mod_card("blur"), mod_card("dust")]);
    session.codas_shuffled = true;
    assert_eq!(round(&mut session).id, "delay");
    assert!(session.delay_held());
    assert!(session.apply(Action::Deal));
    assert_eq!(session.phase(), Phase::CodaChoice);
    assert!(!session.history().contains(&Event::Coda), "nothing recorded until it's answered");
    assert!(session.apply(Action::DelayCoda));
    assert_eq!((session.phase(), session.delay_held(), session.current()), (Phase::Working, false, None));
    assert_eq!(session.deck.iter().filter(|card| card.kind == Kind::Coda).count(), 1, "back in the deck");
    assert_eq!(session.spent().last().map(|spent| spent.tag), Some(Some("set aside")));

    // The right is spent: the next Coda ends it at once.
    session.deck = vec![coda()];
    session.apply(Action::Deal);
    assert_eq!(session.phase(), Phase::Complete);
}

#[test]
fn a_coda_accepted_with_delay_held_ends_the_piece() {
    let mut session = working(vec![coda()]);
    session.delay_held = true;
    session.apply(Action::Deal);
    assert!(!session.apply(Action::Commit));
    assert!(session.apply(Action::AcceptCoda));
    assert_eq!(session.phase(), Phase::Complete);
    assert_eq!(session.history().last(), Some(&Event::Coda));
}

#[test]
fn searcher_takes_any_card_that_takes_a_round_and_nothing_else() {
    let stash = Card { id: STASH_RETURN, kind: Kind::Stash, variant: 1 };
    let mut session = working(vec![mod_card("searcher"), mod_card("blur"), stash, coda(), mod_card("cure")]);
    assert!(!session.apply(Action::PickFromDeck("cure".into())), "not without Searcher in hand");
    session.apply(Action::Deal);
    let findable: Vec<_> = session.findable().iter().map(|count| count.id).collect();
    assert_eq!(findable, ["blur", "cure"]);
    assert!(!session.apply(Action::PickFromDeck(CODA.into())));
    assert!(!session.apply(Action::PickFromDeck(STASH_RETURN.into())));
    assert!(session.apply(Action::PickFromDeck("cure".into())));
    assert_eq!(session.current().map(|card| card.id), Some("cure"));
    assert_eq!(ids(&session.deck), ["blur", STASH_RETURN, CODA]);
    session.apply(Action::Commit);
    let spent: Vec<_> = session.spent().iter().map(|spent| (spent.id, spent.tag)).collect();
    assert_eq!(spent, [("searcher", Some("searched")), ("cure", None)]);
}

#[test]
fn skim_keeps_the_top_card_for_the_next_deal() {
    let mut session = working(vec![mod_card("skim"), mod_card("hue"), mod_card("blur"), mod_card("dust")]);
    assert!(!session.apply(Action::Skim), "not without Skim in hand");
    session.apply(Action::Deal);
    assert!(!session.apply(Action::SkimKeep), "nothing turned up yet");
    assert!(session.apply(Action::Skim));
    assert_eq!(session.skim().and_then(|skim| skim.card).map(|card| card.id), Some("hue"));
    assert!(!session.apply(Action::Skim), "once a round");
    assert!(session.apply(Action::SkimKeep));
    assert!(!session.apply(Action::SkimBury), "one choice");
    session.apply(Action::Commit);
    assert_eq!(session.skim(), None);
    assert_eq!(round(&mut session).id, "hue");
}

#[test]
fn skim_buries_the_top_card_somewhere_at_random() {
    let mut places = std::collections::HashSet::new();
    for seed in 0..50 {
        let mut session = working(vec![mod_card("skim"), mod_card("hue"), mod_card("blur"), mod_card("dust")]);
        session.rng = fastrand::Rng::with_seed(seed);
        session.apply(Action::Deal);
        session.apply(Action::Skim);
        assert!(session.apply(Action::SkimBury));
        places.insert(session.deck.iter().position(|card| card.id == "hue").unwrap());
    }
    assert_eq!(places.len(), 3, "any of the three places, the top included");
}

#[test]
fn skim_sees_a_coda_on_top() {
    let mut session = working(vec![mod_card("skim"), coda()]);
    session.codas_shuffled = true;
    session.apply(Action::Deal);
    session.apply(Action::Skim);
    assert_eq!(session.skim().and_then(|skim| skim.card).map(|card| card.kind), Some(Kind::Coda));
}

#[test]
fn a_card_kept_on_top_stays_there_when_the_codas_go_in() {
    for seed in 0..50 {
        let mut session = working(vec![mod_card("skim"), mod_card("hue"), mod_card("blur"), mod_card("dust")]);
        session.rng = fastrand::Rng::with_seed(seed);
        session.rounds_dealt = ACT_ONE_ROUNDS + ACT_TWO_ROUNDS - 1;
        session.apply(Action::Deal);
        session.apply(Action::Skim);
        session.apply(Action::SkimKeep);
        session.apply(Action::Commit);
        assert!(session.codas_shuffled());
        assert_eq!(session.deck[0].id, "hue", "seed {seed}");
    }
}

#[test]
fn restart_deals_the_same_spec_afresh() {
    let mut session = Session::new(&[Line { id: "dust".into(), copies: 4 }], 9);
    session.apply(Action::SetGrid(grid()));
    assert!(session.apply(Action::Restart));
    assert_eq!((session.phase(), ids(&session.deck)), (Phase::OpeningPick, vec!["dust"; 4]));
    assert!(session.grid().is_empty());
}

/// A session played to its end the same way every time: the pick, then
/// deal and commit, Searcher taking the first card it may, Skim keeping,
/// every Coda accepted. Its record.
fn played(mut session: Session) -> Vec<Event> {
    assert!(session.apply(Action::SetGrid(grid())));
    assert!(session.apply(Action::ConfirmPick { placed: vec!["p1".into()], stashed: vec!["p2".into()] }));
    for _ in 0..500 {
        let acted = match session.phase() {
            Phase::Complete => return session.history().to_vec(),
            Phase::Placement | Phase::StashReturn => session.apply(Action::EndPlacement),
            Phase::StashReturnNotice => session.apply(Action::AckStashReturn),
            Phase::CodaChoice => session.apply(Action::AcceptCoda),
            Phase::OpeningPick => unreachable!("the pick was confirmed"),
            Phase::Working => match session.current().map(|card| card.id) {
                None => session.apply(Action::Deal),
                Some("searcher") => {
                    let first = session.findable().first().map(|count| count.id.to_owned());
                    first.is_some_and(|id| session.apply(Action::PickFromDeck(id))) || session.apply(Action::Commit)
                }
                Some("skim") if session.skim().is_none() => session.apply(Action::Skim),
                Some("skim") if session.skim().is_some_and(|skim| skim.choice.is_none() && skim.card.is_some()) => {
                    session.apply(Action::SkimKeep)
                }
                Some(_) => session.apply(Action::Commit),
            },
        };
        assert!(acted, "stuck in {:?}", session.phase());
    }
    panic!("the session didn't end");
}

/// A deck built in the editor ([357]): twelve cards, none of the house
/// deck's mix.
fn custom() -> Vec<Line> {
    let line = |id: &str, copies| Line { id: id.into(), copies };
    vec![line("ghost", 3), line("blur", 3), line("dust", 2), line("hue", 1), line("skim", 2), line("delay", 1)]
}

#[test]
fn a_custom_deck_deals_exactly_its_cards_and_plays_to_the_end() {
    let session = Session::new(&custom(), 5);
    assert_eq!(session.spec(), custom());
    let mut dealt = ids(&session.deck);
    dealt.sort_unstable();
    let mut built: Vec<&str> = custom()
        .iter()
        .flat_map(|line| std::iter::repeat_n(cards::design(&line.id).unwrap().id, line.copies as usize))
        .collect();
    built.sort_unstable();
    assert_eq!(dealt, built);
    // Its order is as private as the house deck's: what remains is counts.
    let ghost = session.remaining().into_iter().find(|count| count.id == "ghost").unwrap();
    assert_eq!(ghost.count, 3);
    for seed in 0..40 {
        let record = played(Session::new(&custom(), seed));
        assert_eq!(record.last(), Some(&Event::Coda), "seed {seed}");
        let spent = record.iter().filter_map(|event| match event {
            Event::Card(id) | Event::Searched(id) => Some(*id),
            _ => None,
        });
        for id in spent {
            assert!(
                id == STASH_RETURN || custom().iter().any(|line| line.id == id),
                "seed {seed}: {id} isn't in the deck"
            );
        }
    }
}

#[test]
fn a_custom_deck_is_replayed_by_its_seed() {
    assert_eq!(Session::new(&custom(), 21).deck, Session::new(&custom(), 21).deck);
    assert_ne!(Session::new(&custom(), 21).deck, Session::new(&custom(), 22).deck);
    assert_eq!(played(Session::new(&custom(), 21)), played(Session::new(&custom(), 21)));
    // Redealt from a house session, as the window does when the deck
    // editor's deck is chosen: the same seed, the same session again.
    let redealt = || {
        let mut session = Session::house(8);
        session.redeal(&custom());
        session
    };
    assert_eq!(redealt().spec(), custom());
    assert_eq!(redealt().deck, redealt().deck);
    assert_eq!(played(redealt()), played(redealt()));
    // And Start a new composition deals the same custom deck again.
    let mut again = redealt();
    assert!(again.apply(Action::Restart));
    assert_eq!(again.spec(), custom());
    assert_eq!(again.deck.len(), 12);
}

#[test]
fn an_illegal_spec_deals_only_what_the_rules_know() {
    // The cap and the floor are the editor's (`editor`), not the rules':
    // they run on any list, as Zyme Draw's reducer does. What they refuse
    // is a card they don't know, and a line with no copies.
    let line = |id: &str, copies| Line { id: id.into(), copies };
    let over_cap = Session::new(&[line("blur", 30)], 3);
    assert_eq!(over_cap.deck.len(), 30);
    let unknown = Session::new(&[line("rack", 3), line("coda", 2), line("stashReturn", 1), line("hue", 0)], 3);
    assert_eq!(unknown.deck.len(), 20, "nothing it knows: the house deck");
    assert_eq!(played(unknown).last(), Some(&Event::Coda));
}

#[test]
fn the_text_mode_plays_every_seed_to_the_end() {
    for seed in 0..500 {
        let out = text::play(seed);
        assert!(out.lines().last().unwrap().starts_with("Finished after"), "seed {seed}:\n{out}");
    }
    assert_eq!(text::play(11), text::play(11));
}
