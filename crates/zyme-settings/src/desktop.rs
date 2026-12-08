//! The `"desktop"` area ([511]): the apps pinned to the desktop as icons,
//! in the order they were added. `zyme-shell` writes it (the start menu's
//! **Add to desktop** and **Remove from desktop**, a pinned icon's
//! **Remove from desktop** or Delete) and follows it; Settings has no page
//! for it.
//!
//! ```json
//! "desktop": { "pins": ["zyme-files", "zyme-z"] }
//! ```
//!
//! Each a `.desktop` file's name without its extension, as `taskbar.pins`
//! keeps them. It is not a file in `~/Desktop`, so Files never sees a pin.
//! Nothing saved is no pins. A pin whose app isn't installed stays in the
//! list: the shell just doesn't show it, so it's there again when the app
//! is. Where each pin sits is the desktop's layout's (`.zyme-desktop.json`),
//! as for any icon. The library half: the shell reads this with no UI
//! toolkit.

use serde::{Deserialize, Serialize};

use crate::Settings;

/// The area's name in `settings.json`.
pub const AREA: &str = "desktop";

/// The area as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desktop {
    /// The pinned apps' `.desktop` ids, first added first. Always written,
    /// empty too: the store keeps a field an area doesn't write, so leaving
    /// it out would keep the last pin.
    pub pins: Vec<String>,
}

impl Desktop {
    pub fn read(settings: &Settings) -> Desktop {
        settings.area(AREA)
    }

    /// Whether the app with this `.desktop` id is on the desktop.
    pub fn pinned(&self, desktop_id: &str) -> bool {
        self.pins.iter().any(|pin| pin == desktop_id)
    }

    /// Adds the app, after the others; one already there stays where it is.
    pub fn pin(&mut self, desktop_id: &str) {
        if !desktop_id.is_empty() && !self.pinned(desktop_id) {
            self.pins.push(desktop_id.to_owned());
        }
    }

    /// Removes the app; the others keep their order.
    pub fn unpin(&mut self, desktop_id: &str) {
        self.pins.retain(|pin| pin != desktop_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Scratch;
    use crate::taskbar::{self, Taskbar};
    use crate::{Follow, Store};
    use serde_json::json;

    fn from(value: serde_json::Value) -> Desktop {
        let settings = Settings::from_json(json!({ "desktop": value }).to_string().as_bytes()).expect("json");
        Desktop::read(&settings)
    }

    #[test]
    fn nothing_is_on_the_desktop_until_something_is() {
        assert!(Desktop::read(&Settings::default()).pins.is_empty(), "no area");
        assert!(from(json!({})).pins.is_empty(), "no field");
        assert!(from(json!({ "pins": "zyme-z" })).pins.is_empty(), "not a list");
        assert_eq!(from(json!({ "pins": ["zyme-files", "zyme-z"] })).pins, ["zyme-files", "zyme-z"]);
    }

    #[test]
    fn pins_keep_the_order_they_were_added_in() {
        let mut desktop = Desktop::default();
        desktop.pin("zyme-z");
        desktop.pin("zyme-files");
        desktop.pin("zyme-z");
        desktop.pin("");
        assert_eq!(desktop.pins, ["zyme-z", "zyme-files"], "added once, and never a nameless one");
        desktop.unpin("zyme-z");
        assert_eq!(desktop.pins, ["zyme-files"]);
        assert!(desktop.pinned("zyme-files") && !desktop.pinned("zyme-z"));
    }

    /// Through the file: written whole beside the other areas (the
    /// taskbar's pins untouched), and a follower sees each change.
    #[test]
    fn the_area_is_written_beside_the_taskbars_and_followed() {
        let scratch = Scratch::new("desktop");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        store
            .write(
                &Settings::from_json(json!({ "taskbar": { "pins": ["zyme-z"] } }).to_string().as_bytes())
                    .expect("json"),
            )
            .expect("write");
        let mut follow = Follow::new(store.clone());
        let change = |edit: fn(&mut Desktop)| {
            store
                .change(|settings| {
                    let mut desktop = Desktop::read(settings);
                    edit(&mut desktop);
                    settings.set_area(AREA, &desktop).expect("serialise");
                })
                .expect("write")
        };
        assert!(change(|desktop| desktop.pin("zyme-files")));
        assert!(follow.refresh(), "the follower sees the pin");
        assert_eq!(Desktop::read(follow.settings()).pins, ["zyme-files"]);
        assert_eq!(Taskbar::read(follow.settings()).pins, ["zyme-z"], "the taskbar's pins are another area");
        assert!(!change(|desktop| desktop.pin("zyme-files")), "there already: nothing written");
        assert!(change(|desktop| desktop.unpin("zyme-files")));
        assert!(follow.refresh());
        assert_eq!(follow.settings().get(AREA, "pins"), Some(&json!([])), "written empty, not left out");
        assert_eq!(follow.settings().get(taskbar::AREA, "pins"), Some(&json!(["zyme-z"])));
    }
}
