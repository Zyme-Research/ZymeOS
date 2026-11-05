//! Where a picture came from, read from the `derived_from` strings in its
//! manifest.
//!
//! `derived_from` is a free string (`core/file-format.md` §4). Lineage
//! tries it as a path, relative to the picture's folder or absolute: if it
//! names a file, the chain links to it and keeps walking; otherwise it's shown
//! as text and the chain ends there. A flat picture has no manifest; its
//! folder's `.zyme-library.json` may record what it was made from under
//! `derived` (`tags::FolderTags`, written by Matte and Shotgun), and that
//! `from` is walked just the same. A flat picture with no record is where a
//! chain starts.
//!
//! A server's URL is one more way back: it links to the copy fetched from it
//! in one of the folders given (`roots`), found by the provenance those folders
//! record (`provenance`), or else it's "on the server". A picture from a
//! server shows where it was fetched from.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::provenance;
use crate::tags::FolderTags;

/// Chains longer than this are cut short rather than walked forever.
const MAX_DEPTH: usize = 32;

/// One ancestor.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub name: String,
    /// The file it resolved to, or `None` for a dead end.
    pub path: Option<PathBuf>,
    /// Why the chain ends here, when it does: "not found", "a loop".
    pub note: String,
}

/// One chain of ancestors: the piece's own, or one layer's.
#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    /// "made from" for the piece; the layer's name for a layer.
    pub title: String,
    pub steps: Vec<Step>,
}

/// The piece's own chain first, then one per layer that records a source.
/// For a flat picture, what its folder records it was made from, then where
/// it was fetched from, if it was. Empty when nothing is recorded. A server's URL is looked for in each of `roots` in turn: in
/// Files, the open folder and `~/Zyme`'s.
pub fn lineage(item: &Path, roots: &[&Path]) -> Vec<Strip> {
    let base = item.parent().unwrap_or(Path::new("."));
    let Some(manifest) = read_manifest(item) else {
        let mut strips = Vec::new();
        if let Some(origin) = recorded_origin(item) {
            strips.push(Strip { title: "made from".to_owned(), steps: walk(item, &origin, base, roots) });
        }
        if let Some(origin) = provenance::origin(item) {
            let name = origin.source.unwrap_or_else(|| last_part(&origin.url));
            strips.push(Strip {
                title: "fetched from".to_owned(),
                steps: vec![Step { name, path: None, note: origin.url }],
            });
        }
        return strips;
    };
    let mut strips = Vec::new();
    if let Some(origin) = &manifest.derived_from {
        strips.push(Strip { title: "made from".to_owned(), steps: walk(item, origin, base, roots) });
    }
    // Adjustment layers have no lineage of their own.
    for layer in manifest.layers.iter().rev().filter_map(zyme_format::ManifestEntry::pixels) {
        if let Some(origin) = &layer.props.derived_from {
            strips.push(Strip { title: layer.props.name.clone(), steps: walk(item, origin, base, roots) });
        }
    }
    strips
}

/// Follows `origin` back as far as it resolves.
fn walk(item: &Path, origin: &str, base: &Path, roots: &[&Path]) -> Vec<Step> {
    let mut seen: HashSet<PathBuf> = item.canonicalize().into_iter().collect();
    let mut steps = Vec::new();
    let mut next = Some((origin.to_owned(), base.to_owned()));
    while let Some((reference, base)) = next.take() {
        if steps.len() == MAX_DEPTH {
            steps.push(Step { name: "…".to_owned(), path: None, note: "further back".to_owned() });
            break;
        }
        let Some(path) = resolve(&reference, &base, roots) else {
            let note = if is_url(&reference) { "on the server" } else { "not found" };
            let name = if is_url(&reference) { last_part(&reference) } else { reference };
            steps.push(Step { name, path: None, note: note.to_owned() });
            break;
        };
        let name = path.file_name().map_or_else(|| reference.clone(), |name| name.to_string_lossy().into_owned());
        if !seen.insert(path.clone()) {
            steps.push(Step { name, path: None, note: "a loop: it's above already".to_owned() });
            break;
        }
        next = read_manifest(&path)
            .and_then(|manifest| manifest.derived_from)
            .or_else(|| recorded_origin(&path))
            .map(|origin| (origin, path.parent().unwrap_or(Path::new(".")).to_owned()));
        steps.push(Step { name, path: Some(path), note: String::new() });
    }
    steps
}

/// `reference` as an existing path: absolute, or relative to `base`. A
/// server's URL resolves to the first copy fetched from it in `roots`.
fn resolve(reference: &str, base: &Path, roots: &[&Path]) -> Option<PathBuf> {
    if reference.is_empty() {
        return None;
    }
    if is_url(reference) {
        return provenance::find(roots, reference).and_then(|path| path.canonicalize().ok());
    }
    let path = Path::new(reference);
    let path = if path.is_absolute() { path.to_owned() } else { base.join(path) };
    path.canonicalize().ok()
}

fn is_url(reference: &str) -> bool {
    reference.starts_with("https://") || reference.starts_with("http://")
}

/// A URL's file name, for showing.
fn last_part(url: &str) -> String {
    url.trim_end_matches('/').rsplit('/').next().unwrap_or(url).to_owned()
}

/// What the flat picture at `path` was made from, as its folder's sidecar
/// records it (`derived`); `None` for a piece, which carries its own.
fn recorded_origin(path: &Path) -> Option<String> {
    if zyme_format::is_bundle(path) {
        return None;
    }
    let (dir, name) = (path.parent()?, path.file_name()?.to_str()?);
    FolderTags::load(dir).ok()?.derived.remove(name).map(|derived| derived.from)
}

/// A `.zyme`'s manifest; `None` for anything else, or one that can't be read.
fn read_manifest(path: &Path) -> Option<zyme_format::Manifest> {
    zyme_format::is_bundle(path).then(|| zyme_format::load_manifest(path).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use zyme_format::{Document, Layer, RgbaImage};

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("zyme-lineage-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch dir");
            Scratch(dir.canonicalize().expect("canonical"))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn piece(path: &Path, from: Option<&str>, layers: &[(&str, Option<&str>)]) {
        let mut doc = Document::new(1, 1);
        doc.derived_from = from.map(str::to_owned);
        for (name, origin) in layers {
            let mut layer = Layer::new(*name, RgbaImage::new(1, 1));
            layer.props.derived_from = origin.map(str::to_owned);
            doc.layers.push(layer);
        }
        zyme_format::save(path, &mut doc).expect("save");
    }

    fn lineage_of(item: &Path) -> Vec<Strip> {
        lineage(item, &[])
    }

    fn names(strip: &Strip) -> Vec<(&str, bool, &str)> {
        strip.steps.iter().map(|step| (step.name.as_str(), step.path.is_some(), step.note.as_str())).collect()
    }

    #[test]
    fn walks_relative_and_absolute_paths() {
        let scratch = Scratch::new("walk");
        let dir = &scratch.0;
        fs::create_dir_all(dir.join("scans")).expect("dir");
        fs::write(dir.join("scans/map.png"), "x").expect("scan");
        piece(&dir.join("first.zyme"), Some("scans/map.png"), &[]);
        let absolute = dir.join("first.zyme").display().to_string();
        piece(&dir.join("second.zyme"), Some(&absolute), &[]);

        let strips = lineage_of(&dir.join("second.zyme"));
        assert_eq!(strips.len(), 1);
        assert_eq!(strips[0].title, "made from");
        assert_eq!(names(&strips[0]), [("first.zyme", true, ""), ("map.png", true, "")]);
    }

    #[test]
    fn dead_ends_and_loops() {
        let scratch = Scratch::new("ends");
        let dir = &scratch.0;
        piece(&dir.join("lost.zyme"), Some("server image 4411"), &[]);
        assert_eq!(names(&lineage_of(&dir.join("lost.zyme"))[0]), [("server image 4411", false, "not found")]);

        piece(&dir.join("a.zyme"), Some("b.zyme"), &[]);
        piece(&dir.join("b.zyme"), Some("a.zyme"), &[]);
        assert_eq!(
            names(&lineage_of(&dir.join("a.zyme"))[0]),
            [("b.zyme", true, ""), ("a.zyme", false, "a loop: it's above already")]
        );
    }

    #[test]
    fn layers_get_strips_top_first() {
        let scratch = Scratch::new("layers");
        let dir = &scratch.0;
        fs::write(dir.join("paper.jpg"), "x").expect("file");
        piece(
            &dir.join("collage.zyme"),
            None,
            &[("paper", Some("paper.jpg")), ("blank", None), ("torn", Some("gone.png"))],
        );
        let strips = lineage_of(&dir.join("collage.zyme"));
        let titles: Vec<_> = strips.iter().map(|strip| strip.title.as_str()).collect();
        assert_eq!(titles, ["torn", "paper"]);
        assert_eq!(names(&strips[1]), [("paper.jpg", true, "")]);
    }

    #[test]
    fn server_urls_lead_into_the_listed_folders() {
        let scratch = Scratch::new("server");
        let folder = scratch.0.join("pulled");
        fs::create_dir_all(&folder).expect("folder");
        fs::write(folder.join("a.jpg"), "x").expect("image");
        let mut record = crate::tags::FolderTags::default();
        record.fetched.insert(
            "a.jpg".to_owned(),
            crate::tags::Fetched { url: "https://box/a.jpg".to_owned(), name: "a.jpg".to_owned() },
        );
        record.save(&folder).expect("record");

        let piece_path = scratch.0.join("collage.zyme");
        piece(&piece_path, None, &[("a", Some("https://box/a.jpg")), ("b", Some("https://box/b.jpg"))]);
        let strips = lineage(&piece_path, &[&folder]);
        assert_eq!(names(&strips[0]), [("b.jpg", false, "on the server")]);
        assert_eq!(names(&strips[1]), [("a.jpg", true, "")]);
        assert_eq!(
            names(&lineage(&piece_path, &[])[1]),
            [("a.jpg", false, "on the server")],
            "only the listed folders"
        );

        let fetched = lineage(&folder.join("a.jpg"), &[]);
        assert_eq!(fetched[0].title, "fetched from");
        assert_eq!(names(&fetched[0]), [("a.jpg", false, "https://box/a.jpg")]);
    }

    #[test]
    fn an_old_pools_provenance_still_leads_back() {
        let scratch = Scratch::new("old-pool");
        let pool = scratch.0.join("Pool");
        let cache = pool.join(".sources/box");
        fs::create_dir_all(&cache).expect("cache");
        fs::write(cache.join("a.jpg"), "x").expect("image");
        fs::write(
            cache.join(".zyme-pool.json"),
            r#"{"zyme_pool": 1, "url": "https://box/", "images": {"a.jpg": {"url": "https://box/a.jpg", "source": "may/a.jpg", "fetched": 1}}}"#,
        )
        .expect("record");
        let piece_path = scratch.0.join("collage.zyme");
        piece(&piece_path, None, &[("a", Some("https://box/a.jpg"))]);
        assert_eq!(names(&lineage(&piece_path, &[&pool])[0]), [("a.jpg", true, "")]);
        assert_eq!(names(&lineage(&cache.join("a.jpg"), &[])[0]), [("may/a.jpg", false, "https://box/a.jpg")]);
    }

    #[test]
    fn a_flat_pictures_record_is_walked_like_derived_from() {
        let scratch = Scratch::new("derived");
        let (input, parts, more) = (scratch.0.join("in"), scratch.0.join("cutouts/test"), scratch.0.join("more"));
        for dir in [&input, &parts, &more] {
            fs::create_dir_all(dir).expect("dir");
        }
        // A piece made from a scan; a cut-out of the piece, recorded with an
        // absolute path; a crop of the cut-out, recorded relative.
        fs::write(input.join("scan.png"), "x").expect("scan");
        piece(&input.join("collage.zyme"), Some("scan.png"), &[]);
        fs::write(parts.join("collage-cut.png"), "x").expect("part");
        let absolute = input.join("collage.zyme");
        zyme_io::record_derived(
            &parts,
            [("collage-cut.png".to_owned(), zyme_io::Derived::new(&parts, &absolute, "zyme-matte u2netp"))],
        )
        .expect("recorded");
        fs::write(more.join("crop.png"), "x").expect("crop");
        let made =
            zyme_io::Derived { from: "../cutouts/test/collage-cut.png".to_owned(), how: "zyme-shotgun".to_owned() };
        zyme_io::record_derived(&more, [("crop.png".to_owned(), made)]).expect("recorded");

        let strips = lineage_of(&more.join("crop.png"));
        assert_eq!(strips.len(), 1);
        assert_eq!(strips[0].title, "made from");
        assert_eq!(
            names(&strips[0]),
            [("collage-cut.png", true, ""), ("collage.zyme", true, ""), ("scan.png", true, "")]
        );
        assert_eq!(strips[0].steps[1].path.as_deref(), Some(absolute.as_path()));

        // A source that's gone is shown as text, and the chain ends there.
        fs::remove_dir_all(input.join("collage.zyme")).expect("deleted");
        assert_eq!(
            names(&lineage_of(&parts.join("collage-cut.png"))[0]),
            [(absolute.display().to_string().as_str(), false, "not found")]
        );
    }

    #[test]
    fn flat_images_record_nothing() {
        let scratch = Scratch::new("flat");
        fs::write(scratch.0.join("scan.png"), "x").expect("file");
        assert!(lineage_of(&scratch.0.join("scan.png")).is_empty());
    }
}
