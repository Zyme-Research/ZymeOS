//! The `"lite"` area ([404]): Zyme Lite's own two choices, as its window
//! writes them and reads them back at the next open.
//!
//! ```json
//! "lite": { "threads": 4, "engine": "candle" }
//! ```
//!
//! `threads` is the Threads control: how many threads a blend runs on, 1 or
//! more. Nothing saved (no area, no field, 0, or not a number) is the
//! default, which `zyme_lite::threads` settles from the machine's cores, so
//! a later change of the rule reaches everyone who never chose.
//!
//! `engine` is which engine the window uses: nothing saved is ONNX Runtime
//! (`"ort"`), and `"candle"` is saved only once the person takes the
//! fallback the window offers when the ONNX files can't be fetched; the
//! window never switches by itself. Removing the models from the window
//! takes it out again.
//!
//! The second area that belongs to one app, after [`crate::gallery`]: Lite
//! keeps its Threads where the session's settings are, not a file of its own.

use serde::Deserialize;

use crate::Settings;

/// The area's name in `settings.json`.
pub const AREA: &str = "lite";

/// The engine word saved once the fallback is taken.
pub const CANDLE: &str = "candle";

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Lite {
    threads: Option<serde_json::Value>,
    engine: Option<String>,
}

/// The thread count chosen, if one was: 1 or more.
pub fn threads(settings: &Settings) -> Option<usize> {
    let lite: Lite = settings.area(AREA);
    lite.threads.and_then(|value| value.as_u64()).and_then(|count| usize::try_from(count).ok()).filter(|&n| n > 0)
}

/// Saves the thread count; `None` (or 0) takes it out, back to the default.
pub fn set_threads(settings: &mut Settings, threads: Option<usize>) {
    match threads.filter(|&n| n > 0) {
        Some(count) => settings.set(AREA, "threads", count.into()),
        None => {
            settings.remove(AREA, "threads");
        }
    }
}

/// Whether the person took the fallback engine, candle.
pub fn uses_candle(settings: &Settings) -> bool {
    let lite: Lite = settings.area(AREA);
    lite.engine.as_deref() == Some(CANDLE)
}

/// Saves the fallback taken (`true`), or takes it out (`false`): back to
/// ONNX Runtime, the default.
pub fn set_uses_candle(settings: &mut Settings, candle: bool) {
    if candle {
        settings.set(AREA, "engine", CANDLE.into());
    } else {
        settings.remove(AREA, "engine");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn from(value: serde_json::Value) -> Settings {
        Settings::from_json(json!({ "lite": value }).to_string().as_bytes()).expect("json")
    }

    #[test]
    fn nothing_saved_is_the_default_and_onnx_runtime() {
        assert_eq!(threads(&Settings::default()), None);
        assert!(!uses_candle(&Settings::default()));
        assert_eq!(threads(&from(json!({ "threads": 0 }))), None, "0 is no choice");
        assert_eq!(threads(&from(json!({ "threads": "four" }))), None, "not a number");
        assert_eq!(threads(&from(json!({ "threads": -2 }))), None);
        assert_eq!(threads(&from(json!("six"))), None, "not a section");
        assert!(!uses_candle(&from(json!({ "engine": "onnx" }))));
    }

    #[test]
    fn each_choice_round_trips_and_the_default_saves_as_nothing() {
        let mut settings = Settings::default();
        set_threads(&mut settings, Some(6));
        set_uses_candle(&mut settings, true);
        let settings = Settings::from_json(&settings.to_json()).expect("written");
        assert_eq!((threads(&settings), uses_candle(&settings)), (Some(6), true));
        let mut settings = settings;
        set_threads(&mut settings, None);
        set_uses_candle(&mut settings, false);
        assert!(settings.section(AREA).is_none(), "an area left empty goes");
    }
}
