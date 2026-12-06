//! Promise's menus ([204], Z's [121]): what each item of the menu bar
//! does, by the id `ui/app.slint` gives it (`menu-chosen`). An item that a
//! key also does is that key's `Action`, so a menu and its key can't drift
//! apart; the rest are Promise's own (`Item`). `Studio::menu` runs them, and
//! the tests go through it as the window does.
//!
//! Only the menus Promise has commands for: File, Edit, Image and Select.
//! Image holds the whole-canvas effects ([207]): Blur…, Noise… and
//! Hue/Saturation…, each committing the picture in hand and opening a
//! sheet whose Apply bakes it into the ground. Select ([208]) is Z's less
//! All layers: All, Deselect, Reselect, Inverse, Feather… and Cut out
//! subject, which here erases the rest of the picture in hand for good.
//! File gains Export picture as PNG ([224], Z's Export layer as PNG), the
//! picture in hand written as it is, never committed.
//! Edit gains Cut (what's selected into hand) and Clear. Z's Layer menu
//! holds what Promise doesn't have (Clip to canvas, Mirror, a layer
//! stack). There's no Copy (`apps/promise.md` §2); Edit ▸ Paste and the
//! canvas's right-click Paste take only pictures copied in Files or on the
//! desktop ([250]).

use zyme_canvas::SelectKey;
use zyme_canvas::keys::CanvasKey;

use crate::effects::Whole;
use crate::keys::Action;

/// What a menu item asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Item {
    /// What a key does: the item shows that key.
    Key(Action),
    /// File ▸ New: the piece cleared, once it's saved or New is chosen
    /// twice. Click only, so no key (`core/app-feel.md` §3.4).
    New,
    /// File ▸ Settings…: the settings panel, opened or closed.
    Settings,
    /// Image ▸ Blur…, Noise… or Hue/Saturation…: the picture in hand
    /// committed, then the kind's sheet over the canvas ([207]). No key:
    /// new items start in menus, as Z's adjustment layers do.
    Effect(Whole),
    /// The canvas's right-click Paste ([250]): Mod + V's, but the picture
    /// lands where the canvas was right-clicked.
    PasteHere,
    /// File ▸ Open recent ▸ a piece, by its place in the list ([484]).
    Recent(usize),
    /// File ▸ Open recent ▸ Clear list.
    ClearRecent,
}

/// The item with the id `id`, or `None` for one Promise doesn't have.
pub fn item(id: &str) -> Option<Item> {
    let key = |action| Some(Item::Key(action));
    let select = |key: SelectKey| Some(Item::Key(Action::Canvas(CanvasKey::Select(key))));
    match id {
        "file.new" => Some(Item::New),
        "file.import" => key(Action::Import),
        "file.save" => key(Action::Save),
        "file.export" => key(Action::Export),
        "file.export-picture" => key(Action::ExportPicture),
        "file.settings" => Some(Item::Settings),
        "file.recent-clear" => Some(Item::ClearRecent),
        _ if id.starts_with("file.recent.") => id["file.recent.".len()..].parse().ok().map(Item::Recent),
        "edit.commit" => key(Action::Commit),
        "edit.throw-away" => key(Action::ThrowAway),
        "edit.cut" => key(Action::Cut),
        "edit.paste" => key(Action::Paste),
        "edit.paste-here" => Some(Item::PasteHere),
        "edit.clear" => select(SelectKey::Delete),
        "edit.flip-h" => key(Action::Flip { across: true }),
        "edit.flip-v" => key(Action::Flip { across: false }),
        "edit.keys" => key(Action::OpenSheet),
        "image.blur" => Some(Item::Effect(Whole::Blur)),
        "image.noise" => Some(Item::Effect(Whole::Noise)),
        "image.hsv" => Some(Item::Effect(Whole::Hsv)),
        "select.all" => select(SelectKey::All),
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

    /// Every id `ui/app.slint` gives an item is one Promise runs, and every
    /// command Promise has is in the window.
    #[test]
    fn every_id_in_the_window_is_an_item() {
        let window = include_str!("../ui/app.slint");
        let ids: Vec<&str> = window
            .split("id: \"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .chain(window.split("menu-chosen(\"").skip(1).filter_map(|rest| rest.split('"').next()))
            .collect();
        // Open recent's own id opens its submenu, filled by the app ([484]).
        for id in &ids {
            assert!(item(id).is_some() || *id == "file.recent", "{id} is an item");
        }
        assert!(item("file.recent").is_none());
        assert_eq!(item("file.recent.3"), Some(Item::Recent(3)));
        assert_eq!(item("file.recent-clear"), Some(Item::ClearRecent));
        let reached: Vec<Item> = ids.iter().filter_map(|id| item(id)).collect();
        for expected in [
            Item::New,
            Item::Settings,
            Item::Key(Action::Import),
            Item::Key(Action::Save),
            Item::Key(Action::Export),
            Item::Key(Action::ExportPicture),
            Item::Key(Action::Commit),
            Item::Key(Action::ThrowAway),
            Item::Key(Action::Flip { across: true }),
            Item::Key(Action::Flip { across: false }),
            Item::Key(Action::OpenSheet),
            Item::Effect(Whole::Blur),
            Item::Effect(Whole::Noise),
            Item::Effect(Whole::Hsv),
            Item::Key(Action::Cut),
            Item::Key(Action::Paste),
            Item::PasteHere,
            Item::Key(Action::CutOut),
            Item::Key(Action::Canvas(CanvasKey::Select(SelectKey::Delete))),
            Item::Key(Action::Canvas(CanvasKey::Select(SelectKey::All))),
            Item::Key(Action::Canvas(CanvasKey::Select(SelectKey::Deselect))),
            Item::Key(Action::Canvas(CanvasKey::Select(SelectKey::Reselect))),
            Item::Key(Action::Canvas(CanvasKey::Select(SelectKey::Invert))),
            Item::Key(Action::Canvas(CanvasKey::Select(SelectKey::Feather))),
        ] {
            assert!(reached.contains(&expected), "{expected:?}");
        }
        for gone in ["file.save-as", "edit.copy", "edit.clipboard-copy", "edit.undo", "select.all-layers"] {
            assert!(item(gone).is_none(), "{gone}");
        }
    }
}
