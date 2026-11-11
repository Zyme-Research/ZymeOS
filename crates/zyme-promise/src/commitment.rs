//! The commitment line ([237]): the status strip names the last thing
//! Promise committed, in one quiet line the next commitment replaces
//! (`apps/promise.md` §7). Every line's wording is here, so they read
//! alike: a verb in the past tense first, then what it was done to, then
//! where it went. Brush strokes, moves and warps say nothing: a line per
//! gesture would be noise. A gesture backed out of with Esc commits
//! nothing, so it sets nothing.

use zyme_format::Adjust;

/// What a commitment was made to: the picture in hand, by its name, or
/// the ground.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Picture(String),
    Ground,
}

impl Target {
    fn name(&self) -> &str {
        match self {
            Target::Picture(name) => name,
            Target::Ground => "the ground",
        }
    }
}

/// One commitment, as the line names it.
#[derive(Debug, Clone, PartialEq)]
pub enum Commitment {
    /// An ADJUST push baked into `into` at its release (or early, by a
    /// commit); `within` a selection.
    Baked { push: Adjust, into: Target, within: bool },
    /// The picture in hand merged into the ground: Enter, and the commits
    /// Save, Export as PNG, Cut, an Image command, an import and a drop
    /// make on the way.
    Committed(String),
    /// Delete with nothing selected: the picture in hand thrown away.
    ThrownAway(String),
    /// Delete with a selection: what's selected cleared for good.
    Cleared(Target),
    /// Cut: what's selected lifted into hand, and from the picture in hand
    /// the rest committed.
    Cut(Target),
    /// An Image sheet's effect applied to the ground, by its title.
    Applied(&'static str),
    /// H or Shift + H: the picture in hand flipped.
    Flipped { name: String, across: bool },
    /// Cut out subject: everything of the picture in hand but its subject
    /// erased.
    CutOut(String),
    /// Save: the piece written, by its file name.
    Saved(String),
}

impl Commitment {
    /// The line the status strip shows.
    pub fn line(&self) -> String {
        match self {
            Commitment::Baked { push, into, within } => {
                let of = if *within { "what was selected of " } else { "" };
                format!("Baked {} into {of}{}.", pushes(*push), into.name())
            }
            Commitment::Committed(name) => format!("Committed {name} to the ground."),
            Commitment::ThrownAway(name) => format!("Threw away {name}."),
            Commitment::Cleared(target) => format!("Cleared what was selected of {}.", target.name()),
            Commitment::Cut(Target::Picture(name)) => {
                format!("Cut what was selected of {name} into hand, and committed the rest to the ground.")
            }
            Commitment::Cut(Target::Ground) => "Cut what was selected of the ground into hand.".to_owned(),
            Commitment::Applied(title) => format!("Applied {title} to the ground."),
            Commitment::Flipped { name, across } => {
                format!("Flipped {name} {}.", if *across { "horizontal" } else { "vertical" })
            }
            Commitment::CutOut(name) => format!("Cut out the subject of {name}, and erased the rest."),
            Commitment::Saved(file) => format!("Saved {file}."),
        }
    }
}

/// A push as its rows read it, in ADJUST's order: "Hue +12", or several
/// joined ("Hue +12, Contrast -4"). Whole units, as the strips push.
fn pushes(push: Adjust) -> String {
    let rows = [
        ("Hue", push.hue),
        ("Saturation", push.saturation),
        ("Lightness", push.lightness),
        ("Brightness", push.brightness),
        ("Contrast", push.contrast),
    ];
    let pushed: Vec<String> = rows
        .into_iter()
        .map(|(name, value)| (name, value.round() as i32))
        .filter(|&(_, value)| value != 0)
        .map(|(name, value)| format!("{name} {value:+}"))
        .collect();
    if pushed.is_empty() { "ADJUST".to_owned() } else { pushed.join(", ") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Target {
        Target::Picture("sunset".to_owned())
    }

    #[test]
    fn a_bake_names_the_push_and_where_it_went() {
        let hue = Adjust { hue: 12.0, ..Adjust::default() };
        let line = Commitment::Baked { push: hue, into: Target::Ground, within: false }.line();
        assert_eq!(line, "Baked Hue +12 into the ground.");
        let line = Commitment::Baked { push: hue, into: picture(), within: false }.line();
        assert_eq!(line, "Baked Hue +12 into sunset.");
        let contrast = Adjust { contrast: -4.0, ..Adjust::default() };
        let line = Commitment::Baked { push: contrast, into: picture(), within: true }.line();
        assert_eq!(line, "Baked Contrast -4 into what was selected of sunset.");
    }

    #[test]
    fn every_kind_reads_as_a_verb_then_what_it_was_done_to() {
        let lines = [
            (Commitment::Committed("sunset".to_owned()), "Committed sunset to the ground."),
            (Commitment::ThrownAway("sunset".to_owned()), "Threw away sunset."),
            (Commitment::Cleared(picture()), "Cleared what was selected of sunset."),
            (Commitment::Cleared(Target::Ground), "Cleared what was selected of the ground."),
            (
                Commitment::Cut(picture()),
                "Cut what was selected of sunset into hand, and committed the rest to the ground.",
            ),
            (Commitment::Cut(Target::Ground), "Cut what was selected of the ground into hand."),
            (Commitment::Applied("Blur"), "Applied Blur to the ground."),
            (Commitment::Flipped { name: "sunset".to_owned(), across: true }, "Flipped sunset horizontal."),
            (Commitment::Flipped { name: "sunset".to_owned(), across: false }, "Flipped sunset vertical."),
            (Commitment::CutOut("sunset".to_owned()), "Cut out the subject of sunset, and erased the rest."),
            (Commitment::Saved("untitled.zyme".to_owned()), "Saved untitled.zyme."),
        ];
        for (commitment, line) in lines {
            assert_eq!(commitment.line(), line);
        }
    }
}
