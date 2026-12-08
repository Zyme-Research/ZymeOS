//! Where each desktop icon sits: a grid of cells, snapped, never shared.
//!
//! The files are the truth; the layout lives beside them, in a hidden
//! `.zyme-desktop.json` in the Desktop folder, mapping file names to cells,
//! as Files keeps tags in `.zyme-library.json`. The launcher (Files, on
//! `~/Zyme`) and the Trash aren't files there, so each has a field of its
//! own rather than a name a file could also have. The launcher's is
//! `library`, kept from when it opened the library (retired in [47]) so a
//! saved cell stays where it was; a layout from before that was the Pool's,
//! `pool`, which is read in its place and not written again. The apps
//! pinned to the desktop ([511]) aren't files either: theirs is `apps`, by
//! `.desktop` id.
//!
//! Placing is a pure function of three things: the cells the layout holds,
//! the order icons arrived in, and the grid the screen has room for.
//!
//! - An icon with a cell that fits the grid sits there.
//! - An icon whose cell is off the grid (a smaller screen, a window) is drawn
//!   at the nearest free cell that fits, so it stays visible. Its saved cell
//!   is kept, so it goes back when the room does.
//! - An icon with no cell takes the first free cell, column-first from the
//!   top left, in the order icons arrived (the folder's name order at start,
//!   then each new file after). *A new file joins the end; it doesn't push
//!   the others along.*
//!
//! Any change the shell makes to the layout (a drag, a new folder, a rename,
//! a trash) first pins every icon to the cell it's drawn in, so nothing else
//! moves, and then writes the file. Entries for files that have gone are
//! dropped as it's written. Before the first such change no file is
//! written: a desktop nobody has arranged leaves its folder as it was.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::desktop::Item;

/// The format version this shell reads and writes.
pub const VERSION: u32 = 1;
/// The layout file, hidden, in the Desktop folder.
pub const FILE: &str = ".zyme-desktop.json";

/// A grid cell: column from the left, row from the top.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Cell {
    pub col: u32,
    pub row: u32,
}

impl Cell {
    pub const fn new(col: u32, row: u32) -> Self {
        Cell { col, row }
    }

    /// This cell moved by `by` cells, stopping at the top and left edges.
    fn shifted(self, (cols, rows): (i32, i32)) -> Self {
        Cell { col: self.col.saturating_add_signed(cols), row: self.row.saturating_add_signed(rows) }
    }

    fn distance(self, other: Cell) -> u64 {
        let cols = u64::from(self.col.abs_diff(other.col));
        let rows = u64::from(self.row.abs_diff(other.row));
        cols * cols + rows * rows
    }
}

/// How many cells the screen has room for. Never less than one each way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grid {
    pub cols: u32,
    pub rows: u32,
}

impl Grid {
    pub fn new(cols: u32, rows: u32) -> Self {
        Grid { cols: cols.max(1), rows: rows.max(1) }
    }

    fn contains(self, cell: Cell) -> bool {
        cell.col < self.cols && cell.row < self.rows
    }

    fn clamp(self, cell: Cell) -> Cell {
        Cell { col: cell.col.min(self.cols - 1), row: cell.row.min(self.rows - 1) }
    }

    /// Every cell, column-first.
    fn cells(self) -> impl Iterator<Item = Cell> {
        (0..self.cols).flat_map(move |col| (0..self.rows).map(move |row| Cell { col, row }))
    }

    /// The first free cell, column-first. With the grid full, the columns
    /// carry on past its right edge: more icons than room is the one case
    /// an icon can't be kept on screen.
    fn first_free(self, taken: &HashSet<Cell>) -> Cell {
        (0..)
            .flat_map(|col| (0..self.rows).map(move |row| Cell { col, row }))
            .find(|cell| !taken.contains(cell))
            .unwrap_or_default()
    }

    /// `want` if it's free, else the free cell on the grid closest to it
    /// (ties go column-first), else the first free cell past the grid.
    fn nearest_free(self, want: Cell, taken: &HashSet<Cell>) -> Cell {
        if !taken.contains(&want) {
            return want;
        }
        self.cells()
            .filter(|cell| !taken.contains(cell))
            .min_by_key(|cell| (cell.distance(want), *cell))
            .unwrap_or_else(|| self.first_free(taken))
    }
}

impl Default for Cell {
    fn default() -> Self {
        Cell::new(0, 0)
    }
}

/// The layout file as it's written: sorted by name, so it diffs cleanly.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct File {
    zyme_desktop: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    library: Option<[u32; 2]>,
    /// The Pool's cell, from before the launcher took its place: read, never
    /// written.
    #[serde(default, skip_serializing)]
    pool: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trash: Option<[u32; 2]>,
    #[serde(default)]
    cells: BTreeMap<String, [u32; 2]>,
    /// The apps pinned to the desktop ([511]), by `.desktop` id: not files,
    /// so a map of their own, as the launcher's and the Trash's are fields.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    apps: BTreeMap<String, [u32; 2]>,
}

pub struct Arrangement {
    /// The Desktop folder, where the layout file lives.
    dir: Option<PathBuf>,
    /// The cells the layout holds, by icon. Can name icons that have gone
    /// until the next write.
    saved: HashMap<Item, Cell>,
    /// The icons there are, in the order they arrived.
    order: Vec<Item>,
    grid: Grid,
    /// Where each icon is drawn.
    cells: HashMap<Item, Cell>,
    /// False when the file was written by a newer shell: it's left alone.
    writable: bool,
}

impl Arrangement {
    /// The layout saved in `dir`, if any. A file that can't be read is said
    /// once and the desktop starts unarranged; one from a newer shell is
    /// used but never overwritten.
    pub fn load(dir: Option<PathBuf>) -> Self {
        let mut saved = HashMap::new();
        let mut writable = true;
        if let Some(dir) = dir.as_deref() {
            match read(dir) {
                Ok(Some(file)) => {
                    if file.zyme_desktop > VERSION {
                        eprintln!(
                            "zyme-shell: {FILE} is version {}, newer than this shell; it won't be changed",
                            file.zyme_desktop
                        );
                        writable = false;
                    }
                    if let Some([col, row]) = file.library.or(file.pool) {
                        saved.insert(Item::Launcher, Cell::new(col, row));
                    }
                    if let Some([col, row]) = file.trash {
                        saved.insert(Item::Trash, Cell::new(col, row));
                    }
                    for (app, [col, row]) in file.apps {
                        saved.insert(Item::App(app), Cell::new(col, row));
                    }
                    for (name, [col, row]) in file.cells {
                        // A name, never a path: nothing outside the folder.
                        if Path::new(&name).file_name().is_some_and(|plain| plain == name.as_str()) {
                            saved.insert(Item::Path(dir.join(name)), Cell::new(col, row));
                        }
                    }
                }
                Ok(None) => {}
                Err(err) => eprintln!("zyme-shell: {}: {err}", dir.join(FILE).display()),
            }
        }
        Arrangement { dir, saved, order: Vec::new(), grid: Grid::new(8, 6), cells: HashMap::new(), writable }
    }

    /// Where `item` is drawn.
    pub fn cell(&self, item: &Item) -> Option<Cell> {
        self.cells.get(item).copied()
    }

    /// The icons there are now, in layout order. What's gone leaves the
    /// order; what's new joins its end. True when anything is drawn
    /// somewhere else.
    pub fn sync(&mut self, items: impl IntoIterator<Item = Item>) -> bool {
        let present: Vec<Item> = items.into_iter().collect();
        let set: HashSet<&Item> = present.iter().collect();
        self.order.retain(|item| set.contains(item));
        let known: HashSet<Item> = self.order.iter().cloned().collect();
        self.order.extend(present.into_iter().filter(|item| !known.contains(item)));
        self.place()
    }

    /// The icons there are, in layout order, as if they had all arrived
    /// together in that order: at the start, once what the shell starts
    /// with is all known (the pinned apps after the Trash, [511]).
    pub fn sync_afresh(&mut self, items: impl IntoIterator<Item = Item>) -> bool {
        self.order.clear();
        self.sync(items)
    }

    /// The screen has room for `grid`. True when anything moved.
    pub fn set_grid(&mut self, grid: Grid) -> bool {
        if self.grid == grid {
            return false;
        }
        self.grid = grid;
        self.place()
    }

    /// The icons drawn inside the cells from `from` (top left) to `to`
    /// (bottom right), in layout order. Either corner may be off the grid;
    /// a `to` above or left of `from` covers nothing.
    pub fn within(&self, from: (i32, i32), to: (i32, i32)) -> Vec<Item> {
        let (cols, rows) = ((from.0, to.0), (from.1, to.1));
        let inside = |value: u32, (low, high): (i32, i32)| {
            i64::from(value) >= i64::from(low) && i64::from(value) <= i64::from(high)
        };
        self.order
            .iter()
            .filter(|item| self.cells.get(item).is_some_and(|cell| inside(cell.col, cols) && inside(cell.row, rows)))
            .cloned()
            .collect()
    }

    /// Where an arrow key goes from `from`, `by` one cell (one of the four
    /// directions): the nearest icon drawn that way, one in line counting
    /// as nearer than one off it (a row off weighs as two along), ties
    /// going to the first in layout order. None when nothing is that way.
    pub fn toward(&self, from: &Item, by: (i32, i32)) -> Option<Item> {
        let at = *self.cells.get(from)?;
        let (along, across) = (i64::from(by.0.signum()), i64::from(by.1.signum()));
        self.order
            .iter()
            .filter(|item| *item != from)
            .filter_map(|item| {
                let cell = self.cells.get(item)?;
                let cols = i64::from(cell.col) - i64::from(at.col);
                let rows = i64::from(cell.row) - i64::from(at.row);
                let (ahead, aside) = if along != 0 { (cols * along, rows) } else { (rows * across, cols) };
                (ahead > 0).then(|| (ahead * ahead + 4 * aside * aside, item))
            })
            .min_by_key(|(score, _)| *score)
            .map(|(_, item)| item.clone())
    }

    /// A drop: `movers` move by `by` cells, keeping their shape. `anchor`,
    /// the icon under the pointer, is placed first, so it lands where it
    /// was dropped; the rest follow in layout order. Each that lands on the
    /// edge or on another icon takes the nearest free cell instead.
    pub fn move_items(&mut self, anchor: &Item, by: (i32, i32), movers: &[Item]) {
        if !self.cells.contains_key(anchor) {
            return;
        }
        self.pin();
        let moving: HashSet<&Item> = movers.iter().chain(std::iter::once(anchor)).collect();
        let mut taken: HashSet<Cell> =
            self.cells.iter().filter(|(item, _)| !moving.contains(item)).map(|(_, cell)| *cell).collect();
        let rest = self.order.iter().filter(|item| *item != anchor && moving.contains(item));
        let mut landed = Vec::new();
        for item in std::iter::once(anchor).chain(rest) {
            let Some(from) = self.cells.get(item) else { continue };
            let cell = self.grid.nearest_free(self.grid.clamp(from.shifted(by)), &taken);
            taken.insert(cell);
            landed.push((item.clone(), cell));
        }
        self.saved.extend(landed);
        self.place();
    }

    /// The free cell nearest `near`: where something put down there would
    /// land, as [`put_at`](Self::put_at) places it.
    pub fn free_near(&self, near: Cell) -> Cell {
        let taken: HashSet<Cell> = self.cells.values().copied().collect();
        self.grid.nearest_free(self.grid.clamp(near), &taken)
    }

    /// Puts `item` (just made) at the free cell nearest `near`.
    pub fn put(&mut self, item: Item, near: Cell) {
        self.put_at(item, Some(near));
    }

    /// Puts `item` (just made or pasted) at the free cell nearest `near`, or
    /// with none, the first free cell, column-first. A cell it had saved
    /// before (a file that went and came back) doesn't count.
    pub fn put_at(&mut self, item: Item, near: Option<Cell>) {
        self.pin();
        let taken: HashSet<Cell> =
            self.cells.iter().filter(|(placed, _)| **placed != item).map(|(_, cell)| *cell).collect();
        let cell = match near {
            Some(near) => self.grid.nearest_free(self.grid.clamp(near), &taken),
            None => self.grid.first_free(&taken),
        };
        self.saved.insert(item.clone(), cell);
        if !self.order.contains(&item) {
            self.order.push(item);
        }
        self.place();
    }

    /// `from` is now called `to`, in the same place.
    pub fn rename(&mut self, from: &Item, to: Item) {
        self.pin();
        if let Some(cell) = self.saved.remove(from) {
            self.saved.insert(to.clone(), cell);
        }
        if let Some(slot) = self.order.iter_mut().find(|item| *item == from) {
            *slot = to;
        }
        self.place();
    }

    /// Every icon without a saved cell keeps the one it's drawn in, so a
    /// change to one icon doesn't move another.
    pub fn pin(&mut self) {
        for item in &self.order {
            if !self.saved.contains_key(item)
                && let Some(cell) = self.cells.get(item)
            {
                self.saved.insert(item.clone(), *cell);
            }
        }
    }

    /// Writes the layout of the icons there are, dropping the rest.
    pub fn save(&mut self) {
        let Some(dir) = self.dir.as_deref() else { return };
        if !self.writable {
            return;
        }
        let present: HashSet<&Item> = self.order.iter().collect();
        self.saved.retain(|item, _| present.contains(item));
        let mut file = File { zyme_desktop: VERSION, ..File::default() };
        for (item, cell) in &self.saved {
            match item {
                Item::Launcher => file.library = Some([cell.col, cell.row]),
                Item::Trash => file.trash = Some([cell.col, cell.row]),
                Item::App(app) => {
                    file.apps.insert(app.clone(), [cell.col, cell.row]);
                }
                Item::Path(path) => {
                    if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                        file.cells.insert(name.to_owned(), [cell.col, cell.row]);
                    }
                }
            }
        }
        if let Err(err) = write(dir, &file) {
            eprintln!("zyme-shell: could not save the desktop's layout: {err}");
        }
    }

    /// Draws every icon. True when anything is drawn somewhere else.
    fn place(&mut self) -> bool {
        let grid = self.grid;
        let mut taken = HashSet::new();
        let mut cells = HashMap::new();
        // Saved cells that fit, as they are.
        for item in &self.order {
            if let Some(cell) = self.saved.get(item)
                && grid.contains(*cell)
                && taken.insert(*cell)
            {
                cells.insert(item.clone(), *cell);
            }
        }
        // Saved cells off the grid (or shared, in a hand-edited file): near.
        for item in &self.order {
            if !cells.contains_key(item)
                && let Some(cell) = self.saved.get(item)
            {
                let near = grid.nearest_free(grid.clamp(*cell), &taken);
                taken.insert(near);
                cells.insert(item.clone(), near);
            }
        }
        // The rest, column-first.
        for item in &self.order {
            if !cells.contains_key(item) {
                let free = grid.first_free(&taken);
                taken.insert(free);
                cells.insert(item.clone(), free);
            }
        }
        let changed = cells != self.cells;
        self.cells = cells;
        changed
    }
}

fn read(dir: &Path) -> Result<Option<File>, String> {
    let bytes = match fs::read(dir.join(FILE)) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.to_string()),
    };
    serde_json::from_slice(&bytes).map(Some).map_err(|err| err.to_string())
}

/// Written whole, then moved into place, so a crash never leaves half a file.
fn write(dir: &Path, file: &File) -> Result<(), String> {
    let json = serde_json::to_string_pretty(file).map_err(|err| err.to_string())?;
    let temp = dir.join(format!("{FILE}.tmp"));
    fs::write(&temp, json + "\n").map_err(|err| err.to_string())?;
    fs::rename(&temp, dir.join(FILE)).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-shell-arrange-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    fn path(dir: &Path, name: &str) -> Item {
        Item::Path(dir.join(name))
    }

    fn icons(dir: &Path, names: &[&str]) -> Vec<Item> {
        std::iter::once(Item::Launcher).chain(names.iter().map(|name| path(dir, name))).collect()
    }

    fn at(arrangement: &Arrangement, item: &Item) -> (u32, u32) {
        let cell = arrangement.cell(item).expect("placed");
        (cell.col, cell.row)
    }

    #[test]
    fn unarranged_icons_fill_columns_and_new_ones_join_the_end() {
        let dir = scratch("fill");
        let mut layout = Arrangement::load(Some(dir.clone()));
        layout.set_grid(Grid::new(4, 3));
        layout.sync(icons(&dir, &["b", "c", "d"]));
        assert_eq!(at(&layout, &Item::Launcher), (0, 0));
        assert_eq!(at(&layout, &path(&dir, "b")), (0, 1));
        assert_eq!(at(&layout, &path(&dir, "d")), (1, 0), "column-first");

        // "a" sorts first but arrives last: it takes the first free cell.
        layout.sync(icons(&dir, &["a", "b", "c", "d"]));
        assert_eq!(at(&layout, &path(&dir, "b")), (0, 1), "nothing is pushed along");
        assert_eq!(at(&layout, &path(&dir, "a")), (1, 1));
        assert!(!dir.join(FILE).exists(), "nothing is written until something is arranged");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn drops_snap_to_free_cells_keep_their_shape_and_survive_a_restart() {
        let dir = scratch("drop");
        let mut layout = Arrangement::load(Some(dir.clone()));
        layout.set_grid(Grid::new(6, 4));
        layout.sync(icons(&dir, &["a", "b", "c"]));
        let (a, b, c) = (path(&dir, "a"), path(&dir, "b"), path(&dir, "c"));
        // Launcher (0,0), a (0,1), b (0,2), c (0,3).

        // a and b, dragged three columns right: the pair keeps its shape.
        layout.move_items(&a, (3, 0), &[a.clone(), b.clone()]);
        assert_eq!(at(&layout, &a), (3, 1));
        assert_eq!(at(&layout, &b), (3, 2));
        assert_eq!(at(&layout, &c), (0, 3), "the others stay where they were");

        // c dropped onto a: it takes the nearest free cell, never a's.
        layout.move_items(&c, (3, -2), std::slice::from_ref(&c));
        assert_eq!(at(&layout, &a), (3, 1));
        assert_ne!(at(&layout, &c), (3, 1));
        assert_eq!(layout.cell(&c).map(|cell| cell.distance(Cell::new(3, 1))), Some(1), "one cell over");

        // Off the edge stops at the edge.
        layout.move_items(&Item::Launcher, (40, 40), &[Item::Launcher]);
        assert_eq!(at(&layout, &Item::Launcher), (5, 3));
        layout.save();

        // A restart reads the same places back.
        let mut again = Arrangement::load(Some(dir.clone()));
        again.set_grid(Grid::new(6, 4));
        again.sync(icons(&dir, &["a", "b", "c"]));
        for item in [&Item::Launcher, &a, &b, &c] {
            assert_eq!(at(&again, item), at(&layout, item));
        }
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn a_smaller_screen_keeps_icons_visible_and_their_cells() {
        let dir = scratch("small");
        let mut layout = Arrangement::load(Some(dir.clone()));
        layout.set_grid(Grid::new(10, 8));
        layout.sync(icons(&dir, &["a", "b"]));
        let (a, b) = (path(&dir, "a"), path(&dir, "b"));
        layout.move_items(&a, (9, 6), std::slice::from_ref(&a));
        layout.move_items(&b, (9, 4), std::slice::from_ref(&b));
        assert_eq!(at(&layout, &a), (9, 7));
        assert_eq!(at(&layout, &b), (9, 6));

        // Shrunk to 4x4: both are pulled in, onto different cells.
        assert!(layout.set_grid(Grid::new(4, 4)));
        let (pa, pb) = (at(&layout, &a), at(&layout, &b));
        assert!(pa.0 < 4 && pa.1 < 4 && pb.0 < 4 && pb.1 < 4);
        assert_ne!(pa, pb);

        // Grown back: they return to their own cells.
        layout.set_grid(Grid::new(10, 8));
        assert_eq!(at(&layout, &a), (9, 7));
        assert_eq!(at(&layout, &b), (9, 6));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn saving_drops_what_has_gone_and_renames_keep_their_place() {
        let dir = scratch("save");
        let mut layout = Arrangement::load(Some(dir.clone()));
        layout.set_grid(Grid::new(6, 4));
        layout.sync(icons(&dir, &["a", "b"]));
        let b = path(&dir, "b");
        layout.move_items(&b, (4, 1), std::slice::from_ref(&b));
        assert_eq!(at(&layout, &b), (4, 3));

        let renamed = path(&dir, "z");
        layout.rename(&b, renamed.clone());
        assert_eq!(at(&layout, &renamed), (4, 3));

        layout.sync(vec![Item::Launcher, Item::Trash, renamed.clone()]);
        layout.move_items(&Item::Trash, (2, 0), &[Item::Trash]);
        layout.save();
        let file = read(&dir).expect("readable").expect("written");
        assert_eq!(file.zyme_desktop, VERSION);
        assert_eq!(file.library, Some([0, 0]));
        assert_eq!(file.pool, None);
        assert_eq!(file.trash, Some([2, 1]), "the Trash's cell, under its own key");
        let mut again = Arrangement::load(Some(dir.clone()));
        again.set_grid(Grid::new(6, 4));
        again.sync(vec![Item::Launcher, Item::Trash, renamed.clone()]);
        assert_eq!(at(&again, &Item::Trash), (2, 1));
        assert_eq!(file.cells.keys().collect::<Vec<_>>(), ["z"], "a has gone, b is z now");
        assert_eq!(file.cells.get("z"), Some(&[4, 3]));
        assert!(!dir.join(format!("{FILE}.tmp")).exists());

        // New folders go to the free cell nearest where they were asked for.
        let made = path(&dir, "untitled folder");
        layout.put(made.clone(), Cell::new(4, 3));
        assert_ne!(at(&layout, &made), (4, 3));
        assert_eq!(layout.cell(&made).map(|cell| cell.distance(Cell::new(4, 3))), Some(1));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn a_band_finds_the_icons_inside_it() {
        let dir = scratch("band");
        let mut layout = Arrangement::load(Some(dir.clone()));
        layout.set_grid(Grid::new(4, 3));
        layout.sync(icons(&dir, &["a", "b", "c", "d"]));
        // Launcher (0,0) a (0,1) b (0,2) c (1,0) d (1,1)
        assert_eq!(layout.within((0, 0), (1, 1)), icons(&dir, &["a", "c", "d"]));
        assert_eq!(layout.within((-3, 2), (0, 9)), vec![path(&dir, "b")]);
        assert!(layout.within((3, 0), (5, 5)).is_empty());
        assert!(layout.within((1, 1), (0, 0)).is_empty(), "between two icons: nothing");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn the_pools_old_cell_becomes_the_launchers() {
        let dir = scratch("migrate");
        fs::write(dir.join(FILE), format!(r#"{{"zyme_desktop": {VERSION}, "pool": [3, 2]}}"#)).expect("file");
        let mut layout = Arrangement::load(Some(dir.clone()));
        layout.set_grid(Grid::new(6, 4));
        layout.sync(vec![Item::Launcher, Item::Trash]);
        assert_eq!(at(&layout, &Item::Launcher), (3, 2));
        layout.save();
        let file = read(&dir).expect("readable").expect("written");
        assert_eq!((file.library, file.pool), (Some([3, 2]), None), "written under its own key");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn a_file_from_a_newer_shell_is_read_but_left_alone() {
        let dir = scratch("newer");
        fs::write(dir.join(FILE), r#"{"zyme_desktop": 9, "pool": [2, 1], "cells": {"../x": [0, 0]}}"#).expect("file");
        let mut layout = Arrangement::load(Some(dir.clone()));
        layout.set_grid(Grid::new(4, 3));
        layout.sync(vec![Item::Launcher]);
        assert_eq!(at(&layout, &Item::Launcher), (2, 1));
        assert!(layout.saved.keys().all(|item| *item == Item::Launcher), "no paths outside the folder");
        layout.move_items(&Item::Launcher, (1, 0), &[Item::Launcher]);
        layout.save();
        let file = read(&dir).expect("readable").expect("still there");
        assert_eq!(file.zyme_desktop, 9);
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
