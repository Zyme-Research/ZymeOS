//! "Open in Orb" ([306], `apps/orb.md`): the folder shown, handed to Orb
//! (`zyme-orb FOLDER`), the experimental voronoi viewer. Offered only where
//! Orb is installed, which Files learns as the start menu does: from its
//! `.desktop` file (`zyme_io::installed`). Looked for once, as the window
//! opens.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Orb's program, which is also its package and `.desktop` file.
pub(crate) const PROGRAM: &str = "zyme-orb";

/// Whether Orb is installed: its `.desktop` file is among those the session
/// can see.
pub(crate) fn installed() -> bool {
    listed(&zyme_io::installed::desktop_files())
}

/// Whether Orb's is among these `.desktop` files, as (id, contents).
pub(crate) fn listed(desktop_files: &[(String, String)]) -> bool {
    desktop_files.iter().any(|(id, _)| id == PROGRAM)
}

/// Starts Orb on `folder`. A thread waits for it to close, so it's never
/// left a zombie. Fails only if Orb can't be started.
pub(crate) fn open(folder: &Path) -> io::Result<()> {
    let mut child = Command::new(program()).arg(folder).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Orb beside this program's executable (`/usr/bin` when installed,
/// `target/debug` in development), or else wherever `PATH` finds it.
fn program() -> PathBuf {
    let name = format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}
