//! Tags: plain words that organise the pictures (`apps/files.md`).
//!
//! The files are the truth, so tags live on disk beside the pictures: one
//! hidden `.zyme-library.json` per folder, mapping file names to tags. It
//! travels when the folder is copied. A picture renamed or moved by another
//! app loses its tags; its entry stays in the file, unused, and isn't
//! counted.
//!
//! The same file records, under `fetched`, where each picture pulled into
//! the folder came from (the library's Pull, `provenance`): its server URL and the
//! server's name for it, so its lineage reaches the server. It describes
//! what's present: saving drops the entries whose files have gone, and keeps
//! the rest as they are.
//!
//! Under `derived` it records what each flat picture made in the folder was
//! made from (`zyme_io::Derived`: a source path and how), written by
//! Matte's `--run` and Shotgun's export; lineage walks it as a piece's
//! `derived_from`. Like `fetched`, an entry goes when its file does, and a
//! picture renamed or moved leaves it behind. Fields this doesn't know are
//! kept as read.
//!
//! A tag matches without regard to case and keeps the spelling it was first
//! given: `Paper` and `paper` are one tag, shown as whichever came first.
//!
//! A tag is renamed or deleted across folders at once ([397]):
//! [`rename_everywhere`] and [`delete_everywhere`] rewrite each folder's
//! file whole, and a folder that can't be read or written is reported in
//! [`Rewritten`] and left as it was while the rest are done. Renaming onto
//! a tag in use merges the two. A tag can be named before any picture has
//! it ([`Made`]); those are the person's, not a folder's, so they're kept
//! elsewhere (Files keeps them in `settings.json`).

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
pub use zyme_io::Derived;

/// The format version this library reads and writes.
pub const VERSION: u32 = zyme_io::LIBRARY_VERSION;
/// The file, hidden, in each folder that has tags.
pub const FILE: &str = zyme_io::LIBRARY_FILE;
/// Longer than this isn't a tag, it's a note.
const MAX_LEN: usize = 64;

/// One folder's tags.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FolderTags {
    pub zyme_library: u32,
    /// File name → tags, in the order they were added. Sorted by name on
    /// disk, so the file diffs cleanly.
    #[serde(default)]
    pub tags: BTreeMap<String, Vec<String>>,
    /// File name → where it was pulled from. Sorted by name on disk, as the
    /// tags are.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fetched: BTreeMap<String, Fetched>,
    /// File name → what it was made from. Sorted by name on disk.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub derived: BTreeMap<String, Derived>,
    /// Fields a later library added, kept as read so saving here doesn't
    /// lose them.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// Where one pulled picture came from:
/// `{"url": "https://…/a.jpg", "name": "a.jpg"}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "FetchedOnDisk")]
pub struct Fetched {
    pub url: String,
    /// The server's name for it.
    pub name: String,
}

/// A `fetched` entry as read: the object above, or a bare URL, as #50
/// first wrote it.
#[derive(Deserialize)]
#[serde(untagged)]
enum FetchedOnDisk {
    Url(String),
    Full { url: String, name: Option<String> },
}

impl From<FetchedOnDisk> for Fetched {
    fn from(read: FetchedOnDisk) -> Self {
        let (url, name) = match read {
            FetchedOnDisk::Url(url) => (url, None),
            FetchedOnDisk::Full { url, name } => (url, name),
        };
        let name = name.unwrap_or_else(|| url.trim_end_matches('/').rsplit('/').next().unwrap_or(&url).to_owned());
        Fetched { url, name }
    }
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Json(serde_json::Error),
    /// A newer library wrote this folder's tags; they're read-only here.
    Version(u32),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Json(e) => write!(f, "{FILE}: {e}"),
            Error::Version(v) => write!(f, "{FILE} is version {v}, newer than this library ({VERSION})"),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl FolderTags {
    /// The folder's tags; none when it has no tag file yet.
    pub fn load(dir: &Path) -> Result<FolderTags, Error> {
        let bytes = match fs::read(dir.join(FILE)) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(FolderTags::default()),
            Err(err) => return Err(err.into()),
        };
        let tags: FolderTags = serde_json::from_slice(&bytes).map_err(Error::Json)?;
        if tags.zyme_library > VERSION {
            return Err(Error::Version(tags.zyme_library));
        }
        Ok(tags)
    }

    /// Writes the folder's tag file, or removes it once nothing is tagged
    /// or recorded, so a folder you've stopped tagging is left as it was. A
    /// `fetched` or `derived` entry whose file has gone goes with it. Written
    /// whole beside its place and renamed in, as Matte and Shotgun write it.
    pub fn save(&mut self, dir: &Path) -> Result<(), Error> {
        let path = dir.join(FILE);
        self.fetched.retain(|name, _| dir.join(name).exists());
        self.derived.retain(|name, _| dir.join(name).exists());
        if self.tags.values().all(Vec::is_empty)
            && self.fetched.is_empty()
            && self.derived.is_empty()
            && self.other.is_empty()
        {
            return match fs::remove_file(&path) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err.into()),
                _ => Ok(()),
            };
        }
        let tags = FolderTags {
            zyme_library: VERSION,
            tags: self.tags.iter().filter(|(_, tags)| !tags.is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect(),
            fetched: self.fetched.clone(),
            derived: self.derived.clone(),
            other: self.other.clone(),
        };
        let json = serde_json::to_string_pretty(&tags).map_err(Error::Json)?;
        zyme_io::write_whole(&path, (json + "\n").as_bytes())?;
        Ok(())
    }

    pub fn of(&self, name: &str) -> &[String] {
        self.tags.get(name).map_or(&[], Vec::as_slice)
    }

    /// Tags `name` with `tag`, unless it has it already in any case.
    pub fn add(&mut self, name: &str, tag: &str) {
        let tags = self.tags.entry(name.to_owned()).or_default();
        if !tags.iter().any(|known| same(known, tag)) {
            tags.push(tag.to_owned());
        }
    }

    pub fn remove(&mut self, name: &str, tag: &str) {
        if let Some(tags) = self.tags.get_mut(name) {
            tags.retain(|known| !same(known, tag));
        }
    }

    /// Renames `from` to `to` on every picture here that has it ([397]),
    /// in its place among the picture's tags. A picture that has `to`
    /// already keeps it once, where it first was: the two tags merge. The
    /// names of the pictures it changed.
    pub fn rename_tag(&mut self, from: &str, to: &str) -> Vec<String> {
        let mut changed = Vec::new();
        for (name, tags) in &mut self.tags {
            if !tags.iter().any(|known| same(known, from)) {
                continue;
            }
            let mut renamed: Vec<String> = Vec::with_capacity(tags.len());
            for tag in tags.drain(..) {
                let tag = if same(&tag, from) { to.to_owned() } else { tag };
                if !renamed.iter().any(|kept| same(kept, &tag)) {
                    renamed.push(tag);
                }
            }
            *tags = renamed;
            changed.push(name.clone());
        }
        changed
    }

    /// Takes `tag` off every picture here that has it ([397]). The names of
    /// the pictures it changed.
    pub fn delete_tag(&mut self, tag: &str) -> Vec<String> {
        let mut changed = Vec::new();
        for (name, tags) in &mut self.tags {
            let before = tags.len();
            tags.retain(|known| !same(known, tag));
            if tags.len() != before {
                changed.push(name.clone());
            }
        }
        changed
    }
}

/// What rewriting a tag across folders did ([397]): how many pictures that
/// still exist it changed, the folders whose tag file it wrote, and those
/// it couldn't read or write, each with why. A folder that fails is left as
/// it was and the rest are still done.
#[derive(Debug, Default)]
pub struct Rewritten {
    pub pictures: usize,
    pub written: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, Error)>,
}

/// Renames `from` to `to` in every folder of `dirs` (`~/Zyme`'s tree, for
/// Files' TAGS): on every picture that has it, merging with `to` where a
/// picture has both. Each folder's tag file is read as it is now and
/// written whole, beside its place and renamed in ([`FolderTags::save`]);
/// one that can't be read is never written over.
pub fn rename_everywhere(dirs: &[PathBuf], from: &str, to: &str) -> Rewritten {
    rewrite(dirs, |folder| folder.rename_tag(from, to))
}

/// Takes `tag` off every picture in every folder of `dirs`, as
/// [`rename_everywhere`] writes them.
pub fn delete_everywhere(dirs: &[PathBuf], tag: &str) -> Rewritten {
    rewrite(dirs, |folder| folder.delete_tag(tag))
}

fn rewrite(dirs: &[PathBuf], edit: impl Fn(&mut FolderTags) -> Vec<String>) -> Rewritten {
    let mut done = Rewritten::default();
    for dir in dirs {
        let mut folder = match FolderTags::load(dir) {
            Ok(folder) => folder,
            Err(err) => {
                done.failed.push((dir.clone(), err));
                continue;
            }
        };
        let changed = edit(&mut folder);
        if changed.is_empty() {
            continue;
        }
        match folder.save(dir) {
            Ok(()) => {
                done.pictures += changed.iter().filter(|name| dir.join(name).exists()).count();
                done.written.push(dir.clone());
            }
            Err(err) => done.failed.push((dir.clone(), err)),
        }
    }
    done
}

/// The tags named in TAGS before any picture has them ([397]): New tag…
/// makes one, and it's listed with a count of 0 until it's deleted, whether
/// or not pictures have it since. The person's, not a folder's: Files keeps
/// them beside the tag keys in `settings.json`. Each tag once, in any case,
/// in the order made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Made {
    names: Vec<String>,
}

impl Made {
    /// The tags as stored. What isn't a tag, and a tag twice, are passed
    /// over.
    pub fn from_stored<S: AsRef<str>>(stored: &[S]) -> Made {
        let mut made = Made::default();
        for tag in stored {
            if let Some(tag) = clean(tag.as_ref()) {
                made.make(&tag);
            }
        }
        made
    }

    /// The tags to store, in the order made.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Whether `tag` was made, in any case.
    pub fn has(&self, tag: &str) -> bool {
        self.names.iter().any(|made| same(made, tag))
    }

    /// Makes `tag`. False when it was made already.
    pub fn make(&mut self, tag: &str) -> bool {
        if self.has(tag) {
            return false;
        }
        self.names.push(tag.to_owned());
        true
    }

    /// A tag renamed: a made one keeps its place under the new name, or goes
    /// into `to` where that was made too. True when it was made.
    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        let Some(at) = self.names.iter().position(|made| same(made, from)) else { return false };
        if !same(from, to) && self.has(to) {
            self.names.remove(at);
        } else {
            self.names[at] = to.to_owned();
        }
        true
    }

    /// A tag deleted: it's made no longer. True when it was.
    pub fn forget(&mut self, tag: &str) -> bool {
        let before = self.names.len();
        self.names.retain(|made| !same(made, tag));
        self.names.len() != before
    }
}

/// The sidebar's list with the made tags in it: each made tag no picture
/// has, with a count of 0, in its place by name.
pub fn with_made(listed: &[Listed], made: &Made) -> Vec<Listed> {
    let mut all: BTreeMap<String, Listed> = listed.iter().map(|tag| (key(&tag.name), tag.clone())).collect();
    for tag in made.names() {
        all.entry(key(tag)).or_insert_with(|| Listed { name: tag.clone(), count: 0 });
    }
    all.into_values().collect()
}

/// Whether two tags are the same tag.
pub fn same(a: &str, b: &str) -> bool {
    key(a) == key(b)
}

/// What a tag is matched by.
pub fn key(tag: &str) -> String {
    tag.to_lowercase()
}

/// A typed tag made plain: trimmed, inner whitespace collapsed to single
/// spaces. `None` if nothing's left or it's too long to be a word.
pub fn clean(typed: &str) -> Option<String> {
    let tag = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    (!tag.is_empty() && tag.chars().count() <= MAX_LEN).then_some(tag)
}

/// Every folder's tags, for the sidebar and for gathering a tag's pictures
/// across folders. Only pictures that still exist count.
#[derive(Debug, Default)]
pub struct Index {
    pub folders: HashMap<PathBuf, FolderTags>,
}

/// A tag as the sidebar lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub name: String,
    pub count: usize,
}

impl Index {
    /// Reads `dir`'s tags again. A tag file that can't be read is reported
    /// and that folder's tags left out, rather than risk writing over it.
    pub fn reload(&mut self, dir: &Path) -> Result<(), Error> {
        self.folders.remove(dir);
        let tags = FolderTags::load(dir)?;
        self.folders.insert(dir.to_owned(), tags);
        Ok(())
    }

    /// How a tag is spelled, if it's in use anywhere: its first spelling,
    /// so `paper` typed later joins `Paper`.
    pub fn spelling(&self, tag: &str) -> Option<String> {
        self.listed().into_iter().find(|listed| same(&listed.name, tag)).map(|listed| listed.name)
    }

    /// Every tag in use, by name, with how many pictures have it.
    pub fn listed(&self) -> Vec<Listed> {
        let mut counts: BTreeMap<String, Listed> = BTreeMap::new();
        for (dir, tags) in self.sorted() {
            for (name, file_tags) in &tags.tags {
                if !dir.join(name).exists() {
                    continue;
                }
                for tag in file_tags {
                    counts.entry(key(tag)).or_insert_with(|| Listed { name: tag.clone(), count: 0 }).count += 1;
                }
            }
        }
        counts.into_values().collect()
    }

    /// Every existing picture tagged `tag`, in any folder.
    pub fn tagged(&self, tag: &str) -> Vec<PathBuf> {
        self.sorted()
            .into_iter()
            .flat_map(|(dir, tags)| {
                tags.tags
                    .iter()
                    .filter(|(_, file_tags)| file_tags.iter().any(|known| same(known, tag)))
                    .map(move |(name, _)| dir.join(name))
            })
            .filter(|path| path.exists())
            .collect()
    }

    /// Folders in path order, so the first spelling of a tag is the same on
    /// every run.
    fn sorted(&self) -> Vec<(&PathBuf, &FolderTags)> {
        let mut folders: Vec<_> = self.folders.iter().collect();
        folders.sort_by(|a, b| a.0.cmp(b.0));
        folders
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-tags-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[test]
    fn plain_words() {
        assert_eq!(clean("  torn \t paper "), Some("torn paper".to_owned()));
        assert_eq!(clean("   "), None);
        assert_eq!(clean(&"x".repeat(65)), None);
        assert!(same("Paper", "paper"));
    }

    #[test]
    fn add_remove_and_case() {
        let mut tags = FolderTags::default();
        tags.add("scan.png", "Paper");
        tags.add("scan.png", "paper");
        tags.add("scan.png", "blue");
        assert_eq!(tags.of("scan.png"), ["Paper", "blue"]);
        tags.remove("scan.png", "PAPER");
        assert_eq!(tags.of("scan.png"), ["blue"]);
        assert!(tags.of("other.png").is_empty());
    }

    #[test]
    fn the_file_comes_and_goes() {
        let dir = scratch("file");
        assert_eq!(FolderTags::load(&dir).expect("no file yet"), FolderTags::default());
        let mut tags = FolderTags::default();
        tags.add("scan.png", "paper");
        tags.save(&dir).expect("save");
        assert!(dir.join(FILE).is_file());
        assert_eq!(FolderTags::load(&dir).expect("load").of("scan.png"), ["paper"]);

        tags.remove("scan.png", "paper");
        tags.save(&dir).expect("save empty");
        assert!(!dir.join(FILE).exists(), "an untagged folder is left as it was");

        // What was fetched into the folder stays when its tags go, and goes
        // when its file does.
        fs::write(dir.join("scan.png"), "x").expect("picture");
        let pulled = Fetched { url: "https://box/scan%20a.png".to_owned(), name: "scan.png".to_owned() };
        tags.fetched.insert("scan.png".to_owned(), pulled.clone());
        tags.add("scan.png", "paper");
        tags.save(&dir).expect("save");
        tags.remove("scan.png", "paper");
        tags.save(&dir).expect("save untagged");
        assert_eq!(FolderTags::load(&dir).expect("load").fetched.get("scan.png"), Some(&pulled));
        fs::remove_file(dir.join("scan.png")).expect("deleted");
        tags.save(&dir).expect("save after");
        assert!(!dir.join(FILE).exists(), "the entry went with its file");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn derived_records_round_trip_and_unknown_fields_stay() {
        let dir = scratch("derived");
        fs::write(dir.join("cat-cut.png"), "x").expect("part");
        fs::write(dir.join("dog-cut.png"), "x").expect("part");
        // Matte writes its records without this library…
        let made = |from: &str| Derived { from: from.to_owned(), how: "zyme-matte u2netp".to_owned() };
        zyme_io::record_derived(&dir, [("cat-cut.png".to_owned(), made("/in/cat.png"))]).expect("recorded");
        // …a later library's field is there too…
        let mut raw: Value = serde_json::from_slice(&fs::read(dir.join(FILE)).expect("read")).expect("json");
        raw["later"] = Value::from("kept");
        fs::write(dir.join(FILE), raw.to_string()).expect("write");
        // …and Files tags the folder, and reads both back.
        let mut tags = FolderTags::load(&dir).expect("load");
        assert_eq!(tags.derived.get("cat-cut.png"), Some(&made("/in/cat.png")));
        tags.add("dog-cut.png", "dog");
        tags.save(&dir).expect("save");
        zyme_io::record_derived(&dir, [("dog-cut.png".to_owned(), made("../dog.png"))]).expect("recorded");
        let tags = FolderTags::load(&dir).expect("load");
        assert_eq!(tags.of("dog-cut.png"), ["dog"], "recording keeps the tags");
        assert_eq!(tags.derived.len(), 2);
        assert_eq!(tags.other.get("later"), Some(&Value::from("kept")), "an unknown field survives a save");

        // An older reader, which knew only tags and fetched, still reads it.
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct Older {
            zyme_library: u32,
            #[serde(default)]
            tags: BTreeMap<String, Vec<String>>,
        }
        let older: Older = serde_json::from_slice(&fs::read(dir.join(FILE)).expect("read")).expect("older reads it");
        assert_eq!(older.tags["dog-cut.png"], ["dog"]);

        // A part that's gone takes its record with it.
        fs::remove_file(dir.join("cat-cut.png")).expect("deleted");
        let mut tags = FolderTags::load(&dir).expect("load");
        tags.save(&dir).expect("save");
        let tags = FolderTags::load(&dir).expect("load");
        assert!(!tags.derived.contains_key("cat-cut.png") && tags.derived.contains_key("dog-cut.png"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bare_url_reads_as_an_entry() {
        let tags: FolderTags =
            serde_json::from_str(r#"{"zyme_library": 1, "fetched": {"a.jpg": "https://box/a.jpg"}}"#).expect("read");
        assert_eq!(tags.fetched["a.jpg"], Fetched { url: "https://box/a.jpg".to_owned(), name: "a.jpg".to_owned() });
    }

    #[test]
    fn newer_files_are_left_alone() {
        let dir = scratch("version");
        fs::write(dir.join(FILE), r#"{"zyme_library": 2, "tags": {}}"#).expect("write");
        let mut index = Index::default();
        assert!(matches!(index.reload(&dir), Err(Error::Version(2))));
        assert!(!index.folders.contains_key(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_index_counts_existing_pictures_across_folders() {
        let (a, b) = (scratch("index-a"), scratch("index-b"));
        for path in [a.join("one.png"), a.join("two.png"), b.join("three.png")] {
            fs::write(path, "x").expect("file");
        }
        let mut tags_a = FolderTags::default();
        tags_a.add("one.png", "Paper");
        tags_a.add("two.png", "paper");
        tags_a.add("gone.png", "paper");
        tags_a.save(&a).expect("save a");
        let mut tags_b = FolderTags::default();
        tags_b.add("three.png", "PAPER");
        tags_b.add("three.png", "blue");
        tags_b.save(&b).expect("save b");

        let mut index = Index::default();
        index.reload(&a).expect("a");
        index.reload(&b).expect("b");
        let listed = index.listed();
        let spelling = index.spelling("pAPer");
        let _ = (fs::remove_dir_all(&a), fs::remove_dir_all(&b));

        let first = if a < b { "Paper" } else { "PAPER" };
        assert_eq!(
            listed,
            [Listed { name: "blue".to_owned(), count: 1 }, Listed { name: first.to_owned(), count: 3 },]
        );
        assert_eq!(spelling.as_deref(), Some(first));
    }

    /// Three folders tagged: `one` and `two` have `paper` (one picture also
    /// has `sky`), `three` has only `sky`.
    fn three_folders(name: &str) -> [PathBuf; 3] {
        let dirs =
            [scratch(&format!("{name}-one")), scratch(&format!("{name}-two")), scratch(&format!("{name}-three"))];
        let files: [(&str, &[&str]); 4] =
            [("a.png", &["Paper", "blue"]), ("b.png", &["sky", "paper"]), ("c.png", &["PAPER"]), ("d.png", &["sky"])];
        for (dir, picked) in dirs.iter().zip([&files[0..2], &files[2..3], &files[3..4]]) {
            let mut tags = FolderTags::default();
            for (file, given) in picked {
                fs::write(dir.join(file), "x").expect("picture");
                for tag in *given {
                    tags.add(file, tag);
                }
            }
            tags.save(dir).expect("save");
        }
        dirs
    }

    fn clean_up(dirs: &[PathBuf]) {
        for dir in dirs {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_rename_reaches_every_folder_and_keeps_each_tags_place() {
        let dirs = three_folders("rename");
        let done = rename_everywhere(&dirs, "paper", "torn paper");
        let loaded: Vec<FolderTags> = dirs.iter().map(|dir| FolderTags::load(dir).expect("load")).collect();
        clean_up(&dirs);

        assert_eq!(done.pictures, 3, "a, b and c, in two folders");
        assert_eq!(done.written, dirs[..2], "the folder without it isn't written");
        assert!(done.failed.is_empty());
        assert_eq!(loaded[0].of("a.png"), ["torn paper", "blue"], "in its place");
        assert_eq!(loaded[0].of("b.png"), ["sky", "torn paper"]);
        assert_eq!(loaded[1].of("c.png"), ["torn paper"], "any spelling of it");
        assert_eq!(loaded[2].of("d.png"), ["sky"]);
    }

    #[test]
    fn a_rename_onto_a_tag_in_use_merges_them() {
        let dirs = three_folders("merge");
        let done = rename_everywhere(&dirs, "paper", "sky");
        let loaded: Vec<FolderTags> = dirs.iter().map(|dir| FolderTags::load(dir).expect("load")).collect();
        let mut index = Index::default();
        for dir in &dirs {
            index.reload(dir).expect("index");
        }
        let listed = index.listed();
        clean_up(&dirs);

        assert_eq!(done.pictures, 3);
        assert_eq!(loaded[0].of("a.png"), ["sky", "blue"]);
        assert_eq!(loaded[0].of("b.png"), ["sky"], "had both: kept once, where it first was");
        assert_eq!(loaded[1].of("c.png"), ["sky"]);
        assert_eq!(
            listed,
            [Listed { name: "blue".to_owned(), count: 1 }, Listed { name: "sky".to_owned(), count: 4 }],
            "one tag now, on every picture either was on"
        );

        // Only a new spelling: the same tag, respelled everywhere.
        let mut tags = FolderTags::default();
        tags.add("e.png", "sky");
        tags.add("e.png", "blue");
        assert_eq!(tags.rename_tag("SKY", "Sky"), ["e.png"]);
        assert_eq!(tags.of("e.png"), ["Sky", "blue"]);
    }

    #[test]
    fn a_delete_takes_the_tag_off_every_folder() {
        let dirs = three_folders("delete");
        let done = delete_everywhere(&dirs, "Paper");
        let loaded: Vec<FolderTags> = dirs.iter().map(|dir| FolderTags::load(dir).expect("load")).collect();
        let two_has_file = dirs[1].join(FILE).exists();
        clean_up(&dirs);

        assert_eq!(done.pictures, 3);
        assert_eq!(done.written, dirs[..2]);
        assert_eq!(loaded[0].of("a.png"), ["blue"]);
        assert_eq!(loaded[0].of("b.png"), ["sky"]);
        assert!(loaded[1].of("c.png").is_empty());
        assert!(!two_has_file, "a folder left with no tags has no tag file");
        assert_eq!(loaded[2].of("d.png"), ["sky"], "untouched");
    }

    #[test]
    fn a_folder_that_cant_be_written_or_read_is_said_and_the_rest_still_done() {
        let dirs = three_folders("failed");
        // `one`'s tag file can't be written: where it's written first, beside
        // its place, a folder stands (which even root can't write over).
        let beside = dirs[0].join(format!(".{FILE}.{}.tmp", std::process::id()));
        fs::create_dir_all(&beside).expect("in the way");
        // `three`'s can't be read: a newer library wrote it.
        fs::write(dirs[2].join(FILE), r#"{"zyme_library": 99, "tags": {"d.png": ["paper"]}}"#).expect("newer");

        let done = rename_everywhere(&dirs, "paper", "card");
        let loaded = [FolderTags::load(&dirs[0]).expect("one"), FolderTags::load(&dirs[1]).expect("two")];
        let three = fs::read_to_string(dirs[2].join(FILE)).expect("three");
        clean_up(&dirs);

        assert_eq!(done.written, [dirs[1].clone()], "the rest still done");
        assert_eq!(done.pictures, 1);
        let failed: Vec<&PathBuf> = done.failed.iter().map(|(dir, _)| dir).collect();
        assert_eq!(failed, [&dirs[0], &dirs[2]]);
        assert!(matches!(done.failed[1].1, Error::Version(99)));
        assert_eq!(loaded[0].of("a.png"), ["Paper", "blue"], "as it was");
        assert_eq!(loaded[1].of("c.png"), ["card"]);
        assert!(three.contains("\"paper\""), "never written over");
    }

    #[test]
    fn made_tags_are_listed_until_deleted() {
        let mut made = Made::from_stored(&["sky", "  ", "SKY", "paper"]);
        assert_eq!(made.names(), ["sky", "paper"], "a tag once, what isn't a tag passed over");
        assert!(!made.make("Sky"));
        assert!(made.make("cloud"));

        let listed = [Listed { name: "Paper".to_owned(), count: 2 }, Listed { name: "blue".to_owned(), count: 1 }];
        assert_eq!(
            with_made(&listed, &made),
            [
                Listed { name: "blue".to_owned(), count: 1 },
                Listed { name: "cloud".to_owned(), count: 0 },
                Listed { name: "Paper".to_owned(), count: 2 },
                Listed { name: "sky".to_owned(), count: 0 },
            ],
            "in use, its count; made and unused, 0; in order by name"
        );

        // Renamed, it keeps its place; renamed onto another made tag, they're
        // one; deleted, it's gone.
        assert!(made.rename("CLOUD", "cumulus"));
        assert_eq!(made.names(), ["sky", "paper", "cumulus"]);
        assert!(made.rename("cumulus", "sky"));
        assert_eq!(made.names(), ["sky", "paper"]);
        assert!(!made.rename("never", "made"));
        assert!(made.forget("PAPER"));
        assert!(!made.forget("paper"));
        assert_eq!(made.names(), ["sky"]);
    }

    #[test]
    fn tagged_gathers_from_every_folder() {
        let (a, b) = (scratch("tagged-a"), scratch("tagged-b"));
        fs::write(a.join("one.png"), "x").expect("file");
        fs::write(b.join("two.png"), "x").expect("file");
        let mut index = Index::default();
        for (dir, name) in [(&a, "one.png"), (&b, "two.png")] {
            let mut tags = FolderTags::default();
            tags.add(name, "paper");
            index.folders.insert(dir.clone(), tags);
        }
        let mut tagged = index.tagged("Paper");
        tagged.sort();
        let mut expected = vec![a.join("one.png"), b.join("two.png")];
        expected.sort();
        let _ = (fs::remove_dir_all(&a), fs::remove_dir_all(&b));
        assert_eq!(tagged, expected);
    }
}
