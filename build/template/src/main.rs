//! @NAME@.

use std::process::ExitCode;

use slint::ComponentHandle;

slint::include_modules!();

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("@PACKAGE@: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme init read, before the window shows (`zyme_app::theme`).
    app.global::<Theme>().set_ground(zyme_app::ground());
    app.run()
}

#[cfg(test)]
mod tests;
