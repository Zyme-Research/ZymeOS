//! A whole session dealt in a terminal, with every choice made at random:
//! `zyme-deck --deal [SEED]` ([321]). It tries the rules before there's a
//! window, and shows what a seed deals. No pictures are read: the opening
//! grid is named, not drawn.

use std::fmt::Write;

use crate::cards;
use crate::deck::{Action, Kind, OPENING_GRID, Phase, Session};

/// Far more steps than any session takes; a guard against a rule that
/// never ends, which the tests would catch first.
const MOST_STEPS: usize = 1000;

/// The session `seed` deals, played to its end, as lines of text.
pub fn play(seed: u64) -> String {
    let mut session = Session::house(seed);
    // The choices have their own seed, so the same deck can be played two
    // ways in a test.
    let mut choose = fastrand::Rng::with_seed(seed ^ 0x5eed);
    let mut out = format!("Deck, seed {seed}: the house deck\n");

    let grid: Vec<String> = (1..=OPENING_GRID).map(|n| format!("picture-{n:02}")).collect();
    session.apply(Action::SetGrid(grid.clone()));
    let mut picks = grid.clone();
    choose.shuffle(&mut picks);
    let (placed, stashed) = if choose.u8(..4) == 0 {
        (vec![picks[0].clone(), picks[1].clone()], vec![])
    } else {
        (vec![picks[0].clone()], vec![picks[1].clone()])
    };
    match stashed.first() {
        Some(stash) => line(&mut out, format!("Opening pick: placed {}, stashed {stash}", placed[0])),
        None => line(&mut out, format!("Opening pick: placed {} and {}, nothing stashed", placed[0], placed[1])),
    }
    session.apply(Action::ConfirmPick { placed, stashed });

    for _ in 0..MOST_STEPS {
        match session.phase() {
            Phase::OpeningPick => unreachable!("the pick was confirmed"),
            Phase::Placement => {
                session.apply(Action::EndPlacement);
            }
            Phase::StashReturnNotice => {
                line(&mut out, format!("{}: {} comes back", cards::STASH_RETURN_NAME, session.stash().join(", ")));
                session.apply(Action::AckStashReturn);
            }
            Phase::StashReturn => {
                session.apply(Action::EndPlacement);
            }
            Phase::CodaChoice => {
                if choose.bool() {
                    line(&mut out, format!("{}: set aside with Delay", cards::CODA_NAME));
                    session.apply(Action::DelayCoda);
                } else {
                    line(&mut out, format!("{}: accepted, with Delay unspent", cards::CODA_NAME));
                    session.apply(Action::AcceptCoda);
                }
            }
            Phase::Complete => break,
            Phase::Working => round(&mut session, &mut choose, &mut out),
        }
    }

    let spent: Vec<&str> = session.spent().iter().map(|spent| cards::name(spent.id)).collect();
    line(&mut out, format!("Finished after {} rounds. Spent: {}", session.rounds_dealt(), spent.join(", ")));
    out
}

/// One deal, and the card worked and committed.
fn round(session: &mut Session, choose: &mut fastrand::Rng, out: &mut String) {
    let progress = session.progress().unwrap_or_default();
    if !session.apply(Action::Deal) {
        unreachable!("a working session always has a card to deal");
    }
    let Some(card) = session.current() else {
        // A Stash Return with nothing stashed: gone, no round.
        return;
    };
    match (card.kind, card.id) {
        (Kind::Coda, _) if session.phase() == Phase::Complete => {
            line(out, format!("{progress}: {}, and the piece is finished", card.name()));
            return;
        }
        (Kind::Stash | Kind::Coda, _) => return,
        (Kind::Mod, "searcher") => {
            let findable = session.findable();
            if findable.is_empty() {
                line(out, format!("{progress}: {}, with nothing left to take", card.name()));
            } else {
                let taken = findable[choose.usize(..findable.len())];
                session.apply(Action::PickFromDeck(taken.id.into()));
                line(out, format!("{progress}: {}, and took {}", card.name(), taken.name));
            }
        }
        (Kind::Mod, "skim") => {
            session.apply(Action::Skim);
            match session.skim().and_then(|skim| skim.card) {
                Some(top) if choose.bool() => {
                    session.apply(Action::SkimKeep);
                    line(out, format!("{progress}: {}, turned up {} and kept it on top", card.name(), top.name()));
                }
                Some(top) => {
                    session.apply(Action::SkimBury);
                    line(out, format!("{progress}: {}, turned up {} and buried it", card.name(), top.name()));
                }
                None => line(out, format!("{progress}: {}, and the deck is empty", card.name())),
            }
        }
        (Kind::Mod, _) => line(out, format!("{progress}: {}", card.name())),
    }
    session.apply(Action::Commit);
}

fn line(out: &mut String, text: String) {
    let _ = writeln!(out, "{text}");
}
