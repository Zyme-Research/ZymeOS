//! The tool bar as the user arranges it ([105]): the tools' order and the
//! hidden ones, set in the settings panel and kept in Z's settings file
//! (`settings`) under `toolbar`:
//!
//! ```json
//! "toolbar": { "order": ["move", "blur", …], "hidden": ["noise"] }
//! ```
//!
//! Tools are stored by `tools::id`, never by index or by the name on
//! screen, so the order outlives tools added, moved or renamed later: a
//! stored name with no tool any more is skipped, and a tool the file
//! doesn't name (a new one) goes at the end, shown. Hiding takes a tool off
//! the bar only: its key still picks it up. Reset takes the key out of the
//! file, back to `tools::ALL`'s order with every tool shown.

use std::io;
use std::path::PathBuf;

use serde_json::Value;
use zyme_canvas::Kind;

use crate::{settings, tools};

/// The key in `z.json`.
const KEY: &str = "toolbar";

pub struct Toolbar {
    /// `<config>/zyme/z.json`; `None` without a config folder, when the
    /// arrangement lasts the session only.
    file: Option<PathBuf>,
    /// Every tool, once each, top first.
    order: Vec<Kind>,
    hidden: Vec<Kind>,
}

impl Toolbar {
    /// Reads the arrangement from `file`. A missing file, one that can't be
    /// read, or one with no `toolbar` gives the default.
    pub fn open(file: Option<PathBuf>) -> Toolbar {
        let stored = file.as_deref().and_then(settings::read);
        let (order, hidden) = parse(stored.as_ref().map_or(&Value::Null, |settings| &settings[KEY]));
        Toolbar { file, order, hidden }
    }

    /// Every tool, top first, hidden ones too: the settings panel's list.
    pub fn order(&self) -> &[Kind] {
        &self.order
    }

    /// The tools on the bar, top first.
    pub fn shown(&self) -> impl Iterator<Item = Kind> + '_ {
        self.order.iter().copied().filter(|&tool| self.is_shown(tool))
    }

    pub fn is_shown(&self, tool: Kind) -> bool {
        !self.hidden.contains(&tool)
    }

    /// Shows or hides the tool at `row` of the list. `Ok(false)` if there's
    /// no such row.
    pub fn toggle(&mut self, row: usize) -> io::Result<bool> {
        let Some(&tool) = self.order.get(row) else { return Ok(false) };
        if self.is_shown(tool) {
            self.hidden.push(tool);
        } else {
            self.hidden.retain(|&hidden| hidden != tool);
        }
        self.save().map(|()| true)
    }

    /// Moves the tool at row `from` of the list to row `to`. `Ok(false)` if
    /// nothing moved.
    pub fn move_tool(&mut self, from: usize, to: usize) -> io::Result<bool> {
        if from == to || from >= self.order.len() || to >= self.order.len() {
            return Ok(false);
        }
        let tool = self.order.remove(from);
        self.order.insert(to, tool);
        self.save().map(|()| true)
    }

    /// Back to the default order, every tool shown.
    pub fn reset(&mut self) -> io::Result<()> {
        (self.order, self.hidden) = parse(&Value::Null);
        match &self.file {
            Some(file) => settings::store(file, KEY, None),
            None => Ok(()),
        }
    }

    /// Writes the arrangement to the file at once. The bar follows it
    /// whether or not the write works.
    fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        let ids = |tools: &[Kind]| tools.iter().map(|&tool| tools::id(tool)).collect::<Vec<_>>();
        let toolbar = serde_json::json!({ "order": ids(&self.order), "hidden": ids(&self.hidden) });
        settings::store(file, KEY, Some(toolbar))
    }
}

/// The order and the hidden tools in a stored `toolbar`: names no tool has
/// any more, and repeats, skipped; tools it doesn't name appended in the
/// default order. Anything that isn't a list reads as an empty one.
fn parse(toolbar: &Value) -> (Vec<Kind>, Vec<Kind>) {
    let named = |key: &str| -> Vec<Kind> {
        let mut tools = Vec::new();
        for tool in toolbar[key].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(tools::from_id) {
            if !tools.contains(&tool) {
                tools.push(tool);
            }
        }
        tools
    };
    let mut order = named("order");
    order.extend(tools::ALL.into_iter().filter(|tool| !order.contains(tool)).collect::<Vec<_>>());
    (order, named("hidden"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_arrangement_is_kept_by_name_and_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("zyme-z-toolbar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = settings::beside(&dir.join("zyme/io.json")).expect("beside");
        let toolbar = Toolbar::open(Some(file.clone()));
        assert_eq!(toolbar.order(), tools::ALL, "nothing stored: the default");
        assert!(toolbar.shown().eq(tools::ALL));

        let mut toolbar = Toolbar::open(Some(file.clone()));
        assert!(toolbar.move_tool(0, 2).expect("written"), "Move down two");
        assert!(toolbar.toggle(0).expect("written"), "Blur, now first, hidden");
        assert!(!toolbar.move_tool(3, 3).expect("nothing"), "no move");
        assert!(!toolbar.toggle(99).expect("nothing"), "no such row");
        let expected = [Kind::Blur, Kind::Noise, Kind::Move];
        assert_eq!(toolbar.order()[..3], expected);
        assert!(!toolbar.is_shown(Kind::Blur));
        assert_eq!(toolbar.shown().next(), Some(Kind::Noise));

        // The next start reads the same, as names.
        let again = Toolbar::open(Some(file.clone()));
        assert_eq!(again.order(), toolbar.order());
        assert!(again.shown().eq(toolbar.shown()));
        let stored = settings::read(&file).expect("z.json");
        assert_eq!(stored[KEY]["order"][0], "blur");
        assert_eq!(stored[KEY]["hidden"], serde_json::json!(["blur"]));

        // Shown again.
        let mut again = again;
        again.toggle(0).expect("written");
        assert!(Toolbar::open(Some(file.clone())).is_shown(Kind::Blur));

        // A tool gone (or renamed) is skipped, a repeat too, and a tool the
        // file doesn't name comes in at the end; the size New offers stays.
        fs::write(
            &file,
            r#"{"new": {"width": 777, "height": 333}, "toolbar": {"order": ["shape", "gone", "wand", "shape"], "hidden": ["gone", "wand", 3]}}"#,
        )
        .expect("scratch");
        let older = Toolbar::open(Some(file.clone()));
        assert_eq!(older.order().len(), tools::ALL.len(), "every tool once");
        assert_eq!(older.order()[..3], [Kind::Shape, Kind::Wand, Kind::Move]);
        assert_eq!(older.order().last(), Some(&Kind::Quick));
        assert!(!older.is_shown(Kind::Wand));

        // Reset: the default, and the key out of the file, the rest kept.
        let mut older = older;
        older.reset().expect("written");
        assert_eq!(older.order(), tools::ALL);
        assert!(older.shown().eq(tools::ALL));
        let stored = settings::read(&file).expect("z.json");
        assert!(stored.get(KEY).is_none());
        assert_eq!(stored["new"]["width"], 777);
        assert_eq!(Toolbar::open(Some(file)).order(), tools::ALL);

        // No config folder: for the session.
        let mut session = Toolbar::open(None);
        session.toggle(0).expect("nothing to write");
        assert!(!session.is_shown(Kind::Move));
        let _ = fs::remove_dir_all(&dir);
    }
}
