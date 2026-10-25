//! The key dispatcher's machinery (`core/app-feel.md` §3.4) and Shift from
//! winit. Every key-down in an app's window goes through one dispatcher: a
//! list of scopes, most specific first (an open panel, then the tool in hand
//! and its gesture, then the window). The first scope that acts on a key
//! takes it; one that declines lets it fall through. The app writes its
//! scopes and its table; the canvas gives it the two scopes every canvas has
//! (`gesture`, `navigation`) and what they ask for (`CanvasKey`, which
//! `Canvas::key` does). Key-ups aren't dispatched: they only drop the hand
//! (`camera::Hand`), which is safe whatever has the keys.
//!
//! Plain Rust over a plain `KeyPress`, so a whole table is testable.

use slint::platform::Key;
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};

use crate::camera::NavKey;

/// The name of Mod, the key Save is on: Cmd on macOS, Ctrl elsewhere. Slint
/// already reports Cmd as Control on macOS, so only the name differs.
pub const MOD: &str = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };

/// A key-down as the dispatcher sees it: the app's `.slint` builds its own
/// struct of these fields from Slint's event and hands it over.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct KeyPress {
    pub text: String,
    /// Mod: Slint reports Cmd as Control on macOS.
    pub command: bool,
    /// Shift, from `ShiftKey`: never Slint's, which can stick.
    pub shift: bool,
    pub alt: bool,
    pub repeat: bool,
    /// A text field inside has the keys.
    pub typing: bool,
}

impl KeyPress {
    /// It's the one key `key` names (Escape, Control).
    pub fn is(&self, key: Key) -> bool {
        let mut chars = self.text.chars();
        chars.next() == Some(char::from(key)) && chars.next().is_none()
    }
}

/// One scope of a dispatcher: what it makes of a key, given what the app
/// tells it about the window (`C`), or `None` to let the key fall through.
pub type Scope<C, A> = fn(&KeyPress, &C) -> Option<A>;

/// What a key-down does, through `scopes` in order, or `None` for a key
/// nothing takes. A focused text field gets every key, and an Alt
/// combination never dispatches (on macOS Option types characters).
pub fn dispatch<C, A>(press: &KeyPress, context: &C, scopes: &[Scope<C, A>]) -> Option<A> {
    if press.typing || press.alt {
        return None;
    }
    scopes.iter().find_map(|scope| scope(press, context))
}

/// What a key asks of the canvas itself (`Canvas::key`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CanvasKey {
    /// Taken, and nothing happens: a navigation key's repeat.
    Swallow,
    /// Esc during a press that hasn't marked: abandon it.
    BackOut,
    /// The brush's size by this many screen pixels.
    Size(f32),
    /// Fit the canvas to the view.
    Fit,
    /// A navigation key went down: the hand is out.
    Hand(NavKey),
    /// Undo the last step, or redo the last undone (`Canvas::undo`), with
    /// undo on.
    Undo,
    Redo,
}

/// The tool in hand: Esc backs out of a press that hasn't marked
/// (`pressing`, `Canvas::abandonable`), and a brush's size keys, `[` / `]`
/// ±5 and with Shift ±10. Slint has no physical keys, so Shift's `{` and `}`
/// are matched too.
pub fn gesture(press: &KeyPress, pressing: bool, brush: bool) -> Option<CanvasKey> {
    if press.is(Key::Escape) {
        return pressing.then_some(CanvasKey::BackOut);
    }
    if !brush || press.command {
        return None;
    }
    let sign = match press.text.as_str() {
        "[" | "{" => -1.0,
        "]" | "}" => 1.0,
        _ => return None,
    };
    Some(CanvasKey::Size(sign * if press.shift { 10.0 } else { 5.0 }))
}

/// The window's canvas keys: the navigation keys arm the hand on their way
/// down (holding them changes nothing until a drag), and `0` fits. Mod + `0`
/// falls through.
pub fn navigation(press: &KeyPress) -> Option<CanvasKey> {
    let nav = if press.text == " " {
        Some(NavKey::Space)
    } else if press.is(Key::Control) {
        Some(NavKey::Control)
    } else {
        None
    };
    if let Some(nav) = nav {
        return Some(if press.repeat { CanvasKey::Swallow } else { CanvasKey::Hand(nav) });
    }
    (!press.command && press.text == "0").then_some(CanvasKey::Fit)
}

/// Undo and redo, Mod + Z and Mod + Shift + Z, for an app that turns undo
/// on to put in its window's scope. Slint reports Shift + Z as `Z`.
pub fn history(press: &KeyPress) -> Option<CanvasKey> {
    (press.command && press.text.eq_ignore_ascii_case("z")).then_some(if press.shift { CanvasKey::Redo } else { CanvasKey::Undo })
}

/// The Keys sheet's rows for undo and redo, for an app that binds them.
pub fn history_sheet() -> Vec<(String, String)> {
    vec![(format!("{MOD}+Z"), "Undo".to_owned()), (format!("{MOD}+Shift+Z"), "Redo".to_owned())]
}

/// The Keys sheet's rows for what the canvas binds, for an app's sheet to
/// list after its own.
pub fn sheet() -> Vec<(String, String)> {
    let row = |keys: &str, what: &str| (keys.to_owned(), what.to_owned());
    vec![
        row("[  ]", "Brush size −5 / +5"),
        row("Shift + [  ]", "Brush size −10 / +10"),
        row("Shift + drag", "Resize the brush"),
        row("Drag a handle", "Resize the layer (Move)"),
        row("Shift + corner", "Resize it, keeping its shape"),
        row("Space + drag", "Pan"),
        row(&format!("{MOD} + drag"), "Pan"),
        row(&format!("{MOD} + scroll"), "Zoom to the cursor"),
        row("0", "Fit the canvas"),
    ]
}

/// Whether Shift is held, from winit's own modifier state, never from
/// Slint's. Slint 1.18 tracks a modifier from key events alone and forgets it
/// only when the window loses focus. Under xkb's `shift:both_capslock_cancel`
/// a Shift key's release doesn't translate into any Slint key at all (a key
/// logger on the author's machine saw Shift go down and never come up), so
/// Slint's `modifiers.shift` sticks after the first Shift. winit's
/// `ModifiersChanged`, which comes from the compositor's modifier state,
/// reports every release (`follow_winit_shift`). Losing focus lets go too.
/// It starts up.
#[derive(Debug, Default)]
pub struct ShiftKey {
    held: bool,
}

impl ShiftKey {
    /// winit reported the modifiers: Shift is `held` or not.
    pub fn set(&mut self, held: bool) {
        self.held = held;
    }

    /// The window lost the keys: whatever was held went up elsewhere.
    pub fn lost(&mut self) {
        self.held = false;
    }

    pub fn held(&self) -> bool {
        self.held
    }
}

/// Calls `shift` with whether Shift is held every time winit reports the
/// modifiers on `window`: the one place the canvas reaches past Slint, to
/// winit through Slint's unstable `unstable-winit-030` API, so a Slint
/// upgrade may need it adjusted. An app on the winit backend calls it once,
/// and feeds `ShiftKey::set` from it.
pub fn follow_winit_shift(window: &slint::Window, mut shift: impl FnMut(bool) + 'static) {
    window.on_winit_window_event(move |_, event| {
        if let WindowEvent::ModifiersChanged(modifiers) = event {
            shift(modifiers.state().shift_key());
        }
        EventResult::Propagate
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(text: &str) -> KeyPress {
        KeyPress { text: text.into(), ..KeyPress::default() }
    }

    #[test]
    fn the_size_keys_need_a_brush() {
        assert_eq!(gesture(&press("["), false, true), Some(CanvasKey::Size(-5.0)));
        assert_eq!(gesture(&press("]"), false, true), Some(CanvasKey::Size(5.0)));
        assert_eq!(gesture(&KeyPress { shift: true, ..press("{") }, false, true), Some(CanvasKey::Size(-10.0)));
        assert_eq!(gesture(&KeyPress { shift: true, ..press("}") }, false, true), Some(CanvasKey::Size(10.0)));
        assert_eq!(gesture(&press("]"), false, false), None);
        assert_eq!(gesture(&KeyPress { command: true, ..press("]") }, false, true), None, "Mod + ]");
    }

    #[test]
    fn esc_backs_out_only_while_pressing() {
        let escape = press(&char::from(Key::Escape).to_string());
        assert_eq!(gesture(&escape, true, false), Some(CanvasKey::BackOut));
        assert_eq!(gesture(&escape, false, true), None);
    }

    #[test]
    fn the_navigation_keys_arm_once() {
        let control = press(&char::from(Key::Control).to_string());
        assert_eq!(navigation(&press(" ")), Some(CanvasKey::Hand(NavKey::Space)));
        assert_eq!(navigation(&control), Some(CanvasKey::Hand(NavKey::Control)));
        let held = KeyPress { command: true, ..control };
        assert_eq!(navigation(&held), Some(CanvasKey::Hand(NavKey::Control)), "Ctrl reports itself held");
        let repeat = KeyPress { repeat: true, ..press(" ") };
        assert_eq!(navigation(&repeat), Some(CanvasKey::Swallow));
        assert_eq!(navigation(&press("0")), Some(CanvasKey::Fit));
        assert_eq!(navigation(&KeyPress { command: true, ..press("0") }), None, "Mod + 0 falls through");
    }

    #[test]
    fn mod_z_undoes_and_with_shift_redoes() {
        assert_eq!(history(&KeyPress { command: true, ..press("z") }), Some(CanvasKey::Undo));
        assert_eq!(history(&KeyPress { command: true, shift: true, ..press("Z") }), Some(CanvasKey::Redo));
        assert_eq!(history(&press("z")), None, "plain Z is nothing");
    }

    #[test]
    fn alt_and_a_text_field_never_dispatch() {
        let scopes: [Scope<(), CanvasKey>; 1] = [|press, _| navigation(press)];
        assert_eq!(dispatch(&press(" "), &(), &scopes), Some(CanvasKey::Hand(NavKey::Space)));
        assert_eq!(dispatch(&KeyPress { alt: true, ..press(" ") }, &(), &scopes), None);
        assert_eq!(dispatch(&KeyPress { typing: true, ..press(" ") }, &(), &scopes), None);
    }

    /// Shift's release can come as Caps Lock's (`shift:both_capslock_cancel`)
    /// and still lets go; losing focus lets go; nothing else moves it.
    #[test]
    fn shift_follows_the_modifiers_and_lets_go_on_focus_loss() {
        let mut shift = ShiftKey::default();
        assert!(!shift.held(), "it starts up");
        shift.set(true);
        assert!(shift.held());
        shift.set(false);
        assert!(!shift.held());
        shift.set(true);
        shift.lost();
        assert!(!shift.held(), "focus loss lets go");
    }
}
