//! The tool bar as the user arranges it ([105]): the slots' order and the
//! hidden ones, set in the settings panel and kept in Z's settings file
//! (`zyme_io::settings`) under `toolbar`:
//!
//! ```json
//! "toolbar": { "order": ["move", "blur", …, "select", "shape"], "hidden": ["noise"] }
//! ```
//!
//! A slot is a tool, or the Select tool ([166], `select`), whose kinds are
//! the selection tools, stored as `select`. Slots are stored by name
//! (`tools::id`), never by index or by the name on screen, so the order
//! outlives tools added, moved or renamed later: a stored name with no slot
//! any more is skipped, and a slot the file doesn't name (a new one) goes at
//! the end, shown. Hiding takes a slot off the bar only: its key still picks
//! it up. Reset takes the key out of the file, back to `tools::ALL`'s order
//! with every slot shown.
//!
//! Before [130] each selection tool had a slot of its own, and a name of
//! any of Select's kinds (`select::Member::id`) may be in an older file.
//! Such a file still reads: Select takes the place of the first of them it
//! names, the rest of the order as it was, and it's hidden only if every
//! selection tool was.
//!
//! Select's kind last used is kept beside it under `select` (a
//! `select::Member::id`), so Reset doesn't forget it.

use std::io;
use std::path::PathBuf;

use serde_json::Value;
use zyme_canvas::Kind;
use zyme_canvas::select::{self, Member};

use crate::tools;
use zyme_io::settings;

/// The key in `z.json`.
const KEY: &str = "toolbar";
/// Select's kind last used, in `z.json`.
const FACE: &str = "select";
/// Select's name in the stored order.
const GROUP: &str = "select";

/// A place on the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// A tool of its own.
    Tool(Kind),
    /// The Select tool, the selection tools its kinds ([166]).
    Select,
}

impl Slot {
    /// Its name in the settings file.
    fn id(self) -> &'static str {
        match self {
            Slot::Tool(tool) => tools::id(tool),
            Slot::Select => GROUP,
        }
    }

    /// Its name in the settings panel and the status line.
    pub fn name(self) -> &'static str {
        match self {
            Slot::Tool(tool) => tools::name(tool),
            Slot::Select => "Select",
        }
    }

    /// Its key, as the settings panel's row and the status line say it.
    pub fn key(self) -> &'static str {
        match self {
            Slot::Tool(tool) => tools::key(tool),
            Slot::Select => SELECT_KEY,
        }
    }

    /// Its documentation entry ([265]): `z/blur`, a page in `docs/z/`,
    /// named as the tool is on screen (`z/gwarp`, [470]). Select's one page
    /// covers every kind.
    pub fn docs(self) -> String {
        let page = match self {
            Slot::Tool(tool) => tools::page(tool),
            Slot::Select => GROUP,
        };
        format!("{}/{page}", crate::SLUG)
    }

    /// Its hover tip on the bar: its name and its key ([473]).
    pub fn hint(self) -> String {
        match self {
            Slot::Tool(tool) => tools::hint(tool),
            Slot::Select => format!("Select — {SELECT_KEY}"),
        }
    }

    /// The slot a tool sits in.
    pub fn of(tool: Kind) -> Slot {
        if select::holds(tool) { Slot::Select } else { Slot::Tool(tool) }
    }

    /// The slot stored as `id`, the old names of the selection tools and
    /// of Select's kinds reading as Select.
    fn from_id(id: &str) -> Option<Slot> {
        if id == GROUP || Member::from_id(id).is_some() {
            return Some(Slot::Select);
        }
        tools::from_id(id).map(Slot::of)
    }
}

/// Select's key ([166]): every selection tool's.
pub const SELECT_KEY: &str = "Q";

/// Every slot, once each, in `tools::ALL`'s order: Select where its first
/// tool is.
pub fn default_order() -> Vec<Slot> {
    let mut order = Vec::new();
    for slot in tools::ALL.map(Slot::of) {
        if !order.contains(&slot) {
            order.push(slot);
        }
    }
    order
}

pub struct Toolbar {
    /// `<config>/zyme/z.json`; `None` without a config folder, when the
    /// arrangement lasts the session only.
    file: Option<PathBuf>,
    /// Every slot, once each, top first.
    order: Vec<Slot>,
    hidden: Vec<Slot>,
    /// Select's kind last used: Q takes it up.
    face: Member,
}

impl Toolbar {
    /// Reads the arrangement from `file`. A missing file, one that can't be
    /// read, or one with no `toolbar` gives the default.
    pub fn open(file: Option<PathBuf>) -> Toolbar {
        let stored = file.as_deref().and_then(settings::read);
        let (order, hidden) = parse(stored.as_ref().map_or(&Value::Null, |settings| &settings[KEY]));
        let face = stored
            .as_ref()
            .and_then(|settings| settings[FACE].as_str())
            .and_then(Member::from_id)
            .unwrap_or(select::DEFAULT);
        Toolbar { file, order, hidden, face }
    }

    /// Every slot, top first, hidden ones too: the settings panel's list.
    pub fn order(&self) -> &[Slot] {
        &self.order
    }

    /// The slots on the bar, top first.
    pub fn shown(&self) -> impl Iterator<Item = Slot> + '_ {
        self.order.iter().copied().filter(|&slot| self.is_shown(slot))
    }

    pub fn is_shown(&self, slot: Slot) -> bool {
        !self.hidden.contains(&slot)
    }

    /// Select's kind last used.
    pub fn face(&self) -> Member {
        self.face
    }

    /// `member` was used: Select takes it up from now on, this launch and
    /// the next. `Ok(false)` if it already did.
    pub fn use_member(&mut self, member: Member) -> io::Result<bool> {
        if member == self.face {
            return Ok(false);
        }
        self.face = member;
        match &self.file {
            Some(file) => settings::store(file, FACE, Some(Value::from(member.id()))).map(|()| true),
            None => Ok(true),
        }
    }

    /// Shows or hides the slot at `row` of the list. `Ok(false)` if there's
    /// no such row.
    pub fn toggle(&mut self, row: usize) -> io::Result<bool> {
        let Some(&slot) = self.order.get(row) else { return Ok(false) };
        if self.is_shown(slot) {
            self.hidden.push(slot);
        } else {
            self.hidden.retain(|&hidden| hidden != slot);
        }
        self.save().map(|()| true)
    }

    /// Moves the slot at row `from` of the list to row `to`. `Ok(false)` if
    /// nothing moved.
    pub fn move_slot(&mut self, from: usize, to: usize) -> io::Result<bool> {
        if from == to || from >= self.order.len() || to >= self.order.len() {
            return Ok(false);
        }
        let slot = self.order.remove(from);
        self.order.insert(to, slot);
        self.save().map(|()| true)
    }

    /// Back to the default order, every slot shown. Select's kind stays.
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
        let ids = |slots: &[Slot]| slots.iter().map(|&slot| slot.id()).collect::<Vec<_>>();
        let toolbar = serde_json::json!({ "order": ids(&self.order), "hidden": ids(&self.hidden) });
        settings::store(file, KEY, Some(toolbar))
    }
}

/// The order and the hidden slots in a stored `toolbar`: names no slot has
/// any more, and repeats, skipped; slots it doesn't name appended in the
/// default order. Anything that isn't a list reads as an empty one. The
/// selection tools' old names read as Select, at the first one's place;
/// Select is hidden if `select` is, or if every one of them is.
fn parse(toolbar: &Value) -> (Vec<Slot>, Vec<Slot>) {
    let ids =
        |key: &str| -> Vec<&str> { toolbar[key].as_array().into_iter().flatten().filter_map(Value::as_str).collect() };
    let slots = |ids: &[&str]| -> Vec<Slot> {
        let mut slots = Vec::new();
        for slot in ids.iter().filter_map(|id| Slot::from_id(id)) {
            if !slots.contains(&slot) {
                slots.push(slot);
            }
        }
        slots
    };
    let mut order = slots(&ids("order"));
    order.extend(default_order().into_iter().filter(|slot| !order.contains(slot)).collect::<Vec<_>>());
    let stored = ids("hidden");
    let every_one = select::KINDS.iter().all(|&tool| stored.contains(&tools::id(tool)));
    let hidden = slots(&stored)
        .into_iter()
        .filter(|&slot| slot != Slot::Select || stored.contains(&GROUP) || every_one)
        .collect();
    (order, hidden)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("zyme-z-toolbar-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = settings::beside(&dir.join("zyme/io.json"), crate::SLUG).expect("beside");
        (dir, file)
    }

    #[test]
    fn the_default_folds_the_selection_tools_into_one_slot() {
        let order = default_order();
        assert_eq!(order.len(), tools::ALL.len() - select::KINDS.len() + 1);
        assert_eq!(order.iter().filter(|&&slot| slot == Slot::Select).count(), 1);
        assert_eq!(order[7], Slot::Select, "where Marquee was");
        assert_eq!(order.last(), Some(&Slot::Tool(Kind::Shape)));
        assert!(!order.iter().any(|slot| matches!(slot, Slot::Tool(tool) if select::holds(*tool))));
        assert_eq!(Slot::Select.key(), "Q");
        assert!(select::KINDS.iter().all(|&tool| tools::key(tool) == Slot::Select.key()));
    }

    #[test]
    fn the_arrangement_is_kept_by_name_and_survives_a_restart() {
        let (dir, file) = scratch("kept");
        let toolbar = Toolbar::open(Some(file.clone()));
        assert_eq!(toolbar.order(), default_order(), "nothing stored: the default");
        assert!(toolbar.shown().eq(default_order()));

        let mut toolbar = Toolbar::open(Some(file.clone()));
        assert!(toolbar.move_slot(0, 2).expect("written"), "Move down two");
        assert!(toolbar.toggle(0).expect("written"), "Blur, now first, hidden");
        assert!(!toolbar.move_slot(3, 3).expect("nothing"), "no move");
        assert!(!toolbar.toggle(99).expect("nothing"), "no such row");
        let expected = [Slot::Tool(Kind::Blur), Slot::Tool(Kind::Noise), Slot::Tool(Kind::Move)];
        assert_eq!(toolbar.order()[..3], expected);
        assert!(!toolbar.is_shown(Slot::Tool(Kind::Blur)));
        assert_eq!(toolbar.shown().next(), Some(Slot::Tool(Kind::Noise)));

        // Select moves and hides as one.
        let group = toolbar.order().iter().position(|&slot| slot == Slot::Select).expect("Select");
        assert!(toolbar.move_slot(group, 0).expect("written"));
        assert!(toolbar.toggle(0).expect("written"));
        assert!(!toolbar.is_shown(Slot::Select));

        // The next start reads the same, as names.
        let again = Toolbar::open(Some(file.clone()));
        assert_eq!(again.order(), toolbar.order());
        assert!(again.shown().eq(toolbar.shown()));
        let stored = settings::read(&file).expect("z.json");
        assert_eq!(stored[KEY]["order"][0], "select");
        assert_eq!(stored[KEY]["hidden"], serde_json::json!(["blur", "select"]));

        // Shown again.
        let mut again = again;
        again.toggle(0).expect("written");
        assert!(Toolbar::open(Some(file.clone())).is_shown(Slot::Select));

        // A tool gone (or renamed) is skipped, a repeat too, and a slot the
        // file doesn't name comes in at the end; the size New offers stays.
        fs::write(
            &file,
            r#"{"new": {"width": 777, "height": 333}, "toolbar": {"order": ["shape", "gone", "select", "shape"], "hidden": ["gone", "select", 3]}}"#,
        )
        .expect("scratch");
        let older = Toolbar::open(Some(file.clone()));
        assert_eq!(older.order().len(), default_order().len(), "every slot once");
        assert_eq!(older.order()[..3], [Slot::Tool(Kind::Shape), Slot::Select, Slot::Tool(Kind::Move)]);
        assert_eq!(older.order().last(), Some(&Slot::Tool(Kind::Warp)));
        assert!(!older.is_shown(Slot::Select));

        // Reset: the default, and the key out of the file, the rest kept.
        let mut older = older;
        older.reset().expect("written");
        assert_eq!(older.order(), default_order());
        assert!(older.shown().eq(default_order()));
        let stored = settings::read(&file).expect("z.json");
        assert!(stored.get(KEY).is_none());
        assert_eq!(stored["new"]["width"], 777);
        assert_eq!(Toolbar::open(Some(file)).order(), default_order());

        // No config folder: for the session.
        let mut session = Toolbar::open(None);
        session.toggle(0).expect("nothing to write");
        assert!(!session.is_shown(Slot::Tool(Kind::Move)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_order_from_before_select_maps_onto_it() {
        let (dir, file) = scratch("older");
        fs::create_dir_all(file.parent().expect("folder")).expect("scratch");
        // [105]'s file: each selection tool a slot, Lasso moved to the top.
        let old = |hidden: &str| {
            format!(
                r#"{{"toolbar": {{"order": ["lasso", "move", "blur", "noise", "erase", "smudge", "warp", "marquee", "quick", "wand", "shape"], "hidden": [{hidden}]}}}}"#
            )
        };
        fs::write(&file, old(r#""blur", "wand""#)).expect("scratch");
        let toolbar = Toolbar::open(Some(file.clone()));
        assert_eq!(toolbar.order().len(), default_order().len(), "the four are one");
        assert_eq!(toolbar.order()[..2], [Slot::Select, Slot::Tool(Kind::Move)], "where the first of them was");
        assert!(toolbar.is_shown(Slot::Select), "only Wand was hidden: Select stays");
        assert!(!toolbar.is_shown(Slot::Tool(Kind::Blur)));

        // Every one hidden: Select is.
        fs::write(&file, old(r#""marquee", "lasso", "quick", "wand""#)).expect("scratch");
        let mut toolbar = Toolbar::open(Some(file.clone()));
        assert!(!toolbar.is_shown(Slot::Select));
        assert!(toolbar.shown().all(|slot| slot != Slot::Select));

        // The next change writes the new names.
        toolbar.toggle(1).expect("written");
        let stored = settings::read(&file).expect("z.json");
        assert_eq!(stored[KEY]["order"][0], "select");
        assert_eq!(stored[KEY]["hidden"], serde_json::json!(["select", "move"]));

        // An order naming the seven kinds, as the flyout listed them: one
        // Select where the first was, the others' order kept.
        fs::write(
            &file,
            r#"{"toolbar": {"order": ["blur", "move", "marquee", "ellipse", "lasso", "polygon", "magnetic", "quick", "wand", "shape", "noise"], "hidden": ["polygon"]}}"#,
        )
        .expect("scratch");
        let toolbar = Toolbar::open(Some(file.clone()));
        assert_eq!(toolbar.order().len(), default_order().len());
        let start = [Slot::Tool(Kind::Blur), Slot::Tool(Kind::Move), Slot::Select, Slot::Tool(Kind::Shape)];
        assert_eq!(toolbar.order()[..4], start);
        assert_eq!(toolbar.order()[4], Slot::Tool(Kind::Noise));
        assert!(toolbar.is_shown(Slot::Select), "one kind hidden: Select stays");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_face_is_the_last_used_and_outlives_a_restart_and_a_reset() {
        let (dir, file) = scratch("face");
        let mut toolbar = Toolbar::open(Some(file.clone()));
        assert_eq!(toolbar.face(), select::DEFAULT);
        assert!(!toolbar.use_member(select::DEFAULT).expect("nothing to write"));
        assert!(toolbar.use_member(Member::Polygon).expect("written"));
        assert_eq!(Toolbar::open(Some(file.clone())).face(), Member::Polygon);
        assert_eq!(settings::read(&file).expect("z.json")[FACE], "polygon");

        toolbar.reset().expect("written");
        assert_eq!(Toolbar::open(Some(file.clone())).face(), Member::Polygon, "Reset is the arrangement's");

        // A face no member has any more: the default.
        fs::write(&file, r#"{"select": "gone"}"#).expect("scratch");
        assert_eq!(Toolbar::open(Some(file)).face(), select::DEFAULT);
        let _ = fs::remove_dir_all(&dir);
    }
}
