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
//!
//! What an app needs from the machine is declared the same way ([`Needs`],
//! read by Hello through [`apps`]): `X-Zyme-Wants-GPU=true` and
//! `X-Zyme-Wants-RAM=8` say what it runs slowly without, `X-Zyme-Needs-GPU`
//! and `X-Zyme-Needs-RAM` what it won't run without. RAM is in GB.
//! `X-Zyme-Needs-Network=true` says its core feature can't start until it
//! has fetched something once ([474]). An app that declares nothing needs
//! nothing.
//!
//! An app with a drawn icon names it the same way ([`ICON_KEY`],
//! `X-Zyme-Icon=z`), which the shell reads.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The key an app names its drawn icon with ([338]): a Pebble icon's name
/// (`z`, `brush-designer`), beside its `X-Zyme-Glyph`. The shell draws the
/// icon where `zyme_app::icons` knows the name, and the glyph otherwise.
pub const ICON_KEY: &str = "X-Zyme-Icon";
/// The key an app declares an input folder with.
pub const INPUT_KEY: &str = "X-Zyme-Input";
/// The key an app declares an output folder with.
pub const OUTPUT_KEY: &str = "X-Zyme-Output";
/// The key an app says it runs slowly without a real GPU with (`true`).
pub const WANTS_GPU_KEY: &str = "X-Zyme-Wants-GPU";
/// The key an app says it won't run without a real GPU with (`true`).
pub const NEEDS_GPU_KEY: &str = "X-Zyme-Needs-GPU";
/// The key an app names the RAM it runs slowly below with, in GB.
pub const WANTS_RAM_KEY: &str = "X-Zyme-Wants-RAM";
/// The key an app names the RAM it won't run below with, in GB.
pub const NEEDS_RAM_KEY: &str = "X-Zyme-Needs-RAM";
/// The key an app says its core feature needs the network once to set up
/// with (`true`): a model it downloads before it can do anything ([474]).
pub const NEEDS_NETWORK_KEY: &str = "X-Zyme-Needs-Network";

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

/// How much an app leans on something the machine may lack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lean {
    /// It does without.
    #[default]
    No,
    /// It runs without, but slowly.
    Wants,
    /// It won't run without.
    Needs,
}

/// What an app needs from the machine, as its `.desktop` file declares it.
/// The default, nothing declared, needs nothing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Needs {
    /// A real GPU, not software rendering.
    pub gpu: Lean,
    /// The RAM it runs slowly below, in GB.
    pub wants_ram: Option<f64>,
    /// The RAM it won't run below, in GB.
    pub needs_ram: Option<f64>,
    /// Its core feature needs the network once, to fetch what it runs on.
    pub network: bool,
}

/// An installed Zyme app: one the start menu lists.
#[derive(Debug, Clone, PartialEq)]
pub struct App {
    /// The `.desktop` file's name without its extension.
    pub id: String,
    pub name: String,
    pub needs: Needs,
}

/// Every installed Zyme app with what it needs, sorted by name. Reads the
/// XDG data directories; nothing is written.
pub fn apps() -> Vec<App> {
    let mut apps: Vec<App> = desktop_files().iter().filter_map(|(id, text)| app(id, text)).collect();
    apps.sort_by(|a, b| a.name.cmp(&b.name));
    apps
}

/// The app the `.desktop` file `id` describes: `None` for anything the
/// start menu wouldn't list (not a visible application, no name, no
/// `X-Zyme-Glyph`).
pub fn app(id: &str, text: &str) -> Option<App> {
    let (mut application, mut zyme, mut name) = (false, false, None);
    let (mut wants_gpu, mut needs_gpu) = (false, false);
    let mut needs = Needs::default();
    for (key, value) in desktop_entry(text) {
        match (key, value) {
            ("Type", value) => application = value == "Application",
            ("Name", value) => name = Some(value.to_owned()),
            ("X-Zyme-Glyph", _) => zyme = true,
            (WANTS_GPU_KEY, value) => wants_gpu = value == "true",
            (NEEDS_GPU_KEY, value) => needs_gpu = value == "true",
            (WANTS_RAM_KEY, value) => needs.wants_ram = gb(value),
            (NEEDS_RAM_KEY, value) => needs.needs_ram = gb(value),
            (NEEDS_NETWORK_KEY, value) => needs.network = value == "true",
            ("NoDisplay" | "Hidden", "true") => return None,
            _ => {}
        }
    }
    needs.gpu = match (needs_gpu, wants_gpu) {
        (true, _) => Lean::Needs,
        (false, true) => Lean::Wants,
        (false, false) => Lean::No,
    };
    (application && zyme).then_some(App { id: id.to_owned(), name: name?, needs })
}

/// A RAM floor in GB: a number above zero, else nothing declared.
fn gb(value: &str) -> Option<f64> {
    value.parse().ok().filter(|gb: &f64| gb.is_finite() && *gb > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A visible Zyme app's `.desktop` file, with `extra` lines.
    fn entry(name: &str, extra: &str) -> String {
        format!("[Desktop Entry]\nType=Application\nName={name}\nX-Zyme-Glyph=Xx\n{extra}")
    }

    #[test]
    fn an_app_declares_what_it_needs_from_the_machine() {
        let z = entry("Z", "X-Zyme-Wants-RAM=8\nX-Zyme-Needs-RAM=2\n");
        let needs = Needs { gpu: Lean::No, wants_ram: Some(8.0), needs_ram: Some(2.0), network: false };
        assert_eq!(app("zyme-z", &z), Some(App { id: "zyme-z".into(), name: "Z".into(), needs }));
        let gallery = entry("Gallery", "X-Zyme-Wants-GPU=true\n");
        assert_eq!(app("zyme-gallery", &gallery).map(|app| app.needs.gpu), Some(Lean::Wants));
        // Needs outranks wants; a decimal is read; nonsense is nothing declared.
        let both =
            entry("B", "X-Zyme-Wants-GPU=true\nX-Zyme-Needs-GPU=true\nX-Zyme-Wants-RAM=1.5\nX-Zyme-Needs-RAM=lots\n");
        let needs = Needs { gpu: Lean::Needs, wants_ram: Some(1.5), needs_ram: None, network: false };
        assert_eq!(app("b", &both).map(|app| app.needs), Some(needs));
        // In another group, it doesn't count.
        let other = entry("O", "[Desktop Action new]\nX-Zyme-Needs-GPU=true\n");
        assert_eq!(app("o", &other).map(|app| app.needs), Some(Needs::default()));
    }

    #[test]
    fn an_app_that_declares_nothing_needs_nothing() {
        assert_eq!(app("zyme-files", &entry("Files", "")).map(|app| app.needs), Some(Needs::default()));
        // Only what the start menu lists is an app.
        assert_eq!(app("firefox", "[Desktop Entry]\nType=Application\nName=Firefox\n"), None);
        assert_eq!(app("x", "[Desktop Entry]\nType=Link\nName=X\nX-Zyme-Glyph=X\n"), None);
        assert_eq!(app("x", &entry("X", "Hidden=true\n")), None);
        assert_eq!(app("x", "[Desktop Entry]\nType=Application\nX-Zyme-Glyph=X\n"), None);
    }

    /// The first declarations ([308]), read from the crates' own files.
    #[test]
    fn the_first_four_apps_declare_their_needs() {
        let needs = |slug: &str| {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../zyme-{slug}/zyme-{slug}.desktop"));
            let text = fs::read_to_string(&path).unwrap_or_else(|_| panic!("{} reads", path.display()));
            app(slug, &text).unwrap_or_else(|| panic!("{slug} is an app")).needs
        };
        assert_eq!(needs("gallery"), Needs { gpu: Lean::Wants, wants_ram: None, needs_ram: None, network: false });
        assert!(needs("lite").network, "Zyme Lite's engine is a download");
        assert_eq!(needs("matte"), Needs { gpu: Lean::No, wants_ram: Some(4.0), needs_ram: Some(2.0), network: true });
        assert_eq!(needs("z"), Needs { gpu: Lean::No, wants_ram: Some(8.0), needs_ram: Some(2.0), network: false });
        assert_eq!(
            needs("promise"),
            Needs { gpu: Lean::No, wants_ram: Some(4.0), needs_ram: Some(2.0), network: false }
        );
        assert_eq!(needs("hello"), Needs::default());
    }

    /// The 18 apps with a Pebble icon ([338], Deck's [353]) name it by their
    /// slug.
    #[test]
    fn the_apps_with_an_icon_name_it() {
        let icon = |slug: &str| {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../zyme-{slug}/zyme-{slug}.desktop"));
            let text = fs::read_to_string(&path).unwrap_or_else(|_| panic!("{} reads", path.display()));
            desktop_entry(&text).into_iter().find(|&(key, _)| key == ICON_KEY).map(|(_, value)| value.to_owned())
        };
        for slug in [
            "z",
            "files",
            "brush-designer",
            "terminal",
            "deck",
            "docs",
            "gallery",
            "hello",
            "impress",
            "look",
            "matte",
            "nodes",
            "orb",
            "promise",
            "settings",
            "shotgun",
            "viz",
            "write",
        ] {
            assert_eq!(icon(slug).as_deref(), Some(slug));
        }
    }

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
