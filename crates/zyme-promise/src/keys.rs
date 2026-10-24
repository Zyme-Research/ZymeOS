//! Promise's keys (`core/app-feel.md` §3.4): one dispatcher, and the Keys
//! sheet that lists what it binds, and Promise's own Shift (`ShiftKey`). Every key-down in the window comes here
//! and goes through three scopes, most specific first: an open panel (the
//! Keys sheet, then Settings), then the tool in hand and its gesture, then
//! the window. The first scope that acts on a key takes it; one that declines
//! lets it fall through. Key-ups aren't dispatched: they only drop the hand
//! (`camera::Hand`), which is safe whatever has the keys.
//!
//! Plain Rust over the window's `KeyPress`, so the whole table is testable;
//! it moves to `zyme-app` when a second app needs it.

use slint::platform::Key;

use crate::KeyPress;
use crate::camera::NavKey;
use crate::tools::Tool;

/// The name of Mod, the key Save is on: Cmd on macOS, Ctrl elsewhere. Slint
/// already reports Cmd as Control on macOS, so only the name differs.
pub const MOD: &str = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };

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
    /// abandon it (`Studio::abandonable`).
    pub pressing: bool,
}

/// What a key asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Taken, and nothing happens: the sheet swallowing a key, or a
    /// navigation key's repeat.
    Swallow,
    OpenSheet,
    CloseSheet,
    CloseSettings,
    /// Esc during a press that hasn't marked: abandon it.
    BackOut,
    /// The brush's size by this many screen pixels.
    Size(f32),
    Tool(Tool),
    Import,
    Fit,
    Save,
    SaveAs,
    /// A navigation key went down: the hand is out.
    Hand(NavKey),
}

/// The key `press` is, if it's the one key `key` names (Escape, Control).
fn is(press: &KeyPress, key: Key) -> bool {
    let mut chars = press.text.chars();
    chars.next() == Some(char::from(key)) && chars.next().is_none()
}

/// Whether Shift is held, kept by Promise from its own key events instead of
/// read from Slint's modifiers. Slint 1.18 tracks a modifier by the key's
/// logical text and forgets it only when the window loses focus, so a
/// release reported as another key leaves it held for good. That happens
/// under xkb's `shift:both_capslock_cancel`, where a Shift key has Caps Lock
/// at its second level and its release is read while Shift is still down:
/// Caps Lock, not Shift. So Shift or ShiftR goes down, Shift, ShiftR or Caps
/// Lock comes up, and losing focus lets go. It starts up.
///
/// Given up: Caps Lock's own key released while Shift is held lets go of
/// Shift too, and so does the second Shift of a pair (both read as Caps Lock
/// there); Slint names keys, not key positions, so they can't be told apart.
#[derive(Debug, Default)]
pub struct ShiftKey {
    held: bool,
}

impl ShiftKey {
    /// A key, by Slint's text, went down (`down`) or up.
    pub fn key(&mut self, text: &str, down: bool) {
        let named = |key: Key| {
            let mut chars = text.chars();
            chars.next() == Some(char::from(key)) && chars.next().is_none()
        };
        let shift = named(Key::Shift) || named(Key::ShiftR);
        if down && shift {
            self.held = true;
        } else if !down && (shift || named(Key::CapsLock)) {
            self.held = false;
        }
    }

    /// The window lost the keys: whatever was held went up elsewhere.
    pub fn lost(&mut self) {
        self.held = false;
    }

    pub fn held(&self) -> bool {
        self.held
    }
}

/// What a key-down does here, or `None` for a key nothing takes. A focused
/// text field gets every key, and an Alt combination never dispatches
/// (on macOS Option types characters).
pub fn dispatch(press: &KeyPress, context: Context) -> Option<Action> {
    if press.typing || press.alt {
        return None;
    }
    let scopes: [fn(&KeyPress, Context) -> Option<Action>; 3] = [panel, tool, window];
    scopes.into_iter().find_map(|scope| scope(press, context))
}

/// An open panel. The Keys sheet is modal: Esc closes it, and it swallows
/// every other key. Settings closes on Esc and lets the rest through.
fn panel(press: &KeyPress, context: Context) -> Option<Action> {
    let escape = is(press, Key::Escape);
    if context.sheet {
        return Some(if escape { Action::CloseSheet } else { Action::Swallow });
    }
    (context.settings && escape).then_some(Action::CloseSettings)
}

/// The tool in hand: Esc backs out of a press that hasn't marked, and a
/// brush's size keys, `[` / `]` ±5 and with Shift ±10. Slint has no physical
/// keys, so Shift's `{` and `}` are matched too.
fn tool(press: &KeyPress, context: Context) -> Option<Action> {
    if is(press, Key::Escape) {
        return context.pressing.then_some(Action::BackOut);
    }
    if !context.brush || press.command {
        return None;
    }
    let sign = match press.text.as_str() {
        "[" | "{" => -1.0,
        "]" | "}" => 1.0,
        _ => return None,
    };
    Some(Action::Size(sign * if press.shift { 10.0 } else { 5.0 }))
}

/// The window: the navigation keys, Mod + S, the tool letters, Import, fit,
/// and `?` for the sheet. New has no key: it ends the piece, so it's click
/// only (§3.4).
fn window(press: &KeyPress, _: Context) -> Option<Action> {
    // The navigation keys arm the hand on their way down; holding them
    // changes nothing until a drag.
    let nav = if press.text == " " {
        Some(NavKey::Space)
    } else if is(press, Key::Control) {
        Some(NavKey::Control)
    } else {
        None
    };
    if let Some(nav) = nav {
        return Some(if press.repeat { Action::Swallow } else { Action::Hand(nav) });
    }
    if press.command {
        let save = press.text.eq_ignore_ascii_case("s");
        return save.then_some(if press.shift { Action::SaveAs } else { Action::Save });
    }
    match press.text.as_str() {
        "?" => return Some(Action::OpenSheet),
        "i" => return Some(Action::Import),
        "0" => return Some(Action::Fit),
        _ => {}
    }
    Tool::ALL.into_iter().find(|tool| tool.key().to_lowercase() == press.text.as_str()).map(Action::Tool)
}

/// The Keys sheet: every binding, as the keys and what they do.
pub fn sheet() -> Vec<(String, String)> {
    let row = |keys: &str, what: &str| (keys.to_owned(), what.to_owned());
    let mut rows: Vec<(String, String)> = Tool::ALL.into_iter().map(|tool| row(tool.key(), tool.name())).collect();
    rows.extend([
        row("I", "Import a picture"),
        row("[  ]", "Brush size −5 / +5"),
        row("Shift + [  ]", "Brush size −10 / +10"),
        row("Shift + drag", "Resize the brush"),
        row("Space + drag", "Pan"),
        row(&format!("{MOD} + drag"), "Pan"),
        row(&format!("{MOD} + scroll"), "Zoom to the cursor"),
        row("0", "Fit the canvas"),
        row(&format!("{MOD}+S"), "Save"),
        row(&format!("{MOD}+Shift+S"), "Save As"),
        row("Esc", "Close a panel, or abandon a press that hasn't marked"),
        row("?", "These keys"),
    ]);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(dispatch(&press("0"), Context::default()), Some(Action::Fit));
        assert_eq!(dispatch(&press("?"), Context::default()), Some(Action::OpenSheet));
        assert_eq!(dispatch(&press("x"), Context::default()), None);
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
        assert_eq!(dispatch(&escape(), pressing), Some(Action::BackOut));
        assert_eq!(dispatch(&escape(), Context::default()), None, "otherwise nothing");
    }

    #[test]
    fn the_size_keys_need_a_brush() {
        let brush = Context { brush: true, ..Context::default() };
        assert_eq!(dispatch(&press("["), brush), Some(Action::Size(-5.0)));
        assert_eq!(dispatch(&press("]"), brush), Some(Action::Size(5.0)));
        assert_eq!(dispatch(&KeyPress { shift: true, ..press("{") }, brush), Some(Action::Size(-10.0)));
        assert_eq!(dispatch(&KeyPress { shift: true, ..press("}") }, brush), Some(Action::Size(10.0)));
        assert_eq!(dispatch(&press("]"), Context::default()), None);
    }

    #[test]
    fn the_navigation_keys_arm_once() {
        let control = press(&char::from(Key::Control).to_string());
        assert_eq!(dispatch(&press(" "), Context::default()), Some(Action::Hand(NavKey::Space)));
        assert_eq!(dispatch(&control, Context::default()), Some(Action::Hand(NavKey::Control)));
        let held = KeyPress { command: true, ..control };
        assert_eq!(dispatch(&held, Context::default()), Some(Action::Hand(NavKey::Control)), "Ctrl reports itself held");
        let repeat = KeyPress { repeat: true, ..press(" ") };
        assert_eq!(dispatch(&repeat, Context::default()), Some(Action::Swallow));
    }

    /// Shift's release can come as Caps Lock's (`shift:both_capslock_cancel`)
    /// and still lets go; losing focus lets go; nothing else moves it.
    #[test]
    fn shift_lets_go_on_its_own_caps_lock_release_and_on_focus_loss() {
        let name = |key: Key| char::from(key).to_string();
        let mut shift = ShiftKey::default();
        assert!(!shift.held(), "it starts up");
        shift.key(&name(Key::Shift), true);
        assert!(shift.held());
        shift.key("S", true);
        shift.key("S", false);
        shift.key(&name(Key::Control), false);
        assert!(shift.held(), "other keys leave it");
        shift.key(&name(Key::CapsLock), false);
        assert!(!shift.held(), "Caps Lock up is Shift up");
        shift.key(&name(Key::CapsLock), true);
        assert!(!shift.held(), "Caps Lock down isn't Shift");
        shift.key(&name(Key::ShiftR), true);
        assert!(shift.held());
        shift.key(&name(Key::ShiftR), false);
        assert!(!shift.held());
        shift.key(&name(Key::Shift), true);
        shift.lost();
        assert!(!shift.held(), "focus loss lets go");
    }

    #[test]
    fn the_sheet_lists_every_tool() {
        let rows = sheet();
        for tool in Tool::ALL {
            assert!(rows.iter().any(|(keys, what)| keys == tool.key() && what == tool.name()), "{}", tool.name());
        }
    }
}
