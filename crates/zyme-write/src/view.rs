//! The View menu's switches ([261]): line numbers and word wrap, both on
//! by default, kept between runs in Write's settings file
//! (`zyme_io::settings`, `write.json`) under `view`:
//!
//! ```json
//! "view": { "numbers": true, "wrap": false }
//! ```
//!
//! A switch the file doesn't name, or names as anything but true or false,
//! is on.

use std::io;
use std::path::PathBuf;

use zyme_io::settings::{self, Value};

/// The key in `write.json`.
const KEY: &str = "view";

#[derive(Debug)]
pub struct View {
    /// `<config>/zyme/write.json`; `None` without a config folder, when the
    /// switches last the session only.
    file: Option<PathBuf>,
    /// The line-number gutter.
    pub numbers: bool,
    /// Long lines wrap at the window's edge rather than scroll sideways.
    pub wrap: bool,
}

impl View {
    /// Reads the switches from `file`; a missing or unreadable one gives
    /// both on.
    pub fn open(file: Option<PathBuf>) -> View {
        let stored = file.as_deref().and_then(settings::read);
        let view = stored.as_ref().map_or(&Value::Null, |settings| &settings[KEY]);
        let on = |key: &str| view[key].as_bool().unwrap_or(true);
        View { numbers: on("numbers"), wrap: on("wrap"), file }
    }

    /// The user's: `write.json` beside `io.json`.
    pub fn user() -> View {
        let file = zyme_io::Config::open().and_then(|config| settings::beside(config.file(), "write"));
        View::open(file)
    }

    /// Flips the line numbers and writes both switches at once. The window
    /// follows whether or not the write works.
    pub fn toggle_numbers(&mut self) -> io::Result<()> {
        self.numbers = !self.numbers;
        self.save()
    }

    /// Flips word wrap, as [`View::toggle_numbers`].
    pub fn toggle_wrap(&mut self) -> io::Result<()> {
        self.wrap = !self.wrap;
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        let view = Value::from_iter([("numbers", Value::Bool(self.numbers)), ("wrap", Value::Bool(self.wrap))]);
        settings::store(file, KEY, Some(view))
    }
}
