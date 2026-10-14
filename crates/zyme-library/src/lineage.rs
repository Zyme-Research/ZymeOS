//! Where a picture came from, read from the `derived_from` strings in its
//! manifest.
//!
//! `derived_from` is a free string (`core/file-format.md` §4). The library
//! tries it as a path, relative to the picture's folder or absolute: if it
//! names a file, the chain links to it and keeps walking; otherwise it's shown
//! as text and the chain ends there. Only `.zyme` manifests are walked. A flat
//! image records nothing, so it's where a chain starts.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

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
/// Empty when nothing is recorded.
pub fn lineage(item: &Path) -> Vec<Strip> {
    let Some(manifest) = read_manifest(item) else { return Vec::new() };
    let base = item.parent().unwrap_or(Path::new("."));
    let mut strips = Vec::new();
    if let Some(origin) = &manifest.derived_from {
        strips.push(Strip { title: "made from".to_owned(), steps: walk(item, origin, base) });
    }
    for layer in manifest.layers.iter().rev() {
        if let Some(origin) = &layer.props.derived_from {
            strips.push(Strip { title: layer.props.name.clone(), steps: walk(item, origin, base) });
        }
    }
    strips
}

/// Follows `origin` back as far as it resolves.
fn walk(item: &Path, origin: &str, base: &Path) -> Vec<Step> {
    let mut seen: HashSet<PathBuf> = item.canonicalize().into_iter().collect();
    let mut steps = Vec::new();
    let mut next = Some((origin.to_owned(), base.to_owned()));
    while let Some((reference, base)) = next.take() {
        if steps.len() == MAX_DEPTH {
            steps.push(Step { name: "…".to_owned(), path: None, note: "further back".to_owned() });
            break;
        }
        let Some(path) = resolve(&reference, &base) else {
            steps.push(Step { name: reference, path: None, note: "not found".to_owned() });
            break;
        };
        let name = path.file_name().map_or_else(|| reference.clone(), |name| name.to_string_lossy().into_owned());
        if !seen.insert(path.clone()) {
            steps.push(Step { name, path: None, note: "a loop: it's above already".to_owned() });
            break;
        }
        next = read_manifest(&path)
            .and_then(|manifest| manifest.derived_from)
            .map(|origin| (origin, path.parent().unwrap_or(Path::new(".")).to_owned()));
        steps.push(Step { name, path: Some(path), note: String::new() });
    }
    steps
}

/// `reference` as an existing path: absolute, or relative to `base`.
fn resolve(reference: &str, base: &Path) -> Option<PathBuf> {
    if reference.is_empty() {
        return None;
    }
    let path = Path::new(reference);
    let path = if path.is_absolute() { path.to_owned() } else { base.join(path) };
    path.canonicalize().ok()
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

        let strips = lineage(&dir.join("second.zyme"));
        assert_eq!(strips.len(), 1);
        assert_eq!(strips[0].title, "made from");
        assert_eq!(names(&strips[0]), [("first.zyme", true, ""), ("map.png", true, "")]);
    }

    #[test]
    fn dead_ends_and_loops() {
        let scratch = Scratch::new("ends");
        let dir = &scratch.0;
        piece(&dir.join("lost.zyme"), Some("server image 4411"), &[]);
        assert_eq!(names(&lineage(&dir.join("lost.zyme"))[0]), [("server image 4411", false, "not found")]);

        piece(&dir.join("a.zyme"), Some("b.zyme"), &[]);
        piece(&dir.join("b.zyme"), Some("a.zyme"), &[]);
        assert_eq!(
            names(&lineage(&dir.join("a.zyme"))[0]),
            [("b.zyme", true, ""), ("a.zyme", false, "a loop: it's above already")]
        );
    }

    #[test]
    fn layers_get_strips_top_first() {
        let scratch = Scratch::new("layers");
        let dir = &scratch.0;
        fs::write(dir.join("paper.jpg"), "x").expect("file");
        piece(&dir.join("collage.zyme"), None, &[("paper", Some("paper.jpg")), ("blank", None), ("torn", Some("gone.png"))]);
        let strips = lineage(&dir.join("collage.zyme"));
        let titles: Vec<_> = strips.iter().map(|strip| strip.title.as_str()).collect();
        assert_eq!(titles, ["torn", "paper"]);
        assert_eq!(names(&strips[1]), [("paper.jpg", true, "")]);
    }

    #[test]
    fn flat_images_record_nothing() {
        let scratch = Scratch::new("flat");
        fs::write(scratch.0.join("scan.png"), "x").expect("file");
        assert!(lineage(&scratch.0.join("scan.png")).is_empty());
    }
}
