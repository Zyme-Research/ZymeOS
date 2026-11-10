//! Promise's keys (`core/app-feel.md` §3.4): its table over the canvas's
//! dispatcher (`zyme_canvas::keys`), and the Keys sheet that lists what it
//! binds. Every key-down in the window comes here and goes through three
//! scopes, most specific first: an open panel (the Keys sheet, then
//! Settings), then the tool in hand and its gesture, then the window. The
//! first scope that acts on a key takes it; one that declines lets it fall
//! through.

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
}

/// What a key asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Taken, and nothing happens: the sheet swallowing a key.
    Swallow,
    OpenSheet,
    CloseSheet,
    CloseSettings,
    /// One of the canvas's own: back out, size, fit, the hand.
    Canvas(CanvasKey),
    Tool(Tool),
    /// Enter: the picture in hand committed to the ground.
    Commit,
    /// Delete (or Backspace): the picture in hand thrown away.
    ThrowAway,
    Import,
    Save,
    SaveAs,
}

/// What a key-down does here, or `None` for a key nothing takes.
pub fn dispatch(press: &KeyPress, context: Context) -> Option<Action> {
    let scopes: [Scope<Context, Action>; 3] = [panel, tool, window];
    keys::dispatch(press, &context, &scopes)
}

/// An open panel. The Keys sheet is modal: Esc closes it, and it swallows
/// every other key. Settings closes on Esc and lets the rest through.
fn panel(press: &KeyPress, context: &Context) -> Option<Action> {
    let escape = press.is(Key::Escape);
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
/// picture in hand and Delete (or Backspace) to throw it away, Mod + S, the
/// tool letters, Import, and `?` for the sheet. New has no key: it ends the
/// piece, so it's click only (§3.4). There's no Clip to canvas: the edge
/// crops at the commit.
fn window(press: &KeyPress, _: &Context) -> Option<Action> {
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
        let save = press.text.eq_ignore_ascii_case("s");
        return save.then_some(if press.shift { Action::SaveAs } else { Action::Save });
    }
    match press.text.as_str() {
        "?" => return Some(Action::OpenSheet),
        "i" => return Some(Action::Import),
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
    rows.extend(keys::sheet());
    rows.extend([
        row(&format!("{MOD}+S"), "Save, committing the picture in hand"),
        row(&format!("{MOD}+Shift+S"), "Save As"),
        row("Esc", "Close a panel, or abandon a press that hasn't marked"),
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
        assert_eq!(dispatch(&save_as, Context::default()), Some(Action::SaveAs));
        for text in ["v", "i", "0", "["] {
            let modded = KeyPress { command: true, ..press(text) };
            assert_eq!(dispatch(&modded, Context { brush: true, ..Context::default() }), None, "Mod + {text}");
        }
    }

    #[test]
    fn the_sheet_swallows_every_key_and_esc_closes_it() {
        let open = Context { sheet: true, settings: true, brush: true, pressing: true };
        for text in ["v", "i", "0", "[", " ", "?"] {
            assert_eq!(dispatch(&press(text), open), Some(Action::Swallow), "{text}");
        }
        let save = KeyPress { command: true, ..press("s") };
        assert_eq!(dispatch(&save, open), Some(Action::Swallow));
        assert_eq!(dispatch(&escape(), open), Some(Action::CloseSheet));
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
