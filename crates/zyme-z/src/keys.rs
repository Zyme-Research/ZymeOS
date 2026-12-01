//! Z's keys (`core/app-feel.md` §3.4): its table over the canvas's
//! dispatcher (`zyme_canvas::keys`), and the Keys sheet that lists what it
//! binds. Promise's table, plus Mod + O for Open image, Mod + Z and Mod +
//! Shift + Z for undo and redo, Mod + C, Mod + X and Mod + V for Copy, Cut
//! and Paste ([189]), Mod + Shift + C for Canvas size, C for Clip
//! to canvas ([150]), and the
//! selection's keys (`zyme_canvas::keys::selection`: Mod + A, Mod + D,
//! Mod + Shift + I, Shift + F6, Mod + J, Mod + Shift + J, Delete), Delete
//! (or Backspace) with nothing selected deleting the selected layers
//! (Layer ▸ Delete, [163]), Q for
//! Select at its kind last used (again, the next kind; Shift + Q the previous,
//! [166], `select::keyed`; L and A take nothing), M and Shift + M for
//! Layer ▸ Add mask and Add mask hiding ([167]), U for Shape, Enter to
//! close a polygon or magnetic lasso or (with Shift, Mod or both) commit a placed shape,
//! Backspace (or Delete) taking a polygon's or magnetic lasso's last corner or anchor off mid-trace, Mod + Shift + W for
//! Export as PNG, the whole canvas (Photoshop's Export As, without its Alt), Mod + Alt + Shift + W
//! for Export layer as PNG ([127], Z's one Alt key: `alt`), Mod + Shift + O for Cut out subject, and X and Shift + D, while a mask is targeted, swapping the mask
//! Brush's black and white and resetting them (Photoshop's X, [153]; plain D is
//! Dust everywhere, so the reset is Shift + D, [470]), Y switching
//! Mirror on and off and Shift + Y for Mirror duplicate ([89]), and H and
//! Shift + H for Flip horizontal and Flip vertical ([90]), Photoshop's
//! Arrange keys (Mod + ] and Mod + [ up and down the stack, with Shift to
//! the top and the bottom, `zyme_canvas::keys::arrange`) and Esc
//! cancelling a layer row's drag ([101]), and Photoshop's Merge keys (Mod +
//! E merging down, or the selected layers, and Mod + Shift + E the visible
//! ones, `zyme_canvas::keys::merge`, [103]), and F10 opening the menu bar
//! ([121]), whose items show these keys (`menus`), and Mod + U for
//! Hue/Saturation (Photoshop's key, focusing Adjust, [131]). Every
//! key-down in the window comes here and goes through three scopes, most specific first: an
//! open panel (the Keys sheet, then Settings), then the tool in hand and its
//! gesture, then the window. The first scope that acts on a key takes it;
//! one that declines lets it fall through.

use slint::platform::Key;
use zyme_canvas::Kind;
use zyme_canvas::keys::{self, CanvasKey, KeyPress, MOD, Scope};
use zyme_canvas::select;

use crate::tools;

/// What the dispatcher is told about the window when a key goes down.
#[derive(Default, Clone, Copy)]
pub struct Context {
    /// The Keys sheet is open.
    pub sheet: bool,
    /// The size sheet (New's or Canvas size's) is open.
    pub size_sheet: bool,
    /// The feather sheet (Select ▸ Feather…, Shift + F6) is open.
    pub feather_sheet: bool,
    /// The Settings panel is open.
    pub settings: bool,
    /// The tool in hand is a brush, so it has a size.
    pub brush: bool,
    /// A press is under way that hasn't marked anything yet, so Esc can
    /// abandon it (`Canvas::abandonable`): an open polygon lasso too.
    pub pressing: bool,
    /// A polygon or magnetic lasso is open between its clicks, so Enter
    /// closes it.
    pub tracing: bool,
    /// A polygon or magnetic lasso is open, so Backspace (or Delete) takes
    /// its last corner or anchor off rather than clearing the selection's
    /// pixels or deleting layers.
    pub anchoring: bool,
    /// There's a selection, so Delete clears its pixels; without one it
    /// deletes the selected layers.
    pub selected: bool,
    /// The current layer's mask is targeted, so P takes the mask Brush, X
    /// and Shift + D swap and reset its greys, and Mod + I inverts it.
    pub on_mask: bool,
    /// The current layer has a mask, so `\\` views it alone.
    pub masked: bool,
    /// A shape is placed with the Shape tool, so Enter commits it.
    pub placed: bool,
    /// A layer row, or a tool row in the settings ([105]), is being dragged
    /// up or down its list, so Esc cancels it.
    pub dragging: bool,
    /// Deeper's frame is laid and no press is on it ([469]): Enter commits
    /// it, Esc drops it.
    pub framing: bool,
    /// Deeper is working on its thread: Esc cancels it.
    pub deepening: bool,
}

/// What a key asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Taken, and nothing happens: the sheet swallowing a key.
    Swallow,
    OpenSheet,
    CloseSheet,
    CloseSizeSheet,
    CloseFeatherSheet,
    CloseSettings,
    /// F10: the menu bar, opened from the keyboard ([120], [121]).
    MenuBar,
    /// Esc during a layer row's or a tool row's drag: it lands nowhere.
    CancelDrag,
    /// One of the canvas's own: back out, size, fit, the hand.
    Canvas(CanvasKey),
    Tool(Kind),
    /// Q: the Select tool at its kind last used, or with Select in hand the
    /// next kind (`back`, Shift + Q: the previous one, [166]).
    Select {
        back: bool,
    },
    /// A picture at random from the input folder.
    Import,
    /// A picture chosen through Files' picker.
    Open,
    Save,
    SaveAs,
    /// The size sheet, for Canvas size.
    CanvasSize,
    /// Export as PNG: the whole canvas, flattened ([127]).
    Export,
    /// Export layer as PNG: the selection's part of the layer, or the
    /// layer, trimmed ([91]).
    ExportLayer,
    /// Cut out subject: the current layer's subject, selected.
    CutOut,
    /// Layer ▸ Delete: every selected layer, one undo step (Delete or
    /// Backspace with nothing selected, [163]).
    DeleteLayers,
    /// On a mask, the Brush's black and white swap (X, [153]).
    SwapGreys,
    /// On a mask, the Brush's greys back to black over white (Shift + D,
    /// [470]: plain D is Dust, on a mask or off it).
    ResetGreys,
    /// Invert the targeted mask (Photoshop's Mod + I on a mask, [96]).
    InvertMask,
    /// View the current layer's mask alone, or the piece again.
    ViewMask,
    /// Layer ▸ Add mask (M), or Add mask hiding (`hides`, Shift + M,
    /// [167]): revealing or hiding the selection, or all.
    AddMask {
        hides: bool,
    },
    /// Clip to canvas on or off ([150], `zyme_canvas::clip`).
    Clip,
    /// Mirror on or off.
    Mirror,
    /// Mirror duplicate: flipped, linked copies of the current layer.
    MirrorDuplicate,
    /// Flip the current layer left for right (`across`) or top for bottom.
    Flip {
        across: bool,
    },
    /// Hue/Saturation: the Adjust section focused, for the current
    /// layer's hue, saturation, lightness, brightness and contrast ([122],
    /// [131]).
    Adjust,
    /// Copy (Mod + C, [189]): the selected layers whole, or with a
    /// selection what it selects of the current layer, into Z's clipboard.
    Copy,
    /// Cut (Mod + X): Copy, then the selected layers deleted, or the
    /// selection's pixels cleared. One undo step.
    Cut,
    /// Paste (Mod + V): the clipboard as new layers above the current
    /// one, in place, selected, or, if they were copied since, pictures
    /// copied in Files ([250]) at the view's centre. One undo step.
    Paste,
    /// Image ▸ Deeper ([469]): its frame laid, or, laid, committed. No key.
    Deeper,
    /// Enter on Deeper's frame: flattened, cropped and upscaled in place.
    DeeperCommit,
    /// Esc on Deeper's frame, or while it works: nothing changes.
    DeeperCancel,
}

/// What a key-down does here, or `None` for a key nothing takes.
pub fn dispatch(press: &KeyPress, context: Context) -> Option<Action> {
    // The shared dispatcher declines every Alt key (§3.4); Z's one is
    // taken here, after the panels, which swallow it as any other.
    if press.alt && !press.typing {
        return panel(press, &context).or_else(|| alt(press));
    }
    let scopes: [Scope<Context, Action>; 4] = [panel, deeper, tool, window];
    keys::dispatch(press, &context, &scopes)
}

/// An open panel. The Keys sheet, the size sheet and the feather sheet
/// are modal: Esc closes them, and they swallow every other key (the size
/// sheet's fields and the feather sheet take their own keys before the
/// dispatcher, and Esc there closes it in the sheet itself). A layer row being dragged takes Esc, to cancel it.
/// Settings closes on Esc and lets the rest through.
fn panel(press: &KeyPress, context: &Context) -> Option<Action> {
    let escape = press.is(Key::Escape);
    if context.dragging && escape {
        return Some(Action::CancelDrag);
    }
    if context.size_sheet {
        return Some(if escape { Action::CloseSizeSheet } else { Action::Swallow });
    }
    if context.feather_sheet {
        return Some(if escape { Action::CloseFeatherSheet } else { Action::Swallow });
    }
    if context.sheet {
        return Some(if escape { Action::CloseSheet } else { Action::Swallow });
    }
    (context.settings && escape).then_some(Action::CloseSettings)
}

/// Deeper ([469]), ahead of the tool: Enter commits its frame and Esc
/// drops it, or cancels its work. A press on the frame lets them through
/// to the tool, where Esc puts the drag back.
fn deeper(press: &KeyPress, context: &Context) -> Option<Action> {
    let escape = press.is(Key::Escape);
    if context.deepening && escape {
        return Some(Action::DeeperCancel);
    }
    if !context.framing {
        return None;
    }
    if escape {
        return Some(Action::DeeperCancel);
    }
    press.is(Key::Return).then_some(Action::DeeperCommit)
}

/// Z's Alt keys: Mod + Alt + Shift + W for Export layer as PNG
/// (Photoshop's Export As, with its Alt).
fn alt(press: &KeyPress) -> Option<Action> {
    (press.command && press.shift && press.text.eq_ignore_ascii_case("w")).then_some(Action::ExportLayer)
}

/// The tool in hand: the canvas's Esc and size keys, Enter closing a
/// polygon or magnetic lasso, Backspace taking a polygon's or magnetic
/// lasso's last corner or anchor off, and Enter (with Shift or Mod) committing a placed shape.
fn tool(press: &KeyPress, context: &Context) -> Option<Action> {
    keys::gesture(press, context.pressing, context.brush)
        .or_else(|| keys::outline(press, context.tracing))
        .or_else(|| keys::anchors(press, context.anchoring))
        .or_else(|| keys::place(press, context.placed))
        .map(Action::Canvas)
}

/// The window: the canvas's navigation keys and fit, undo and redo, the
/// selection's keys (Delete, with nothing selected, deleting the selected
/// layers, Photoshop's rule), the Arrange and Merge keys, C for Clip to canvas, Mod + C, Mod + X and Mod + V, Mod + S, Mod + O, Mod + Shift + O, Mod + Shift + C, Mod + Shift + W, Mod + U, M and Shift + M for
/// Add mask, the tool letters, Import, F10 for the menu bar, and `?` for the sheet. New has no key: it
/// ends the piece, so it's click only (§3.4).
fn window(press: &KeyPress, context: &Context) -> Option<Action> {
    if press.is(Key::F10) && !press.command {
        return Some(Action::MenuBar);
    }
    let delete = press.is(Key::Delete) || press.is(Key::Backspace);
    if delete && !context.selected && !press.command && !press.shift {
        return Some(Action::DeleteLayers);
    }
    if let Some(key) = keys::navigation(press)
        .or_else(|| keys::history(press))
        .or_else(|| keys::selection(press))
        .or_else(|| keys::arrange(press))
        .or_else(|| keys::merge(press))
    {
        return Some(Action::Canvas(key));
    }
    if keys::clip(press) {
        return Some(Action::Clip);
    }
    if press.command {
        if press.text.eq_ignore_ascii_case("o") {
            return Some(if press.shift { Action::CutOut } else { Action::Open });
        }
        if press.text.eq_ignore_ascii_case("c") {
            return Some(if press.shift { Action::CanvasSize } else { Action::Copy });
        }
        if press.text.eq_ignore_ascii_case("x") {
            return (!press.shift).then_some(Action::Cut);
        }
        if press.text.eq_ignore_ascii_case("v") {
            return (!press.shift).then_some(Action::Paste);
        }
        if press.text.eq_ignore_ascii_case("w") {
            return press.shift.then_some(Action::Export);
        }
        if press.text.eq_ignore_ascii_case("i") {
            return (!press.shift && context.on_mask).then_some(Action::InvertMask);
        }
        if press.text.eq_ignore_ascii_case("u") {
            return (!press.shift).then_some(Action::Adjust);
        }
        let save = press.text.eq_ignore_ascii_case("s");
        return save.then_some(if press.shift { Action::SaveAs } else { Action::Save });
    }
    match press.text.as_str() {
        "?" => return Some(Action::OpenSheet),
        "i" => return Some(Action::Import),
        "x" if context.on_mask => return Some(Action::SwapGreys),
        "d" | "D" if press.shift && context.on_mask => return Some(Action::ResetGreys),
        // The Brush paints a mask and nothing else ([153]).
        "p" if !context.on_mask => return None,
        "\\" if context.masked => return Some(Action::ViewMask),
        "y" | "Y" => return Some(if press.shift { Action::MirrorDuplicate } else { Action::Mirror }),
        "h" | "H" => return Some(Action::Flip { across: !press.shift }),
        "q" | "Q" => return Some(Action::Select { back: press.shift }),
        // On a layer that has a mask, the studio says so ([167]).
        "m" | "M" => return Some(Action::AddMask { hides: press.shift }),
        _ => {}
    }
    tools::ALL
        .into_iter()
        .filter(|&tool| !select::holds(tool))
        .find(|&tool| tools::key(tool).to_lowercase() == press.text.as_str())
        .map(Action::Tool)
}

/// The Keys sheet: every binding, as the keys and what they do.
pub fn sheet() -> Vec<(String, String)> {
    let row = |keys: &str, what: &str| (keys.to_owned(), what.to_owned());
    let mut rows: Vec<(String, String)> =
        // The Brush has a row of its own below, saying it's a mask's;
        // Select's kinds are one tool, on Q ([166]).
        tools::ALL
            .into_iter()
            .filter(|&tool| tool != Kind::Brush && !select::holds(tool))
            .map(|tool| row(tools::key(tool), tools::name(tool)))
            .collect();
    rows.push(row("Q", "Select: the selection tool last used; again, the next kind"));
    rows.push(row("Shift+Q", "Select: the previous kind"));
    rows.push(row("I", "Import a picture at random"));
    rows.push(row(&format!("{MOD}+O"), "Open an image…"));
    rows.extend(keys::sheet());
    rows.extend(keys::outline_sheet());
    rows.extend(keys::shape_sheet());
    rows.extend(keys::history_sheet());
    rows.push(row(&format!("{MOD}+C"), "Copy: the selected layers, or what's selected of the layer"));
    rows.push(row(&format!("{MOD}+X"), "Cut: copy, then delete the layers or clear what's selected"));
    rows.push(row(&format!("{MOD}+V"), "Paste: what was copied last, Z's layers in place or a picture from Files"));
    rows.extend(keys::selection_sheet());
    rows.push(row("Delete  Backspace", "With nothing selected: delete the selected layers"));
    rows.extend(keys::arrange_sheet());
    rows.extend(keys::merge_sheet());
    rows.push(row(&format!("{MOD}+Shift+C"), "Canvas size…"));
    rows.extend(keys::clip_sheet());
    rows.push(row(&format!("{MOD}+Shift+O"), "Cut out subject: select the current layer's subject"));
    rows.push(row("Deeper: Enter", "Flatten, crop to the frame and upscale it to the canvas"));
    rows.push(row("Deeper: Esc", "Drop the frame, or cancel the upscale"));
    rows.push(row(&format!("{MOD}+Shift+W"), "Export as PNG: the whole canvas"));
    rows.push(row(&format!("{MOD}+Alt+Shift+W"), "Export layer as PNG: the selection, or the layer, trimmed"));
    rows.push(row(&format!("{MOD}+U"), "Hue/Saturation: focus Adjust"));
    rows.push(row("Shift+click a mask", "Disable or enable the layer's mask"));
    rows.push(row("Alt+click a mask  \\", "View the mask alone, or the piece again"));
    rows.push(row(&format!("{MOD}+click a thumbnail"), "Load the layer's pixels, or its mask, as the selection"));
    rows.push(row(&format!("{MOD}+Shift/Alt+click"), "Add the thumbnail to the selection, or subtract it"));
    rows.push(row("M", "Add mask: revealing the selection, or all; the Brush in hand on it"));
    rows.push(row("Shift+M", "Add mask, hiding: hiding the selection, or all; the Brush in hand on it"));
    rows.push(row(&format!("{MOD}+I"), "On a mask: invert it (an adjustment's: Hide all, the Brush in hand)"));
    rows.push(row("P", "On a mask: the Brush, black hides and white reveals"));
    rows.push(row("X", "On a mask: swap the Brush's black and white"));
    rows.push(row("Shift+D", "On a mask: the Brush back to black over white"));
    rows.push(row("Y", "Mirror on or off"));
    rows.push(row("Shift+Y", "Mirror duplicate: a flipped twin across the axis"));
    rows.push(row("H", "Flip the layer horizontal"));
    rows.push(row("Shift+H", "Flip the layer vertical"));
    rows.push(row("Move: drag just outside a corner", "Turn the layer (Shift snaps to 15°)"));
    rows.push(row(&format!("Move: {MOD}+drag a corner"), "Distort: move that corner alone"));
    rows.push(row(&format!("Move: {MOD}+Shift+drag a corner"), "Skew: the corner slides along an edge"));
    rows.push(row("Drag a layer row out of Z", "Onto Files or the desktop: the layer as a PNG"));
    rows.push(row(&format!("Move: {MOD}+drag the selection"), "Out of Z: what's selected of the layer as a PNG"));
    rows.extend([
        row(&format!("{MOD}+S"), "Save"),
        row(&format!("{MOD}+Shift+S"), "Save As"),
        row("F10", "The menu bar: arrows move, Enter chooses, Esc closes"),
        row(
            "Right-click",
            "A tool's Show documentation, a layer row's Layer menu, a mask's, or the canvas's Select and Edit",
        ),
        row("Esc", "Close a panel, or abandon a press that hasn't marked"),
        row("?", "These keys"),
    ]);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use zyme_canvas::SelectKey;

    fn press(text: &str) -> KeyPress {
        KeyPress { text: text.into(), ..KeyPress::default() }
    }

    fn escape() -> KeyPress {
        press(&char::from(Key::Escape).to_string())
    }

    #[test]
    fn the_tool_letters_are_promises() {
        let letters = ["v", "b", "d", "e", "p", "s", "g", "u"];
        let own: Vec<Kind> = tools::ALL.into_iter().filter(|&tool| !select::holds(tool)).collect();
        assert_eq!(letters.len(), own.len());
        let on_mask = Context { on_mask: true, ..Context::default() };
        for (letter, tool) in letters.into_iter().zip(own) {
            assert_eq!(dispatch(&press(letter), on_mask), Some(Action::Tool(tool)));
            let off = if tool == Kind::Brush { None } else { Some(Action::Tool(tool)) };
            assert_eq!(dispatch(&press(letter), Context::default()), off, "{letter}: the Brush only on a mask");
        }
        // The selection tools are Select's kinds, on Q ([166]); L and A are
        // free, and M adds a mask, Shift + M a hiding one ([167]).
        assert_eq!(dispatch(&press("q"), Context::default()), Some(Action::Select { back: false }));
        let shift_q = KeyPress { shift: true, ..press("Q") };
        assert_eq!(dispatch(&shift_q, Context::default()), Some(Action::Select { back: true }));
        assert_eq!(dispatch(&press("m"), Context::default()), Some(Action::AddMask { hides: false }));
        let shift_m = KeyPress { shift: true, ..press("M") };
        assert_eq!(dispatch(&shift_m, Context::default()), Some(Action::AddMask { hides: true }));
        let masked = Context { masked: true, on_mask: true, ..Context::default() };
        assert_eq!(dispatch(&press("m"), masked), Some(Action::AddMask { hides: false }), "the studio declines");
        assert_eq!(dispatch(&press("m"), Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
        for free in ["l", "a"] {
            assert_eq!(dispatch(&press(free), Context::default()), None, "{free} takes nothing");
        }
        assert_eq!(dispatch(&press("i"), Context::default()), Some(Action::Import));
        assert_eq!(dispatch(&press("0"), Context::default()), Some(Action::Canvas(CanvasKey::Fit)));
        assert_eq!(dispatch(&press("?"), Context::default()), Some(Action::OpenSheet));
        assert_eq!(dispatch(&press("x"), Context::default()), None, "X only on a mask");
        assert_eq!(dispatch(&press("y"), Context::default()), Some(Action::Mirror));
        let shift_y = KeyPress { shift: true, ..press("Y") };
        assert_eq!(dispatch(&shift_y, Context::default()), Some(Action::MirrorDuplicate));
        assert_eq!(dispatch(&press("h"), Context::default()), Some(Action::Flip { across: true }));
        let shift_h = KeyPress { shift: true, ..press("H") };
        assert_eq!(dispatch(&shift_h, Context::default()), Some(Action::Flip { across: false }));
        assert_eq!(dispatch(&press("h"), Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
        let rows = sheet();
        assert!(rows.iter().any(|(keys, what)| keys == "H" && what.starts_with("Flip")));
        assert!(rows.iter().any(|(keys, what)| keys == "Shift+H" && what.starts_with("Flip")));
        assert!(rows.iter().any(|(keys, what)| keys == "M" && what.starts_with("Add mask")));
        assert!(rows.iter().any(|(keys, what)| keys == "Shift+M" && what.starts_with("Add mask, hiding")));
        // X swaps the Brush's greys and Shift + D resets them, on a mask
        // only ([153]); plain D is Dust, on a mask or off it ([470]).
        assert_eq!(dispatch(&press("x"), on_mask), Some(Action::SwapGreys));
        let shift_d = KeyPress { shift: true, ..press("D") };
        assert_eq!(dispatch(&shift_d, on_mask), Some(Action::ResetGreys));
        assert_eq!(dispatch(&shift_d, Context::default()), None, "Shift + D only on a mask");
        assert_eq!(dispatch(&press("d"), on_mask), Some(Action::Tool(Kind::Noise)), "D is Dust on a mask");
        assert_eq!(dispatch(&press("d"), Context::default()), Some(Action::Tool(Kind::Noise)));
        assert_eq!(dispatch(&press("g"), Context::default()), Some(Action::Tool(Kind::Warp)), "G is Gwarp");
        for free in ["w", "n"] {
            assert_eq!(dispatch(&press(free), Context::default()), None, "{free} is free ([470])");
        }
        assert!(rows.iter().any(|(keys, what)| keys == "X" && what.contains("swap")));
        assert!(rows.iter().any(|(keys, what)| keys == "Shift+D" && what.contains("black over white")));
        assert!(rows.iter().any(|(keys, what)| keys == "D" && what == "Dust"));
        assert!(rows.iter().any(|(keys, what)| keys == "G" && what == "Gwarp"));
        assert_eq!(rows.iter().filter(|(keys, _)| keys == "P").count(), 1, "one row for the Brush");
    }

    #[test]
    fn mod_o_opens_and_mod_s_saves() {
        assert_eq!(dispatch(&KeyPress { command: true, ..press("o") }, Context::default()), Some(Action::Open));
        let cut_out = KeyPress { command: true, shift: true, ..press("O") };
        assert_eq!(dispatch(&cut_out, Context::default()), Some(Action::CutOut), "Cut out subject");
        assert!(sheet().iter().any(|(keys, what)| *keys == format!("{MOD}+Shift+O") && what.starts_with("Cut out")));
        assert_eq!(dispatch(&KeyPress { command: true, ..press("s") }, Context::default()), Some(Action::Save));
        let save_as = KeyPress { command: true, shift: true, ..press("S") };
        assert_eq!(dispatch(&save_as, Context::default()), Some(Action::SaveAs));
        assert_eq!(dispatch(&press("o"), Context::default()), None, "plain O is nothing");
        let open = Context { sheet: true, ..Context::default() };
        assert_eq!(dispatch(&KeyPress { command: true, ..press("o") }, open), Some(Action::Swallow));
    }

    #[test]
    fn mod_z_undoes_and_mod_shift_z_redoes() {
        let undo = KeyPress { command: true, ..press("z") };
        assert_eq!(dispatch(&undo, Context::default()), Some(Action::Canvas(CanvasKey::Undo)));
        let redo = KeyPress { command: true, shift: true, ..press("Z") };
        assert_eq!(dispatch(&redo, Context::default()), Some(Action::Canvas(CanvasKey::Redo)));
        let brush = Context { brush: true, pressing: true, ..Context::default() };
        assert_eq!(dispatch(&undo, brush), Some(Action::Canvas(CanvasKey::Undo)), "past the tool's scope");
        assert_eq!(dispatch(&undo, Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
        let rows = sheet();
        assert!(rows.iter().any(|(keys, what)| *keys == format!("{MOD}+Z") && what == "Undo"));
        assert!(rows.iter().any(|(keys, what)| *keys == format!("{MOD}+Shift+Z") && what == "Redo"));
    }

    /// Photoshop's mask keys ([96]): Mod + I inverts a targeted mask, and
    /// `\\` views the layer's mask alone; neither does anything without one,
    /// and plain I is still Import.
    #[test]
    fn mod_i_inverts_a_mask_and_backslash_views_it() {
        let mod_i = KeyPress { command: true, ..press("i") };
        assert_eq!(dispatch(&mod_i, Context::default()), None);
        let on_mask = Context { on_mask: true, masked: true, ..Context::default() };
        assert_eq!(dispatch(&mod_i, on_mask), Some(Action::InvertMask));
        assert_eq!(dispatch(&press("i"), on_mask), Some(Action::Import));
        assert_eq!(dispatch(&press("\\"), Context::default()), None);
        assert_eq!(dispatch(&press("\\"), Context { masked: true, ..Context::default() }), Some(Action::ViewMask));
    }

    /// Photoshop's Arrange keys ([101]): Mod + ] up, Mod + [ down, and with
    /// Shift (which Slint may report as `{` and `}`) to the top and the
    /// bottom. Plain [ and ] stay the brush's size, and Esc cancels a layer
    /// row's drag before anything else takes it.
    #[test]
    fn mod_brackets_arrange_the_layer_and_esc_cancels_a_drag() {
        use zyme_canvas::Arrange;
        let arrange = |arrange| Some(Action::Canvas(CanvasKey::Arrange(arrange)));
        let mod_key = |text: &str, shift: bool| KeyPress { command: true, shift, ..press(text) };
        let brush = Context { brush: true, ..Context::default() };
        for context in [Context::default(), brush] {
            assert_eq!(dispatch(&mod_key("]", false), context), arrange(Arrange::Up));
            assert_eq!(dispatch(&mod_key("[", false), context), arrange(Arrange::Down));
            assert_eq!(dispatch(&mod_key("]", true), context), arrange(Arrange::Top));
            assert_eq!(dispatch(&mod_key("[", true), context), arrange(Arrange::Bottom));
            assert_eq!(dispatch(&mod_key("}", true), context), arrange(Arrange::Top));
            assert_eq!(dispatch(&mod_key("{", true), context), arrange(Arrange::Bottom));
        }
        assert_eq!(dispatch(&press("]"), brush), Some(Action::Canvas(CanvasKey::Size(5.0))), "plain ] sizes");
        assert_eq!(dispatch(&press("]"), Context::default()), None);
        let open = Context { sheet: true, ..Context::default() };
        assert_eq!(dispatch(&mod_key("]", false), open), Some(Action::Swallow));
        let dragging = Context { dragging: true, pressing: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), dragging), Some(Action::CancelDrag), "before the gesture's Esc");
        assert_eq!(dispatch(&escape(), Context::default()), None);
        let rows = sheet();
        for keys in [format!("{MOD}+]"), format!("{MOD}+["), format!("{MOD}+Shift+]"), format!("{MOD}+Shift+[")] {
            assert!(rows.iter().any(|(k, what)| *k == keys && what.starts_with("Move the selected layers")), "{keys}");
        }
    }

    #[test]
    fn mod_shift_c_is_canvas_size_and_the_size_sheet_is_modal() {
        let canvas_size = KeyPress { command: true, shift: true, ..press("C") };
        assert_eq!(dispatch(&canvas_size, Context::default()), Some(Action::CanvasSize));
        assert_eq!(dispatch(&KeyPress { command: true, ..press("c") }, Context::default()), Some(Action::Copy));
        assert_eq!(dispatch(&KeyPress { command: true, ..press("x") }, Context::default()), Some(Action::Cut));
        assert_eq!(dispatch(&KeyPress { command: true, ..press("v") }, Context::default()), Some(Action::Paste));
        let on_mask = Context { on_mask: true, ..Context::default() };
        assert_eq!(dispatch(&press("x"), on_mask), Some(Action::SwapGreys), "plain X keeps its meaning");
        assert_eq!(dispatch(&press("v"), Context::default()), Some(Action::Tool(Kind::Move)), "plain V is Move");
        assert_eq!(dispatch(&press("c"), Context::default()), Some(Action::Clip), "plain C clips");
        assert_eq!(dispatch(&KeyPress { shift: true, ..press("C") }, Context::default()), None, "Shift + C is nothing");
        let brush = Context { brush: true, ..Context::default() };
        assert_eq!(dispatch(&press("c"), brush), Some(Action::Clip), "with any tool");
        assert!(sheet().iter().any(|(keys, what)| keys == "C" && what.starts_with("Clip to canvas")));
        let open = Context { size_sheet: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), open), Some(Action::CloseSizeSheet));
        assert_eq!(dispatch(&press("b"), open), Some(Action::Swallow), "no tool behind it");
        assert_eq!(dispatch(&canvas_size, open), Some(Action::Swallow));
        assert!(sheet().iter().any(|(keys, what)| *keys == format!("{MOD}+Shift+C") && what == "Canvas size…"));
    }

    #[test]
    fn the_selection_keys_reach_the_canvas() {
        let select = |key| Some(Action::Canvas(CanvasKey::Select(key)));
        let mod_key = |text: &str, shift: bool| KeyPress { command: true, shift, ..press(text) };
        assert_eq!(dispatch(&mod_key("a", false), Context::default()), select(SelectKey::All));
        assert_eq!(dispatch(&mod_key("d", false), Context::default()), select(SelectKey::Deselect));
        assert_eq!(dispatch(&mod_key("A", true), Context::default()), select(SelectKey::Deselect));
        assert_eq!(dispatch(&mod_key("D", true), Context::default()), select(SelectKey::Reselect));
        assert_eq!(dispatch(&mod_key("I", true), Context::default()), select(SelectKey::Invert));
        assert_eq!(dispatch(&mod_key("j", false), Context::default()), select(SelectKey::Copy));
        assert_eq!(dispatch(&mod_key("J", true), Context::default()), select(SelectKey::Cut));
        let delete = press(&char::from(Key::Delete).to_string());
        let selected = Context { selected: true, ..Context::default() };
        assert_eq!(dispatch(&delete, selected), select(SelectKey::Delete));
        assert_eq!(dispatch(&press(&char::from(Key::Backspace).to_string()), selected), select(SelectKey::Delete));
        let feather = KeyPress { shift: true, ..press(&char::from(Key::F6).to_string()) };
        assert_eq!(dispatch(&feather, Context::default()), select(SelectKey::Feather));
        // The others keep theirs.
        assert_eq!(dispatch(&press("i"), Context::default()), Some(Action::Import));
        assert_eq!(dispatch(&mod_key("C", true), Context::default()), Some(Action::CanvasSize));
        assert_eq!(
            dispatch(&mod_key("a", false), Context { sheet: true, ..Context::default() }),
            Some(Action::Swallow)
        );
        let rows = sheet();
        assert!(rows.iter().any(|(keys, what)| *keys == format!("{MOD}+J") && what.starts_with("Copy")));
    }

    /// Export as PNG moved to Mod + Shift + W ([103]) when Mod + E became
    /// Merge down; Mod + W alone is nothing. Since [127] it's the whole
    /// canvas, and Mod + Alt + Shift + W the layer; Alt with anything else
    /// is still nothing.
    #[test]
    fn mod_shift_w_exports() {
        let export = KeyPress { command: true, shift: true, ..press("W") };
        assert_eq!(dispatch(&export, Context::default()), Some(Action::Export));
        let layer = KeyPress { alt: true, ..export.clone() };
        assert_eq!(dispatch(&layer, Context::default()), Some(Action::ExportLayer));
        assert_eq!(dispatch(&layer, Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
        assert_eq!(dispatch(&KeyPress { typing: true, ..layer.clone() }, Context::default()), None);
        assert_eq!(dispatch(&KeyPress { alt: true, ..press("e") }, Context::default()), None);
        assert_eq!(dispatch(&KeyPress { alt: true, command: true, ..press("w") }, Context::default()), None);
        assert!(
            sheet()
                .iter()
                .any(|(keys, what)| *keys == format!("{MOD}+Alt+Shift+W") && what.starts_with("Export layer"))
        );
        assert_eq!(dispatch(&KeyPress { command: true, ..press("w") }, Context::default()), None);
        assert_eq!(
            dispatch(&press("e"), Context::default()),
            Some(Action::Tool(Kind::Erase)),
            "plain E is still Erase"
        );
        assert_eq!(dispatch(&export, Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
        assert!(
            sheet().iter().any(|(keys, what)| *keys == format!("{MOD}+Shift+W") && what.starts_with("Export as PNG"))
        );
    }

    /// Photoshop's Merge keys ([103]): Mod + E merges down (or the
    /// selected layers), Mod + Shift + E the visible ones, from any tool;
    /// plain E is still Erase.
    #[test]
    fn mod_e_merges() {
        use zyme_canvas::Merge;
        let merge = |merge| Some(Action::Canvas(CanvasKey::Merge(merge)));
        let brush = Context { brush: true, ..Context::default() };
        for context in [Context::default(), brush] {
            assert_eq!(dispatch(&KeyPress { command: true, ..press("e") }, context), merge(Merge::Down));
            let visible = KeyPress { command: true, shift: true, ..press("E") };
            assert_eq!(dispatch(&visible, context), merge(Merge::Visible));
        }
        assert_eq!(dispatch(&press("e"), Context::default()), Some(Action::Tool(Kind::Erase)));
        let rows = sheet();
        assert!(rows.iter().any(|(keys, what)| *keys == format!("{MOD}+E") && what.starts_with("Merge")));
        assert!(rows.iter().any(|(keys, what)| *keys == format!("{MOD}+Shift+E") && what.starts_with("Merge")));
    }

    /// F10 opens the menu bar ([121]), but not past a modal sheet; the
    /// feather sheet is modal, Esc closing it.
    #[test]
    fn f10_opens_the_menus_and_the_feather_sheet_is_modal() {
        let f10 = press(&char::from(Key::F10).to_string());
        assert_eq!(dispatch(&f10, Context::default()), Some(Action::MenuBar));
        assert_eq!(dispatch(&f10, Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
        let feather = Context { feather_sheet: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), feather), Some(Action::CloseFeatherSheet));
        assert_eq!(dispatch(&press("b"), feather), Some(Action::Swallow), "no tool behind it");
        assert!(sheet().iter().any(|(keys, _)| keys == "F10"));
    }

    /// Mod + U focuses Adjust ([122], [131]), U alone is still Shape.
    #[test]
    fn mod_u_focuses_adjust() {
        let mod_u = KeyPress { command: true, ..press("u") };
        assert_eq!(dispatch(&mod_u, Context::default()), Some(Action::Adjust));
        assert_eq!(dispatch(&KeyPress { shift: true, ..mod_u.clone() }, Context::default()), None);
        assert_eq!(dispatch(&press("u"), Context::default()), Some(Action::Tool(Kind::Shape)));
        assert!(sheet().iter().any(|(keys, _)| *keys == format!("{MOD}+U")));
    }

    #[test]
    fn esc_backs_out_one_level() {
        let settings = Context { settings: true, pressing: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), settings), Some(Action::CloseSettings), "the panel first");
        assert_eq!(dispatch(&press("b"), settings), Some(Action::Tool(Kind::Blur)));
        let pressing = Context { pressing: true, ..Context::default() };
        assert_eq!(dispatch(&escape(), pressing), Some(Action::Canvas(CanvasKey::BackOut)));
        assert_eq!(dispatch(&escape(), Context { sheet: true, ..Context::default() }), Some(Action::CloseSheet));
        assert_eq!(dispatch(&escape(), Context::default()), None, "otherwise nothing");
    }

    #[test]
    fn enter_closes_a_polygon_and_esc_cancels_it() {
        let enter = press(&char::from(Key::Return).to_string());
        let open = Context { tracing: true, pressing: true, ..Context::default() };
        assert_eq!(dispatch(&enter, open), Some(Action::Canvas(CanvasKey::Close)));
        assert_eq!(dispatch(&escape(), open), Some(Action::Canvas(CanvasKey::BackOut)));
        assert_eq!(dispatch(&enter, Context::default()), None, "nothing open");
        assert_eq!(dispatch(&enter, Context { sheet: true, ..open }), Some(Action::Swallow));
        assert!(sheet().iter().any(|(keys, _)| keys == "Enter"));
    }

    #[test]
    fn backspace_unanchors_a_magnetic_lasso_and_otherwise_clears() {
        let backspace = press(&char::from(Key::Backspace).to_string());
        let magnetic = Context { tracing: true, anchoring: true, pressing: true, ..Context::default() };
        assert_eq!(dispatch(&backspace, magnetic), Some(Action::Canvas(CanvasKey::Unanchor)));
        // With nothing selected, mid-trace it still unanchors.
        assert_eq!(
            dispatch(&backspace, Context { selected: false, ..magnetic }),
            Some(Action::Canvas(CanvasKey::Unanchor))
        );
        assert_eq!(
            dispatch(&backspace, Context { selected: true, ..Context::default() }),
            Some(Action::Canvas(CanvasKey::Select(zyme_canvas::SelectKey::Delete)))
        );
        assert!(sheet().iter().any(|(keys, what)| keys == "Backspace" && what.contains("anchor")));
    }

    /// Delete and Backspace with nothing selected delete the selected
    /// layers ([163]); with a selection they clear it; a text field or a
    /// sheet keeps them.
    #[test]
    fn delete_with_nothing_selected_deletes_the_layers() {
        for key in [Key::Delete, Key::Backspace] {
            let delete = press(&char::from(key).to_string());
            assert_eq!(dispatch(&delete, Context::default()), Some(Action::DeleteLayers));
            assert_eq!(
                dispatch(&delete, Context { selected: true, ..Context::default() }),
                Some(Action::Canvas(CanvasKey::Select(SelectKey::Delete)))
            );
            assert_eq!(dispatch(&KeyPress { typing: true, ..delete.clone() }, Context::default()), None);
            assert_eq!(dispatch(&delete, Context { sheet: true, ..Context::default() }), Some(Action::Swallow));
            assert_eq!(dispatch(&delete, Context { size_sheet: true, ..Context::default() }), Some(Action::Swallow));
            assert_eq!(dispatch(&KeyPress { command: true, ..delete }, Context::default()), None);
        }
        assert!(sheet().iter().any(|(keys, what)| keys == "Delete  Backspace" && what.contains("layers")));
    }

    #[test]
    fn the_size_keys_need_a_brush() {
        let brush = Context { brush: true, ..Context::default() };
        assert_eq!(dispatch(&press("["), brush), Some(Action::Canvas(CanvasKey::Size(-5.0))));
        assert_eq!(
            dispatch(&KeyPress { shift: true, ..press("}") }, brush),
            Some(Action::Canvas(CanvasKey::Size(10.0)))
        );
        assert_eq!(dispatch(&press("]"), Context::default()), None);
    }

    #[test]
    fn the_sheet_lists_every_tool() {
        let rows = sheet();
        for tool in tools::ALL {
            // The Brush's row says it's a mask's ([153]); the selection
            // tools' is Select's.
            let named = |what: &str| {
                what == tools::name(tool)
                    || what.starts_with("On a mask: the Brush")
                    || (select::holds(tool) && what.starts_with("Select: the selection tool"))
            };
            assert!(rows.iter().any(|(keys, what)| keys == tools::key(tool) && named(what)), "{}", tools::name(tool));
        }
    }
}
