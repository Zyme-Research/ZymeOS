//! Viz's keys (`core/app-feel.md` §3.4): its table over the canvas's
//! dispatcher (`zyme_canvas::keys`), and the Keys sheet that lists what it
//! binds. Every key-down in the window comes here and goes through four
//! scopes, most specific first: the Keys sheet (modal), then the gesture
//! under way (Esc puts it back), then the Board settings panel (Esc closes
//! it; it isn't modal, so the rest fall through), then the window.

use slint::platform::Key;
use zyme_canvas::Arrange;
use zyme_canvas::keys::{self, CanvasKey, KeyPress, MOD, Scope};

/// What the dispatcher is told about the window when a key goes down.
#[derive(Default, Clone, Copy)]
pub struct Context {
    /// The Keys sheet is open.
    pub sheet: bool,
    /// A press is under way: Esc puts its gesture back.
    pub pressing: bool,
    /// The Board settings panel is open.
    pub settings: bool,
}

/// What a key asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Taken, and nothing happens: the sheet swallowing a key, Space's
    /// repeat.
    Swallow,
    OpenSheet,
    CloseSheet,
    /// File ▸ Board settings…, and Esc or its Close.
    OpenSettings,
    CloseSettings,
    /// Esc during a press: the gesture is put back.
    Cancel,
    /// Esc otherwise: nothing selected.
    Deselect,
    /// Space went down: a drag pans while it's held.
    Hand,
    Fit,
    Undo,
    Redo,
    Paste,
    Delete,
    SelectAll,
    /// H (across) and Shift + H.
    Flip(bool),
    Arrange(Arrange),
    Open,
    Import,
    Save,
    SaveAs,
}

/// What a key-down does here, or `None` for a key nothing takes.
pub fn dispatch(press: &KeyPress, context: Context) -> Option<Action> {
    let scopes: [Scope<Context, Action>; 4] = [sheet, gesture, settings, window];
    keys::dispatch(press, &context, &scopes)
}

/// The Keys sheet is modal: Esc closes it, and it swallows every other key.
fn sheet(press: &KeyPress, context: &Context) -> Option<Action> {
    context.sheet.then_some(if press.is(Key::Escape) { Action::CloseSheet } else { Action::Swallow })
}

/// A gesture under way: Esc puts it back.
fn gesture(press: &KeyPress, context: &Context) -> Option<Action> {
    (context.pressing && press.is(Key::Escape)).then_some(Action::Cancel)
}

/// The Board settings panel: Esc closes it. The board's keys go on working
/// while it's open, so a change can be undone.
fn settings(press: &KeyPress, context: &Context) -> Option<Action> {
    (context.settings && press.is(Key::Escape)).then_some(Action::CloseSettings)
}

/// The window's keys. New has no key: it ends the board, so it's a menu
/// item only, as Promise's and Z's are (§3.4).
fn window(press: &KeyPress, _: &Context) -> Option<Action> {
    if press.text == " " {
        return Some(if press.repeat { Action::Swallow } else { Action::Hand });
    }
    if let Some(key) = keys::history(press).or_else(|| keys::arrange(press)) {
        return match key {
            CanvasKey::Undo => Some(Action::Undo),
            CanvasKey::Redo => Some(Action::Redo),
            CanvasKey::Arrange(arrange) => Some(Action::Arrange(arrange)),
            _ => None,
        };
    }
    if press.command {
        return match press.text.to_lowercase().as_str() {
            "s" => Some(if press.shift { Action::SaveAs } else { Action::Save }),
            "o" => Some(Action::Open),
            "v" => Some(Action::Paste),
            "a" => Some(Action::SelectAll),
            "d" => Some(Action::Deselect),
            _ => None,
        };
    }
    if press.is(Key::Escape) {
        return Some(Action::Deselect);
    }
    if press.is(Key::Delete) || press.is(Key::Backspace) {
        return Some(Action::Delete);
    }
    match press.text.as_str() {
        "h" if !press.shift => Some(Action::Flip(true)),
        "h" | "H" => Some(Action::Flip(false)),
        "i" | "I" => Some(Action::Import),
        "0" => Some(Action::Fit),
        "?" => Some(Action::OpenSheet),
        _ => None,
    }
}

/// The Keys sheet: every binding, as the keys and what they do.
pub fn sheet_rows() -> Vec<(String, String)> {
    let row = |keys: String, what: &str| (keys, what.to_owned());
    vec![
        row("Click".to_owned(), "Select a picture"),
        row(format!("Shift or {MOD} + click"), "Add a picture to the selected ones, or take it out"),
        row("Drag the board".to_owned(), "Select what the band touches (Shift or Mod adds)"),
        row("Drag a picture".to_owned(), "Move the selected pictures"),
        row("Drag a corner".to_owned(), "Scale, keeping the shape"),
        row("Shift + drag a corner".to_owned(), "Scale freely (one picture)"),
        row("Drag just outside a corner".to_owned(), "Turn (Shift snaps to 15°)"),
        row("H".to_owned(), "Flip horizontally"),
        row("Shift+H".to_owned(), "Flip vertically"),
        row(format!("{MOD}+]  {MOD}+["), "Bring forward / send backward"),
        row(format!("{MOD}+Shift+]  {MOD}+Shift+["), "Bring to front / send to back"),
        row("Delete".to_owned(), "Remove the selected pictures"),
        row(format!("{MOD}+A  {MOD}+D"), "Select all / nothing"),
        row(format!("{MOD}+V"), "Paste pictures at the cursor"),
        row("I".to_owned(), "Import a picture"),
        row(format!("{MOD}+Z  {MOD}+Shift+Z"), "Undo / redo"),
        row("Scroll".to_owned(), "Zoom to the cursor"),
        row("Space + drag, middle drag".to_owned(), "Pan"),
        row("0".to_owned(), "Fit the pictures"),
        row(format!("{MOD}+O"), "Open a board"),
        row(format!("{MOD}+S  {MOD}+Shift+S"), "Save / Save As"),
        row("F10".to_owned(), "The menus"),
        row("Esc".to_owned(), "Put a drag back, or select nothing"),
        row("?".to_owned(), "These keys"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(text: &str) -> KeyPress {
        KeyPress { text: text.into(), ..KeyPress::default() }
    }

    fn command(text: &str, shift: bool) -> KeyPress {
        KeyPress { text: text.into(), command: true, shift, ..KeyPress::default() }
    }

    fn escape() -> KeyPress {
        press(&char::from(Key::Escape).to_string())
    }

    #[test]
    fn the_window_s_keys() {
        let none = Context::default();
        assert_eq!(dispatch(&press("h"), none), Some(Action::Flip(true)));
        assert_eq!(dispatch(&KeyPress { shift: true, ..press("H") }, none), Some(Action::Flip(false)));
        assert_eq!(dispatch(&command("z", false), none), Some(Action::Undo));
        assert_eq!(dispatch(&command("Z", true), none), Some(Action::Redo));
        assert_eq!(dispatch(&command("]", false), none), Some(Action::Arrange(Arrange::Up)));
        assert_eq!(dispatch(&command("[", false), none), Some(Action::Arrange(Arrange::Down)));
        assert_eq!(dispatch(&command("}", true), none), Some(Action::Arrange(Arrange::Top)));
        assert_eq!(dispatch(&command("{", true), none), Some(Action::Arrange(Arrange::Bottom)));
        assert_eq!(dispatch(&command("v", false), none), Some(Action::Paste));
        assert_eq!(dispatch(&command("s", false), none), Some(Action::Save));
        assert_eq!(dispatch(&command("S", true), none), Some(Action::SaveAs));
        assert_eq!(dispatch(&command("a", false), none), Some(Action::SelectAll));
        assert_eq!(dispatch(&press(&char::from(Key::Delete).to_string()), none), Some(Action::Delete));
        assert_eq!(dispatch(&press(" "), none), Some(Action::Hand));
        assert_eq!(dispatch(&KeyPress { repeat: true, ..press(" ") }, none), Some(Action::Swallow));
        assert_eq!(dispatch(&press("0"), none), Some(Action::Fit));
        assert_eq!(dispatch(&escape(), none), Some(Action::Deselect));
        assert_eq!(dispatch(&press("x"), none), None);
        // A text field's keys, and Alt combinations, are never taken.
        assert_eq!(dispatch(&KeyPress { typing: true, ..press("h") }, none), None);
        assert_eq!(dispatch(&KeyPress { alt: true, ..press("h") }, none), None);
    }

    #[test]
    fn the_sheet_is_modal_and_esc_puts_a_drag_back() {
        let sheet = Context { sheet: true, ..Context::default() };
        assert_eq!(dispatch(&press("h"), sheet), Some(Action::Swallow));
        assert_eq!(dispatch(&escape(), sheet), Some(Action::CloseSheet));
        let pressing = Context { pressing: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), pressing), Some(Action::Cancel));
        assert_eq!(dispatch(&press("?"), Context::default()), Some(Action::OpenSheet));
    }

    #[test]
    fn esc_closes_the_settings_and_the_rest_fall_through() {
        let settings = Context { settings: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), settings), Some(Action::CloseSettings));
        assert_eq!(dispatch(&command("z", false), settings), Some(Action::Undo));
        let pressing = Context { pressing: true, ..settings };
        assert_eq!(dispatch(&escape(), pressing), Some(Action::Cancel), "a drag first");
    }
}
