//! Impress's window ([278]): the name on first run, the opening screen
//! (host a round, or join one heard on the network or by address), the
//! lobby, the building on Z's canvas ([279], `building`) with the tools of
//! the round's toolset ([290], `bench`), and the showing,
//! the stars and the results ([280], `showing`). The game itself is the
//! library (`zyme_impress`, src/lib.rs), which needs no window; what the
//! window shows is `game::Game`, with no Slint in it, and `window` draws it.

mod bench;
mod building;
mod game;
mod showing;
mod window;

use std::process::ExitCode;

slint::include_modules!();

fn main() -> ExitCode {
    match window::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-impress: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod window_tests;
