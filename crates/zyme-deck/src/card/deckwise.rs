//! The cards that reach into the deck rather than the piece (Zyme Draw's
//! `searcher.jsx`, `skim.jsx`, `delay.jsx`), and the placeholder a card
//! with no behaviour yet gets. None of them touches the canvas, so their
//! commit flattens nothing; their deck actions go through their fence
//! (`Card::may`), and the rules still decide whether each is legal.

use super::{Body, Canvas, Card, Control, Ctx, Input, PAGE, Page, Picture, Reply};
use crate::cards;
use crate::deck::{Action, Session, SkimChoice};

/// A card's description, as the pool and the panel give it.
fn description(id: &str) -> &'static str {
    cards::design(id).map_or("", |design| design.description)
}

/// Searcher: look through what remains and take any card; it becomes this
/// round's card. Zyme Draw's `SearcherOverlay`: a page over the canvas,
/// the piece as it stands beside what's left, a card chosen, then taken on
/// the button or Enter. The panel only says what to do.
pub struct Searcher;

impl Card for Searcher {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        let Input::Choose { key: PAGE, option } = input else { return Reply::Nothing };
        match ctx.session.findable().get(option) {
            Some(count) => Reply::Deck(Action::PickFromDeck(count.id.to_owned())),
            None => Reply::Nothing,
        }
    }

    // Zyme Draw's `SearcherTools`.
    fn controls(&self, _canvas: &Canvas, session: &Session) -> Vec<Control> {
        vec![Control::Hint(
            if session.findable().is_empty() {
                "The deck was empty, so this round changes nothing. Draw to end it."
            } else {
                "Pick any card from the deck. It becomes this round's card."
            }
            .to_owned(),
        )]
    }

    // The findable cards only, as Zyme Draw's `findableCounts`: never the
    // Coda, and never the Stash Return, which isn't a round to take.
    fn page(&self, session: &Session) -> Option<Page> {
        let findable = session.findable();
        let (hint, body) = if findable.is_empty() {
            ("The deck is empty.".to_owned(), Body::Empty)
        } else {
            (description("searcher").to_owned(), Body::Cards(findable))
        };
        Some(Page {
            title: "Searcher",
            hint,
            body,
            foot: ["take one", "take it, or click again to put it back"],
            confirm: "Continue with chosen card",
        })
    }

    fn touches(&self) -> bool {
        false
    }

    // Until a card is taken it's this round's choice; the round can only
    // end without one when there's nothing to take.
    fn ready(&self, session: &Session) -> bool {
        session.findable().is_empty()
    }

    fn may(&self, action: &Action) -> bool {
        matches!(action, Action::PickFromDeck(_))
    }
}

/// Skim: turn the deck's top card over and keep it there for the next
/// deal or bury it.
pub struct Skim;

impl Card for Skim {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn update(&mut self, _ctx: Ctx, input: Input) -> Reply {
        match input {
            Input::Choose { key: "turn", .. } => Reply::Deck(Action::Skim),
            Input::Choose { key: "keep", .. } => Reply::Deck(Action::SkimKeep),
            Input::Choose { key: "bury", .. } => Reply::Deck(Action::SkimBury),
            _ => Reply::Nothing,
        }
    }

    fn controls(&self, _canvas: &Canvas, session: &Session) -> Vec<Control> {
        let hint = |text: &str| Control::Hint(text.to_owned());
        match session.skim() {
            // Zyme Draw's first panel: the card's description, then the turn.
            None => {
                vec![hint(description("skim")), Control::Button { key: "turn", label: "Turn the top card".to_owned() }]
            }
            Some(skim) if skim.card.is_none() => vec![hint("The deck is empty; there is nothing on top.")],
            Some(skim) => match skim.choice {
                None => vec![
                    hint("Keep it or bury it. You won't see what replaces it."),
                    Control::Button { key: "keep", label: "Keep it: the next deal".to_owned() },
                    Control::Button { key: "bury", label: "Bury it: somewhere back in the deck".to_owned() },
                ],
                Some(SkimChoice::Kept) => vec![hint("It waits on top. Draw to end the round.")],
                Some(SkimChoice::Buried) => {
                    vec![hint("Gone, somewhere back in the deck. The next deal is unknown. Draw to end the round.")]
                }
            },
        }
    }

    fn touches(&self) -> bool {
        false
    }

    fn ready(&self, session: &Session) -> bool {
        session.skim().is_some_and(|skim| skim.card.is_none() || skim.choice.is_some())
    }

    fn may(&self, action: &Action) -> bool {
        matches!(action, Action::Skim | Action::SkimKeep | Action::SkimBury)
    }

    // The turned card shows face up only while it's being decided on:
    // kept or buried, it goes face down again (Zyme Draw's
    // `skimDockCard`). Where Zyme Draw lays it on the deck, Deck lays it
    // large in the panel, the deck showing the next back ([456]).
    fn dock(&self, session: &Session) -> Option<crate::deck::Card> {
        session.skim().filter(|skim| skim.choice.is_none()).and_then(|skim| skim.card)
    }
}

/// Delay: a beat. The right it grants lives in the rules and pays off at
/// the Coda.
pub struct Delay;

impl Card for Delay {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        // Zyme Draw's: the description, then `toolSuffix`.
        vec![Control::Hint(format!(
            "{} Delay is now held: when the first Coda is dealt, you can set it aside once. Draw to end the round.",
            description("delay")
        ))]
    }

    fn touches(&self) -> bool {
        false
    }
}

/// A card the deck can deal whose behaviour isn't built yet: a round that
/// changes nothing, as Zyme Draw tolerates a missing registry entry.
pub struct Placeholder;

impl Card for Placeholder {
    fn begin(&mut self, _ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {}

    fn controls(&self, _canvas: &Canvas, _session: &Session) -> Vec<Control> {
        // Zyme Draw's `toolsPlaceholder`, word for word.
        vec![Control::Hint("(placeholder: this card's tools arrive in a later phase)".to_owned())]
    }

    fn touches(&self) -> bool {
        false
    }
}
