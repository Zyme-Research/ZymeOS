//! The font deal (Zyme Draw's `fonts.js`, `card_maker.md` §1.1): the
//! type is set in a style pairing, never a draw per slot. One of the
//! styles is dealt, `jp`, `mtg` or `pk`; the name and the type line are
//! set in its title face, the description in its body face, and N deals
//! again.
//!
//! The faces are Zyme Draw's seven, shipped with Deck's package as files
//! beside the plates (`/usr/share/zyme/deck/fonts`, 6.8 MB) with their
//! licence files, laid out as Zyme Draw's `assets/fonts/<style>/<role>/`;
//! a build from the source tree reads the crate's `fonts/`. Cinzel Bold
//! with EB Garamond, Cabin Bold with Jost or Hind, M PLUS Rounded 1c Bold
//! with Kosugi; six are OFL, Kosugi is Apache 2.0. Zyme Draw's local
//! overlay (a folder of the machine's own faces) isn't built.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ab_glyph::FontVec;

/// Where the package puts the faces, beside the binary's `bin`.
const INSTALLED: &str = "share/zyme/deck/fonts";

/// What a face is for: the name and the type line, or the description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Title,
    Body,
}

/// One face in the catalog (`fetchFontCatalog`'s entry).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    pub style: String,
    pub role: Role,
    /// Its file name without the extension, as Zyme Draw names its
    /// `FontFace`: "Cinzel-Bold".
    pub name: String,
    pub file: PathBuf,
}

/// The style pairing dealt (`dealTypeFonts`): a style, a title face and a
/// body face from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub style: String,
    pub title: Face,
    pub body: Face,
}

/// The faces Deck ships: `../share/zyme/deck/fonts` from the binary when
/// they're there, else the crate's own `fonts/`.
pub fn shipped() -> PathBuf {
    let installed = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent().map(|prefix| prefix.join(INSTALLED)))
        .filter(|dir| dir.is_dir());
    installed.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts"))
}

/// Every face in `folder`'s `<style>/<role>/*.ttf` (or `.otf`), sorted by
/// path as Zyme Draw's glob lists them. A folder that can't be read is an
/// empty catalog: the type can't be set, and the panel says so.
pub fn catalog(folder: &Path) -> Vec<Face> {
    let mut faces = Vec::new();
    for (style, style_dir) in entries(folder) {
        for (role, role_dir) in entries(&style_dir) {
            let role = match role.as_str() {
                "title" => Role::Title,
                "body" => Role::Body,
                _ => continue,
            };
            for (file_name, file) in entries(&role_dir) {
                let Some(name) =
                    file_name.strip_suffix(".ttf").or_else(|| file_name.strip_suffix(".otf")).map(str::to_owned)
                else {
                    continue;
                };
                faces.push(Face { style: style.clone(), role, name, file });
            }
        }
    }
    faces
}

/// A folder's entries, by name, sorted.
fn entries(folder: &Path) -> Vec<(String, PathBuf)> {
    let Ok(read) = fs::read_dir(folder) else { return Vec::new() };
    let mut found: Vec<(String, PathBuf)> =
        read.flatten().map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path())).collect();
    found.sort();
    found
}

/// A style that can set a card (both roles present), dealt from `dice`,
/// then one face per role within it; none if the catalog can't set type.
pub fn deal(catalog: &[Face], dice: &mut fastrand::Rng) -> Option<Pair> {
    let mut styles: Vec<&str> = Vec::new();
    for face in catalog {
        if !styles.contains(&face.style.as_str()) {
            styles.push(&face.style);
        }
    }
    let has = |style: &str, role| catalog.iter().any(|face| face.style == style && face.role == role);
    styles.retain(|style| has(style, Role::Title) && has(style, Role::Body));
    if styles.is_empty() {
        return None;
    }
    let style = styles[dice.usize(..styles.len())].to_owned();
    let mut pick = |role| {
        let options: Vec<&Face> = catalog.iter().filter(|face| face.style == style && face.role == role).collect();
        options[dice.usize(..options.len())].clone()
    };
    let title = pick(Role::Title);
    let body = pick(Role::Body);
    Some(Pair { style, title, body })
}

/// A face's outlines, read from its file. One that can't be read or parsed
/// is an error, which the panel says.
pub fn load(face: &Face) -> Result<Arc<FontVec>, String> {
    let bytes = fs::read(&face.file).map_err(|e| format!("Couldn't read {}: {e}", face.name))?;
    FontVec::try_from_vec(bytes).map(Arc::new).map_err(|e| format!("Couldn't read {}: {e}", face.name))
}
