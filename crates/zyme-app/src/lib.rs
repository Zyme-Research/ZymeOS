//! What every Zyme app shares, so a new app starts in the desktop language and
//! the shell knows its windows.
//!
//! The visual side is a Slint library in `ui/`, imported as `@zyme` (each app's
//! build script maps it; `build/template/` writes that script). It provides
//! `Theme` (the tokens), `AppWindow` (the base every app window inherits) and the
//! embedded fonts. The Rust side is [`init`] and [`pick_file`].

use std::path::PathBuf;

use slint::PlatformError;

/// Prepares the windowing platform for a Zyme app. Call it first in `main`,
/// before any window exists.
///
/// It selects winit with the FemtoVG wgpu renderer by name, so every app draws
/// through wgpu (the portability rule) whatever renderer features Cargo
/// unifies. It has to come first anyway: the app id needs a platform, and Slint
/// otherwise only creates one with the first window.
///
/// `app_id` is the app's package name, which is also its binary and its
/// `.desktop` file name: pass `env!("CARGO_PKG_NAME")`. The shell's taskbar
/// matches windows to start-menu entries by it.
pub fn init(app_id: &str) -> Result<(), PlatformError> {
    slint::BackendSelector::new()
        .backend_name("winit".to_owned())
        .renderer_name("femtovg-wgpu".to_owned())
        .select()?;
    slint::set_xdg_app_id(app_id)
}

/// Asks for a file to open, offering only the given extensions.
///
/// Every app chooses files through this, so it's the one place where Zyme's
/// own file browser will plug in (it isn't designed yet). Until then it opens
/// the platform's dialog: the XDG portal on Linux, so where no portal is
/// installed (the live ISO today) it finds nothing and returns `None`, as it
/// does when the person cancels. Await it from `slint::spawn_local`; the UI
/// keeps running meanwhile.
pub async fn pick_file(title: &str, kind: &str, extensions: &[&str]) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title(title)
        .add_filter(kind, extensions)
        .pick_file()
        .await
        .map(|file| file.path().to_owned())
}
