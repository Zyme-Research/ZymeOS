//! Hello, the "this machine" app: the hardware the computer has, then every
//! installed app with how it will run here (runs well, may be slow, won't
//! run) and one line saying why (`apps/hello.md`).
//!
//! Plain `zyme-hello` prints the GPUs wgpu can see and exits, so it works on
//! a bare console: the smoke test of the packaging loop (the ISO's boot
//! test). If it runs inside Zyme OS and names a GPU, the path from source to
//! .deb to installed binary to graphics stack works. `zyme-hello --window`
//! opens the window too, which is how the shell's start menu launches it.

use slint::{ComponentHandle, ModelRc, VecModel};

mod machine;
mod verdict;

use machine::Hardware;
use verdict::Row;

slint::include_modules!();

/// Puts the machine and the apps' verdicts on the window.
fn fill(hello: &Hello, hardware: &Hardware, rows: &[Row]) {
    let facts: Vec<Fact> =
        hardware.facts().into_iter().map(|(label, value)| Fact { label: label.into(), value: value.into() }).collect();
    hello.set_facts(ModelRc::new(VecModel::from(facts)));
    let apps: Vec<AppRow> = rows
        .iter()
        .map(|row| AppRow {
            name: row.name.as_str().into(),
            verdict: row.verdict.words().into(),
            reason: row.verdict.reason().into(),
            warns: row.verdict.warns(),
        })
        .collect();
    hello.set_apps(ModelRc::new(VecModel::from(apps)));
    hello.set_summary(verdict::summary(rows).into());
    hello.set_warned(rows.iter().any(|row| row.verdict.warns()));
}

fn main() -> Result<(), slint::PlatformError> {
    let version = format!("zyme-hello {}", env!("CARGO_PKG_VERSION"));
    // Read once, here.
    let hardware = Hardware::read();

    println!("{version}");
    if hardware.adapters.is_empty() {
        println!("  no adapters found");
    }
    for adapter in &hardware.adapters {
        println!("  {}", adapter.line());
    }

    if !std::env::args().any(|arg| arg == "--window") {
        return Ok(());
    }

    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let hello = Hello::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&hello, |hello, ground| hello.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&hello, |hello, opacity| hello.global::<Theme>().set_windows_opacity(opacity));
    hello.set_version(version.into());
    // Every app the start menu lists, with what its `.desktop` file says it
    // needs (`zyme_io::installed`).
    let apps = zyme_io::installed::apps();
    let rows = verdict::rows(apps.iter().map(|app| (app.name.as_str(), &app.needs)), &hardware.machine());
    fill(&hello, &hardware, &rows);
    hello.on_quit(|| {
        // Only fails with no event loop running, when there's nothing to quit.
        let _ = slint::quit_event_loop();
    });
    hello.run()
}

#[cfg(test)]
mod tests;
