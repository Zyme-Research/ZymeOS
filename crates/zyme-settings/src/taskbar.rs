//! The `"taskbar"` area ([307]): the apps pinned to the shell's taskbar, in
//! the order they were pinned. `zyme-shell` writes it (the start menu's
//! **Pin to taskbar**, a pin's **Unpin from taskbar**) and follows it;
//! Settings has no page for it.
//!
//! ```json
//! "taskbar": { "pins": ["zyme-z", "zyme-files"] }
//! ```
//!
//! Each a `.desktop` file's name without its extension, as the start menu
//! finds apps. Nothing saved is no pins. A pin whose app isn't installed
//! stays in the list: the shell just doesn't show it, so it's there again
//! when the app is. The library half: the shell reads this with no UI
//! toolkit.

use serde::{Deserialize, Serialize};

use crate::Settings;

/// The area's name in `settings.json`.
pub const AREA: &str = "taskbar";

/// The area as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Taskbar {
    /// The pinned apps' `.desktop` ids, first pinned first. Always written,
    /// empty too: the store keeps a field an area doesn't write, so leaving
    /// it out would keep the last pin.
    pub pins: Vec<String>,
}

impl Taskbar {
    pub fn read(settings: &Settings) -> Taskbar {
        settings.area(AREA)
    }

    /// Whether the app with this `.desktop` id is pinned.
    pub fn pinned(&self, desktop_id: &str) -> bool {
        self.pins.iter().any(|pin| pin == desktop_id)
    }

    /// Pins the app, after the others; one already pinned stays where it is.
    pub fn pin(&mut self, desktop_id: &str) {
        if !desktop_id.is_empty() && !self.pinned(desktop_id) {
            self.pins.push(desktop_id.to_owned());
        }
    }

    /// Unpins the app; the others keep their order.
    pub fn unpin(&mut self, desktop_id: &str) {
        self.pins.retain(|pin| pin != desktop_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Scratch;
    use crate::{Follow, Store};
    use serde_json::json;

    fn from(value: serde_json::Value) -> Taskbar {
        let settings = Settings::from_json(json!({ "taskbar": value }).to_string().as_bytes()).expect("json");
        Taskbar::read(&settings)
    }

    #[test]
    fn nothing_is_pinned_until_something_is() {
        assert!(Taskbar::read(&Settings::default()).pins.is_empty(), "no area");
        assert!(from(json!({})).pins.is_empty(), "no field");
        assert!(from(json!({ "pins": "zyme-z" })).pins.is_empty(), "not a list");
        assert!(from(json!({ "pins": ["zyme-z", 3] })).pins.is_empty(), "not a list of names");
        assert_eq!(from(json!({ "pins": ["zyme-z", "zyme-files"] })).pins, ["zyme-z", "zyme-files"]);
    }

    #[test]
    fn pins_keep_the_order_they_were_pinned_in() {
        let mut taskbar = Taskbar::default();
        taskbar.pin("zyme-z");
        taskbar.pin("zyme-files");
        taskbar.pin("zyme-z");
        taskbar.pin("");
        assert_eq!(taskbar.pins, ["zyme-z", "zyme-files"], "pinned once, and never a nameless one");
        assert!(taskbar.pinned("zyme-files") && !taskbar.pinned("zyme-look"));
        taskbar.pin("zyme-look");
        taskbar.unpin("zyme-files");
        assert_eq!(taskbar.pins, ["zyme-z", "zyme-look"]);
        taskbar.unpin("zyme-files");
        assert_eq!(taskbar.pins, ["zyme-z", "zyme-look"], "unpinning what isn't pinned changes nothing");
    }

    /// Through the file: written whole beside the other areas, unknown
    /// fields kept, the last pin's leaving written too, and a follower sees
    /// each change.
    #[test]
    fn the_area_is_written_beside_the_others_and_followed() {
        let scratch = Scratch::new("taskbar");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        store
            .write(
                &Settings::from_json(
                    json!({ "taskbar": { "pins": ["zyme-z"], "later": 1 }, "theme": { "name": "grey" } })
                        .to_string()
                        .as_bytes(),
                )
                .expect("json"),
            )
            .expect("write");
        let mut follow = Follow::new(store.clone());
        assert_eq!(Taskbar::read(follow.settings()).pins, ["zyme-z"]);

        let change = |edit: fn(&mut Taskbar)| {
            store
                .change(|settings| {
                    let mut taskbar = Taskbar::read(settings);
                    edit(&mut taskbar);
                    settings.set_area(AREA, &taskbar).expect("serialise");
                })
                .expect("write")
        };
        assert!(change(|taskbar| taskbar.pin("zyme-files")));
        assert!(follow.refresh(), "the follower sees the pin");
        assert_eq!(Taskbar::read(follow.settings()).pins, ["zyme-z", "zyme-files"]);
        assert_eq!(follow.settings().get(AREA, "later"), Some(&json!(1)), "a field this version doesn't know stays");
        assert_eq!(follow.settings().get("theme", "name"), Some(&json!("grey")), "and the other areas");
        assert!(!change(|taskbar| taskbar.pin("zyme-files")), "pinned already: nothing written");

        assert!(change(|taskbar| {
            taskbar.unpin("zyme-z");
            taskbar.unpin("zyme-files");
        }));
        assert!(follow.refresh());
        assert!(Taskbar::read(follow.settings()).pins.is_empty(), "the last pin leaves too");
        assert_eq!(follow.settings().get(AREA, "pins"), Some(&json!([])), "written empty, not left out");
    }
}
