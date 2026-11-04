//! The app registry: which apps the start menu offers and how to start them.
//!
//! Apps are found the freedesktop way, through `.desktop` files in
//! `applications/` under the XDG data directories, so a `.deb` makes an app
//! appear by installing one file. Only entries carrying `X-Zyme-Glyph` count:
//! the start menu offers Zyme apps, not everything the host has installed.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

pub struct AppInfo {
    /// The `.desktop` file name without its extension, or its
    /// `StartupWMClass` when it has one: a Wayland window's app_id names its
    /// app the same way. A packaged app whose app_id can't be chosen
    /// (mousepad's is `org.xfce.mousepad`) names it there.
    pub id: String,
    pub name: String,
    pub glyph: String,
    exec: Vec<String>,
}

impl AppInfo {
    /// Starts the app as a child process, with `extra` arguments after its
    /// own. A bare program name is looked for beside the shell's own
    /// executable first: `/usr/bin` in an install, `target/debug` during
    /// development.
    pub fn spawn<S: AsRef<OsStr>>(&self, extra: &[S]) -> io::Result<Child> {
        let (program, args) =
            self.exec.split_first().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "empty Exec line"))?;
        Command::new(resolve(program)).args(args).args(extra).spawn()
    }
}

fn resolve(program: &str) -> PathBuf {
    if !program.contains('/')
        && let Ok(shell) = std::env::current_exe()
        && let Some(sibling) = shell.parent().map(|dir| dir.join(program))
        && sibling.is_file()
    {
        return sibling;
    }
    PathBuf::from(program)
}

/// Every Zyme app the session can see, sorted by name.
pub fn discover() -> Vec<AppInfo> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for dir in search_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
            .collect();
        files.sort();
        for path in files {
            // The file name is the app's id; an earlier directory wins.
            let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else { continue };
            if seen.contains(id) {
                continue;
            }
            if let Some(app) = fs::read_to_string(&path).ok().and_then(|text| parse(id, &text)) {
                seen.insert(id.to_owned());
                apps.push(app);
            }
        }
    }
    apps.sort_by(|a, b| a.name.cmp(&b.name));
    apps
}

/// XDG data dirs in priority order. Debug builds look at the workspace's
/// crates first, so `cargo run` offers apps straight from source.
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

/// Reads the `[Desktop Entry]` group. Returns `None` for anything that is
/// not a visible Zyme application.
fn parse(id: &str, text: &str) -> Option<AppInfo> {
    let mut in_entry = false;
    let (mut name, mut glyph, mut exec, mut window) = (None, None, None, None);
    let mut application = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        match (key.trim(), value.trim()) {
            ("Type", value) => application = value == "Application",
            ("Name", value) => name = Some(value.to_owned()),
            ("Exec", value) => exec = Some(exec_args(value)),
            ("X-Zyme-Glyph", value) => glyph = Some(value.to_owned()),
            ("StartupWMClass", value) => window = Some(value.to_owned()),
            ("NoDisplay" | "Hidden", "true") => return None,
            _ => {}
        }
    }
    let exec = exec.filter(|args| !args.is_empty())?;
    let id = window.unwrap_or_else(|| id.to_owned());
    application.then_some(AppInfo { id, name: name?, glyph: glyph?, exec })
}

/// Splits an Exec line into arguments and drops field codes (`%f`, `%U`…),
/// since the start menu never passes files. Quoted arguments aren't
/// supported yet; no Zyme app needs them.
fn exec_args(exec: &str) -> Vec<String> {
    exec.split_whitespace().filter(|arg| !(arg.len() == 2 && arg.starts_with('%'))).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_zyme_app() {
        let app = parse(
            "zyme-hello",
            "[Desktop Entry]\nType=Application\nName=Zyme Hello\nExec=zyme-hello --window %U\nX-Zyme-Glyph=He\n\n[Desktop Action new]\nName=Other\n",
        );
        let app = app.expect("a Zyme app");
        assert_eq!(app.id, "zyme-hello");
        assert_eq!(app.name, "Zyme Hello");
        assert_eq!(app.glyph, "He");
        assert_eq!(app.exec, ["zyme-hello", "--window"]);
    }

    #[test]
    fn a_window_class_names_the_app() {
        let app = parse(
            "zyme-text-editor",
            "[Desktop Entry]\nType=Application\nName=Text\nExec=mousepad\nStartupWMClass=org.xfce.mousepad\nX-Zyme-Glyph=Tx\n",
        );
        assert_eq!(app.expect("a Zyme app").id, "org.xfce.mousepad");
    }

    #[test]
    fn skips_host_apps_and_hidden_entries() {
        assert!(parse("x", "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox %u\n").is_none());
        assert!(
            parse("x", "[Desktop Entry]\nType=Application\nName=X\nExec=x\nX-Zyme-Glyph=X\nNoDisplay=true\n").is_none()
        );
        assert!(parse("x", "[Desktop Entry]\nType=Link\nName=X\nExec=x\nX-Zyme-Glyph=X\n").is_none());
    }
}
