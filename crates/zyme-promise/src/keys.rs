//! Promise's keys (`core/app-feel.md` §3.4): its table over the canvas's
//! dispatcher (`zyme_canvas::keys`), and the Keys sheet that lists what it
//! binds. Every key-down in the window comes here and goes through three
//! scopes, most specific first: an open panel (the Keys sheet, then
//! Settings), then the tool in hand and its gesture, then the window. The
//! first scope that acts on a key takes it; one that declines lets it fall
//! through. The menu bar's items (`menus`) are these keys' actions, so
//! each shows its key; F10 opens it ([204], as Z's). An Image sheet
//! ([207]) is modal as the Keys sheet is: Enter applies it, Esc cancels it;
//! an ADJUST slider being dragged takes Esc first, to back out.

use slint::platform::Key;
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
    /// An ADJUST slider is being dragged ([207]), so Esc backs out of it.
    pub adjusting: bool,
    /// An Image sheet is open ([207]): Blur, Noise or Hue/Saturation over
    /// the whole canvas, previewed.
    pub effect_sheet: bool,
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
    /// Esc during an ADJUST slider's drag ([207]): the change backs out,
    /// and the release bakes nothing.
    BackOutAdjust,
    /// Enter in an Image sheet: its effect baked into the ground.
    ApplyEffect,
    /// Esc in an Image sheet: the ground as it was.
    CancelEffect,
    /// One of the canvas's own: back out, size, fit, the hand.
    Canvas(CanvasKey),
    Tool(Tool),
    /// Enter: the picture in hand committed to the ground.
    Commit,
    /// Delete (or Backspace): the picture in hand thrown away.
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
}

/// What a key-down does here, or `None` for a key nothing takes.
pub fn dispatch(press: &KeyPress, context: Context) -> Option<Action> {
    let scopes: [Scope<Context, Action>; 3] = [panel, tool, window];
    keys::dispatch(press, &context, &scopes)
}

/// An open panel. The Keys sheet is modal: Esc closes it, and it swallows
/// every other key. A tool row being dragged takes Esc, to cancel it, and
/// so does an ADJUST slider being dragged, to back out. An Image sheet is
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

/// The tool in hand: the canvas's Esc and size keys.
fn tool(press: &KeyPress, context: &Context) -> Option<Action> {
    keys::gesture(press, context.pressing, context.brush).map(Action::Canvas)
}

/// The window: the canvas's navigation keys and fit, Enter to commit the
/// picture in hand and Delete (or Backspace) to throw it away, Mod + S,
/// Mod + Shift + W for Export as PNG (Z's), the tool letters, Import, F10
/// for the menu bar, and `?` for the sheet. New has no key: it ends the
/// piece, so it's click only (§3.4). There's no Clip to canvas: the edge
/// crops at the commit. There's no Save As, so Mod + Shift + S does nothing.
fn window(press: &KeyPress, _: &Context) -> Option<Action> {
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
        return Some(Action::ThrowAway);
    }
    if press.command {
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
        _ => {}
    }
    Tool::ALL.into_iter().find(|tool| tool.key().to_lowercase() == press.text.as_str()).map(Action::Tool)
}

/// The Keys sheet: every binding, as the keys and what they do.
pub fn sheet() -> Vec<(String, String)> {
    let row = |keys: &str, what: &str| (keys.to_owned(), what.to_owned());
    let mut rows: Vec<(String, String)> = Tool::ALL.into_iter().map(|tool| row(tool.key(), tool.name())).collect();
    rows.push(row("I", "Import a picture, committing the one in hand"));
    rows.push(row("Enter", "Commit the picture in hand to the ground"));
    rows.push(row("Delete  Backspace", "Throw the picture in hand away"));
    rows.push(row("H", "Flip the picture in hand horizontal"));
    rows.push(row("Shift+H", "Flip the picture in hand vertical"));
    rows.extend(keys::sheet());
    rows.extend([
        row(&format!("{MOD}+S"), "Save, committing the picture in hand: asks for a name once, then in place"),
        row(&format!("{MOD}+Shift+W"), "Export as PNG, committing the picture in hand"),
        row(
            "Image ▸",
            "Blur, Noise or Hue/Saturation over the whole canvas: commits the picture in hand, then a sheet",
        ),
        row("Enter", "In an Image sheet: apply it, baked into the ground for good"),
        row("F10", "The menu bar"),
        row(
            "Esc",
            "Close a panel, cancel an Image sheet, back out of an ADJUST drag, or abandon a press that hasn't marked",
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
        for (letter, tool) in ["v", "b", "n", "e", "s", "w"].into_iter().zip(Tool::ALL) {
            assert_eq!(dispatch(&press(letter), Context::default()), Some(Action::Tool(tool)));
        }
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
        for text in ["v", "i", "s", " ", "?", "["] {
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
        for text in ["v", "i", "0", "["] {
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

    #[test]
    fn the_sheet_lists_every_tool() {
        let rows = sheet();
        for tool in Tool::ALL {
            assert!(rows.iter().any(|(keys, what)| keys == tool.key() && what == tool.name()), "{}", tool.name());
        }
    }
}
