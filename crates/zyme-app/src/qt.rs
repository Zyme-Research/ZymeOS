//! Slint's Qt backend, which every app runs on (`core/drag-and-drop.md` §2).
//!
//! Slint's winit backend can't drag between windows or programs yet; its Qt
//! backend can, with the same markup (`core/drag-and-drop.md` §6.8, §6.9).
//! Qt draws with QPainter, so an app has no wgpu surface inside Slint: GPU
//! work runs on its own wgpu device off-screen and hands Slint an image, as
//! the canvases already do on the CPU. Re-check winit's drag and drop at
//! each Slint bump (winit PR #4571, Slint PR #11966).

use std::env;

use slint::PlatformError;

/// Prepares the windowing platform on Slint's Qt backend, so the app's
/// `DragArea`s and `DropArea`s reach other windows and programs: what
/// [`init`](crate::init) does with the `qt` feature (the default).
///
/// Falls back to winit with the FemtoVG wgpu renderer when Qt can't start:
/// the build found no Qt (a host without Qt's dev files), or there's no Qt
/// platform plugin for the session (no `qt6-wayland` under Wayland). Qt would
/// end the process in that case rather than return an error, so this checks
/// first, and says on stderr why it fell back. `SLINT_BACKEND` overrides the
/// choice, for testing (`SLINT_BACKEND=winit`).
pub(crate) fn init(app_id: &str) -> Result<(), PlatformError> {
    headless_alone();
    if env::var_os("SLINT_BACKEND").is_some_and(|backend| !backend.is_empty()) {
        slint::BackendSelector::new().select()?;
        return slint::set_xdg_app_id(app_id);
    }
    if let Some(why) = qt_blocker() {
        eprintln!("{app_id}: Qt can't start ({why}), so running on winit");
        return crate::init_winit(app_id);
    }
    if let Err(err) = slint::BackendSelector::new().backend_name("qt".to_owned()).select() {
        eprintln!("{app_id}: Qt can't start ({err}), so running on winit");
        return crate::init_winit(app_id);
    }
    slint::set_xdg_app_id(app_id)
}

/// The session's Qt plugins for a display, kept from a window with none
/// ([439]): under `QT_QPA_PLATFORM=offscreen` (an app's `--screenshot`, a
/// render test) Qt would still load the desktop's platform theme and input
/// method from the environment. The GTK theme ends the process where
/// there's no display, and an input method such as fcitx5's segfaults at
/// exit, deleting a window from Qt's posted events after Qt's thread data
/// is gone, so a screenshot saved its file and then dumped core.
/// Offscreen, neither has anything to do, so both are cleared before Qt
/// reads them. A window on a real display is untouched.
fn headless_alone() {
    if env::var_os("QT_QPA_PLATFORM").is_none_or(|platform| platform != "offscreen") {
        return;
    }
    // SAFETY: `init` comes first in an app's `main`, before Qt starts or
    // the app makes a thread, so nothing reads the environment meanwhile.
    unsafe {
        env::set_var("QT_QPA_PLATFORMTHEME", "");
        env::remove_var("QT_IM_MODULE");
        env::remove_var("QT_IM_MODULES");
    }
}

/// Why Qt can't start here, if it can't.
#[cfg(not(zyme_qt))]
fn qt_blocker() -> Option<String> {
    Some("built without Qt: qmake wasn't found".to_owned())
}

/// Why Qt can't start here, if it can't: on Linux, no platform plugin for any
/// display the session has. Qt tries Wayland, then X11, and aborts if neither
/// loads. Where `QT_QPA_PLATFORM` names one, Qt is left to it.
#[cfg(all(zyme_qt, target_os = "linux"))]
fn qt_blocker() -> Option<String> {
    if env::var_os("QT_QPA_PLATFORM").is_some() {
        return None;
    }
    let mut dirs: Vec<_> =
        env::var_os("QT_PLUGIN_PATH").map(|paths| env::split_paths(&paths).collect()).unwrap_or_default();
    if let Some(built) = option_env!("ZYME_QT_PLUGINS") {
        dirs.push(built.into());
    }
    let has_plugin = |prefix: &str| {
        dirs.iter().any(|dir| {
            dir.join("platforms").read_dir().is_ok_and(|mut entries| {
                entries.any(|entry| entry.is_ok_and(|entry| plugin_named(&entry.path(), prefix)))
            })
        })
    };
    let wayland = env::var_os("WAYLAND_DISPLAY").is_some();
    let x11 = env::var_os("DISPLAY").is_some();
    if (wayland && has_plugin("libqwayland")) || (x11 && has_plugin("libqxcb")) {
        None
    } else if wayland {
        Some("no Qt Wayland platform plugin: install qt6-wayland".to_owned())
    } else if x11 {
        Some("no Qt X11 platform plugin".to_owned())
    } else {
        Some("no Wayland or X11 display".to_owned())
    }
}

/// On macOS and Windows Qt's platform plugin ships with the app.
#[cfg(all(zyme_qt, not(target_os = "linux")))]
fn qt_blocker() -> Option<String> {
    None
}

#[cfg(all(zyme_qt, target_os = "linux"))]
fn plugin_named(path: &std::path::Path, prefix: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(prefix) && name.ends_with(".so"))
}
