//! The tool bar as the user arranges it ([204], Z's [105]): the tools'
//! order and the hidden ones, set in the settings panel's TOOLBAR list and
//! kept in Promise's settings file (`zyme_io::settings`, `promise.json`)
//! under `toolbar`, as Z keeps its own in `z.json`:
//!
//! ```json
//! "toolbar": { "order": ["move", "blur", "noise", "erase", "smudge", "warp", "select", "shape"], "hidden": ["noise"] }
//! ```
//!
//! Tools are stored by name (`Tool::id`), never by index or by the name on
//! screen, so the order outlives tools added, moved or renamed later: a
//! stored name with no tool any more is skipped, and a tool the file
//! doesn't name (a new one) goes at the end, shown. Hiding takes a tool off
//! the bar only: its key still picks it up. Reset takes the key out of the
//! file, back to `Tool::ALL`'s order with every tool shown. Z's is the same
//! rule over its slots; Select ([208]) is one entry here as there
//! (`Tool::slot`, stored as `select`), whatever its kind in hand, and a
//! file from before it gets it at the end; so does Shape ([225], `shape`).

use std::io;
use std::path::PathBuf;

use zyme_io::settings::{self, Value};

use crate::tools::Tool;

/// The key in `promise.json`.
const KEY: &str = "toolbar";

pub struct Toolbar {
    /// `<config>/zyme/promise.json`; `None` without a config folder, when
    /// the arrangement lasts the session only.
    file: Option<PathBuf>,
    /// Every tool, once each, top first.
    order: Vec<Tool>,
    hidden: Vec<Tool>,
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
    pub fn order(&self) -> &[Tool] {
        &self.order
    }

    /// The tools on the bar, top first.
    pub fn shown(&self) -> impl Iterator<Item = Tool> + '_ {
        self.order.iter().copied().filter(|&tool| self.is_shown(tool))
    }

    /// Whether `tool` (at any of Select's kinds) is on the bar.
    pub fn is_shown(&self, tool: Tool) -> bool {
        !self.hidden.contains(&tool.slot())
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
        let ids = |tools: &[Tool]| Value::from(tools.iter().map(|tool| tool.id()).collect::<Vec<_>>());
        let toolbar = Value::from_iter([("order", ids(&self.order)), ("hidden", ids(&self.hidden))]);
        settings::store(file, KEY, Some(toolbar))
    }
}

/// The order and the hidden tools in a stored `toolbar`: names no tool has
/// any more, and repeats, skipped; tools it doesn't name appended in the
/// default order. Anything that isn't a list reads as an empty one.
fn parse(toolbar: &Value) -> (Vec<Tool>, Vec<Tool>) {
    let tools = |key: &str| -> Vec<Tool> {
        let mut tools = Vec::new();
        let stored = toolbar[key].as_array().into_iter().flatten().filter_map(Value::as_str);
        for tool in stored.filter_map(Tool::from_id) {
            if !tools.contains(&tool) {
                tools.push(tool);
            }
        }
        tools
    };
    let mut order = tools("order");
    let missing: Vec<Tool> = Tool::ALL.into_iter().filter(|tool| !order.contains(tool)).collect();
    order.extend(missing);
    (order, tools("hidden"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("zyme-promise-toolbar-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = settings::beside(&dir.join("zyme/io.json"), crate::SLUG).expect("beside");
        (dir, file)
    }

    #[test]
    fn the_arrangement_is_kept_by_name_and_survives_a_restart() {
        let (dir, file) = scratch("kept");
        let toolbar = Toolbar::open(Some(file.clone()));
        assert_eq!(toolbar.order(), Tool::ALL, "nothing stored: the default");
        assert!(toolbar.shown().eq(Tool::ALL));

        let mut toolbar = Toolbar::open(Some(file.clone()));
        assert!(toolbar.move_tool(0, 2).expect("written"), "Move down two");
        assert!(toolbar.toggle(0).expect("written"), "Blur, now first, hidden");
        assert!(!toolbar.move_tool(3, 3).expect("nothing"), "no move");
        assert!(!toolbar.toggle(99).expect("nothing"), "no such row");
        assert_eq!(toolbar.order()[..3], [Tool::Blur, Tool::Noise, Tool::Move]);
        assert!(!toolbar.is_shown(Tool::Blur));
        assert_eq!(toolbar.shown().next(), Some(Tool::Noise));

        // The next start reads the same, as names, in promise.json.
        let again = Toolbar::open(Some(file.clone()));
        assert_eq!(again.order(), toolbar.order());
        assert!(again.shown().eq(toolbar.shown()));
        let stored = settings::read(&file).expect("promise.json");
        assert_eq!(stored[KEY]["order"][0], "blur");
        assert_eq!(stored[KEY]["hidden"], Value::from(vec!["blur"]));
        assert_eq!(file.file_name().and_then(|name| name.to_str()), Some("promise.json"));

        // A tool gone (or renamed) is skipped, a repeat too, and a tool the
        // file doesn't name comes in at the end; the rest of the file stays.
        fs::write(
            &file,
            r#"{"other": 7, "toolbar": {"order": ["warp", "gone", "warp", "move"], "hidden": ["gone", "warp", 3]}}"#,
        )
        .expect("scratch");
        let mut older = Toolbar::open(Some(file.clone()));
        assert_eq!(older.order().len(), Tool::ALL.len(), "every tool once");
        assert_eq!(older.order()[..3], [Tool::Warp, Tool::Move, Tool::Blur]);
        assert_eq!(
            older.order()[older.order().len() - 2..],
            [Tool::Select(zyme_canvas::select::DEFAULT), Tool::Shape],
            "new: at the end, Shape ([225]) after Select"
        );
        assert!(older.is_shown(Tool::Select(zyme_canvas::select::Member::Lasso)));
        assert!(!older.is_shown(Tool::Warp));

        // Reset: the default, and the key out of the file, the rest kept.
        older.reset().expect("written");
        assert_eq!(older.order(), Tool::ALL);
        assert!(older.shown().eq(Tool::ALL));
        let stored = settings::read(&file).expect("promise.json");
        assert!(stored.get(KEY).is_none());
        assert_eq!(stored["other"], 7);

        // No config folder: for the session.
        let mut session = Toolbar::open(None);
        session.toggle(0).expect("nothing to write");
        assert!(!session.is_shown(Tool::Move));
        let _ = fs::remove_dir_all(&dir);
    }
}
