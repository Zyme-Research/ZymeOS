//! Starts the Zyme session: Wayfire, configured to manage windows and stay
//! out of the way, which then starts `zyme-shell --panels` (`CONTEXT.md` §4.2).
//!
//! It makes `~/Zyme`, the starting folder every input begins at, for a new
//! user (no io.json yet; no `Default` in it), names the
//! desktop for the apps that ask (portals, `OnlyShowIn=`), lets Slint apps
//! draw without a Vulkan GPU, leaves every window's frame to the compositor,
//! sends the session's output to a log file instead of the console, makes
//! the user's Wayfire config and then becomes Wayfire. Everything else about
//! the session lives in `wayfire.ini`.
//!
//! The packaged `wayfire.ini` is the **base**: Wayfire runs on
//! `$XDG_CONFIG_HOME/zyme/wayfire.ini`, made from it and
//! `<config>/zyme/settings.json` (`zyme_settings::wayfire`). Wayfire starts
//! `zyme-session --follow`, which makes that file again whenever either
//! changes; Wayfire sees the new file and reloads it, so a setting applies
//! without a restart. A change of mode, Floating or Tiled ([355]), also
//! tiles or floats the windows already open, over Wayfire's IPC socket
//! (`zyme_settings::tiling`). The follower also mounts flash drives and other
//! removable drives as they arrive, quietly ([192]): Files lists them.
//!
//! Wayfire also starts `zyme-session --shell`, which runs `zyme-shell
//! --panels` and starts it again if it crashes ([`supervise`], [197]).
//!
//! The logs of the last five logins are kept, and the login hook runs
//! `zyme-session --ended STATUS` to record how Wayfire ended ([`log`], [551]).

mod log;
mod supervise;

use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

use zyme_filing::drives::{Arrivals, Watch};
use zyme_settings::Store;
use zyme_settings::tiling::Wayfire;
use zyme_settings::wayfire::{self, Regenerate};

/// The packaged config, the base the user's is made from. Debug builds use
/// the one beside this file, so a change can be tried without reinstalling.
const BASE: &str = if cfg!(debug_assertions) {
    concat!(env!("CARGO_MANIFEST_DIR"), "/wayfire.ini")
} else {
    "/usr/share/zyme-session/wayfire.ini"
};

/// What every program in the session inherits.
const SESSION_ENV: [(&str, &str); 5] = [
    ("XDG_CURRENT_DESKTOP", "Zyme"),
    ("XDG_SESSION_DESKTOP", "zyme"),
    ("XDG_SESSION_TYPE", "wayland"),
    // Slint's window renderer can't use wgpu's OpenGL backend on Wayland
    // and refuses CPU adapters, so where OpenGL is the only way to the
    // GPU (the VM's virgl, GPUs without Vulkan) apps get no window at all.
    // This lets them fall back to Mesa's CPU Vulkan driver. wgpu ranks
    // CPU adapters last, so machines with a Vulkan GPU are unaffected.
    ("SLINT_WGPU_CPU", "1"),
    // Qt draws no frame of its own (its light "bradient" one) and asks the
    // compositor for one, so Zyme's apps get the same dark bar as every
    // other window (`wayfire.ini`'s `[decoration]`).
    ("QT_WAYLAND_DISABLE_WINDOWDECORATION", "1"),
];

/// The library that lets a crash of Wayfire leave a core dump (`coredump.rs`).
/// Debug builds use the one built beside this program.
fn coredump_library() -> Option<PathBuf> {
    let library = if cfg!(debug_assertions) {
        std::env::current_exe().ok()?.with_file_name("libzyme_coredump.so")
    } else {
        PathBuf::from("/usr/lib/zyme-session/libzyme_coredump.so")
    };
    library.is_file().then_some(library)
}

/// How long the line about a crash stays on the console before Wayfire
/// takes the screen.
const NOTICE: Duration = Duration::from_secs(3);

/// `zyme-session --ended STATUS`, run by the login hook once Wayfire is gone.
fn ended(status: Option<&str>) -> ExitCode {
    let Some(status) = status.and_then(|status| status.parse().ok()) else {
        eprintln!("usage: zyme-session --ended STATUS");
        return ExitCode::from(2);
    };
    match log::Logs::open().map(|logs| logs.end(status)) {
        Some(Err(err)) => {
            eprintln!("zyme-session: can't record how the session ended: {err}");
            ExitCode::FAILURE
        }
        _ => ExitCode::SUCCESS,
    }
}

/// Whether `virtio_gpu`, the driver for QEMU's virtual GPU, is loaded. The
/// card itself reports its bus driver (`virtio-pci`), so ask the module.
fn on_virtio_gpu() -> bool {
    fs::exists("/sys/module/virtio_gpu").unwrap_or(false)
}

/// How often the follower looks at `settings.json` and the base: one `stat`
/// each, and a change applies within this.
const FOLLOW_EVERY: Duration = Duration::from_millis(500);

/// The config Wayfire is started on: the user's, made now from the base and
/// the settings, or the base itself where it can't be made (no config
/// folder, a full disk), so a session always starts.
fn config() -> PathBuf {
    let base = PathBuf::from(BASE);
    let (Some(store), Some(out)) = (Store::open(), wayfire::user_config()) else {
        return base;
    };
    match Regenerate::new(base.clone(), store, out.clone()).now() {
        Ok(_) => out,
        Err(err) => {
            eprintln!("zyme-session: can't make {} from {BASE}: {err}; starting on the base", out.display());
            base
        }
    }
}

/// The compositor's socket, while the session lasts: the follower ends when
/// it goes. `None` outside a Wayland session (a follower started by hand
/// runs until stopped).
fn wayland_socket() -> Option<PathBuf> {
    let display = PathBuf::from(std::env::var_os("WAYLAND_DISPLAY")?);
    if display.is_absolute() {
        return Some(display);
    }
    Some(Path::new(&std::env::var_os("XDG_RUNTIME_DIR")?).join(display))
}

/// `zyme-session --follow`, started by Wayfire (`[autostart]`): makes the
/// user's config again whenever `settings.json` or the base changes, until
/// the session ends.
///
/// A change of mode tiles or floats the open windows through Wayfire's
/// socket (`$WAYFIRE_SOCKET`, which Wayfire's autostart hands it); without
/// one only the file is made.
///
/// It also mounts drives as they're plugged in ([`automount`]), those
/// there at the start included.
fn follow() -> ExitCode {
    let mut follower = match (Store::open(), wayfire::user_config()) {
        (Some(store), Some(out)) => {
            let follower = Regenerate::new(PathBuf::from(BASE), store, out);
            Some(match Wayfire::from_env() {
                Some(windows) => follower.with_windows(Box::new(windows)),
                None => follower,
            })
        }
        _ => {
            eprintln!("zyme-session: no config folder, nothing to follow but the drives");
            None
        }
    };
    let socket = wayland_socket();
    if let Some(Err(err)) = follower.as_mut().map(Regenerate::now) {
        eprintln!("zyme-session: {err}");
    }
    let mut drives = Watch::new();
    let mut arrivals = Arrivals::new();
    automount(&mut drives, &mut arrivals);
    while socket.as_ref().is_none_or(|socket| socket.exists()) {
        std::thread::sleep(FOLLOW_EVERY);
        if let Some(Err(err)) = follower.as_mut().map(Regenerate::tick) {
            eprintln!("zyme-session: {err}");
        }
        automount(&mut drives, &mut arrivals);
    }
    ExitCode::SUCCESS
}

/// A removable drive that arrived (a flash drive, a USB hard drive, an SD
/// card; one there at login too) mounted through udisks, under
/// `/media/<user>/`, where Files lists it. Quietly: no window and no
/// notice, only the log when it fails. Nothing on the drive is changed: no
/// `sudo`, no owner given ([211]). Each mount runs on a thread of its
/// own, so the config is still followed while a slow disk spins up.
/// Internal disks wait for a click in Files ([192], `zyme_filing::drives`).
fn automount(drives: &mut Watch, arrivals: &mut Arrivals) {
    let Some(now) = drives.poll() else { return };
    for drive in arrivals.arrived(now) {
        std::thread::spawn(move || {
            if let Err(err) = zyme_filing::drives::mount(&drive) {
                eprintln!("zyme-session: {err}");
            }
        });
    }
}

/// `zyme-session --shell`, started by Wayfire (`[autostart]`): runs
/// `zyme-shell --panels`, with this process's environment and output (the
/// session's log), and starts it again after a crash until it exits cleanly,
/// the compositor goes, or it has crashed too often ([`supervise`]).
fn shell() -> ExitCode {
    let socket = wayland_socket();
    let outcome = supervise::run(
        || Command::new("zyme-shell").arg("--panels").status(),
        || socket.as_ref().is_none_or(|socket| socket.exists()),
        supervise::DELAY,
        supervise::Budget::new(supervise::LIMIT, supervise::WINDOW),
    );
    match outcome {
        supervise::Outcome::Clean | supervise::Outcome::SessionEnded => ExitCode::SUCCESS,
        supervise::Outcome::GaveUp(why) => {
            eprintln!(
                "zyme-session: zyme-shell {why}, crash {} within {} s; not starting it again until the next login",
                supervise::LIMIT,
                supervise::WINDOW.as_secs()
            );
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("--follow") => return follow(),
        Some("--shell") => return shell(),
        Some("--ended") => return ended(std::env::args().nth(2).as_deref()),
        _ => {}
    }

    // `~/Zyme`: where every input starts (`decisions-log.md`, 3 November
    // 2026), there before any app is opened so pictures can be put in it
    // first. Made once, for a new user (no io.json yet): after that it's a
    // folder like any other, and one trashed stays trashed (10 December
    // 2026). Not having one isn't a reason to refuse a session.
    if let Some(config) = zyme_io::Config::open()
        && let Err(err) = config.make_home_for_new_user()
    {
        eprintln!("zyme-session: can't make {}: {err}", config.home().display());
    }

    let mut wayfire = Command::new("wayfire");
    let config = config();
    wayfire.arg("-c").arg(&config).envs(SESSION_ENV);

    // The library takes itself out of the environment once Wayfire has it.
    // A preload of the person's own is left alone.
    if std::env::var_os("LD_PRELOAD").is_none()
        && let Some(library) = coredump_library()
    {
        wayfire.env("LD_PRELOAD", library);
    }

    // On virtio-gpu (the VM) the hardware cursor comes out upside down, its
    // tip below where clicks land, whichever QEMU display shows it. Drawing
    // the cursor into the frame instead costs nothing that matters in a VM.
    if on_virtio_gpu() {
        wayfire.env("WLR_NO_HARDWARE_CURSORS", "1");
    }

    // Wayfire writes here, and so does the shell: Wayfire sends what it
    // autostarts to /dev/null, so `wayfire.ini` redirects the shell to
    // `$ZYME_SESSION_LOG`. Append mode keeps the writers from overwriting
    // each other. Without a log the console still works, so a failure to
    // open one isn't fatal.
    if let Some(logs) = log::Logs::open() {
        let path = logs.path(0);
        match logs.start(&log::header(&config)).and_then(|log| Ok((log.try_clone()?, log))) {
            Ok((out, err)) => {
                wayfire.stdout(out).stderr(err).env("ZYME_SESSION_LOG", &path);
            }
            Err(err) => eprintln!("zyme-session: no log at {}: {err}", path.display()),
        }
        if let Some(notice) = logs.crash_notice() {
            let mut console = std::io::stdout();
            // A console that can't be written to is no reason to stop here.
            let _ = writeln!(console, "{notice}");
            if console.is_terminal() {
                std::thread::sleep(NOTICE);
            }
        }
    }

    // On success this never returns: the process becomes Wayfire, so logind
    // and the login shell see the compositor itself.
    #[cfg(unix)]
    let err = std::os::unix::process::CommandExt::exec(&mut wayfire);
    #[cfg(not(unix))]
    let err = wayfire.status().err().unwrap_or_else(|| std::io::Error::other("the session is Linux-only"));

    eprintln!("zyme-session: could not start wayfire: {err}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::SESSION_ENV;

    fn value(name: &str) -> Option<&'static str> {
        SESSION_ENV.iter().find(|(key, _)| *key == name).map(|(_, value)| *value)
    }

    #[test]
    fn qt_apps_leave_the_frame_to_the_compositor() {
        assert_eq!(value("QT_WAYLAND_DISABLE_WINDOWDECORATION"), Some("1"));
    }

    #[test]
    fn the_session_names_itself_and_lets_slint_fall_back() {
        assert_eq!(value("XDG_CURRENT_DESKTOP"), Some("Zyme"));
        assert_eq!(value("SLINT_WGPU_CPU"), Some("1"));
    }

    /// The packaged config asks every window for the compositor's bar and
    /// styles it; the session's look depends on these lines staying.
    #[test]
    fn wayfire_ini_draws_one_dark_bar() {
        let ini = include_str!("../wayfire.ini");
        let lines: Vec<&str> = ini.lines().map(str::trim).collect();
        for line in [
            "preferred_decoration_mode = server",
            "force_preferred_decoration_mode = true",
            "[decoration]",
            "font = Inter",
            "active_color = #1a1a1aff",
        ] {
            assert!(lines.contains(&line), "wayfire.ini lacks `{line}`");
        }
        assert!(
            lines.iter().any(|line| line.starts_with("settings = exec zyme-session --follow")),
            "Wayfire starts the follower that keeps the user's config made"
        );
        assert!(
            lines.iter().any(|line| line.starts_with("shell = exec zyme-session --shell")),
            "Wayfire starts the shell through the loop that restarts it after a crash"
        );
        let plugins = lines.iter().find_map(|line| line.strip_prefix("plugins = "));
        assert!(
            plugins.is_some_and(|list| list.split_whitespace().any(|plugin| plugin == "decoration")),
            "the decoration plugin is loaded"
        );
    }
}
