//! The sidebar's places, as the person arranges them ([108]).
//!
//! The defaults are worked out at start ([`crate::places`]: `Zyme`, Home,
//! the usual folders that exist here, the top of the tree, the trash where
//! it's offered). Until the list is changed, that's what shows, so a later
//! change to the defaults reaches everyone who never touched them. Once a
//! folder is added (from its menu, the path's, or dragged onto the PLACES
//! heading), removed or moved, the whole list is kept in `files.json` as
//! paths (and `"trash"`), in order. "Restore default places" forgets it.
//!
//! A kept folder is named as its default place is when it is one
//! (`Desktop`, `Computer`), else by its own name. One that's gone from disk
//! still shows, marked, so a disk that isn't mounted doesn't lose its place;
//! the trash, where it isn't offered (macOS, the pickers), is skipped.

use std::path::{Path, PathBuf};

use crate::{Location, Remembered};

pub struct Places {
    /// The defaults here, as the sidebar lists them.
    defaults: Vec<(String, Location)>,
    /// The person's own list, once changed; `None` is the defaults.
    kept: Option<Vec<Remembered>>,
    /// The trash is offered here (browsing, where it can be listed).
    trash: bool,
}

impl Places {
    pub fn new(defaults: Vec<(String, Location)>) -> Self {
        let trash = defaults.iter().any(|(_, place)| *place == Location::Trash);
        Places { defaults, kept: None, trash }
    }

    /// The list `files.json` kept, if any; a place named twice counts once.
    pub fn keep(&mut self, kept: Option<Vec<Remembered>>) {
        self.kept = kept.map(|list| {
            let mut seen = Vec::with_capacity(list.len());
            for place in list {
                if !seen.contains(&place) {
                    seen.push(place);
                }
            }
            seen
        });
    }

    /// What `files.json` keeps: nothing while the defaults show.
    pub fn kept(&self) -> Option<&[Remembered]> {
        self.kept.as_deref()
    }

    pub fn is_default(&self) -> bool {
        self.kept.is_none()
    }

    /// The whole list, the trash included where it isn't offered.
    fn list(&self) -> Vec<Remembered> {
        self.kept.clone().unwrap_or_else(|| {
            self.defaults
                .iter()
                .filter_map(|(_, place)| match place {
                    Location::Folder(dir) => Some(Remembered::Folder(dir.clone())),
                    Location::Trash => Some(Remembered::Trash),
                    Location::Tag(_) => None,
                })
                .collect()
        })
    }

    /// Where each place the sidebar shows is in [`Places::list`].
    fn positions(&self, list: &[Remembered]) -> Vec<usize> {
        (0..list.len()).filter(|&at| self.trash || list[at] != Remembered::Trash).collect()
    }

    /// The sidebar's places, named, in order.
    pub fn shown(&self) -> Vec<(String, Location)> {
        if self.kept.is_none() {
            return self.defaults.clone();
        }
        let list = self.list();
        self.positions(&list)
            .into_iter()
            .map(|at| {
                let place = list[at].location();
                (self.name(&place), place)
            })
            .collect()
    }

    /// A place's name: its default's, when it's one, else the folder's own.
    pub fn name(&self, place: &Location) -> String {
        if let Some((name, _)) = self.defaults.iter().find(|(_, default)| default == place) {
            return name.clone();
        }
        match place {
            Location::Folder(dir) => folder_name(dir),
            Location::Trash => "Trash".to_owned(),
            Location::Tag(tag) => tag.clone(),
        }
    }

    /// `dir` is one of the places.
    pub fn has(&self, dir: &Path) -> bool {
        self.list().iter().any(|place| matches!(place, Remembered::Folder(at) if at == dir))
    }

    /// `dir` added at the end, before the trash when that ends the list.
    /// False when it's already there.
    pub fn add(&mut self, dir: &Path) -> bool {
        if self.has(dir) {
            return false;
        }
        let mut list = self.list();
        let at = if list.last() == Some(&Remembered::Trash) { list.len() - 1 } else { list.len() };
        list.insert(at, Remembered::Folder(dir.to_owned()));
        self.kept = Some(list);
        true
    }

    /// The place shown at `index` taken out of the sidebar.
    pub fn remove(&mut self, index: usize) -> bool {
        let mut list = self.list();
        let Some(&at) = self.positions(&list).get(index) else { return false };
        list.remove(at);
        self.kept = Some(list);
        true
    }

    /// The place shown at `from` moved to be shown at `to`.
    pub fn reorder(&mut self, from: usize, to: usize) -> bool {
        let mut list = self.list();
        let positions = self.positions(&list);
        let (Some(&from), Some(&to)) = (positions.get(from), positions.get(to)) else { return false };
        if from == to {
            return false;
        }
        let place = list.remove(from);
        list.insert(to, place);
        self.kept = Some(list);
        true
    }

    /// Back to the defaults, which then follow any change to them.
    pub fn restore(&mut self) {
        self.kept = None;
    }
}

/// A folder's own name, or the whole path for the top of a drive.
pub fn folder_name(dir: &Path) -> String {
    dir.file_name().map_or_else(|| dir.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// Where a dropped or chosen path can be a place: a folder, not a bundle.
pub fn placeable(path: &Path) -> Option<PathBuf> {
    (path.is_dir() && !zyme_filing::listing::is_bundle(path)).then(|| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> Vec<(String, Location)> {
        vec![
            ("Zyme".to_owned(), Location::Folder(PathBuf::from("/home/a/Zyme"))),
            ("Home".to_owned(), Location::Folder(PathBuf::from("/home/a"))),
            ("Desktop".to_owned(), Location::Folder(PathBuf::from("/home/a/Desktop"))),
            ("Computer".to_owned(), Location::Folder(PathBuf::from("/"))),
            ("Trash".to_owned(), Location::Trash),
        ]
    }

    fn names(places: &Places) -> Vec<String> {
        places.shown().into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn places_are_added_before_the_trash_removed_moved_and_restored() {
        let mut places = Places::new(defaults());
        assert!(places.is_default() && places.kept().is_none());
        assert_eq!(names(&places), ["Zyme", "Home", "Desktop", "Computer", "Trash"]);

        // Added before the trash, once.
        assert!(places.add(Path::new("/srv/renders")));
        assert!(!places.add(Path::new("/srv/renders")));
        assert!(!places.add(Path::new("/home/a")), "already a place");
        assert_eq!(names(&places), ["Zyme", "Home", "Desktop", "Computer", "renders", "Trash"]);

        // Any place can go, the trash and the defaults too.
        assert!(places.remove(5));
        assert!(places.remove(1));
        assert!(!places.remove(9));
        assert_eq!(names(&places), ["Zyme", "Desktop", "Computer", "renders"]);
        // With the trash gone, a new place goes at the very end.
        assert!(places.add(Path::new("/mnt/scans")));
        assert_eq!(names(&places), ["Zyme", "Desktop", "Computer", "renders", "scans"]);

        // Moved down and up, landing where they were let go.
        assert!(places.reorder(0, 2));
        assert_eq!(names(&places), ["Desktop", "Computer", "Zyme", "renders", "scans"]);
        assert!(places.reorder(4, 0));
        assert_eq!(names(&places), ["scans", "Desktop", "Computer", "Zyme", "renders"]);
        assert!(!places.reorder(1, 1) && !places.reorder(0, 7));

        // Kept as paths, named as their defaults are.
        assert_eq!(places.kept().expect("kept").first(), Some(&Remembered::Folder(PathBuf::from("/mnt/scans"))));
        assert_eq!(places.name(&Location::Folder(PathBuf::from("/"))), "Computer");

        // Restored: the defaults, and nothing kept.
        places.restore();
        assert!(places.is_default());
        assert_eq!(names(&places), ["Zyme", "Home", "Desktop", "Computer", "Trash"]);
    }

    #[test]
    fn a_kept_list_skips_the_trash_where_it_isnt_offered_and_counts_a_place_once() {
        let mut places = Places::new(defaults().into_iter().filter(|(_, at)| *at != Location::Trash).collect());
        places.keep(Some(vec![
            Remembered::Trash,
            Remembered::Folder(PathBuf::from("/home/a/Desktop")),
            Remembered::Folder(PathBuf::from("/data")),
            Remembered::Folder(PathBuf::from("/data")),
        ]));
        assert_eq!(names(&places), ["Desktop", "data"]);
        // Indices are the sidebar's: the hidden trash stays where it is.
        assert!(places.reorder(1, 0));
        assert!(places.remove(1));
        assert_eq!(places.kept().expect("kept"), [Remembered::Trash, Remembered::Folder(PathBuf::from("/data"))]);
    }
}
