//! @NAME@.

use std::process::ExitCode;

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
    app.run()
}

#[cfg(test)]
mod tests;
