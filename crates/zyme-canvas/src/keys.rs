//! The key dispatcher's machinery (`core/app-feel.md` §3.4) and the held
//! Shift and Alt. Every key-down in an app's window goes through one dispatcher: a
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
use crate::piece::{Arrange, Merge};
use crate::selection::Combine;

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
    /// Shift, from `HeldKey`: never Slint's, which can stick.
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
/// nothing takes. A focused text field gets every key. An Alt key
/// combination doesn't dispatch until a key needs one (`core/app-feel.md`
/// §3.4: Alt is allowed, but a scope that takes it must check `alt`).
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
    /// The brush's size by this many screen pixels, times the size in
    /// hundreds past 150 (`brush::stepped`).
    Size(f32),
    /// Fit the canvas to the view.
    Fit,
    /// A navigation key went down: the hand is out.
    Hand(NavKey),
    /// Undo the last step, or redo the last undone (`Canvas::undo`), with
    /// undo on.
    Undo,
    Redo,
    /// One of the selection's operations (`Canvas::selecting`), for an app
    /// that puts selections in its window's scope.
    Select(SelectKey),
    /// Enter: close the polygon or magnetic lasso being clicked
    /// (`Canvas::close_outline`).
    Close,
    /// Backspace: take the magnetic lasso's last anchor off
    /// (`Canvas::unanchor`).
    Unanchor,
    /// Enter: commit the placed shape to the selection, met as the
    /// modifiers say (`Canvas::place`).
    Place(Combine),
    /// Move the current layer in the stack (`Canvas::arrange`).
    Arrange(Arrange),
    /// Merge layers, or flatten the image (`Canvas::merge`).
    Merge(Merge),
}

/// What a selection key asks for ([81]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectKey {
    /// Select everything.
    All,
    /// Select nothing.
    Deselect,
    /// Select what isn't, and not what is.
    Invert,
    /// Soften the selection's edge by the canvas's feather radius.
    Feather,
    /// Clear what's selected of the current layer.
    Delete,
    /// Copy what's selected of the current layer to a new layer above it;
    /// with nothing selected, duplicate the selected layers ([102]).
    Copy,
    /// Cut it to a new layer above it.
    Cut,
    /// Bring back what the last Deselect dropped.
    Reselect,
}

impl SelectKey {
    /// Every one, in the order an app's panel offers them.
    #[cfg(test)]
    pub(crate) const ALL: [SelectKey; 8] = [
        SelectKey::All,
        SelectKey::Deselect,
        SelectKey::Invert,
        SelectKey::Feather,
        SelectKey::Delete,
        SelectKey::Copy,
        SelectKey::Cut,
        SelectKey::Reselect,
    ];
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

/// A polygon or magnetic lasso being clicked (`tracing`,
/// `Canvas::tracing`): Enter closes it. Its Esc is `gesture`'s, since an
/// open outline is abandonable.
pub fn outline(press: &KeyPress, tracing: bool) -> Option<CanvasKey> {
    (tracing && press.is(Key::Return) && !press.command).then_some(CanvasKey::Close)
}

/// A polygon or magnetic lasso being traced (`anchoring`,
/// `Canvas::anchoring`): Backspace, or Delete, takes its last corner or
/// anchor off. Taken with any
/// modifier, so it never falls through to clearing the selection's pixels
/// mid-trace.
pub fn anchors(press: &KeyPress, anchoring: bool) -> Option<CanvasKey> {
    (anchoring && (press.is(Key::Backspace) || press.is(Key::Delete))).then_some(CanvasKey::Unanchor)
}

/// A shape placed with the Shape tool (`placed`, `Canvas::placed`): Enter
/// commits it to the selection, replacing it; with Shift it adds, with Mod
/// subtracts, with both intersects ([82]'s modifiers). Its Esc is
/// `gesture`'s, since a placed shape is abandonable.
pub fn place(press: &KeyPress, placed: bool) -> Option<CanvasKey> {
    // No modifier is Replace here, which the canvas reads as its panel's mode.
    (placed && press.is(Key::Return))
        .then(|| CanvasKey::Place(crate::canvas::combining(press.shift, press.command, Combine::Replace)))
}

/// The Keys sheet's rows for the Shape tool, for an app that has it.
pub fn shape_sheet() -> Vec<(String, String)> {
    let row = |keys: String, what: &str| (keys, what.to_owned());
    vec![
        row("Drag".to_owned(), "Drag out a shape; Shift keeps its aspect (Shape)"),
        row("Drag the knob".to_owned(), "Turn the shape; Shift snaps to 15° (Shape)"),
        row("Enter".to_owned(), "Select the shape (Shape)"),
        row("Shift+Enter".to_owned(), "Add the shape to the selection"),
        row(format!("{MOD}+Enter"), "Subtract the shape from the selection"),
        row(format!("Shift+{MOD}+Enter"), "Intersect the shape with the selection"),
        row("Esc".to_owned(), "Drop the shape"),
    ]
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

/// C: Clip to canvas on or off (`clip`, [150]), for an app to put in its
/// window's scope as its own action, since it's remembered in the app's
/// settings (`studio_glue!`'s `toggle_clip`). Plain C only: Mod + Shift + C
/// is Z's Canvas size, and Shift + C is nothing.
pub fn clip(press: &KeyPress) -> bool {
    !press.command && !press.shift && press.text.eq_ignore_ascii_case("c")
}

/// The Keys sheet's row for C, for an app that binds it.
pub fn clip_sheet() -> Vec<(String, String)> {
    vec![("C".to_owned(), "Clip to canvas: hide what hangs off, or show it dimmed".to_owned())]
}

/// Undo and redo, Mod + Z and Mod + Shift + Z, for an app that turns undo
/// on to put in its window's scope. Slint reports Shift + Z as `Z`.
pub fn history(press: &KeyPress) -> Option<CanvasKey> {
    (press.command && press.text.eq_ignore_ascii_case("z")).then_some(if press.shift {
        CanvasKey::Redo
    } else {
        CanvasKey::Undo
    })
}

/// Photoshop's Arrange keys ([101]), for an app that lets layers be
/// reordered to put in its window's scope: Mod + ] moves the current layer
/// up one and Mod + [ down one; with Shift, to the top and to the bottom.
/// Slint may report Shift + [ as `{` (as the brush's size keys find), so
/// those are matched too.
pub fn arrange(press: &KeyPress) -> Option<CanvasKey> {
    if !press.command {
        return None;
    }
    let arrange = match press.text.as_str() {
        "]" if !press.shift => Arrange::Up,
        "[" if !press.shift => Arrange::Down,
        "]" | "}" => Arrange::Top,
        "[" | "{" => Arrange::Bottom,
        _ => return None,
    };
    Some(CanvasKey::Arrange(arrange))
}

/// The Keys sheet's rows for the Arrange keys, for an app that binds them.
pub fn arrange_sheet() -> Vec<(String, String)> {
    let row = |keys: String, what: &str| (keys, what.to_owned());
    vec![
        row(format!("{MOD}+]"), "Move the selected layers up the stack"),
        row(format!("{MOD}+["), "Move the selected layers down the stack"),
        row(format!("{MOD}+Shift+]"), "Move the selected layers to the top"),
        row(format!("{MOD}+Shift+["), "Move the selected layers to the bottom"),
        row("Drag a layer row".to_owned(), "Move it in the stack, with the selected ones (Esc cancels)"),
        row(format!("{MOD}+click a layer row"), "Add the layer to the selected ones, or take it out"),
        row("Shift+click a layer row".to_owned(), "Select the layers from the current one to it"),
    ]
}

/// Photoshop's Merge keys ([103]), for an app that lets layers be merged
/// to put in its window's scope: Mod + E merges the current layer down, or
/// the selected layers with several selected, and Mod + Shift + E merges
/// the visible ones. Slint reports Shift + E as `E`. Flatten image has no
/// key, as in Photoshop.
pub fn merge(press: &KeyPress) -> Option<CanvasKey> {
    (press.command && press.text.eq_ignore_ascii_case("e")).then_some(CanvasKey::Merge(if press.shift {
        Merge::Visible
    } else {
        Merge::Down
    }))
}

/// The Keys sheet's rows for the Merge keys, for an app that binds them.
pub fn merge_sheet() -> Vec<(String, String)> {
    let row = |keys: String, what: &str| (keys, what.to_owned());
    vec![
        row(format!("{MOD}+E"), "Merge the layer down, or merge the selected layers"),
        row(format!("{MOD}+Shift+E"), "Merge the visible layers"),
        row("Right-click a layer row".to_owned(), "Merge down, Merge selected, Merge visible, Flatten image"),
    ]
}

/// The selection's keys, Photoshop's where the dispatcher has them: Mod + A
/// selects all; Mod + D or Mod + Shift + A deselects; Mod + Shift + D
/// reselects; Mod + Shift + I
/// inverts; Shift + F6 feathers; Mod + J copies to a new layer and Mod +
/// Shift + J cuts to one; Delete or Backspace clears. For an app that puts
/// selections in its window's scope.
pub fn selection(press: &KeyPress) -> Option<CanvasKey> {
    if press.is(Key::Delete) || press.is(Key::Backspace) {
        return (!press.command && !press.shift).then_some(CanvasKey::Select(SelectKey::Delete));
    }
    if press.is(Key::F6) {
        return (press.shift && !press.command).then_some(CanvasKey::Select(SelectKey::Feather));
    }
    if !press.command {
        return None;
    }
    let key = match (press.text.to_lowercase().as_str(), press.shift) {
        ("a", false) => SelectKey::All,
        ("a", true) | ("d", false) => SelectKey::Deselect,
        ("d", true) => SelectKey::Reselect,
        ("i", true) => SelectKey::Invert,
        ("j", false) => SelectKey::Copy,
        ("j", true) => SelectKey::Cut,
        _ => return None,
    };
    Some(CanvasKey::Select(key))
}

/// The Keys sheet's rows for the selection's keys, for an app that binds
/// them.
pub fn selection_sheet() -> Vec<(String, String)> {
    let row = |keys: String, what: &str| (keys, what.to_owned());
    vec![
        row(format!("{MOD}+A"), "Select all"),
        row(format!("{MOD}+D  {MOD}+Shift+A"), "Deselect"),
        row(format!("{MOD}+Shift+D"), "Reselect what was deselected"),
        row(format!("{MOD}+Shift+I"), "Invert the selection"),
        row("Shift+F6".to_owned(), "Feather the selection"),
        row("Delete  Backspace".to_owned(), "Clear what's selected of the layer"),
        row(format!("{MOD}+J"), "Copy what's selected to a new layer, or duplicate the layers"),
        row(format!("{MOD}+Shift+J"), "Cut what's selected to a new layer"),
    ]
}

/// The Keys sheet's rows for the selection tools' modifiers and keys
/// (Marquee and Lasso), for an app that has them.
pub fn outline_sheet() -> Vec<(String, String)> {
    let row = |keys: String, what: &str| (keys, what.to_owned());
    vec![
        row("Shift + select".to_owned(), "Add to the selection (Marquee, Lasso, Wand; Quick always adds)"),
        row(format!("Alt or {MOD} + select"), "Subtract from the selection"),
        row(format!("Shift+Alt or Shift+{MOD}"), "Intersect with the selection"),
        row("Shift, dragging".to_owned(), "A square or a circle (Marquee)"),
        row("Click".to_owned(), "Deselect (Marquee, Lasso)"),
        row("Enter".to_owned(), "Close the polygon or magnetic lasso (Lasso)"),
        row("Backspace".to_owned(), "Take the last anchor off (magnetic Lasso)"),
        row("Esc".to_owned(), "Cancel the outline, or a Quick stroke"),
    ]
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

/// Whether a modifier (Shift, or Alt) is held, kept by the canvas, never
/// taken from Slint's `modifiers`. Slint 1.18 tracks a modifier from key
/// events alone and forgets it only when the window loses focus. Under xkb's
/// `shift:both_capslock_cancel` a Shift key's release doesn't come back as
/// Shift's (a key logger on the author's machine saw Shift go down and never
/// come up under winit), so Slint's `modifiers.shift` sticks after the first
/// Shift. Two sources feed it, and each app wires both (`canvas_glue!`):
/// - the window's own key events, Shift's and Alt's going down and up, with a
///   Caps Lock going up taken as Shift's release (`modifier_key`), which is
///   what the Qt backend has;
/// - on winit, winit's `ModifiersChanged`, which comes from the compositor's
///   modifier state and reports every release (`follow_winit_modifiers`).
///
/// Losing focus lets go too. It starts up.
#[derive(Debug, Default)]
pub struct HeldKey {
    held: bool,
}

impl HeldKey {
    /// winit reported the modifiers: the key is `held` or not.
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

/// Calls `held` with whether Shift and Alt are held every time winit
/// reports the modifiers on `window`: the one place the canvas reaches past
/// Slint, to winit through Slint's unstable `unstable-winit-030` API, so a
/// Slint upgrade may need it adjusted. An app calls it once, and feeds the
/// canvas's `shift` and `alt` (`HeldKey::set`) from it. On the Qt backend
/// (every app's, `zyme_app::init`) winit never reports, so nothing is
/// called and `modifier_key` alone keeps them; on the winit fallback both do.
pub fn follow_winit_modifiers(window: &slint::Window, mut held: impl FnMut(bool, bool) + 'static) {
    window.on_winit_window_event(move |_, event| {
        if let WindowEvent::ModifiersChanged(modifiers) = event {
            held(modifiers.state().shift_key(), modifiers.state().alt_key());
        }
        EventResult::Propagate
    });
}

/// A held key the canvas keeps (`HeldKey`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Shift,
    Alt,
}

/// What a key going down (`down`) or up does to the held keys, from the
/// window's key event's text, or `None` for a key that moves neither.
/// Either Shift's going down holds Shift, and either's going up lets it go.
/// So does a Caps Lock going up: under `shift:both_capslock_cancel` a
/// Shift's release can come as Caps Lock's. A Caps Lock going down moves
/// nothing (it's the second Shift, with both down). Alt holds Alt; Alt or
/// AltGr going up lets it go.
pub fn modifier_key(text: &str, down: bool) -> Option<(Modifier, bool)> {
    let named = |key: Key| text.chars().eq(std::iter::once(char::from(key)));
    if named(Key::Shift) || named(Key::ShiftR) {
        Some((Modifier::Shift, down))
    } else if named(Key::CapsLock) {
        (!down).then_some((Modifier::Shift, false))
    } else if named(Key::Alt) {
        Some((Modifier::Alt, down))
    } else if named(Key::AltGr) {
        (!down).then_some((Modifier::Alt, false))
    } else {
        None
    }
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
    fn plain_c_clips() {
        assert!(clip(&press("c")));
        assert!(clip(&press("C")), "Caps Lock");
        assert!(!clip(&KeyPress { shift: true, ..press("C") }));
        assert!(!clip(&KeyPress { command: true, shift: true, ..press("C") }), "Canvas size");
        assert!(!clip(&KeyPress { command: true, ..press("c") }));
        assert!(!clip(&press("x")));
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
    fn the_selection_keys_are_photoshops() {
        let mod_key = |text: &str, shift: bool| KeyPress { command: true, shift, ..press(text) };
        let select = |key| Some(CanvasKey::Select(key));
        assert_eq!(selection(&mod_key("a", false)), select(SelectKey::All));
        assert_eq!(selection(&mod_key("A", true)), select(SelectKey::Deselect));
        assert_eq!(selection(&mod_key("d", false)), select(SelectKey::Deselect));
        assert_eq!(selection(&mod_key("I", true)), select(SelectKey::Invert));
        assert_eq!(selection(&mod_key("j", false)), select(SelectKey::Copy));
        assert_eq!(selection(&mod_key("J", true)), select(SelectKey::Cut));
        let key = |key: Key| press(&char::from(key).to_string());
        assert_eq!(selection(&key(Key::Delete)), select(SelectKey::Delete));
        assert_eq!(selection(&key(Key::Backspace)), select(SelectKey::Delete));
        assert_eq!(selection(&KeyPress { shift: true, ..key(Key::F6) }), select(SelectKey::Feather));
        assert_eq!(selection(&key(Key::F6)), None, "F6 alone");
        assert_eq!(selection(&press("a")), None, "plain A");
        assert_eq!(selection(&mod_key("i", false)), None, "Mod + I");
        assert_eq!(selection(&mod_key("z", false)), None);
        assert_eq!(selection_sheet().len(), SelectKey::ALL.len());
    }

    #[test]
    fn mod_e_merges_and_with_shift_merges_the_visible() {
        assert_eq!(merge(&KeyPress { command: true, ..press("e") }), Some(CanvasKey::Merge(Merge::Down)));
        let shift = KeyPress { command: true, shift: true, ..press("E") };
        assert_eq!(merge(&shift), Some(CanvasKey::Merge(Merge::Visible)));
        assert_eq!(merge(&press("e")), None, "plain E is a tool's");
        assert_eq!(merge(&KeyPress { command: true, ..press("w") }), None);
    }

    #[test]
    fn enter_closes_only_a_polygon_being_clicked() {
        let enter = press(&char::from(Key::Return).to_string());
        assert_eq!(outline(&enter, true), Some(CanvasKey::Close));
        assert_eq!(outline(&enter, false), None);
        assert_eq!(outline(&KeyPress { command: true, ..enter }, true), None);
        assert_eq!(outline(&press("a"), true), None);
    }

    #[test]
    fn backspace_takes_a_magnetic_anchor_off_mid_trace() {
        let key = |key: Key| press(&char::from(key).to_string());
        assert_eq!(anchors(&key(Key::Backspace), true), Some(CanvasKey::Unanchor));
        assert_eq!(anchors(&key(Key::Delete), true), Some(CanvasKey::Unanchor));
        assert_eq!(anchors(&KeyPress { shift: true, ..key(Key::Backspace) }, true), Some(CanvasKey::Unanchor));
        assert_eq!(anchors(&key(Key::Backspace), false), None, "nothing traced: it clears");
        assert_eq!(anchors(&press("a"), true), None);
    }

    #[test]
    fn enter_commits_a_placed_shape_with_the_modifiers() {
        let enter = press(&char::from(Key::Return).to_string());
        assert_eq!(place(&enter, true), Some(CanvasKey::Place(Combine::Replace)));
        assert_eq!(place(&KeyPress { shift: true, ..enter.clone() }, true), Some(CanvasKey::Place(Combine::Add)));
        assert_eq!(
            place(&KeyPress { command: true, ..enter.clone() }, true),
            Some(CanvasKey::Place(Combine::Subtract))
        );
        let both = KeyPress { command: true, shift: true, ..enter.clone() };
        assert_eq!(place(&both, true), Some(CanvasKey::Place(Combine::Intersect)));
        assert_eq!(place(&enter, false), None, "nothing placed");
        assert_eq!(place(&press("a"), true), None);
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
        let mut shift = HeldKey::default();
        assert!(!shift.held(), "it starts up");
        shift.set(true);
        assert!(shift.held());
        shift.set(false);
        assert!(!shift.held());
        shift.set(true);
        shift.lost();
        assert!(!shift.held(), "focus loss lets go");
    }

    /// Shift and Alt from the window's own key events, as on Qt: a Caps
    /// Lock going up lets Shift go (`shift:both_capslock_cancel`).
    #[test]
    fn the_held_keys_follow_the_key_events() {
        let key = |key: Key| char::from(key).to_string();
        assert_eq!(modifier_key(&key(Key::Shift), true), Some((Modifier::Shift, true)));
        assert_eq!(modifier_key(&key(Key::ShiftR), true), Some((Modifier::Shift, true)));
        assert_eq!(modifier_key(&key(Key::Shift), false), Some((Modifier::Shift, false)));
        assert_eq!(modifier_key(&key(Key::CapsLock), false), Some((Modifier::Shift, false)));
        assert_eq!(modifier_key(&key(Key::CapsLock), true), None, "the second Shift, both down");
        assert_eq!(modifier_key(&key(Key::Alt), true), Some((Modifier::Alt, true)));
        assert_eq!(modifier_key(&key(Key::Alt), false), Some((Modifier::Alt, false)));
        assert_eq!(modifier_key(&key(Key::AltGr), false), Some((Modifier::Alt, false)));
        assert_eq!(modifier_key(&key(Key::AltGr), true), None);
        assert_eq!(modifier_key("a", true), None);
        assert_eq!(modifier_key(&key(Key::Control), true), None);
    }
}
