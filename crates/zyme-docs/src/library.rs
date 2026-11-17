//! The entries on disk, with their titles, and the list the window shows:
//! grouped by app, each group under its own page's title.

use std::path::{Path, PathBuf};

use crate::page;

/// An entry found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// `group/entry`.
    pub id: String,
    pub title: String,
    pub path: PathBuf,
}

impl Entry {
    pub fn group(&self) -> &str {
        self.id.split_once('/').map_or(self.id.as_str(), |(group, _)| group)
    }

    pub fn is_index(&self) -> bool {
        self.id.ends_with("/index")
    }
}

/// A line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The entry it opens: a group's own page, or an entry under it. A
    /// group with no page of its own has a heading that opens nothing ("").
    pub id: String,
    pub title: String,
    pub heading: bool,
}

/// Every entry in `roots`, titled by its first heading (or else its id).
pub fn read(roots: &[PathBuf]) -> Vec<Entry> {
    zyme_app::docs::entries_in(roots)
        .into_iter()
        .map(|(id, path)| {
            let title =
                std::fs::read_to_string(&path).ok().and_then(|text| page::title(&text)).unwrap_or_else(|| id.clone());
            Entry { id, title, path }
        })
        .collect()
}

/// The entry `id` names (normalised: `z` is `z/index`).
pub fn find<'a>(entries: &'a [Entry], id: &str) -> Option<&'a Entry> {
    let id = zyme_app::docs::normalize(id)?;
    entries.iter().find(|entry| entry.id == id)
}

/// The list: groups in their pages' titles' order, each a heading (its own
/// page) and then its other entries by title. With `filter`, only entries
/// whose title or id holds it (ignoring case), under their groups' headings.
pub fn lines(entries: &[Entry], filter: &str) -> Vec<Line> {
    let filter = filter.trim().to_lowercase();
    let matches =
        |entry: &Entry| filter.is_empty() || entry.title.to_lowercase().contains(&filter) || entry.id.contains(&filter);
    let mut groups: Vec<&str> = entries.iter().map(Entry::group).collect();
    groups.dedup();
    let index = |group: &str| entries.iter().find(|entry| entry.is_index() && entry.group() == group);
    let label = |group: &str| index(group).map_or_else(|| group.to_owned(), |entry| entry.title.clone());
    groups.sort_by_cached_key(|group| label(group).to_lowercase());
    let mut lines = Vec::new();
    for group in groups {
        let mut under: Vec<&Entry> =
            entries.iter().filter(|entry| entry.group() == group && !entry.is_index() && matches(entry)).collect();
        under.sort_by_cached_key(|entry| entry.title.to_lowercase());
        let own = index(group);
        if under.is_empty() && !own.is_some_and(matches) {
            continue;
        }
        lines.push(Line {
            id: own.map(|entry| entry.id.clone()).unwrap_or_default(),
            title: label(group),
            heading: true,
        });
        lines.extend(under.into_iter().map(|entry| Line {
            id: entry.id.clone(),
            title: entry.title.clone(),
            heading: false,
        }));
    }
    lines
}

/// Where a picture written `path` in the entry at `entry` is: beside it.
pub fn picture(entry: &Path, path: &str) -> PathBuf {
    entry.parent().map_or_else(|| PathBuf::from(path), |dir| dir.join(path))
}
