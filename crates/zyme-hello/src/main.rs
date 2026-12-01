//! Hello, the "this machine" app: the hardware the computer has, then every
//! installed app with how it will run here (runs well, may be slow, won't
//! run) and one line saying why (`apps/hello.md`).
//!
//! Plain `zyme-hello` prints the GPUs wgpu can see and exits, so it works on
//! a bare console: the smoke test of the packaging loop (the ISO's boot
//! test). If it runs inside Zyme OS and names a GPU, the path from source to
//! .deb to installed binary to graphics stack works. `zyme-hello --window`
//! opens the window too, which is how the shell's start menu launches it.
//!
//! `zyme-hello --welcome` is what the session starts at every login
//! ([341]): the first time in a home folder it opens the window on the
//! welcome ([`welcome`]), and after that it exits at once, before reading
//! anything.

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

mod machine;
mod verdict;
mod welcome;

use machine::Hardware;
use verdict::Row;
use welcome::Welcome;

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
            note: row.note().into(),
            warns: row.verdict.warns(),
        })
        .collect();
    hello.set_apps(ModelRc::new(VecModel::from(apps)));
    hello.set_summary(verdict::summary(rows).into());
    hello.set_warned(rows.iter().any(|row| row.verdict.warns()));
}

/// Puts the welcome's current step on the window.
fn present(hello: &Hello, welcome: &Welcome) {
    let view = welcome.view();
    let (place, count) = welcome.place();
    hello.set_welcome_place(format!("{} of {count}", place + 1).into());
    hello.set_welcome_first(place == 0);
    hello.set_welcome_last(welcome.is_last());
    hello.set_welcome_title(view.title.into());
    hello.set_welcome_body(view.body.into());
    hello.set_welcome_note(view.note.into());
    let choices: Vec<WelcomeChoice> = view
        .choices
        .into_iter()
        .map(|choice| WelcomeChoice { label: choice.label.into(), detail: choice.detail.into(), active: choice.active })
        .collect();
    hello.set_welcome_choices(ModelRc::new(VecModel::from(choices)));
    hello.set_welcome_action(view.action.unwrap_or_default().into());
    hello.set_welcome_docs(view.docs.unwrap_or_default().into());
    hello.set_welcome_updates(view.updates.unwrap_or_default().into());
    hello.set_welcome_status(welcome.status.as_str().into());
}

/// The welcome over, finished or skipped: marked seen, and the window is
/// the "this machine" page again.
fn finish(hello: &Hello, welcome: &mut Welcome) {
    if let Err(err) = welcome.finish() {
        eprintln!("zyme-hello: can't keep that the welcome was seen: {err}");
    }
    hello.set_welcoming(false);
}

/// The welcome's buttons, each forwarded to [`Welcome`] and the step shown
/// again.
fn wire_welcome(hello: &Hello, welcome: &Rc<RefCell<Welcome>>) {
    let act = |hello: &Hello, welcome: &Rc<RefCell<Welcome>>, step: fn(&Hello, &mut Welcome)| {
        let (weak, welcome) = (hello.as_weak(), Rc::clone(welcome));
        move || {
            let Some(hello) = weak.upgrade() else { return };
            let mut welcome = welcome.borrow_mut();
            step(&hello, &mut welcome);
            present(&hello, &welcome);
        }
    };
    hello.on_welcome_open(act(hello, welcome, |hello, welcome| {
        welcome.open();
        hello.set_welcoming(true);
    }));
    hello.on_welcome_back(act(hello, welcome, |_, welcome| welcome.back()));
    hello.on_welcome_next(act(hello, welcome, |hello, welcome| {
        if !welcome.next() {
            finish(hello, welcome);
        }
    }));
    hello.on_welcome_skip(act(hello, welcome, finish));
    hello.on_welcome_act(act(hello, welcome, |_, welcome| {
        if let Some(launch) = welcome.launch()
            && let Err(err) = launch.start()
        {
            welcome.status = format!("Couldn't open {}: {err}", launch.program);
        }
    }));
    hello.on_welcome_open_docs(act(hello, welcome, |_, welcome| {
        if let Some(entry) = welcome.docs()
            && let Err(err) = start_docs(entry)
        {
            welcome.status = format!("Couldn't open Docs: {err}");
        }
    }));
    let (weak, chosen) = (hello.as_weak(), Rc::clone(welcome));
    hello.on_welcome_choose(move |index| {
        let Some(hello) = weak.upgrade() else { return };
        let mut welcome = chosen.borrow_mut();
        if let Err(err) = usize::try_from(index).map_or(Ok(()), |index| welcome.choose(index)) {
            welcome.status = format!("Couldn't save that: {err}");
        }
        present(&hello, &welcome);
    });
}

/// Starts Docs on `entry`, as its own program (`zyme_app::docs::show`).
#[cfg(not(test))]
fn start_docs(entry: &str) -> std::io::Result<()> {
    zyme_app::docs::show(entry)
}

/// The tests' Docs: the entry noted, no program started.
#[cfg(test)]
fn start_docs(entry: &str) -> std::io::Result<()> {
    tests::docs_started(entry)
}

fn main() -> Result<(), slint::PlatformError> {
    let version = format!("zyme-hello {}", env!("CARGO_PKG_VERSION"));
    let window = std::env::args().any(|arg| arg == "--window");
    let asked = std::env::args().any(|arg| arg == "--welcome");
    let store = zyme_settings::Store::open();
    let welcoming = asked && store.as_ref().is_some_and(|store| !welcome::welcomed(store));
    // The login's `--welcome` in a home that has already seen it: nothing
    // to do, so nothing is read or printed.
    if asked && !welcoming && !window {
        return Ok(());
    }
    // Read once, here.
    let hardware = Hardware::read();

    println!("{version}");
    if hardware.adapters.is_empty() {
        println!("  no adapters found");
    }
    for adapter in &hardware.adapters {
        println!("  {}", adapter.line());
    }

    if !window && !welcoming {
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
    let welcome = Rc::new(RefCell::new(Welcome::new(store)));
    wire_welcome(&hello, &welcome);
    if welcoming {
        hello.invoke_welcome_open();
    }
    let ran = hello.run();
    // Closed on the welcome: seen once is enough.
    let mut welcome = welcome.borrow_mut();
    if welcome.seen
        && let Err(err) = welcome.finish()
    {
        eprintln!("zyme-hello: can't keep that the welcome was seen: {err}");
    }
    ran
}

#[cfg(test)]
mod tests;
