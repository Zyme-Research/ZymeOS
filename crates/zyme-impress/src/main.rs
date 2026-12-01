//! Impress's window ([278]): the name on first run, the opening screen
//! (host a round, or join one heard on the network or by address), the
//! lobby, the building on Z's canvas ([279], `building`) with the tools of
//! the round's toolset ([290], `bench`), and the showing,
//! the stars and the results ([280], `showing`). The game itself is the
//! library (`zyme_impress`, src/lib.rs), which needs no window; what the
//! window shows is `game::Game`, with no Slint in it, and `window` draws it.
//!
//! `zyme-impress --rehearse` opens no window: it plays a round of twelve
//! over loopback and prints how long each part took ([467],
//! `zyme_impress::rehearsal`).

mod bench;
mod building;
mod game;
mod showing;
mod window;

use std::process::ExitCode;

slint::include_modules!();

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--rehearse") {
        return rehearse();
    }
    match window::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-impress: {err}");
            ExitCode::FAILURE
        }
    }
}

/// `--rehearse`: a round of twelve over loopback, its timings printed. The
/// hand-ins are kept in a folder of the system's temporary one, removed
/// after.
fn rehearse() -> ExitCode {
    use zyme_impress::rehearsal::{self, Plan};
    let plan = Plan::new(std::env::temp_dir().join(format!("zyme-impress-rehearsal-{}", std::process::id())));
    let ran = rehearsal::run(&plan);
    rehearsal::clear(&plan);
    match ran {
        Ok(report) => {
            println!("{report}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("zyme-impress: the rehearsal failed: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod window_tests;
