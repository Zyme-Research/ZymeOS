//! The card flip's sound and the reduced-motion flip ([444]), Zyme Draw's
//! `sound.js` and `editor.css`'s three `prefers-reduced-motion` blocks.
//!
//! Zyme Draw plays `cardflip.mp3` at half volume as a card turns over,
//! each play its own so quick deals overlap, and swallows a refused play.
//! The suite has no audio library, so Deck runs PipeWire's own player,
//! `pw-play` (trixie's `pipewire-bin`, in the image through
//! `pipewire-audio`), as a program of its own on the same file: Zyme
//! Draw's mp3 as it is, which `pw-play` reads through libsndfile (trixie's
//! 1.2.2, built with mpg123). The window starts it and never waits on it;
//! a missing player or sink is silence.
//!
//! The suite has no reduced-motion setting, so Deck's settings file
//! (`deck.json`) holds one, `reduced_motion`, false unless set, and
//! nothing in Settings shows it. On, the four turns Zyme Draw drops are
//! instant: the dealt card's flip, the deck's top card turned in place,
//! a card coming to lie in the panel, and the dock's one-shot line.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use zyme_io::settings::{self, Value};

/// The file, as Zyme Draw names it.
pub const FLIP: &str = "cardflip.mp3";

/// Where the package puts the sounds, beside the binary's `bin`.
const INSTALLED: &str = "share/zyme/deck/sounds";

/// Zyme Draw's `VOLUME`: half.
pub const VOLUME: f32 = 0.5;

/// PipeWire's player.
pub const PLAYER: &str = "pw-play";

/// The key in Deck's settings file that turns the motion off.
pub const REDUCED_MOTION: &str = "reduced_motion";

/// The flip's file: `../share/zyme/deck/sounds/cardflip.mp3` from the
/// binary (`/usr/share/zyme/deck/sounds` for the package) when it's
/// there; else the crate's own `sounds/`, for a build from the source
/// tree and its tests.
pub fn flip() -> PathBuf {
    let installed = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent().map(|prefix| prefix.join(INSTALLED).join(FLIP)))
        .filter(|file| file.is_file());
    installed.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("sounds").join(FLIP))
}

/// The player's command for `file`, at Zyme Draw's volume, saying nothing
/// and reading nothing.
pub fn command(file: &Path) -> Command {
    let mut command = Command::new(PLAYER);
    command
        .arg("--volume")
        .arg(VOLUME.to_string())
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// The sound played: the player started, and waited on by a thread of its
/// own so the window never is and no child is left unreaped. A player
/// that can't be started, or fails, is silence, as Zyme Draw's refused
/// `play()` is.
pub fn play(file: &Path) {
    let mut command = command(file);
    std::thread::spawn(move || {
        if let Ok(mut child) = command.spawn() {
            let _ = child.wait();
        }
    });
}

/// Motion is reduced on this machine: `reduced_motion` is true in Deck's
/// settings file. No file, one that can't be read, or no key: full motion.
pub fn reduced_motion(settings: Option<&Path>) -> bool {
    settings
        .and_then(settings::read)
        .and_then(|stored| stored.get(REDUCED_MOTION).and_then(Value::as_bool))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flip_is_zyme_draw_s_file_at_half_volume() {
        let file = flip();
        assert!(file.is_file(), "{}", file.display());
        assert_eq!(file.file_name().and_then(|name| name.to_str()), Some(FLIP));
        // Never run: the command only read back.
        let command = command(&file);
        assert_eq!(command.get_program(), PLAYER);
        let args: Vec<_> = command.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["--volume", "0.5", &file.display().to_string()]);
    }

    #[test]
    fn motion_is_full_unless_deck_json_reduces_it() {
        let dir = std::env::temp_dir().join(format!("zyme-deck-{}-motion", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("deck.json");
        assert!(!reduced_motion(None));
        assert!(!reduced_motion(Some(&file)), "no file yet");
        settings::store(&file, "faces", Some(Value::from("x"))).expect("store");
        assert!(!reduced_motion(Some(&file)), "no key");
        settings::store(&file, REDUCED_MOTION, Some(Value::Bool(true))).expect("store");
        assert!(reduced_motion(Some(&file)));
        settings::store(&file, REDUCED_MOTION, Some(Value::Bool(false))).expect("store");
        assert!(!reduced_motion(Some(&file)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
