//! The tags Files knows: those in `~/Zyme`'s tree, for the sidebar's TAGS
//! and the tag views that gather a tag's pictures from every folder, and
//! those of any other folder the inspector tags in (`decisions-log.md`,
//! 2026-10-23: the library merges into Files).
//!
//! The files are the truth: each folder's hidden `.zyme-library.json`
//! (`zyme_filing::tags`). Once a second `~/Zyme` and the folders under it are
//! walked (breadth first, outside hidden folders and bundles, links not
//! followed, up to [`MAX_FOLDERS`], the library's cap), and a folder's tag
//! file is read again only when its time or size changed, so the tick reads
//! the small tag files and nothing else. A tag's count is the pictures that
//! still exist.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use zyme_filing::tags::{self, FolderTags, Listed};

/// The most folders the walk gathers, so a deep `~/Zyme` can't stall the
/// window: the library's cap.
pub const MAX_FOLDERS: usize = 2000;

/// A folder's tag file as last read: its time and size, or none when there
/// was no file.
type FileStamp = Option<(Option<SystemTime>, u64)>;

fn file_stamp(dir: &Path) -> FileStamp {
    fs::metadata(dir.join(tags::FILE)).ok().map(|meta| (meta.modified().ok(), meta.len()))
}

/// `zyme` and the folders under it, breadth first and by name, outside
/// hidden folders and bundles, links not followed, up to [`MAX_FOLDERS`].
pub fn walk(zyme: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if !zyme.is_dir() {
        return found;
    }
    let mut queue = VecDeque::from([zyme.to_owned()]);
    while let Some(folder) = queue.pop_front() {
        if found.len() >= MAX_FOLDERS {
            break;
        }
        let Ok(read) = fs::read_dir(&folder) else {
            found.push(folder);
            continue;
        };
        let mut inside: Vec<PathBuf> = read
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
            .map(|entry| entry.path())
            .filter(|path| !zyme_thumbs::is_bundle(path))
            .collect();
        inside.sort();
        queue.extend(inside);
        found.push(folder);
    }
    found
}

pub struct Tagged {
    /// `~/Zyme`, whose tree the sidebar's tags come from.
    zyme: Option<PathBuf>,
    /// `~/Zyme` and the folders under it, as last walked.
    walked: Vec<PathBuf>,
    walked_set: HashSet<PathBuf>,
    /// The walked folders' tags: what the sidebar lists and tag views gather.
    index: tags::Index,
    /// Other folders' tags, read for the inspector when it tags there.
    elsewhere: tags::Index,
    /// Folders whose tag file couldn't be read, and why: left out, so
    /// they're never written over.
    failed: HashMap<PathBuf, String>,
    /// Each folder's tag file when it was read.
    stamps: HashMap<PathBuf, FileStamp>,
    /// The sidebar's list, as last counted.
    listed: Vec<Listed>,
}

impl Tagged {
    pub fn new(zyme: Option<PathBuf>) -> Self {
        Tagged {
            zyme,
            walked: Vec::new(),
            walked_set: HashSet::new(),
            index: tags::Index::default(),
            elsewhere: tags::Index::default(),
            failed: HashMap::new(),
            stamps: HashMap::new(),
            listed: Vec::new(),
        }
    }

    /// Whether `dir` is in `~/Zyme`'s tree, where a tag shows in the
    /// sidebar and a tag view gathers it: the only place tags are added.
    pub fn takes_tags(&self, dir: &Path) -> bool {
        self.zyme.as_deref().is_some_and(|zyme| dir.starts_with(zyme))
    }

    /// The folders of `~/Zyme`'s tree, as last walked.
    pub fn walked(&self) -> &[PathBuf] {
        &self.walked
    }

    /// The tick: walks `~/Zyme` again, reads the tag files that changed and
    /// counts the tags again. True when the sidebar's list changed.
    pub fn refresh(&mut self) -> bool {
        let walked = self.zyme.as_deref().map(walk).unwrap_or_default();
        let set: HashSet<PathBuf> = walked.iter().cloned().collect();
        if set != self.walked_set {
            // Folders that left the tree are forgotten; those that joined it
            // from elsewhere move into the index.
            self.index.folders.retain(|dir, _| set.contains(dir));
            let joined: Vec<PathBuf> =
                self.elsewhere.folders.keys().filter(|dir| set.contains(*dir)).cloned().collect();
            for dir in joined {
                if let Some(folder) = self.elsewhere.folders.remove(&dir) {
                    self.index.folders.insert(dir, folder);
                }
            }
        }
        self.walked = walked;
        self.walked_set = set;
        for dir in self.walked.clone() {
            self.read(&dir);
        }
        let (index, elsewhere, failed) = (&self.index, &self.elsewhere, &self.failed);
        self.stamps.retain(|dir, _| {
            index.folders.contains_key(dir) || elsewhere.folders.contains_key(dir) || failed.contains_key(dir)
        });
        let listed = self.index.listed();
        let changed = listed != self.listed;
        self.listed = listed;
        changed
    }

    /// Reads `dir`'s tag file if it changed since it was last read. True
    /// when it was read.
    fn read(&mut self, dir: &Path) -> bool {
        let stamp = file_stamp(dir);
        if self.stamps.get(dir) == Some(&stamp) {
            return false;
        }
        self.stamps.insert(dir.to_owned(), stamp);
        self.index.folders.remove(dir);
        self.elsewhere.folders.remove(dir);
        self.failed.remove(dir);
        match FolderTags::load(dir) {
            Ok(folder) => {
                let into = if self.walked_set.contains(dir) { &mut self.index } else { &mut self.elsewhere };
                into.folders.insert(dir.to_owned(), folder);
            }
            Err(err) => {
                self.failed.insert(dir.to_owned(), format!("can't read the tags in {}: {err}", dir.display()));
            }
        }
        true
    }

    /// `dir`'s tags, read again if its tag file changed. One that can't be
    /// read says why.
    pub fn fresh(&mut self, dir: &Path) -> Result<&mut FolderTags, String> {
        self.read(dir);
        if let Some(err) = self.failed.get(dir) {
            return Err(err.clone());
        }
        let folder = if self.walked_set.contains(dir) { &mut self.index } else { &mut self.elsewhere };
        folder.folders.get_mut(dir).ok_or_else(|| format!("can't read the tags in {}", dir.display()))
    }

    /// `dir`'s tags as last read, if they were.
    pub fn folder(&self, dir: &Path) -> Option<&FolderTags> {
        self.index.folders.get(dir).or_else(|| self.elsewhere.folders.get(dir))
    }

    /// `dir`'s tag file was just written: it's read again, and the tags
    /// counted again, so the sidebar shows it at once.
    pub fn saved(&mut self, dir: &Path) {
        self.stamps.remove(dir);
        self.read(dir);
        self.listed = self.index.listed();
    }

    /// Every tag in `~/Zyme`'s tree, by name, with how many pictures have it.
    pub fn listed(&self) -> &[Listed] {
        &self.listed
    }

    /// Every existing picture in `~/Zyme`'s tree tagged `tag`.
    pub fn tagged(&self, tag: &str) -> Vec<PathBuf> {
        self.index.tagged(tag)
    }

    /// How a typed tag is spelled where it's already in use: in `~/Zyme`'s
    /// tree first, then in the other folders read.
    pub fn spelling(&self, tag: &str) -> Option<String> {
        self.index.spelling(tag).or_else(|| self.elsewhere.spelling(tag))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-files-tagged-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[test]
    fn the_walk_is_breadth_first_outside_hidden_folders_and_bundles() {
        let zyme = scratch("walk");
        for dir in ["b/deep", "a", ".hidden/inside", "piece.zyme", "c"] {
            fs::create_dir_all(zyme.join(dir)).expect("folder");
        }
        fs::write(zyme.join("piece.zyme/manifest.json"), "{}").expect("manifest");
        let walked = walk(&zyme);
        let _ = fs::remove_dir_all(&zyme);
        assert_eq!(walked, [zyme.clone(), zyme.join("a"), zyme.join("b"), zyme.join("c"), zyme.join("b/deep")]);
    }

    #[test]
    fn tags_across_the_tree_are_counted_and_followed() {
        let zyme = scratch("tree");
        for dir in ["one", "two"] {
            fs::create_dir_all(zyme.join(dir)).expect("folder");
        }
        for path in ["one/a.png", "one/b.png", "two/c.png"] {
            fs::write(zyme.join(path), "x").expect("picture");
        }
        let mut tagged = Tagged::new(Some(zyme.clone()));
        assert!(!tagged.refresh(), "nothing tagged yet");
        assert!(tagged.listed().is_empty());

        // Tagged in two folders: one tag, counted across both.
        tagged.fresh(&zyme.join("one")).expect("one").add("a.png", "Paper");
        tagged.fresh(&zyme.join("one")).expect("one").add("b.png", "paper");
        tagged.fresh(&zyme.join("one")).expect("one").save(&zyme.join("one")).expect("save one");
        tagged.saved(&zyme.join("one"));
        let mut two = FolderTags::default();
        two.add("c.png", "PAPER");
        two.save(&zyme.join("two")).expect("save two");
        assert!(tagged.refresh(), "two's new tag file is read");
        assert_eq!(tagged.listed(), [Listed { name: "Paper".to_owned(), count: 3 }]);
        assert_eq!(tagged.spelling("paPER").as_deref(), Some("Paper"));
        let mut found = tagged.tagged("paper");
        found.sort();
        assert_eq!(found, [zyme.join("one/a.png"), zyme.join("one/b.png"), zyme.join("two/c.png")]);
        assert!(!tagged.refresh(), "nothing changed since");

        // A picture gone isn't counted; a folder gone takes its tags.
        fs::remove_file(zyme.join("one/b.png")).expect("delete");
        assert!(tagged.refresh());
        assert_eq!(tagged.listed()[0].count, 2);
        fs::remove_dir_all(zyme.join("two")).expect("delete folder");
        assert!(tagged.refresh());
        assert_eq!(tagged.listed()[0].count, 1);
        let _ = fs::remove_dir_all(&zyme);
    }

    #[test]
    fn a_folder_outside_the_tree_is_read_but_not_listed() {
        let (zyme, other) = (scratch("inside"), scratch("outside"));
        fs::write(other.join("a.png"), "x").expect("picture");
        let mut tagged = Tagged::new(Some(zyme.clone()));
        tagged.refresh();
        let folder = tagged.fresh(&other).expect("other");
        folder.add("a.png", "blue");
        folder.save(&other).expect("save");
        tagged.saved(&other);
        assert!(tagged.listed().is_empty(), "only ~/Zyme's tree is listed");
        assert_eq!(tagged.spelling("BLUE").as_deref(), Some("blue"));
        assert_eq!(tagged.folder(&other).map(|folder| folder.of("a.png").to_vec()), Some(vec!["blue".to_owned()]));
        assert!(!tagged.takes_tags(&other), "so the inspector takes no new tag there");
        assert!(tagged.takes_tags(&zyme) && tagged.takes_tags(&zyme.join("pics")));

        // A tag file it can't read is said, and left alone.
        fs::write(other.join(tags::FILE), "not json").expect("broken");
        assert!(tagged.fresh(&other).is_err());
        let _ = (fs::remove_dir_all(&zyme), fs::remove_dir_all(&other));
    }
}
