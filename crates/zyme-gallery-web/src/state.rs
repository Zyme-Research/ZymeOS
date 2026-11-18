//! The room: every canvas's place and whether it's hung, keyed by filename,
//! as the page saves it (`web/src/persistence.js`: a debounced save after a
//! change, a beacon on the way out). Kept as `room` in the app's settings
//! file, `<config>/zyme/gallery-web.json`, beside the other apps'; the plugin
//! kept it in the repo's `data/state.json`. Its shape is the page's
//! business: only `{version, canvases}` is checked, as the plugin checked it.

use std::io;
use std::path::Path;

use serde_json::{Value, json};
use zyme_io::settings;

const KEY: &str = "room";

fn empty() -> Value {
    json!({ "version": 1, "canvases": {} })
}

/// The room as last saved, or an empty one.
pub fn read(file: &Path) -> Value {
    settings::read(file)
        .and_then(|mut all| all.get_mut(KEY).map(Value::take))
        .filter(|room| room.get("canvases").is_some_and(Value::is_object))
        .unwrap_or_else(empty)
}

/// Why a room wasn't kept.
#[derive(Debug)]
pub enum Unkept {
    /// The body isn't JSON (answered 400).
    NotJson,
    /// The file couldn't be written (answered 500).
    Unwritten(io::Error),
}

/// Keeps the room the page sent. Its `canvases` must be an object (anything
/// else keeps none) and its `version` defaults to 1.
pub fn write(file: &Path, body: &[u8]) -> Result<(), Unkept> {
    let sent: Value =
        if body.is_empty() { json!({}) } else { serde_json::from_slice(body).map_err(|_| Unkept::NotJson)? };
    let canvases = sent.get("canvases").filter(|c| c.is_object()).cloned().unwrap_or_else(|| json!({}));
    let version = sent.get("version").filter(|v| v.as_u64().is_some_and(|n| n > 0)).cloned().unwrap_or(json!(1));
    settings::store(file, KEY, Some(json!({ "version": version, "canvases": canvases }))).map_err(Unkept::Unwritten)
}
