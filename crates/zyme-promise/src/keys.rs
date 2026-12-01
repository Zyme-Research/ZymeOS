//! Promise's keys (`core/app-feel.md` §3.4): its table over the canvas's
//! dispatcher (`zyme_canvas::keys`), and the Keys sheet that lists what it
//! binds. Every key-down in the window comes here and goes through three
//! scopes, most specific first: an open panel (the Keys sheet, then
//! Settings), then the tool in hand and its gesture, then the window. The
//! first scope that acts on a key takes it; one that declines lets it fall
//! through. The menu bar's items (`menus`) are these keys' actions, so
//! each shows its key; F10 opens it ([204], as Z's). An Image sheet
//! ([207]) is modal as the Keys sheet is: Enter applies it, Esc cancels it;
//! an ADJUST strip being pushed ([236]) takes Esc first, to back out.
//!
//! Select ([208]) brings Z's selection keys, less what Promise doesn't
//! have: Q (Shift + Q) for its kinds, Mod + A, Mod + D, Mod + Shift + D,
//! Mod + Shift + I and Shift + F6 (the feather sheet, modal), Enter and
//! Backspace for a polygon or magnetic lasso being clicked, Delete clearing
//! what's selected (with nothing selected it throws the picture in hand
//! away, Z's and Photoshop's rule), Mod + X cutting it into hand and Mod +
//! Shift + O cutting out the subject. Mod + V pastes a picture copied in
//! Files ([250]). No Mod + C or Mod + J.
//!
//! Export picture as PNG ([224]) is Z's Export layer as PNG and its key,
//! Mod + Alt + Shift + W: Promise's one Alt key, as it is Z's.
//!
//! Shape ([225]) is Z's U, and Enter with a shape placed commits it to the
//! selection (Shift adds, Mod subtracts, both intersect), Z's `keys::place`.
//! Enter means two things, kept apart by scope as Z keeps them: a placed
//! shape is the tool's, so the tool scope takes Enter for it before the
//! window's Enter, which commits the picture in hand, is reached; one
//! press never does both. With nothing placed Enter commits, as before.

use slint::platform::Key;
use zyme_canvas::SelectKey;
use zyme_canvas::keys::{self, CanvasKey, KeyPress, MOD, Scope};

use crate::tools::Tool;

/// What the dispatcher is told about the window when a key goes down.
#[derive(Default, Clone, Copy)]
pub struct Context {
    /// The Keys sheet is open.
    pub sheet: bool,
    /// The Settings panel is open.
    pub settings: bool,
    /// The tool in hand is a brush, so it has a size.
    pub brush: bool,
    /// A press is under way that hasn't marked anything yet, so Esc can
    /// abandon it (`Canvas::abandonable`).
    pub pressing: bool,
    /// A tool row in the settings' TOOLBAR list is being dragged, so Esc
    /// cancels it.
    pub dragging: bool,
    /// An ADJUST strip is being pushed ([207], [236]), so Esc backs out of it.
    pub adjusting: bool,
    /// An Image sheet is open ([207]): Blur, Noise or Hue/Saturation over
    /// the whole canvas, previewed.
    pub effect_sheet: bool,
    /// The feather sheet is open ([208], Select ▸ Feather…).
    pub feather_sheet: bool,
    /// New's size sheet is open ([223], Z's): its fields take their own
    /// keys, Esc closes it, and it swallows the rest.
    pub size_sheet: bool,
    /// A polygon or magnetic lasso is being clicked (`Canvas::tracing`),
    /// so Enter closes it; and it has corners or anchors to take off
    /// (`Canvas::anchoring`), so Backspace takes the last one.
    pub tracing: bool,
    pub anchoring: bool,
    /// Something is selected, so Delete clears it rather than throwing the
    /// picture in hand away.
    pub selected: bool,
    /// A shape is placed with Shape ([225], `Canvas::placed`), so Enter
    /// commits it to the selection, not the picture to the ground.
    pub placed: bool,
}

/// What a key asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Taken, and nothing happens: the sheet swallowing a key.
    Swallow,
    OpenSheet,
    CloseSheet,
    CloseSettings,
    /// F10: the menu bar, opened from the keyboard ([204], Z's [121]).
    MenuBar,
    /// Esc during a tool row's drag in the settings: it lands nowhere.
    CancelDrag,
    /// Esc during an ADJUST strip's push ([207]): the change backs out,
    /// and the release bakes nothing.
    BackOutAdjust,
    /// Enter in an Image sheet: its effect baked into the ground.
    ApplyEffect,
    /// Esc in an Image sheet: the ground as it was.
    CancelEffect,
    /// Esc in the feather sheet.
    CloseFeatherSheet,
    /// Esc in New's size sheet ([223]): no new piece.
    CloseSizeSheet,
    /// One of the canvas's own: back out, size, fit, the hand.
    Canvas(CanvasKey),
    Tool(Tool),
    /// Q, Shift + Q: Select at its kind last used, or with Select in hand
    /// the next kind (`back`: the previous), as Z's ([166]).
    Select {
        back: bool,
    },
    /// Mod + X: what's selected cut out as the new picture in hand, the
    /// one there committed without it ([208]).
    Cut,
    /// Mod + V: the pictures copied in Files or on the desktop, in hand at
    /// the view's centre as a drop there ([250]).
    Paste,
    /// Mod + Shift + O: the picture in hand's subject kept, the rest
    /// erased for good ([208]).
    CutOut,
    /// Enter: the picture in hand committed to the ground.
    Commit,
    /// Delete (or Backspace) with nothing selected: the picture in hand
    /// thrown away. With a selection Delete clears it
    /// (`Canvas(Select(Delete))`).
    ThrowAway,
    /// H, Shift + H: the picture in hand flipped left for right
    /// (`across`) or top for bottom, as Z's ([206]).
    Flip {
        across: bool,
    },
    Import,
    /// Save: commits, asks once for a name, then saves in place. There's
    /// no Save As (`apps/promise.md` §2): a piece is never reopened.
    Save,
    /// Export as PNG: the picture in hand committed, then the canvas
    /// flattened into the output folder, as Z's ([127]).
    Export,
    /// Export picture as PNG ([224], Z's Export layer as PNG): what's
    /// selected of the picture in hand, or all of it, trimmed, into the
    /// output folder. It stays in hand.
    ExportPicture,
}

/// What a key-down does here, or `None` for a key nothing takes.
pub fn dispatch(press: &KeyPress, context: Context) -> Option<Action> {
    // The shared dispatcher declines every Alt key (§3.4); the one Promise
    // has, Z's, is taken here, after the panels, which swallow it as any
    // other.
    if press.alt && !press.typing {
        return panel(press, &context).or_else(|| alt(press));
    }
    let scopes: [Scope<Context, Action>; 3] = [panel, tool, window];
    keys::dispatch(press, &context, &scopes)
}

/// An open panel. New's size sheet is modal ([223], Z's): Esc closes it,
/// and it swallows every other key. The Keys sheet is modal: Esc closes it, and it swallows
/// every other key. A tool row being dragged takes Esc, to cancel it, and
/// so does an ADJUST strip being pushed, to back out. An Image sheet is
/// modal too: Enter applies, Esc cancels, and it swallows the rest.
/// Settings closes on Esc and lets the rest through.
fn panel(press: &KeyPress, context: &Context) -> Option<Action> {
    let escape = press.is(Key::Escape);
    if context.dragging && escape {
        return Some(Action::CancelDrag);
    }
    if context.adjusting && escape {
        return Some(Action::BackOutAdjust);
    }
    if context.size_sheet {
        return Some(if escape { Action::CloseSizeSheet } else { Action::Swallow });
    }
    if context.feather_sheet {
        return Some(if escape { Action::CloseFeatherSheet } else { Action::Swallow });
    }
    if context.effect_sheet {
        return Some(if escape {
            Action::CancelEffect
        } else if press.is(Key::Return) {
            Action::ApplyEffect
        } else {
            Action::Swallow
        });
    }
    if context.sheet {
        return Some(if escape { Action::CloseSheet } else { Action::Swallow });
    }
    (context.settings && escape).then_some(Action::CloseSettings)
}

/// Promise's Alt keys, Z's: Mod + Alt + Shift + W for Export picture as
/// PNG ([224]).
fn alt(press: &KeyPress) -> Option<Action> {
    (press.command && press.shift && press.text.eq_ignore_ascii_case("w")).then_some(Action::ExportPicture)
}

/// The tool in hand: the canvas's Esc and size keys, Enter closing a
/// polygon or magnetic lasso, Backspace taking its last corner or anchor
/// off, and Enter (with Shift or Mod) committing a placed shape to the
/// selection ([225], Z's): taken here, so it never reaches the window's
/// Enter, which commits the picture in hand.
fn tool(press: &KeyPress, context: &Context) -> Option<Action> {
    keys::gesture(press, context.pressing, context.brush)
        .or_else(|| keys::outline(press, context.tracing))
        .or_else(|| keys::anchors(press, context.anchoring))
        .or_else(|| keys::place(press, context.placed))
        .map(Action::Canvas)
}

/// The window: the canvas's navigation keys and fit, Enter to commit the
/// picture in hand and Delete (or Backspace) to clear what's selected or,
/// with nothing selected, throw the picture away, the selection's keys
/// (`selection`), Mod + X to cut into hand, Mod + Shift + O to cut out the
/// subject, Q for Select, Mod + S,
/// Mod + Shift + W for Export as PNG (Z's), the tool letters, Import, F10
/// for the menu bar, and `?` for the sheet. New has no key: it ends the
/// piece, so it's click only (§3.4). There's no Clip to canvas: the edge
/// crops at the commit. There's no Save As, so Mod + Shift + S does nothing.
fn window(press: &KeyPress, context: &Context) -> Option<Action> {
    if press.is(Key::F10) && !press.command {
        return Some(Action::MenuBar);
    }
    if let Some(key) = keys::navigation(press) {
        return Some(Action::Canvas(key));
    }
    if press.is(Key::Return) {
        return Some(Action::Commit);
    }
    if press.is(Key::Delete) || press.is(Key::Backspace) {
        if press.command || press.shift {
            return None;
        }
        return Some(if context.selected {
            Action::Canvas(CanvasKey::Select(SelectKey::Delete))
        } else {
            Action::ThrowAway
        });
    }
    if let Some(key) = selection(press) {
        return Some(Action::Canvas(CanvasKey::Select(key)));
    }
    if press.command {
        if press.text.eq_ignore_ascii_case("x") {
            return (!press.shift).then_some(Action::Cut);
        }
        if press.text.eq_ignore_ascii_case("v") {
            return (!press.shift).then_some(Action::Paste);
        }
        if press.text.eq_ignore_ascii_case("o") {
            return press.shift.then_some(Action::CutOut);
        }
        if press.text.eq_ignore_ascii_case("w") {
            return press.shift.then_some(Action::Export);
        }
        let save = press.text.eq_ignore_ascii_case("s") && !press.shift;
        return save.then_some(Action::Save);
    }
    match press.text.as_str() {
        "?" => return Some(Action::OpenSheet),
        "i" => return Some(Action::Import),
        "h" | "H" => return Some(Action::Flip { across: !press.shift }),
        "q" | "Q" => return Some(Action::Select { back: press.shift }),
        _ => {}
    }
    Tool::ALL
        .into_iter()
        .filter(|tool| tool.member().is_none())
        .find(|tool| tool.key().to_lowercase() == press.text.as_str())
        .map(Action::Tool)
}

/// The selection's keys Promise has, Z's (`keys::selection`) less Mod + J
/// and Mod + Shift + J: there's no Copy to new layer or Cut to new layer
/// (`apps/promise.md` §2). Delete is `window`'s, which knows whether
/// anything is selected.
fn selection(press: &KeyPress) -> Option<SelectKey> {
    match keys::selection(press) {
        Some(CanvasKey::Select(SelectKey::Copy | SelectKey::Cut | SelectKey::Delete)) | None => None,
        Some(CanvasKey::Select(key)) => Some(key),
        Some(_) => None,
    }
}

/// The Keys sheet: every binding, as the keys and what they do.
pub fn sheet() -> Vec<(String, String)> {
    let row = |keys: &str, what: &str| (keys.to_owned(), what.to_owned());
    let mut rows: Vec<(String, String)> = Tool::ALL.into_iter().map(|tool| row(tool.key(), tool.name())).collect();
    rows.push(row("Shift+Q", "Select: the previous kind (Q again: the next)"));
    rows.push(row("I", "Import a picture, committing the one in hand"));
    rows.push(row("Enter", "Commit the picture in hand to the ground"));
    rows.push(row(
        "Delete  Backspace",
        "Clear what's selected, or with nothing selected throw the picture in hand away",
    ));
    rows.push(row(&format!("{MOD}+X"), "Cut what's selected into hand, committing the rest of the one there"));
    rows.push(row(&format!("{MOD}+V"), "Paste a picture copied in Files, committing the one in hand"));
    rows.push(row(&format!("{MOD}+Shift+O"), "Cut out subject: the rest of the picture in hand erased for good"));
    rows.extend([
        row(&format!("{MOD}+A"), "Select all"),
        row(&format!("{MOD}+D  {MOD}+Shift+A"), "Deselect"),
        row(&format!("{MOD}+Shift+D"), "Reselect what was deselected"),
        row(&format!("{MOD}+Shift+I"), "Invert the selection"),
        row("Shift+F6", "Feather the selection"),
    ]);
    rows.extend(keys::outline_sheet());
    rows.extend(keys::shape_sheet());
    rows.push(row("H", "Flip the picture in hand horizontal"));
    rows.push(row("Shift+H", "Flip the picture in hand vertical"));
    rows.extend(keys::sheet());
    rows.extend([
        row(&format!("{MOD}+S"), "Save, committing the picture in hand: asks for a name once, then in place"),
        row(&format!("{MOD}+Shift+W"), "Export as PNG, committing the picture in hand"),
        row(
            &format!("{MOD}+Alt+Shift+W"),
            "Export picture as PNG: what's selected of the picture in hand, or all of it, trimmed; it stays in hand",
        ),
        row(&format!("{MOD}+drag"), "With Move, on the picture in hand: drag it out as a PNG; it stays in hand"),
        row(
            "Image ▸",
            "Blur, Dust or Hue/Saturation over the whole canvas: commits the picture in hand, then a sheet",
        ),
        row("Enter", "In an Image sheet: apply it, baked into the ground for good"),
        row("F10", "The menu bar"),
        row("Right-click", "A tool's Show documentation, or the canvas's Paste"),
        row(
            "Esc",
            "Close a panel, cancel an Image sheet, back out of an ADJUST drag, drop a placed shape, or abandon a press that hasn't marked",
        ),
        row("?", "These keys"),
    ]);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use zyme_canvas::camera::NavKey;

    fn press(text: &str) -> KeyPress {
        KeyPress { text: text.into(), ..KeyPress::default() }
    }

    fn escape() -> KeyPress {
        press(&char::from(Key::Escape).to_string())
    }

    #[test]
    fn the_tool_letters_are_promises_own() {
        for (letter, tool) in ["v", "b", "d", "e", "s", "g"].into_iter().zip(Tool::ALL) {
            assert_eq!(dispatch(&press(letter), Context::default()), Some(Action::Tool(tool)));
        }
        // Gwarp on G and Dust on D, Deck's names ([470]); W and N are free.
        for free in ["w", "n"] {
            assert_eq!(dispatch(&press(free), Context::default()), None, "{free} is free");
        }
        let rows = sheet();
        assert!(rows.iter().any(|(keys, what)| keys == "G" && what == "Gwarp"));
        assert!(rows.iter().any(|(keys, what)| keys == "D" && what == "Dust"));
        assert!(rows.iter().any(|(keys, what)| keys == "S" && what == "Smieer"));
        assert_eq!(dispatch(&press("i"), Context::default()), Some(Action::Import));
        assert_eq!(dispatch(&press("0"), Context::default()), Some(Action::Canvas(CanvasKey::Fit)));
        assert_eq!(dispatch(&press("?"), Context::default()), Some(Action::OpenSheet));
        assert_eq!(dispatch(&press("x"), Context::default()), None);
    }

    /// Enter commits and Delete or Backspace throws the picture in hand
    /// away, with any tool; the sheet swallows them. C no longer clips:
    /// the edge crops at the commit.
    #[test]
    fn enter_commits_and_delete_throws_away() {
        let key = |key: Key| press(&char::from(key).to_string());
        let brush = Context { brush: true, ..Context::default() };
        assert_eq!(dispatch(&key(Key::Return), brush), Some(Action::Commit));
        for delete in [Key::Delete, Key::Backspace] {
            assert_eq!(dispatch(&key(delete), Context::default()), Some(Action::ThrowAway));
        }
        assert_eq!(dispatch(&key(Key::Return), Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
        assert_eq!(dispatch(&press("c"), Context::default()), None);
        assert!(sheet().iter().any(|(keys, _)| keys == "Enter"));
        assert!(!sheet().iter().any(|(keys, _)| keys == "C"));
    }

    #[test]
    fn alt_and_a_text_field_never_dispatch() {
        for text in ["v", "i", "s", " ", "?", "[", "w"] {
            let alt = KeyPress { alt: true, ..press(text) };
            assert_eq!(dispatch(&alt, Context { brush: true, ..Context::default() }), None, "Alt + {text}");
            let typing = KeyPress { typing: true, ..press(text) };
            assert_eq!(dispatch(&typing, Context { brush: true, ..Context::default() }), None, "typing {text}");
        }
        let typing = KeyPress { typing: true, ..escape() };
        assert_eq!(dispatch(&typing, Context { sheet: true, ..Context::default() }), None);
    }

    #[test]
    fn mod_s_saves_and_other_mod_keys_fall_through() {
        let save = KeyPress { command: true, ..press("s") };
        assert_eq!(dispatch(&save, Context::default()), Some(Action::Save));
        let save_as = KeyPress { command: true, shift: true, ..press("S") };
        assert_eq!(dispatch(&save_as, Context::default()), None, "no Save As");
        let export = KeyPress { command: true, shift: true, ..press("W") };
        assert_eq!(dispatch(&export, Context::default()), Some(Action::Export));
        let plain = KeyPress { command: true, ..press("w") };
        assert_eq!(dispatch(&plain, Context::default()), None);
        assert!(!sheet().iter().any(|(_, what)| what == "Save As"));
        // Export picture as PNG ([224]): Z's Export layer as PNG key, the
        // Keys sheet swallowing it as any other.
        let picture = KeyPress { alt: true, ..export.clone() };
        assert_eq!(dispatch(&picture, Context::default()), Some(Action::ExportPicture));
        assert_eq!(dispatch(&picture, Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
        assert_eq!(dispatch(&KeyPress { alt: true, command: true, ..press("w") }, Context::default()), None);
        assert!(
            sheet()
                .iter()
                .any(|(keys, what)| *keys == format!("{MOD}+Alt+Shift+W") && what.starts_with("Export picture"))
        );
        let paste = KeyPress { command: true, ..press("v") };
        assert_eq!(dispatch(&paste, Context::default()), Some(Action::Paste), "a picture copied in Files");
        assert_eq!(dispatch(&KeyPress { shift: true, ..paste }, Context::default()), None);
        for text in ["i", "0", "["] {
            let modded = KeyPress { command: true, ..press(text) };
            assert_eq!(dispatch(&modded, Context { brush: true, ..Context::default() }), None, "Mod + {text}");
        }
    }

    #[test]
    fn the_sheet_swallows_every_key_and_esc_closes_it() {
        let open = Context { sheet: true, settings: true, brush: true, pressing: true, ..Context::default() };
        for text in ["v", "i", "0", "[", " ", "?"] {
            assert_eq!(dispatch(&press(text), open), Some(Action::Swallow), "{text}");
        }
        let save = KeyPress { command: true, ..press("s") };
        assert_eq!(dispatch(&save, open), Some(Action::Swallow));
        assert_eq!(dispatch(&escape(), open), Some(Action::CloseSheet));
    }

    /// F10 opens the menu bar ([204]); a tool row's drag takes Esc first.
    #[test]
    fn f10_opens_the_menus_and_esc_cancels_a_drag() {
        let f10 = press(&char::from(Key::F10).to_string());
        assert_eq!(dispatch(&f10, Context::default()), Some(Action::MenuBar));
        assert_eq!(dispatch(&f10, Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
        let dragging = Context { settings: true, dragging: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), dragging), Some(Action::CancelDrag));
        assert!(sheet().iter().any(|(keys, _)| keys == "F10"));
    }

    /// An Image sheet ([207]) is modal: Enter applies, Esc cancels, the
    /// rest is swallowed. An ADJUST drag takes Esc before anything else.
    #[test]
    fn an_image_sheet_takes_enter_and_esc_and_an_adjust_drag_takes_esc() {
        let sheet = Context { effect_sheet: true, brush: true, ..Context::default() };
        let enter = press(&char::from(Key::Return).to_string());
        assert_eq!(dispatch(&enter, sheet), Some(Action::ApplyEffect));
        assert_eq!(dispatch(&escape(), sheet), Some(Action::CancelEffect));
        for text in ["v", "i", "0", "[", "h", "?"] {
            assert_eq!(dispatch(&press(text), sheet), Some(Action::Swallow), "{text}");
        }
        let adjusting = Context { adjusting: true, pressing: true, settings: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), adjusting), Some(Action::BackOutAdjust));
        assert_eq!(dispatch(&press("b"), adjusting), Some(Action::Tool(Tool::Blur)), "only Esc");
        assert!(super::sheet().iter().any(|(keys, _)| keys == "Image ▸"));
    }

    #[test]
    fn esc_backs_out_one_level() {
        let settings = Context { settings: true, pressing: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), settings), Some(Action::CloseSettings), "the panel first");
        // Settings isn't modal: the rest falls through it.
        assert_eq!(dispatch(&press("b"), settings), Some(Action::Tool(Tool::Blur)));
        let pressing = Context { pressing: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), pressing), Some(Action::Canvas(CanvasKey::BackOut)));
        assert_eq!(dispatch(&escape(), Context::default()), None, "otherwise nothing");
    }

    #[test]
    fn the_size_keys_need_a_brush() {
        let brush = Context { brush: true, ..Context::default() };
        let size = |step| Some(Action::Canvas(CanvasKey::Size(step)));
        assert_eq!(dispatch(&press("["), brush), size(-5.0));
        assert_eq!(dispatch(&press("]"), brush), size(5.0));
        assert_eq!(dispatch(&KeyPress { shift: true, ..press("{") }, brush), size(-10.0));
        assert_eq!(dispatch(&KeyPress { shift: true, ..press("}") }, brush), size(10.0));
        assert_eq!(dispatch(&press("]"), Context::default()), None);
    }

    #[test]
    fn the_navigation_keys_arm_once() {
        let hand = |key| Some(Action::Canvas(CanvasKey::Hand(key)));
        let control = press(&char::from(Key::Control).to_string());
        assert_eq!(dispatch(&press(" "), Context::default()), hand(NavKey::Space));
        assert_eq!(dispatch(&control, Context::default()), hand(NavKey::Control));
        let held = KeyPress { command: true, ..control };
        assert_eq!(dispatch(&held, Context::default()), hand(NavKey::Control), "Ctrl reports itself held");
        let repeat = KeyPress { repeat: true, ..press(" ") };
        assert_eq!(dispatch(&repeat, Context::default()), Some(Action::Canvas(CanvasKey::Swallow)));
    }

    /// Select's keys ([208]): Q for its kinds, Z's selection keys less
    /// Mod + J, Delete clearing what's selected (with nothing selected it
    /// throws the picture away), Mod + X cutting into hand, Mod + Shift + O
    /// cutting out the subject; Enter and Backspace close and unanchor a
    /// lasso being clicked; the feather sheet is modal. No Copy; Mod + V
    /// pastes only what Files copied ([250]).
    #[test]
    fn selects_keys_are_zs_less_the_copies() {
        let select = |key| Some(Action::Canvas(CanvasKey::Select(key)));
        let modded = |text: &str, shift| KeyPress { command: true, shift, ..press(text) };
        assert_eq!(dispatch(&press("q"), Context::default()), Some(Action::Select { back: false }));
        let shift_q = KeyPress { shift: true, ..press("Q") };
        assert_eq!(dispatch(&shift_q, Context::default()), Some(Action::Select { back: true }));
        assert_eq!(dispatch(&modded("a", false), Context::default()), select(SelectKey::All));
        assert_eq!(dispatch(&modded("d", false), Context::default()), select(SelectKey::Deselect));
        assert_eq!(dispatch(&modded("D", true), Context::default()), select(SelectKey::Reselect));
        assert_eq!(dispatch(&modded("I", true), Context::default()), select(SelectKey::Invert));
        let f6 = KeyPress { shift: true, ..press(&char::from(Key::F6).to_string()) };
        assert_eq!(dispatch(&f6, Context::default()), select(SelectKey::Feather));
        for gone in [modded("j", false), modded("J", true), modded("c", false)] {
            assert_eq!(dispatch(&gone, Context::default()), None, "{}", gone.text);
        }
        assert_eq!(dispatch(&modded("x", false), Context::default()), Some(Action::Cut));
        assert_eq!(dispatch(&modded("O", true), Context::default()), Some(Action::CutOut));
        let delete = press(&char::from(Key::Delete).to_string());
        let selected = Context { selected: true, ..Context::default() };
        assert_eq!(dispatch(&delete, selected), select(SelectKey::Delete));
        assert_eq!(dispatch(&delete, Context::default()), Some(Action::ThrowAway));
        let enter = press(&char::from(Key::Return).to_string());
        let tracing = Context { tracing: true, anchoring: true, selected: true, ..Context::default() };
        assert_eq!(dispatch(&enter, tracing), Some(Action::Canvas(CanvasKey::Close)));
        let backspace = press(&char::from(Key::Backspace).to_string());
        assert_eq!(dispatch(&backspace, tracing), Some(Action::Canvas(CanvasKey::Unanchor)));
        let feather = Context { feather_sheet: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), feather), Some(Action::CloseFeatherSheet));
        assert_eq!(dispatch(&press("b"), feather), Some(Action::Swallow));
        let rows = sheet();
        for keys in ["Q", "Shift+Q", "Shift+F6", &format!("{MOD}+X"), &format!("{MOD}+Shift+O")] {
            assert!(rows.iter().any(|(each, _)| each == keys), "{keys}");
        }
        assert!(!rows.iter().any(|(each, _)| each == &format!("{MOD}+J")));
    }

    /// Shape ([225]): U takes it up; with a shape placed Enter commits it to
    /// the selection as the modifiers say and never the picture in hand,
    /// which Enter commits again once nothing is placed.
    #[test]
    fn enter_commits_a_placed_shape_before_the_picture() {
        assert_eq!(dispatch(&press("u"), Context::default()), Some(Action::Tool(Tool::Shape)));
        let enter = press(&char::from(Key::Return).to_string());
        let placed = Context { placed: true, pressing: true, ..Context::default() };
        let place = |how| Some(Action::Canvas(CanvasKey::Place(how)));
        assert_eq!(dispatch(&enter, placed), place(zyme_canvas::Combine::Replace));
        assert_eq!(dispatch(&KeyPress { shift: true, ..enter.clone() }, placed), place(zyme_canvas::Combine::Add));
        assert_eq!(
            dispatch(&KeyPress { command: true, ..enter.clone() }, placed),
            place(zyme_canvas::Combine::Subtract)
        );
        assert_eq!(dispatch(&escape(), placed), Some(Action::Canvas(CanvasKey::BackOut)), "Esc drops it");
        assert_eq!(dispatch(&enter, Context::default()), Some(Action::Commit));
        assert_eq!(
            dispatch(&enter, Context { placed: true, sheet: true, ..Context::default() }),
            Some(Action::Swallow)
        );
        let rows = sheet();
        assert!(rows.iter().any(|(keys, what)| keys == "U" && what == "Shape"));
        assert!(rows.iter().any(|(keys, _)| keys == "Shift+Enter"));
    }

    /// New's size sheet is modal ([223]): Esc closes it, and every other
    /// key, Enter and a tool's letter among them, is swallowed.
    #[test]
    fn the_size_sheet_is_modal() {
        let open = Context { size_sheet: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), open), Some(Action::CloseSizeSheet));
        assert_eq!(dispatch(&press("b"), open), Some(Action::Swallow));
        assert_eq!(dispatch(&press(&char::from(Key::Return).to_string()), open), Some(Action::Swallow));
        let save = KeyPress { text: "s".into(), command: true, ..KeyPress::default() };
        assert_eq!(dispatch(&save, open), Some(Action::Swallow));
    }

    #[test]
    fn the_sheet_lists_every_tool() {
        let rows = sheet();
        for tool in Tool::ALL {
            assert!(rows.iter().any(|(keys, what)| keys == tool.key() && what == tool.name()), "{}", tool.name());
        }
    }
}
