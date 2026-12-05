//! The recipe as the UI's cards, and edits from the cards back into it.
//! Card 0 is the source; card `n` is step `n - 1`. A combine step's card
//! carries its own source's settings after its mode.

use std::path::Path;

use slint::{ModelRc, SharedString, VecModel};

use crate::recipe::{Mode, NoiseKind, Op, Recipe, Source, VIGNETTE, new_seed};
use crate::render::{MAX_SCALE, MIN_SCALE};
use crate::{Card, Choice, Param};

fn param(label: &str, value: f32, minimum: f32, maximum: f32) -> Param {
    Param { label: label.into(), value, minimum, maximum, integer: false }
}

fn whole(label: &str, value: u32, minimum: u32, maximum: u32) -> Param {
    Param { integer: true, ..param(label, value as f32, minimum as f32, maximum as f32) }
}

/// A row of toggles, one of them selected.
fn choice<'a>(label: &str, options: impl IntoIterator<Item = &'a str>, selected: usize) -> Choice {
    let options: Vec<SharedString> = options.into_iter().map(SharedString::from).collect();
    Choice { label: label.into(), options: ModelRc::new(VecModel::from(options)), selected: selected as i32 }
}

fn source_params(source: &Source) -> Vec<Param> {
    match source {
        Source::Noise { scale, octaves, vignette, .. } => vec![
            param("scale", *scale, 4.0, 256.0),
            whole("octaves", *octaves, 1, 8),
            param("vignette", *vignette, 0.0, 1.0),
        ],
        Source::Shape { size, aspect, falloff } => {
            vec![
                param("size", *size, 0.05, 1.0),
                param("aspect", *aspect, 0.1, 4.0),
                param("falloff", *falloff, 0.0, 1.0),
            ]
        }
        Source::Image { vignette, scale, offset_x, offset_y, .. } => vec![
            param("scale", *scale, MIN_SCALE, MAX_SCALE),
            param("offset x", *offset_x, -0.5, 0.5),
            param("offset y", *offset_y, -0.5, 0.5),
            param("vignette", *vignette, 0.0, 1.0),
        ],
    }
}

fn set_source_param(source: &mut Source, index: usize, value: f32) {
    match (source, index) {
        (Source::Noise { scale, .. }, 0) => *scale = value,
        // The slider rounds integer settings, so this cast is exact.
        (Source::Noise { octaves, .. }, 1) => *octaves = value as u32,
        (Source::Noise { vignette, .. }, 2) => *vignette = value,
        (Source::Image { scale, .. }, 0) => *scale = value,
        (Source::Image { offset_x, .. }, 1) => *offset_x = value,
        (Source::Image { offset_y, .. }, 2) => *offset_y = value,
        (Source::Image { vignette, .. }, 3) => *vignette = value,
        (Source::Shape { size, .. }, 0) => *size = value,
        (Source::Shape { aspect, .. }, 1) => *aspect = value,
        (Source::Shape { falloff, .. }, 2) => *falloff = value,
        _ => {}
    }
}

fn source_choices(source: &Source) -> Vec<Choice> {
    let mut choices = vec![choice("source", Source::KINDS, source.kind())];
    if let Source::Noise { noise, .. } = source {
        let selected = NoiseKind::ALL.iter().position(|kind| kind == noise).unwrap_or_default();
        choices.push(choice("noise", NoiseKind::ALL.map(NoiseKind::name), selected));
    }
    choices
}

fn select_source(source: &mut Source, choice: usize, option: usize) {
    match (source, choice) {
        (source, 0) => {
            if let Some(new) = Source::of_kind(option).filter(|new| new.kind() != source.kind()) {
                *source = new;
            }
        }
        (Source::Noise { noise, .. }, 1) => {
            if let Some(kind) = NoiseKind::ALL.get(option) {
                *noise = *kind;
            }
        }
        _ => {}
    }
}

fn reroll_source(source: &mut Source) {
    if let Source::Noise { seed, .. } = source {
        *seed = new_seed();
    }
}

fn card(title: &str, removable: bool, params: Vec<Param>, choices: Vec<Choice>, source: Option<&Source>) -> Card {
    // Only the file's name: a pasted path isn't how files are chosen.
    let file = match source {
        Some(Source::Image { file, .. }) => {
            Some(Path::new(file).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default())
        }
        _ => None,
    };
    Card {
        title: title.to_uppercase().into(),
        removable,
        first: false,
        last: false,
        params: ModelRc::new(VecModel::from(params)),
        choices: ModelRc::new(VecModel::from(choices)),
        seeded: matches!(source, Some(Source::Noise { .. })),
        image: file.is_some(),
        file: SharedString::from(file.unwrap_or_default()),
    }
}

pub fn cards(recipe: &Recipe) -> Vec<Card> {
    let source = &recipe.source;
    let mut cards = vec![card("source", false, source_params(source), source_choices(source), Some(source))];
    for op in &recipe.steps {
        cards.push(match op {
            Op::Levels { black, white, gamma } => card(
                op.name(),
                true,
                vec![
                    param("black", *black, 0.0, 1.0),
                    param("white", *white, 0.0, 1.0),
                    param("gamma", *gamma, 0.1, 4.0),
                ],
                Vec::new(),
                None,
            ),
            Op::Threshold { level, softness } => card(
                op.name(),
                true,
                vec![param("level", *level, 0.0, 1.0), param("softness", *softness, 0.0, 1.0)],
                Vec::new(),
                None,
            ),
            Op::Blur { radius } => card(op.name(), true, vec![param("radius", *radius, 0.0, 64.0)], Vec::new(), None),
            Op::Invert => card(op.name(), true, Vec::new(), Vec::new(), None),
            Op::Warp { amount, scale, .. } => Card {
                seeded: true,
                ..card(
                    op.name(),
                    true,
                    vec![param("amount", *amount, 0.0, 128.0), param("scale", *scale, 4.0, 256.0)],
                    Vec::new(),
                    None,
                )
            },
            Op::Combine { mode, source } => {
                let selected = Mode::ALL.iter().position(|m| m == mode).unwrap_or_default();
                let mut choices = vec![choice("mode", Mode::ALL.map(Mode::name), selected)];
                choices.extend(source_choices(source));
                card(op.name(), true, source_params(source), choices, Some(source))
            }
        });
    }
    let last = cards.len() - 1;
    for (index, card) in cards.iter_mut().enumerate() {
        card.first = index == 1;
        card.last = index == last;
    }
    cards
}

/// The source a card edits: the recipe's own, or a combine step's.
fn source_mut(recipe: &mut Recipe, card: usize) -> Option<&mut Source> {
    match card {
        0 => Some(&mut recipe.source),
        n => match recipe.steps.get_mut(n - 1) {
            Some(Op::Combine { source, .. }) => Some(source),
            _ => None,
        },
    }
}

pub fn set_param(recipe: &mut Recipe, card: usize, index: usize, value: f32) {
    if card == 0 {
        return set_source_param(&mut recipe.source, index, value);
    }
    match (recipe.steps.get_mut(card - 1), index) {
        (Some(Op::Levels { black, .. }), 0) => *black = value,
        (Some(Op::Levels { white, .. }), 1) => *white = value,
        (Some(Op::Levels { gamma, .. }), 2) => *gamma = value,
        (Some(Op::Threshold { level, .. }), 0) => *level = value,
        (Some(Op::Threshold { softness, .. }), 1) => *softness = value,
        (Some(Op::Blur { radius }), 0) => *radius = value,
        (Some(Op::Warp { amount, .. }), 0) => *amount = value,
        (Some(Op::Warp { scale, .. }), 1) => *scale = value,
        (Some(Op::Combine { source, .. }), index) => set_source_param(source, index, value),
        _ => {}
    }
}

pub fn select(recipe: &mut Recipe, card: usize, choice: usize, option: usize) {
    if card == 0 {
        return select_source(&mut recipe.source, choice, option);
    }
    match (recipe.steps.get_mut(card - 1), choice) {
        (Some(Op::Combine { mode, .. }), 0) => {
            if let Some(new) = Mode::ALL.get(option) {
                *mode = *new;
            }
        }
        // After the mode come the combine source's own choices.
        (Some(Op::Combine { source, .. }), choice) => select_source(source, choice - 1, option),
        _ => {}
    }
}

pub fn reroll(recipe: &mut Recipe, card: usize) {
    if let Some(Op::Warp { seed, .. }) = card.checked_sub(1).and_then(|step| recipe.steps.get_mut(step)) {
        *seed = new_seed();
    } else if let Some(source) = source_mut(recipe, card) {
        reroll_source(source);
    }
}

/// A picture chosen for a card, or dropped on the window (card 0). A card
/// whose source is noise or a shape takes it as an image source in their
/// place; the picture comes in unscaled and centred, the old one's framing
/// meaning nothing for it. On a stack with no steps yet a threshold is
/// added, so it shows as a cutout.
pub fn set_file(recipe: &mut Recipe, card: usize, path: &Path) {
    let Some(source) = source_mut(recipe, card) else { return };
    let vignette = match source {
        Source::Image { vignette, .. } => *vignette,
        _ => VIGNETTE,
    };
    *source = Source::Image { file: path.display().to_string(), vignette, scale: 1.0, offset_x: 0.0, offset_y: 0.0 };
    if recipe.steps.is_empty() {
        recipe.steps.push(Op::cutout());
    }
}

pub fn remove(recipe: &mut Recipe, card: usize) {
    if card >= 1 && card <= recipe.steps.len() {
        recipe.steps.remove(card - 1);
    }
}

/// Moves a step up (`-1`) or down (`1`) the stack. The source stays on top.
pub fn shift(recipe: &mut Recipe, card: usize, by: i32) {
    let Some(from) = card.checked_sub(1) else { return };
    let Some(to) = from.checked_add_signed(by as isize) else { return };
    if from < recipe.steps.len() && to < recipe.steps.len() {
        recipe.steps.swap(from, to);
    }
}
