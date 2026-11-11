//! Opening a file in its default app: what a double-click or Enter does to a
//! file that isn't a folder or a picture Files hands to Look itself.
//!
//! On Linux the session's defaults are the freedesktop MIME apps lists: a
//! person's own `mimeapps.list` first, then the session's
//! `/etc/xdg/zyme-mimeapps.list` (shipped by `zyme-session`: pictures in
//! Look, text in mousepad, `.zyme` pieces in Z). Files reads them itself, with the same `.desktop`
//! files the shell's start menu reads, because the ISO has no `xdg-utils`
//! (`decisions-log.md`, 13 October 2026: opening goes through Zyme's own
//! registry). A file's type comes from its extension, and a file with none
//! Files knows is text if its first bytes read as UTF-8. A `.zyme` bundle
//! is a directory, which no shared-mime-info glob types, so it gets one of
//! Zyme's own here: [`BOARD`] for a Viz board, [`PIECE`] for any other
//! (#320). Where no default is found, and on macOS and Windows, the
//! platform's opener decides (`open`).

use std::io;
use std::path::Path;

/// Opens `path` in its default app. Fails only if nothing could be started.
pub fn open(path: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    if let Some(exec) = freedesktop::default_exec(path) {
        return freedesktop::spawn(&exec);
    }
    open::that_detached(path)
}

/// A `.zyme` piece's type: the session's default opens it in Z.
pub const PIECE: &str = "application/x-zyme";

/// A `.zyme` that is a Viz board: the session's default opens it in Viz,
/// and where nothing opens boards it is a piece ([`lookup_types`]).
pub const BOARD: &str = "application/x-zyme-board";

/// The MIME type of `path`: a `.zyme` bundle's by its manifest, any other
/// file's by its extension, or text for a file without a known one whose
/// start is UTF-8. `None` when Files can't tell.
pub fn mime_type(path: &Path) -> Option<&'static str> {
    if zyme_format::is_bundle(path) {
        return Some(if is_board(path) { BOARD } else { PIECE });
    }
    let ext = path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase);
    if let Some(mime) = ext.as_deref().and_then(by_extension) {
        return Some(mime);
    }
    looks_like_text(path).then_some("text/plain")
}

/// The types to look a default up for, most specific first: every textual
/// type falls back to `text/plain`, as shared-mime-info makes it their parent.
/// A board falls back to a piece, which Z opens (flattened, its transforms
/// baked in).
pub fn lookup_types(mime: &str) -> Vec<&str> {
    let textual = mime.starts_with("text/") || TEXTUAL.contains(&mime);
    let mut types = vec![mime];
    if textual && mime != "text/plain" {
        types.push("text/plain");
    } else if mime == BOARD {
        types.push(PIECE);
    }
    types
}

/// Whether the bundle at `path` is a Viz board: its manifest carries
/// `board` (a board's look, `{}` at the default: the mark every board Viz
/// saves has since [228]), or some picture on it is scaled, turned or
/// flipped. Z writes neither (it bakes transforms into pixels), so only Viz
/// has made it. A board saved before the mark with Viz's default look and
/// every picture as placed tells nothing apart, and is a piece: Z opens it
/// whole, losing nothing.
fn is_board(path: &Path) -> bool {
    zyme_format::load_manifest(path).is_ok_and(|manifest| manifest.board.is_some() || manifest.transformed())
}

/// Application types that are text underneath.
const TEXTUAL: &[&str] =
    &["application/json", "application/toml", "application/yaml", "application/xml", "application/x-shellscript"];

fn by_extension(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "txt" | "text" | "log" | "ini" | "cfg" | "conf" | "slint" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" => "text/javascript",
        "rs" => "text/rust",
        "py" => "text/x-python",
        "c" => "text/x-csrc",
        "h" => "text/x-chdr",
        "json" => "application/json",
        "toml" => "application/toml",
        "yaml" | "yml" => "application/yaml",
        "xml" => "application/xml",
        "sh" => "application/x-shellscript",
        _ => return None,
    })
}

/// Whether the first 4 KiB of `path` read as text: UTF-8 (a character cut
/// at the end allowed) with no NUL. An empty file is text.
fn looks_like_text(path: &Path) -> bool {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(path) else { return false };
    let mut head = Vec::with_capacity(4096);
    if file.take(4096).read_to_end(&mut head).is_err() {
        return false;
    }
    is_text(&head)
}

fn is_text(bytes: &[u8]) -> bool {
    if bytes.contains(&0) {
        return false;
    }
    match std::str::from_utf8(bytes) {
        Ok(_) => true,
        // Only an incomplete character at the very end, where the read cut it.
        Err(err) => err.error_len().is_none(),
    }
}

/// The freedesktop half: MIME apps lists, `.desktop` files and their Exec.
#[cfg(target_os = "linux")]
mod freedesktop {
    use std::ffi::OsString;
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    /// The default app's command line for `path`, the path in it.
    pub fn default_exec(path: &Path) -> Option<Vec<OsString>> {
        let mime = super::mime_type(path)?;
        let lists: Vec<String> = mimeapps_lists().iter().filter_map(|list| fs::read_to_string(list).ok()).collect();
        let apps = applications_dirs();
        super::lookup_types(mime)
            .into_iter()
            .flat_map(|mime| lists.iter().flat_map(move |list| defaults(list, mime)))
            .find_map(|id| apps.iter().find_map(|dir| fs::read_to_string(dir.join(&id)).ok()))
            .and_then(|entry| exec_line(&entry))
            .map(|exec| command(&exec, path))
            .filter(|args| !args.is_empty())
    }

    /// Starts `args`, and waits for it on a thread of its own so it's never
    /// left a zombie, as `look::start` does.
    pub fn spawn(args: &[OsString]) -> io::Result<()> {
        let (program, rest) = args.split_first().ok_or_else(|| io::Error::other("empty Exec line"))?;
        let mut child = Command::new(program).args(rest).stdin(Stdio::null()).spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    /// The MIME apps lists in the spec's order: the config home, then the
    /// config dirs, each the desktop's own list before the shared one.
    fn mimeapps_lists() -> Vec<PathBuf> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let config_home =
            std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home.map(|home| home.join(".config")));
        let config_dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|dirs| !dirs.is_empty());
        let config_dirs = config_dirs.as_deref().unwrap_or("/etc/xdg");
        let desktops = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
        let mut names: Vec<String> =
            desktops.split(':').filter(|name| !name.is_empty()).map(|name| format!("{name}-mimeapps.list")).collect();
        names.push("mimeapps.list".to_owned());
        config_home
            .into_iter()
            .chain(config_dirs.split(':').map(PathBuf::from))
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .collect()
    }

    /// Where `.desktop` files live, as the shell's start menu looks.
    fn applications_dirs() -> Vec<PathBuf> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let data_home =
            std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home.map(|home| home.join(".local/share")));
        let data_dirs = std::env::var("XDG_DATA_DIRS").ok().filter(|dirs| !dirs.is_empty());
        let data_dirs = data_dirs.as_deref().unwrap_or("/usr/local/share:/usr/share");
        data_home
            .into_iter()
            .chain(data_dirs.split(':').map(PathBuf::from))
            .map(|dir| dir.join("applications"))
            .collect()
    }

    /// The `.desktop` ids a list's `[Default Applications]` names for `mime`.
    pub(super) fn defaults(list: &str, mime: &str) -> Vec<String> {
        group_value(list, "Default Applications", mime)
            .map(|value| value.split(';').filter(|id| !id.is_empty()).map(str::to_owned).collect())
            .unwrap_or_default()
    }

    /// The Exec line of a `.desktop` file's `[Desktop Entry]`.
    pub(super) fn exec_line(entry: &str) -> Option<String> {
        group_value(entry, "Desktop Entry", "Exec").map(str::to_owned)
    }

    fn group_value<'a>(text: &'a str, group: &str, key: &str) -> Option<&'a str> {
        let mut in_group = false;
        for line in text.lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
                in_group = name == group;
            } else if in_group
                && let Some((k, value)) = line.split_once('=')
                && k.trim() == key
            {
                return Some(value.trim());
            }
        }
        None
    }

    /// An Exec line with `path` in place of its file field code, or after it
    /// when it has none. Other field codes are dropped; quoting isn't
    /// supported, as in the shell's start menu.
    pub(super) fn command(exec: &str, path: &Path) -> Vec<OsString> {
        let mut placed = false;
        let mut args = Vec::new();
        for arg in exec.split_whitespace() {
            match arg {
                "%f" | "%F" | "%u" | "%U" => {
                    if !placed {
                        args.push(path.as_os_str().to_owned());
                        placed = true;
                    }
                }
                code if code.len() == 2 && code.starts_with('%') => {}
                arg => args.push(OsString::from(arg.replace("%%", "%"))),
            }
        }
        if !placed && !args.is_empty() {
            args.push(path.as_os_str().to_owned());
        }
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_by_extension() {
        assert_eq!(mime_type(Path::new("notes.MD")), Some("text/markdown"));
        assert_eq!(mime_type(Path::new("a.json")), Some("application/json"));
        assert_eq!(mime_type(Path::new("Cargo.toml")), Some("application/toml"));
        assert_eq!(mime_type(Path::new("readme.txt")), Some("text/plain"));
        assert_eq!(mime_type(Path::new("scan.jpg")), Some("image/jpeg"));
    }

    #[test]
    fn text_falls_back_to_plain() {
        assert_eq!(lookup_types("text/markdown"), ["text/markdown", "text/plain"]);
        assert_eq!(lookup_types("application/toml"), ["application/toml", "text/plain"]);
        assert_eq!(lookup_types("text/plain"), ["text/plain"]);
        assert_eq!(lookup_types("image/png"), ["image/png"]);
        assert_eq!(lookup_types(BOARD), [BOARD, PIECE]);
        assert_eq!(lookup_types(PIECE), [PIECE]);
    }

    #[test]
    fn pieces_and_boards_by_manifest() {
        let dir = std::env::temp_dir().join(format!("zyme-filing-opener-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        let manifest = |name: &str, json: &str| {
            let bundle = dir.join(name);
            std::fs::create_dir_all(&bundle).expect("bundle");
            std::fs::write(bundle.join("manifest.json"), json).expect("manifest");
            bundle
        };
        let piece = manifest("collage.zyme", r#"{"zyme":1,"width":8,"height":8,"layers":[]}"#);
        let board =
            manifest("refs.zyme", r##"{"zyme":1,"width":8,"height":8,"board":{"background":"#f4f4ef"},"layers":[]}"##);
        let chunk = "0".repeat(64);
        let turned = manifest(
            "turned.zyme",
            &format!(
                r#"{{"zyme":1,"width":8,"height":8,"layers":[{{"name":"a","x":0,"y":0,"chunk":"{chunk}","width":8,"height":8,"transform":{{"rotation":30.0}}}}]}}"#
            ),
        );
        assert_eq!(mime_type(&piece), Some(PIECE));
        assert_eq!(mime_type(&board), Some(BOARD));
        assert_eq!(mime_type(&turned), Some(BOARD), "a turned picture is a board's");
        // A folder with the extension but no manifest is a folder, untyped.
        let folder = dir.join("not a piece.zyme");
        std::fs::create_dir_all(&folder).expect("folder");
        assert_eq!(mime_type(&folder), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sniffs_text() {
        assert!(is_text(b""));
        assert!(is_text("caf\u{e9}\n".as_bytes()));
        // A character cut by the 4 KiB read still reads as text.
        assert!(is_text(&"\u{e9}".as_bytes()[..1]));
        assert!(!is_text(b"\x89PNG\r\n\x1a\n\0\0"));
        assert!(!is_text(b"\xff\xfe a"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reads_lists_and_exec_lines() {
        use super::freedesktop::{command, defaults, exec_line};
        let list = "# comment\n[Added Associations]\ntext/plain=other.desktop;\n[Default Applications]\nimage/png=zyme-look.desktop\ntext/plain=org.xfce.mousepad.desktop;b.desktop;\n";
        assert_eq!(defaults(list, "text/plain"), ["org.xfce.mousepad.desktop", "b.desktop"]);
        assert_eq!(defaults(list, "image/png"), ["zyme-look.desktop"]);
        assert!(defaults(list, "text/markdown").is_empty());

        let entry =
            "[Desktop Entry]\nName=Mousepad\nExec=mousepad %U\n[Desktop Action window]\nExec=mousepad --new-window\n";
        let exec = exec_line(entry).expect("an Exec line");
        assert_eq!(command(&exec, Path::new("/a b.md")), ["mousepad", "/a b.md"]);
        assert_eq!(command("viewer --x", Path::new("/p")), ["viewer", "--x", "/p"]);
        assert_eq!(command("viewer %i %f", Path::new("/p")), ["viewer", "/p"]);
    }
}
