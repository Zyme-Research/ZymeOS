//! The app registry: which apps the start menu offers and how to start them.
//!
//! Apps are found the freedesktop way, through `.desktop` files in
//! `applications/` under the XDG data directories, so a `.deb` makes an app
//! appear by installing one file (`zyme_io::installed` finds them). Only
//! entries carrying `X-Zyme-Glyph` count: the start menu offers Zyme apps,
//! not everything the host has installed. An entry's `X-Zyme-Icon` names its
//! drawn icon ([338]), which the shell draws in the glyph's place where
//! `zyme_app::icons` knows the name.
//!
//! An app's documentation entry ([264]) is named by its `.desktop` file the
//! way Docs' own test names it: `zyme-z.desktop` is entry `z`, Docs'
//! `z/index`. It's offered only where that entry is there.

use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::process::{Child, Command};

pub struct AppInfo {
    /// The `.desktop` file name without its extension, or its
    /// `StartupWMClass` when it has one: a Wayland window's app_id names its
    /// app the same way. A packaged app whose app_id can't be chosen
    /// (a packaged one's often is reverse-DNS, `org.example.Viewer`) names it there.
    pub id: String,
    /// The `.desktop` file name without its extension, whatever its windows
    /// are called: what a pin on the taskbar is kept as ([307]).
    pub desktop: String,
    pub name: String,
    pub glyph: String,
    /// Its drawn icon ([338]): the `X-Zyme-Icon` it names, where
    /// `zyme_app::icons` knows it; "" where it names none or one with no
    /// drawing, and the glyph stands in.
    pub icon: String,
    /// Its documentation entry (`z`), where Docs has one: the start menu's
    /// "Show documentation" opens `zyme-docs <docs>`.
    pub docs: Option<String>,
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

/// Every Zyme app the session can see, sorted by name. The `.desktop`
/// files are found by `zyme_io::installed`, which Nodes reads too.
pub fn discover() -> Vec<AppInfo> {
    let mut apps: Vec<AppInfo> =
        zyme_io::installed::desktop_files().iter().filter_map(|(id, text)| parse(id, text)).collect();
    for app in &mut apps {
        app.docs = offered(app.docs.take());
    }
    apps.sort_by(|a, b| a.name.cmp(&b.name));
    apps
}

/// Reads the `[Desktop Entry]` group. Returns `None` for anything that is
/// not a visible Zyme application.
pub(crate) fn parse(id: &str, text: &str) -> Option<AppInfo> {
    let (mut name, mut glyph, mut exec, mut window, mut icon) = (None, None, None, None, String::new());
    let mut application = false;
    for (key, value) in zyme_io::installed::desktop_entry(text) {
        match (key, value) {
            ("Type", value) => application = value == "Application",
            ("Name", value) => name = Some(value.to_owned()),
            ("Exec", value) => exec = Some(exec_args(value)),
            ("X-Zyme-Glyph", value) => glyph = Some(value.to_owned()),
            (zyme_io::installed::ICON_KEY, value) if zyme_app::icons::is_app(value) => icon = value.to_owned(),
            ("StartupWMClass", value) => window = Some(value.to_owned()),
            ("NoDisplay" | "Hidden", "true") => return None,
            _ => {}
        }
    }
    let exec = exec.filter(|args| !args.is_empty())?;
    let docs = docs_entry(id);
    let desktop = id.to_owned();
    let id = window.unwrap_or_else(|| id.to_owned());
    application.then_some(AppInfo { id, desktop, name: name?, glyph: glyph?, icon, docs, exec })
}

/// The entry, where Docs has it (a few file checks, at discovery).
fn offered(entry: Option<String>) -> Option<String> {
    entry.filter(|entry| zyme_app::docs::exists(entry))
}

/// The documentation entry a `.desktop` file names, whether or not it's
/// there: its name without `zyme-` (`zyme-brush-designer` →
/// `brush-designer`), as Docs' groups are. `None` for a name that isn't a
/// Zyme package's or isn't an entry's.
fn docs_entry(desktop_id: &str) -> Option<String> {
    let slug = desktop_id.strip_prefix("zyme-")?;
    zyme_app::docs::normalize(slug).map(|_| slug.to_owned())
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
        assert_eq!(app.docs.as_deref(), Some("hello"));
        assert_eq!(app.icon, "", "no X-Zyme-Icon: the glyph stands in");
    }

    /// An app names its drawn icon ([338]); a name with no drawing is no
    /// icon, and the glyph stands in.
    #[test]
    fn an_app_names_its_icon() {
        let entry = |icon: &str| {
            let text =
                format!("[Desktop Entry]\nType=Application\nName=Z\nExec=zyme-z\nX-Zyme-Glyph=Z\nX-Zyme-Icon={icon}\n");
            parse("zyme-z", &text).expect("a Zyme app").icon
        };
        assert_eq!(entry("z"), "z");
        assert_eq!(entry("brush-designer"), "brush-designer");
        assert_eq!(entry("composter"), "");
        assert_eq!(entry("move"), "", "a tool's icon isn't an app's");
        // The source tree's apps: Z and Deck have their icons.
        let apps = discover();
        let icon = |id: &str| apps.iter().find(|app| app.id == id).map(|app| app.icon.clone());
        assert_eq!(icon("zyme-z").as_deref(), Some("z"));
        assert_eq!(icon("zyme-deck").as_deref(), Some("deck"));
    }

    #[test]
    fn the_desktop_file_names_the_documentation_entry() {
        assert_eq!(docs_entry("zyme-z").as_deref(), Some("z"));
        assert_eq!(docs_entry("zyme-brush-designer").as_deref(), Some("brush-designer"));
        assert_eq!(docs_entry("firefox"), None, "not a Zyme package");
        assert_eq!(docs_entry("zyme-Odd.App"), None, "not an entry's name");
    }

    /// Every app the start menu lists (here the source tree's `.desktop`
    /// files, as a debug build finds them) has its page, and an app without
    /// one isn't offered it.
    #[test]
    fn start_menu_apps_know_their_documentation() {
        let apps = discover();
        let z = apps.iter().find(|app| app.id == "zyme-z").expect("Z is in the start menu");
        assert_eq!(z.docs.as_deref(), Some("z"));
        for app in &apps {
            assert!(app.docs.as_deref().is_some_and(zyme_app::docs::exists), "{} has no page", app.id);
        }
        let mut stray =
            parse("zyme-nothing-here", "[Desktop Entry]\nType=Application\nName=N\nExec=n\nX-Zyme-Glyph=Nn\n")
                .expect("a Zyme app");
        assert_eq!(stray.docs.as_deref(), Some("nothing-here"));
        assert_eq!(offered(stray.docs.take()), None);
    }

    #[test]
    fn a_window_class_names_the_app() {
        let app = parse(
            "zyme-viewer",
            "[Desktop Entry]\nType=Application\nName=Viewer\nExec=viewer\nStartupWMClass=org.example.Viewer\nX-Zyme-Glyph=Vw\n",
        );
        let app = app.expect("a Zyme app");
        assert_eq!(app.id, "org.example.Viewer");
        assert_eq!(app.desktop, "zyme-viewer", "a pin is kept by the file's name");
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
