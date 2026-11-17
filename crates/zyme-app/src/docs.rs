//! Documentation for people, opened from the thing itself: where Docs'
//! entries are, and [`show`], which opens Docs at one.
//!
//! An entry is a Markdown file a package installs at
//! `/usr/share/zyme/docs/<group>/<entry>.md`, its first heading its title.
//! Its id is `<group>/<entry>`; `<group>` alone means `<group>/index`, the
//! group's own page. A group is usually an app's slug (`z`, `brush-designer`)
//! but needn't be (`shell`, `files` for Zyme's kinds of file). Each part is
//! lowercase letters, digits, `-` and `_`.
//!
//! In source, a crate keeps its pages in `docs/`, laid out as they install
//! (`crates/zyme-z/docs/z/index.md`), and a `build/meta` package keeps them at
//! their installed path. Debug builds read those first, as
//! `zyme_io::installed` reads `.desktop` files, so tests and `cargo run` work
//! without installing anything.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// An entry's id, checked and with `index` filled in for a bare group:
/// `z` → `z/index`. A trailing `.md` is dropped, so a link may name the file.
/// `None` for anything that isn't `group` or `group/entry`.
pub fn normalize(id: &str) -> Option<String> {
    let id = id.trim().trim_end_matches(".md");
    let (group, entry) = id.split_once('/').unwrap_or((id, "index"));
    (part(group) && part(entry)).then(|| format!("{group}/{entry}"))
}

fn part(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Where entries are looked for, in priority order: the source tree in a
/// debug build, then `zyme/docs` under `$XDG_DATA_HOME` and each of
/// `$XDG_DATA_DIRS` (`/usr/local/share:/usr/share` by default). The first
/// root holding an entry wins.
pub fn roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if cfg!(debug_assertions) {
        roots.extend(source_roots());
    }
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    roots.extend(data_home.map(|dir| dir.join("zyme/docs")));
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    roots.extend(data_dirs.split(':').map(|dir| Path::new(dir).join("zyme/docs")));
    roots
}

/// `crates/*/docs` and `build/meta/*/usr/share/zyme/docs`, the ones there.
fn source_roots() -> Vec<PathBuf> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let meta = crates.join("../build/meta");
    let mut roots: Vec<PathBuf> = [(crates, "docs"), (meta, "usr/share/zyme/docs")]
        .iter()
        .flat_map(|(dir, under)| {
            std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .map(move |entry| entry.path().join(under))
        })
        .filter(|root| root.is_dir())
        .collect();
    roots.sort();
    roots
}

/// The file entry `id` is read from, if any root has it.
pub fn find(id: &str) -> Option<PathBuf> {
    find_in(&roots(), id)
}

/// [`find`], in the given roots.
pub fn find_in(roots: &[PathBuf], id: &str) -> Option<PathBuf> {
    let id = normalize(id)?;
    roots.iter().map(|root| root.join(format!("{id}.md"))).find(|path| path.is_file())
}

/// Whether entry `id` exists: a few file checks, cheap enough to ask before
/// offering "Show documentation".
pub fn exists(id: &str) -> bool {
    find(id).is_some()
}

/// Every entry in the roots, as (id, file), sorted by id; an id in two roots
/// is the first root's.
pub fn entries_in(roots: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for root in roots {
        let Ok(groups) = std::fs::read_dir(root) else { continue };
        for group in groups.filter_map(Result::ok).map(|entry| entry.path()) {
            let Some(group_name) = group.file_name().and_then(OsStr::to_str).filter(|name| part(name)) else {
                continue;
            };
            let Ok(files) = std::fs::read_dir(&group) else { continue };
            for file in files.filter_map(Result::ok).map(|entry| entry.path()) {
                if file.extension().is_none_or(|ext| ext != "md") || !file.is_file() {
                    continue;
                }
                let Some(name) = file.file_stem().and_then(OsStr::to_str).filter(|name| part(name)) else {
                    continue;
                };
                let id = format!("{group_name}/{name}");
                if !found.iter().any(|(seen, _)| *seen == id) {
                    found.push((id, file));
                }
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// Opens Docs at entry `id` (`zyme-docs <id>`), as its own process; the
/// child is waited on by a thread so it never lingers. Docs says so itself
/// when the entry isn't there, so only a failure to start is an error.
pub fn show(id: &str) -> io::Result<()> {
    let mut child = Command::new(zyme_docs()).arg(id).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// `zyme-docs` beside this app's executable (`/usr/bin` when installed,
/// `target/debug` in development), or else wherever `PATH` finds it.
fn zyme_docs() -> PathBuf {
    let name = format!("zyme-docs{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_group_and_entry() {
        assert_eq!(normalize("z").as_deref(), Some("z/index"));
        assert_eq!(normalize("z/brush").as_deref(), Some("z/brush"));
        assert_eq!(normalize("shell/top-bar.md").as_deref(), Some("shell/top-bar"));
        assert_eq!(normalize("brush-designer").as_deref(), Some("brush-designer/index"));
        for bad in ["", "/", "z/", "/x", "Z", "z/a/b", "../etc", "z/../x", "z b"] {
            assert_eq!(normalize(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_source_tree_holds_every_page() {
        // Debug builds (tests) read the crates' own docs/ folders.
        assert!(exists("docs"));
        assert!(exists("z"));
        assert!(!exists("z/no-such-entry"));
        let ids: Vec<String> = entries_in(&roots()).into_iter().map(|(id, _)| id).collect();
        assert!(ids.contains(&"z/index".to_owned()) && ids.contains(&"terminal/index".to_owned()));
    }
}
