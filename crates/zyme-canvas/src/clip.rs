//! Clip to canvas ([150]): whether the layers' pixels past the canvas's
//! edge are hidden (on, the default) or shown dimmed under the matte (off).
//! It's one state, `Canvas::clip`, the same whatever tool is in hand; Move
//! no longer shows what hangs off by itself. It changes the display only:
//! the pixels past the edge are kept, saved and exported as before, and it
//! isn't saved in `.zyme`.
//!
//! It's app-wide and remembered across launches, under `clip` in the app's
//! own settings file (`zyme_io::settings`, `z.json`). The key is C
//! (`keys::clip`); Z also has a button for it at the right end of its
//! options bar and an Image menu item. All of them go through
//! `studio_glue!`'s `toggle_clip`, which flips it and writes it at once.
//! Promise has none since [202]: its edge crops at the commit, and its
//! canvas keeps the default, on.

use std::io;
use std::path::Path;

use zyme_io::settings::{self, Value};

/// Its name in an app's settings file.
pub const KEY: &str = "clip";

/// Whether `file` has Clip to canvas on: on unless it says off, so a
/// missing or unreadable file clips.
pub fn remembered(file: &Path) -> bool {
    settings::read(file).and_then(|stored| stored.get(KEY).and_then(Value::as_bool)).unwrap_or(true)
}

/// Writes Clip to canvas into `file`, keeping everything else in it.
pub fn remember(file: &Path, on: bool) -> io::Result<()> {
    settings::store(file, KEY, Some(Value::Bool(on)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_clips_unless_the_file_says_not() {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-clip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("z.json");
        assert!(remembered(&file), "no file: on");
        settings::store(&file, "new", Some(Value::from(1))).expect("another key");
        assert!(remembered(&file), "no key: on");
        remember(&file, false).expect("off");
        assert!(!remembered(&file));
        remember(&file, true).expect("on");
        assert!(remembered(&file));
        assert_eq!(settings::read(&file).expect("read")["new"], 1, "the rest stays");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
