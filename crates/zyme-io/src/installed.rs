//! Which Zyme apps are installed, read the freedesktop way: the `.desktop`
//! files in `applications/` under the XDG data directories, which each
//! app's `.deb` installs. The start menu lists them from here
//! (`zyme-shell`'s `apps`), and Nodes reads the folders each one declares
//! ([`declared`]), so an app that has never run can be shown with the
//! folders it would get.
//!
//! An app declares its folders beside its glyph, as desktop-entry booleans:
//! `X-Zyme-Input=true` if it draws from an input folder, `X-Zyme-Output=true`
//! if it saves to an output folder. *Nodes can't ask an app that has never
//! run; the `.desktop` file is already how the desktop learns what is
//! installed.*

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The key an app declares an input folder with.
pub const INPUT_KEY: &str = "X-Zyme-Input";
/// The key an app declares an output folder with.
pub const OUTPUT_KEY: &str = "X-Zyme-Output";

/// Every `.desktop` file the session can see, as (id, contents): the id is
/// the file name without its extension, and the file in the earliest
/// directory wins ([`search_dirs`]). Files that can't be read are skipped.
pub fn desktop_files() -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for dir in search_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
            .collect();
        files.sort();
        for path in files {
            let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else { continue };
            if seen.contains(id) {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&path) {
                seen.insert(id.to_owned());
                found.push((id.to_owned(), text));
            }
        }
    }
    found
}

/// XDG data dirs' `applications/`, in priority order. Debug builds look at
/// the workspace's crates first, so `cargo run` sees apps straight from
/// source.
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if cfg!(debug_assertions) {
        dirs.extend(workspace_crates());
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data_home =
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home.map(|home| home.join(".local/share")));
    dirs.extend(data_home.map(|dir| dir.join("applications")));
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    dirs.extend(data_dirs.split(':').map(|dir| Path::new(dir).join("applications")));
    dirs
}

fn workspace_crates() -> Vec<PathBuf> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let Ok(entries) = fs::read_dir(crates) else { return Vec::new() };
    let mut dirs: Vec<PathBuf> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    dirs.sort();
    dirs
}

/// The `[Desktop Entry]` group's keys and values, trimmed, in file order.
/// Other groups (`[Desktop Action …]`) are left out.
pub fn desktop_entry(text: &str) -> Vec<(&str, &str)> {
    let mut in_entry = false;
    let mut keys = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            keys.push((key.trim(), value.trim()));
        }
    }
    keys
}

/// An installed app's folders, as its `.desktop` file declares them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// Its slug in `io.json`: the command without `zyme-`.
    pub slug: String,
    pub input: bool,
    pub output: bool,
}

/// Every installed app that declares a folder, sorted by slug. Reads the
/// XDG data directories; nothing is written.
pub fn declared() -> Vec<Declared> {
    let mut apps: Vec<Declared> = desktop_files().iter().filter_map(|(id, text)| declaration(id, text)).collect();
    apps.sort_by(|a, b| a.slug.cmp(&b.slug));
    apps.dedup_by(|a, b| a.slug == b.slug);
    apps
}

/// What the `.desktop` file `id` declares: `None` for anything that isn't
/// a visible application declaring at least one folder.
pub fn declaration(id: &str, text: &str) -> Option<Declared> {
    let (mut application, mut input, mut output) = (false, false, false);
    for (key, value) in desktop_entry(text) {
        match (key, value) {
            ("Type", value) => application = value == "Application",
            (INPUT_KEY, value) => input = value == "true",
            (OUTPUT_KEY, value) => output = value == "true",
            ("NoDisplay" | "Hidden", "true") => return None,
            _ => {}
        }
    }
    let slug = id.strip_prefix("zyme-").unwrap_or(id).to_owned();
    (application && (input || output) && !slug.is_empty()).then_some(Declared { slug, input, output })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_entry_group_only() {
        let text = "Name=Before\n[Desktop Entry]\nName = Z\nExec=zyme-z %f\n\n[Desktop Action new]\nName=Other\n";
        assert_eq!(desktop_entry(text), [("Name", "Z"), ("Exec", "zyme-z %f")]);
    }

    #[test]
    fn an_app_declares_its_folders() {
        let promise = "[Desktop Entry]\nType=Application\nName=Promise\nExec=zyme-promise\nX-Zyme-Glyph=Pr\nX-Zyme-Input=true\nX-Zyme-Output=true\n";
        assert_eq!(
            declaration("zyme-promise", promise),
            Some(Declared { slug: "promise".into(), input: true, output: true })
        );
        let viz =
            "[Desktop Entry]\nType=Application\nName=Viz\nExec=zyme-viz\nX-Zyme-Output=true\nX-Zyme-Input=false\n";
        assert_eq!(declaration("zyme-viz", viz), Some(Declared { slug: "viz".into(), input: false, output: true }));
        assert_eq!(
            declaration("zyme-brush-designer", "[Desktop Entry]\nType=Application\nX-Zyme-Output=true\n")
                .map(|app| app.slug),
            Some("brush-designer".into())
        );
    }

    #[test]
    fn no_folders_no_declaration() {
        assert_eq!(declaration("zyme-files", "[Desktop Entry]\nType=Application\nX-Zyme-Glyph=Fi\n"), None);
        assert_eq!(declaration("zyme-z", "[Desktop Entry]\nType=Link\nX-Zyme-Output=true\n"), None);
        assert_eq!(
            declaration("zyme-z", "[Desktop Entry]\nType=Application\nX-Zyme-Output=true\nNoDisplay=true\n"),
            None
        );
        // In another group, it doesn't count.
        assert_eq!(declaration("zyme-z", "[Desktop Entry]\nType=Application\n[Other]\nX-Zyme-Output=true\n"), None);
    }
}
