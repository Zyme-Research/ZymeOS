//! Promise's menus ([204], Z's [121]): what each item of the menu bar
//! does, by the id `ui/app.slint` gives it (`menu-chosen`). An item that a
//! key also does is that key's `Action`, so a menu and its key can't drift
//! apart; the rest are Promise's own (`Item`). `Studio::menu` runs them, and
//! the tests go through it as the window does.
//!
//! Only the menus Promise has commands for: File and Edit. Z's Image,
//! Layer and Select hold what Promise doesn't have (a canvas size to
//! change, Clip to canvas, Mirror, a layer stack, selections); Select comes
//! with the Select tool ([208]). There's no Copy or Paste
//! (`apps/promise.md` §2), and Cut arrives with Select.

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
}

/// The item with the id `id`, or `None` for one Promise doesn't have.
pub fn item(id: &str) -> Option<Item> {
    let key = |action| Some(Item::Key(action));
    match id {
        "file.new" => Some(Item::New),
        "file.import" => key(Action::Import),
        "file.save" => key(Action::Save),
        "file.export" => key(Action::Export),
        "file.settings" => Some(Item::Settings),
        "edit.commit" => key(Action::Commit),
        "edit.throw-away" => key(Action::ThrowAway),
        "edit.flip-h" => key(Action::Flip { across: true }),
        "edit.flip-v" => key(Action::Flip { across: false }),
        "edit.keys" => key(Action::OpenSheet),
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
        for id in &ids {
            assert!(item(id).is_some(), "{id} is an item");
        }
        let reached: Vec<Item> = ids.iter().filter_map(|id| item(id)).collect();
        for expected in [
            Item::New,
            Item::Settings,
            Item::Key(Action::Import),
            Item::Key(Action::Save),
            Item::Key(Action::Export),
            Item::Key(Action::Commit),
            Item::Key(Action::ThrowAway),
            Item::Key(Action::Flip { across: true }),
            Item::Key(Action::Flip { across: false }),
            Item::Key(Action::OpenSheet),
        ] {
            assert!(reached.contains(&expected), "{expected:?}");
        }
        for gone in ["file.save-as", "edit.copy", "edit.paste", "edit.clipboard-copy", "edit.undo"] {
            assert!(item(gone).is_none(), "{gone}");
        }
    }
}
