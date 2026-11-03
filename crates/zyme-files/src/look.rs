//! Handing a picture to Look (`zyme-look`), the picture viewer: Files opens
//! a picture there on a double-click or Enter, fullscreen, with the pictures
//! its listing shows in the listing's order, so Look's arrows step through
//! what Files shows (its sort, its filter, a tag view's pictures from every
//! folder) and not some order of Look's own.
//!
//! `zyme-look --fullscreen --order PICTURE` reads that order from its
//! standard input: each path's bytes, ended by a NUL, the one byte no path
//! holds. *Not arguments: a folder of thousands of pictures would pass
//! Windows' 32K command line, and stdin has no limit on any platform.* Both
//! sides go through [`encode`] and [`decode`], so the format lives here once.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Look's program, which is also its package and `.desktop` file.
pub const PROGRAM: &str = "zyme-look";

/// The pictures in order, as Look reads them from its standard input.
pub fn encode(paths: &[PathBuf]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for path in paths {
        bytes.extend_from_slice(&path_bytes(path));
        bytes.push(0);
    }
    bytes
}

/// The pictures [`encode`] wrote, in order. Empty names are skipped.
pub fn decode(bytes: &[u8]) -> Vec<PathBuf> {
    bytes.split(|&byte| byte == 0).filter(|name| !name.is_empty()).map(path_from).collect()
}

/// Starts Look on `picture`, fullscreen, to step through `order`. It's
/// written to Look on a thread of its own, which then waits for Look to
/// close, so it's never left a zombie. Fails only if Look can't be started.
pub fn start(picture: &Path, order: &[PathBuf]) -> io::Result<()> {
    let mut child =
        Command::new(program()).args(["--fullscreen", "--order"]).arg(picture).stdin(Stdio::piped()).spawn()?;
    let bytes = encode(order);
    let stdin = child.stdin.take();
    std::thread::spawn(move || {
        if let Some(mut stdin) = stdin {
            // A Look that closed before reading it all doesn't matter.
            let _ = stdin.write_all(&bytes);
        }
        let _ = child.wait();
    });
    Ok(())
}

/// Look beside this program's executable (`/usr/bin` when installed,
/// `target/debug` in development), or else wherever `PATH` finds it.
fn program() -> PathBuf {
    let name = format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

#[cfg(unix)]
fn path_bytes(path: &Path) -> Vec<u8> {
    std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()).to_vec()
}

#[cfg(not(unix))]
fn path_bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().into_owned().into_bytes()
}

#[cfg(unix)]
fn path_from(bytes: &[u8]) -> PathBuf {
    PathBuf::from(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(bytes))
}

#[cfg(not(unix))]
fn path_from(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_comes_back_as_it_went() {
        let order = vec![
            PathBuf::from("/home/me/Zyme/scan 2.png"),
            PathBuf::from("/home/me/Zyme/a\nline.jpg"),
            PathBuf::from("/home/me/Zyme/collage.zyme"),
        ];
        assert_eq!(decode(&encode(&order)), order);
        assert!(decode(b"").is_empty());
        assert_eq!(decode(b"\0a.png\0\0"), [PathBuf::from("a.png")]);
    }
}
