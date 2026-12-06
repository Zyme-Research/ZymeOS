//! Z's menus ([121]): what each item of the menu bar, the right-click
//! menus and the options bar's selection buttons does, by the id
//! `ui/app.slint` gives it (`menu-chosen`). An item that a key also does is
//! that key's `Action`, so a menu and its key can't drift apart; the rest
//! are Z's own (`Item`). `Studio::menu` runs them, and the tests go through
//! it as the window does.

use zyme_canvas::keys::CanvasKey;
use zyme_canvas::{Arrange, MaskOp, Merge, SelectKey};

use crate::effects::Fresh;
use crate::keys::Action;

/// What a menu item asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Item {
    /// What a key does: the item shows that key.
    Key(Action),
    /// File ▸ New…: the size sheet, once the piece is saved or New is
    /// chosen twice.
    New,
    /// File ▸ Settings…: the settings panel, opened or closed.
    Settings,
    /// Image ▸ Mirror ▸ an axis, by its index in `Axis::ALL`.
    Axis(usize),
    /// The options bar's Mask: the layer masked to the selection (Alt
    /// hides), or a mask it has replaced by the selection.
    SelectionMask,
    /// Layer ▸ Mask ▸ Invert, Replace with selection, Apply, Disable or
    /// Enable, Delete.
    Mask(MaskOp),
    /// Layer ▸ Mask ▸ Load as selection (Shift adds, Alt subtracts).
    LoadMask,
    /// Layer ▸ Duplicate: every selected layer.
    Duplicate,
    /// Select ▸ All layers ([102]).
    AllLayers,
    /// Layer ▸ New adjustment layer ▸ Blur, Noise or Hue/Saturation
    /// ([140], [155]): above the current layer, over the whole canvas or
    /// the selection; Alt + click hides it all, the Brush in hand.
    NewAdjustment(Fresh),
    /// Layer ▸ Rename layer…: the current row's name, to type over.
    Rename,
    /// Layer ▸ Rasterise ([164]): the layer's mask and its HSL and
    /// brightness/contrast baked into its pixels, one undo step.
    Rasterise,
    /// The canvas's right-click Paste ([250]): Mod + V's, but a picture
    /// copied in Files lands where the canvas was right-clicked.
    PasteHere,
    /// File ▸ Open recent ▸ a piece, by its place in the list ([484]).
    Recent(usize),
    /// File ▸ Open recent ▸ Clear list.
    ClearRecent,
}

/// The item with the id `id`, or `None` for one Z doesn't have (a
/// submenu's own id is never chosen).
pub fn item(id: &str) -> Option<Item> {
    let key = |action| Some(Item::Key(action));
    let canvas = |key: CanvasKey| Some(Item::Key(Action::Canvas(key)));
    let select = |key: SelectKey| canvas(CanvasKey::Select(key));
    match id {
        "file.new" => Some(Item::New),
        "file.open" => key(Action::Open),
        "file.import" => key(Action::Import),
        "file.save" => key(Action::Save),
        "file.save-as" => key(Action::SaveAs),
        "file.export" => key(Action::Export),
        "file.export-layer" => key(Action::ExportLayer),
        "file.settings" => Some(Item::Settings),
        "file.recent-clear" => Some(Item::ClearRecent),
        _ if id.starts_with("file.recent.") => id["file.recent.".len()..].parse().ok().map(Item::Recent),
        "edit.undo" => canvas(CanvasKey::Undo),
        "edit.redo" => canvas(CanvasKey::Redo),
        "edit.clipboard-cut" => key(Action::Cut),
        "edit.clipboard-copy" => key(Action::Copy),
        "edit.paste" => key(Action::Paste),
        "edit.paste-here" => Some(Item::PasteHere),
        "edit.cut" => select(SelectKey::Cut),
        "edit.copy" => select(SelectKey::Copy),
        "edit.clear" => select(SelectKey::Delete),
        "edit.keys" => key(Action::OpenSheet),
        "image.canvas-size" => key(Action::CanvasSize),
        "image.clip" => key(Action::Clip),
        "image.mirror" => key(Action::Mirror),
        "image.axis-0" => Some(Item::Axis(0)),
        "image.axis-1" => Some(Item::Axis(1)),
        "image.axis-2" => Some(Item::Axis(2)),
        "image.mirror-duplicate" => key(Action::MirrorDuplicate),
        "image.deeper" => key(Action::Deeper),
        "layer.new-adjustment.blur" => Some(Item::NewAdjustment(Fresh::Blur)),
        "layer.new-adjustment.noise" => Some(Item::NewAdjustment(Fresh::Noise)),
        "layer.new-adjustment.hsv" => Some(Item::NewAdjustment(Fresh::Hsv)),
        "layer.rename" => Some(Item::Rename),
        "layer.duplicate" => Some(Item::Duplicate),
        "layer.delete" => key(Action::DeleteLayers),
        "layer.add-mask" => key(Action::AddMask { hides: false }),
        "layer.add-hiding-mask" => key(Action::AddMask { hides: true }),
        "layer.selection-mask" => Some(Item::SelectionMask),
        "layer.mask.invert" => Some(Item::Mask(MaskOp::Invert)),
        "layer.mask.from-selection" => Some(Item::Mask(MaskOp::FromSelection)),
        "layer.mask.load" => Some(Item::LoadMask),
        "layer.mask.view" => key(Action::ViewMask),
        "layer.mask.apply" => Some(Item::Mask(MaskOp::Apply)),
        "layer.mask.toggle" => Some(Item::Mask(MaskOp::Toggle)),
        "layer.mask.delete" => Some(Item::Mask(MaskOp::Delete)),
        "layer.hsl" => key(Action::Adjust),
        "layer.rasterise" => Some(Item::Rasterise),
        "layer.flip-h" => key(Action::Flip { across: true }),
        "layer.flip-v" => key(Action::Flip { across: false }),
        "layer.arrange.front" => canvas(CanvasKey::Arrange(Arrange::Top)),
        "layer.arrange.forward" => canvas(CanvasKey::Arrange(Arrange::Up)),
        "layer.arrange.backward" => canvas(CanvasKey::Arrange(Arrange::Down)),
        "layer.arrange.back" => canvas(CanvasKey::Arrange(Arrange::Bottom)),
        "layer.merge" => canvas(CanvasKey::Merge(Merge::Down)),
        "layer.merge-visible" => canvas(CanvasKey::Merge(Merge::Visible)),
        "layer.flatten" => canvas(CanvasKey::Merge(Merge::Flatten)),
        "select.all" => select(SelectKey::All),
        "select.all-layers" => Some(Item::AllLayers),
        "select.deselect" => select(SelectKey::Deselect),
        "select.reselect" => select(SelectKey::Reselect),
        "select.invert" => select(SelectKey::Invert),
        "select.feather" => select(SelectKey::Feather),
        "select.cut-out" => key(Action::CutOut),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every id `ui/app.slint` gives an item is one Z runs, but a
    /// submenu's own; and every item Z runs is in the window.
    #[test]
    fn every_id_in_the_window_is_an_item() {
        let window = include_str!("../ui/app.slint");
        let submenus = ["file.recent", "layer.mask", "layer.arrange", "image.mirror-menu", "layer.new-adjustment"];
        let ids: Vec<&str> = window
            .split("id: \"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .chain(window.split("menu-chosen(\"").skip(1).filter_map(|rest| rest.split('"').next()))
            .collect();
        assert!(ids.len() > 40, "the menus are there: {}", ids.len());
        for id in &ids {
            assert!(item(id).is_some() || submenus.contains(id), "{id} is an item");
        }
        for id in submenus {
            assert!(item(id).is_none(), "{id} opens a submenu");
        }
        // Every item is reachable from the window.
        let mut reached: Vec<Item> = ids.iter().filter_map(|id| item(id)).collect();
        reached.dedup();
        for expected in [
            Item::New,
            Item::Settings,
            Item::AllLayers,
            Item::Duplicate,
            Item::Key(Action::DeleteLayers),
            Item::Key(Action::AddMask { hides: false }),
            Item::Key(Action::AddMask { hides: true }),
            Item::LoadMask,
            Item::Rename,
            Item::Rasterise,
            Item::Key(Action::Copy),
            Item::Key(Action::Cut),
            Item::Key(Action::Paste),
            Item::PasteHere,
            Item::NewAdjustment(Fresh::Blur),
            Item::NewAdjustment(Fresh::Noise),
            Item::NewAdjustment(Fresh::Hsv),
            Item::Key(Action::Deeper),
        ] {
            assert!(reached.contains(&expected), "{expected:?}");
        }
    }
}
