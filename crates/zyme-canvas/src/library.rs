//! The Shape tool's picker ([88], Z's; Promise's since [225]): the
//! built-in primitives (`Primitive`, drawn in code), then the shape
//! library, a folder of `.zb` brush bundles (`core/brush-format.md`),
//! `~/Zyme/shapes` by default: one format, so the brush designer can make
//! shapes and any shape doubles as a brush. Shape from layer alpha, from
//! layer brightness and from selection save a new bundle there, named
//! after the layer, and it's chosen in the picker. Moved from Z so the two
//! apps' pickers read one library alike; each app's window draws it with
//! `@zyme/controls.slint`'s `ZShapesMenu`.
//!
//! The library is read when the Shape tool is taken in hand and after each
//! save, so a shape saved elsewhere (the brush designer, another app) shows
//! up the next time the tool is chosen. A bundle that can't be read is
//! left out, with a line on stderr named after the running program.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::export;
use crate::tips;
use crate::{Primitive, Stencil};

/// The library's folder in `~/Zyme`.
pub const FOLDER: &str = "shapes";

/// One shape in the picker: ready to place, where it was read from (none
/// for a primitive), and its thumbnail.
pub struct Entry {
    pub stencil: Arc<Stencil>,
    pub path: Option<PathBuf>,
    pub thumb: slint::Image,
}

impl Entry {
    fn new(stencil: Stencil, path: Option<PathBuf>) -> Entry {
        let thumb = tips::thumb(&stencil.thumbnail(tips::SIDE));
        Entry { stencil: Arc::new(stencil), path, thumb }
    }
}

/// Where a new shape comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The current layer's alpha, as it shows (through its mask).
    Alpha,
    /// The current layer's brightness, by a threshold and a softness.
    Brightness,
    /// The selection.
    Selection,
}

impl Source {
    /// In the order of the settings' buttons.
    pub const ALL: [Source; 3] = [Source::Alpha, Source::Brightness, Source::Selection];
}

/// The picker: the primitives, then the library's shapes by file name,
/// and which is chosen.
pub struct Library {
    dir: Option<PathBuf>,
    primitives: Vec<Entry>,
    saved: Vec<Entry>,
    chosen: usize,
}

impl Library {
    /// The primitives, and the shapes in `dir` (none without one).
    pub fn open(dir: Option<PathBuf>) -> Library {
        let primitives =
            Primitive::ALL.into_iter().map(|primitive| Entry::new(Stencil::primitive(primitive), None)).collect();
        let mut library = Library { dir, primitives, saved: Vec::new(), chosen: 0 };
        library.reload();
        library
    }

    /// The library's folder.
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Every shape in the picker's order.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.primitives.iter().chain(&self.saved)
    }

    pub fn len(&self) -> usize {
        self.primitives.len() + self.saved.len()
    }

    /// Never, as the primitives are always there.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The chosen one's place in the picker.
    pub fn chosen(&self) -> usize {
        self.chosen
    }

    /// The shape at `index` in the picker, chosen; `None` if there's none.
    pub fn choose(&mut self, index: usize) -> Option<Arc<Stencil>> {
        let stencil = self.entries().nth(index).map(|entry| Arc::clone(&entry.stencil))?;
        self.chosen = index;
        Some(stencil)
    }

    /// The chosen shape.
    pub fn stencil(&self) -> Option<Arc<Stencil>> {
        self.entries().nth(self.chosen).map(|entry| Arc::clone(&entry.stencil))
    }

    /// Reads the folder again. The chosen shape stays chosen if it's still
    /// there (by its path); otherwise the first primitive is.
    pub fn reload(&mut self) {
        let chosen = self.entries().nth(self.chosen).and_then(|entry| entry.path.clone());
        self.saved = self
            .dir
            .as_deref()
            .map(zyme_brush::bundles)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|path| match zyme_brush::load(&path) {
                Ok(brush) => Some(Entry::new(Stencil::new(brush.manifest.name, brush.mask), Some(path))),
                Err(e) => {
                    eprintln!("{}: skipping the shape {}: {e}", program(), path.display());
                    None
                }
            })
            .collect();
        if chosen.is_some() || self.chosen >= self.len() {
            self.chosen = chosen
                .and_then(|path| self.saved.iter().position(|entry| entry.path.as_ref() == Some(&path)))
                .map_or(0, |i| self.primitives.len() + i);
        }
    }

    /// Saves `mask` as a new shape named `name` (its file named after it,
    /// `-2` on if that's taken), with `derived_from` as its lineage, reads
    /// the folder again and chooses it. Its bundle, or why not.
    pub fn save(&mut self, name: &str, mask: zyme_brush::Mask, derived_from: String) -> Result<PathBuf, String> {
        let dir = self.dir.as_deref().ok_or("no home folder for the shape library")?;
        let stem = zyme_io::unclaimed(&export::stem(name), |stem| {
            dir.join(format!("{stem}.{}", zyme_brush::EXTENSION)).exists()
        });
        let path = dir.join(format!("{stem}.{}", zyme_brush::EXTENSION));
        let manifest = zyme_brush::Manifest {
            zyme_brush: zyme_brush::VERSION,
            name: name.to_owned(),
            width: mask.width,
            height: mask.height,
            derived_from: Some(derived_from),
        };
        zyme_brush::save(&path, &zyme_brush::Brush { manifest, mask }).map_err(|e| e.to_string())?;
        self.reload();
        if let Some(i) = self.saved.iter().position(|entry| entry.path.as_ref() == Some(&path)) {
            self.chosen = self.primitives.len() + i;
        }
        Ok(path)
    }
}

/// The running program's file name, for its lines on stderr (Z's still
/// read `zyme-z:`).
fn program() -> String {
    std::env::args_os()
        .next()
        .and_then(|arg| Path::new(&arg).file_name().map(|name| name.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "zyme".to_owned())
}
