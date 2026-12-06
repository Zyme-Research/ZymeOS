//! What every Zyme app shares, so a new app starts in the desktop language and
//! the shell knows its windows.
//!
//! The visual side is a Slint library in `ui/`, imported as `@zyme` (each app's
//! build script maps it; `build/template/` writes that script). It provides
//! `Theme` (the tokens), `AppWindow` (the base every app window inherits) and the
//! embedded fonts, and in `@zyme/controls.slint` the shared controls: `ZButton`,
//! `ZSlider`, `ZField`, `ZMenu`, the right-click menu, `ZMenuBar`, and
//! `ZFlyout`, a tool group's flyout, and `ZToolKey`, a canvas tool's key; in
//! `@zyme/icons.slint` the Plain icons (`ZIcon`; their names in [`icons`]); and in
//! `@zyme/canvas.slint` the canvas on screen for the apps on `zyme-canvas`
//! (`CanvasView`, filled through its `CanvasState` by
//! `zyme_canvas::canvas_glue!`). The Rust side is
//! [`init`] and the theme it reads ([`ground`], [`theme`]), the windows'
//! transparency ([`transparency`]), the title bar an app draws for itself
//! while Settings' switch says so ([`title_bar`], put on each window by
//! [`theme::follow`]), and [`pick_file`],
//! [`pick_folder`] (or [`pick_folder_in`] a given folder) and [`save_file`], which open Zyme's file browser
//! (`zyme-files`) to choose, and [`docs`], which finds documentation pages
//! and opens Docs at one ([`docs::show`]). For an app's tests, behind the
//! `testing` feature, `testing::assert_fits_at_minimum` checks that nothing is
//! cut off when the window is at its minimum size (`core/app-feel.md` §3.15).
//!
//! # The right-click menu
//!
//! `ZMenu` is drawn inside the window (or layer-shell surface) that opens it,
//! so it needs nothing from the platform. Put it last in the window, filling
//! it, give it `ZMenuItem`s, open it at the pointer in window coordinates and
//! act on the `id` it reports. `closed` comes before `chosen`, so it is the
//! place to hand the keyboard back:
//!
//! ```slint
//! import { ZMenu, ZMenuItem } from "@zyme/controls.slint";
//!
//! TouchArea {
//!     pointer-event(event) => {
//!         if event.kind == PointerEventKind.down && event.button == PointerEventButton.right {
//!             menu.open(self.absolute-position.x + self.mouse-x, self.absolute-position.y + self.mouse-y);
//!         }
//!     }
//! }
//! menu := ZMenu {
//!     width: parent.width;
//!     height: parent.height;
//!     items: [
//!         { id: "copy", label: "Copy", shortcut: "Ctrl+C", enabled: root.has-selection },
//!         { separator: true },
//!         { id: "trash", label: "Move to trash", shortcut: "Delete", enabled: root.has-selection },
//!     ];
//!     closed => { keys.focus(); }
//!     chosen(id) => { if id == "copy" { root.copy(); } else if id == "trash" { root.trash(); } }
//! }
//! ```
//!
//! `zyme-files` is the first app to use it (`crates/zyme-files/ui/app.slint`).
//! An item with a `submenu` (a list of `ZSubmenuItem`s, one level deep) opens
//! it beside the menu instead of being chosen.
//!
//! # The menu bar
//!
//! `ZMenuBar` is a row of titles, each opening a menu of `ZMenuItem`s under
//! it, drawn inside the window as `ZMenu` is (no native menu, so it looks the
//! same everywhere). It is an overlay too: put it last in the window, filling
//! it, make room for its titles in the top bar, and point `bar-x`/`bar-y` at
//! that room. Items are bound to the app's properties, so they enable and
//! disable themselves as its state changes. `Theme.mod-name` names Mod in the
//! key hints as the Keys sheet does. The app opens it from the keyboard on F10
//! with `open-by-keys(0)`, and `closed` hands the keyboard back:
//!
//! ```slint
//! import { Theme } from "@zyme/theme.slint";
//! import { ZMenuBar } from "@zyme/controls.slint";
//!
//! // In the top bar:
//! slot := Rectangle { width: menubar.bar-width; height: menubar.bar-height; }
//!
//! // Last in the window:
//! menubar := ZMenuBar {
//!     width: parent.width;
//!     height: parent.height;
//!     bar-x: slot.absolute-position.x;
//!     bar-y: slot.absolute-position.y;
//!     menus: [
//!         { title: "File", items: [
//!             { id: "save", label: "Save", shortcut: Theme.mod-name + "+S", enabled: root.can-save },
//!         ] },
//!         { title: "Image", items: [
//!             { id: "mirror", label: "Mirror", enabled: true, submenu: [
//!                 { id: "mirror-h", label: "Horizontally", enabled: true },
//!                 { id: "mirror-v", label: "Vertically", enabled: true },
//!             ] },
//!         ] },
//!     ];
//!     closed => { keys.focus(); }
//!     chosen(id) => { root.menu-chosen(id); }
//! }
//! ```
//!
//! `zyme-hello` shows one (`crates/zyme-hello/ui/hello.slint`).
//!
//! # The tool group's flyout
//!
//! `ZFlyout` lists the members of a tool group that shares one slot of a tool
//! bar ([130]), each a `ZFlyoutItem`: a glyph (SVG path commands in a 16 × 16
//! box), a name, a key hint, and whether it's the one in hand. It is an
//! overlay as `ZMenu` is: put it last in the window, filling it, and open it
//! beside the slot (a press held on it, or a right-click). The slot and its
//! hold are the app's; Z's Select slot is the first
//! (`crates/zyme-z/ui/app.slint`):
//!
//! ```slint
//! import { ZFlyout, ZFlyoutItem } from "@zyme/controls.slint";
//!
//! flyout := ZFlyout {
//!     width: parent.width;
//!     height: parent.height;
//!     items: root.members;
//!     closed => { keys.focus(); }
//!     chosen(id) => { root.member-chosen(id); }
//! }
//! // From the slot: flyout.open(slot.absolute-position.x + slot.width + 4px, slot.absolute-position.y);
//! ```

// The `cpp!` macro walks its C++ a token at a time (`title_bar`'s filter),
// past the default 128; Slint's Qt backend raises it the same way.
#![recursion_limit = "512"]

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use futures_channel::oneshot;
use slint::PlatformError;

pub mod custom_theme;
#[cfg(feature = "qt")]
pub mod docs;
pub mod icons;
pub mod look;
mod qt;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod theme;
pub mod title_bar;
pub mod transparency;

pub use theme::ground;

/// Prepares the windowing platform for a Zyme app. Call it first in `main`,
/// before any window exists.
///
/// It selects Slint's Qt backend by name (the `qt` feature, on by default),
/// so every app can take drops from, and start drags to, other programs
/// (`core/drag-and-drop.md` §2). Where Qt can't start it falls back to winit
/// with the FemtoVG wgpu renderer, and says why on stderr; `SLINT_BACKEND`
/// overrides both. Without the feature it's winit alone. It has to come first
/// anyway: the app id needs a platform, and Slint otherwise only creates one
/// with the first window.
///
/// `app_id` is the app's package name, which is also its binary and its
/// `.desktop` file name: pass `env!("CARGO_PKG_NAME")`. The shell's taskbar
/// matches windows to start-menu entries by it.
///
/// It also reads the theme Settings keeps ([`theme`]). The app gives it to
/// its window before it shows, and keeps it in step after, with
/// [`theme::follow`]: `zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground))`;
/// and the windows' transparency the same way, with [`transparency::follow`].
pub fn init(app_id: &str) -> Result<(), PlatformError> {
    theme::load();
    #[cfg(feature = "qt")]
    let init = qt::init;
    #[cfg(not(feature = "qt"))]
    let init = init_winit;
    init(app_id)
}

/// winit with the FemtoVG wgpu renderer, by name, so the app draws through
/// wgpu (the portability rule) whatever renderer features Cargo unifies: the
/// fallback where Qt can't start.
fn init_winit(app_id: &str) -> Result<(), PlatformError> {
    slint::BackendSelector::new().backend_name("winit".to_owned()).renderer_name("femtovg-wgpu".to_owned()).select()?;
    slint::set_xdg_app_id(app_id)
}

/// Asks for a file to open, offering only the given extensions.
///
/// Every app chooses files through this. It opens Zyme's own file browser in
/// pick mode (`zyme-files --pick`), the same on every platform and on the
/// live ISO. Where `zyme-files` isn't installed (an app run alone from
/// source) it falls back to the platform's dialog: the XDG portal on Linux,
/// which finds nothing where no portal is installed. Returns `None` when the
/// person cancels. Await it from `slint::spawn_local`; the UI keeps running
/// meanwhile.
pub async fn pick_file(title: &str, kind: &str, extensions: &[&str]) -> Option<PathBuf> {
    let ext = extensions.join(",");
    match pick_with_zyme_files(&["--pick", "--title", title, "--kind", kind, "--ext", &ext]) {
        Ok(picked) => picked.await.ok().flatten(),
        Err(_) => rfd::AsyncFileDialog::new()
            .set_title(title)
            .add_filter(kind, extensions)
            .pick_file()
            .await
            .map(|file| file.path().to_owned()),
    }
}

/// Asks for a folder, as [`pick_file`] asks for a file: Zyme's file browser
/// showing a folder's files as well as its folders (so a folder of pictures
/// is seen to be the one meant), only a folder chosen: the selected one or
/// else the one that's open. Returns `None` when the person cancels.
pub async fn pick_folder(title: &str) -> Option<PathBuf> {
    match pick_with_zyme_files(&["--pick", "--folder", "--title", title]) {
        Ok(picked) => picked.await.ok().flatten(),
        Err(_) => {
            rfd::AsyncFileDialog::new().set_title(title).pick_folder().await.map(|folder| folder.path().to_owned())
        }
    }
}

/// Asks for a folder as [`pick_folder`] does, the browser opening in
/// `start` rather than its own default: Nodes' Add folder… starts in Home,
/// where a folder anywhere on disk is a few steps away.
pub async fn pick_folder_in(title: &str, start: &Path) -> Option<PathBuf> {
    let args: [&OsStr; 5] =
        ["--pick".as_ref(), "--folder".as_ref(), "--title".as_ref(), title.as_ref(), start.as_os_str()];
    match pick_with_zyme_files(&args) {
        Ok(picked) => picked.await.ok().flatten(),
        Err(_) => rfd::AsyncFileDialog::new()
            .set_title(title)
            .set_directory(start)
            .pick_folder()
            .await
            .map(|folder| folder.path().to_owned()),
    }
}

/// Asks where to save, as [`pick_file`] asks for a file to open: Zyme's file
/// browser in save mode (`zyme-files --save`), with a name field under the
/// folder, filled with `suggested` and its name selected up to the
/// extension. Returns the full path chosen, or `None` when the person
/// cancels. A name that's taken is confirmed ("Replace it?") before it
/// comes back, so the app can write over it.
///
/// `suggested` is a name (`untitled.zyme`), which opens in Pictures, or a
/// path (`/home/me/Desktop/collage.zyme`), which opens in its folder. Its
/// extension is the one the saved name keeps: it's added if what's typed
/// doesn't end in it, and the folder shows only files with it. Falls back to
/// the platform's dialog where `zyme-files` isn't installed.
pub async fn save_file(title: &str, suggested: impl AsRef<Path>) -> Option<PathBuf> {
    let suggested = suggested.as_ref();
    let name = suggested.file_name().unwrap_or_default();
    let folder = suggested.parent().filter(|folder| !folder.as_os_str().is_empty());
    let ext = suggested.extension().and_then(OsStr::to_str).unwrap_or_default();
    let mut args: Vec<&OsStr> = vec!["--save".as_ref(), "--title".as_ref(), title.as_ref(), "--name".as_ref(), name];
    if !ext.is_empty() {
        args.extend::<[&OsStr; 2]>(["--ext".as_ref(), ext.as_ref()]);
    }
    if let Some(folder) = folder {
        args.push(folder.as_os_str());
    }
    match pick_with_zyme_files(&args) {
        Ok(picked) => picked.await.ok().flatten(),
        Err(_) => {
            let mut dialog = rfd::AsyncFileDialog::new().set_title(title).set_file_name(name.to_string_lossy());
            if let Some(folder) = folder {
                dialog = dialog.set_directory(folder);
            }
            if !ext.is_empty() {
                dialog = dialog.add_filter(ext, &[ext]);
            }
            dialog.save_file().await.map(|file| file.path().to_owned())
        }
    }
}

/// Starts the picker with `args` and waits for it on a thread of its own.
/// Fails only if `zyme-files` can't be started.
fn pick_with_zyme_files<A: AsRef<OsStr>>(args: &[A]) -> io::Result<oneshot::Receiver<Option<PathBuf>>> {
    let child = Command::new(zyme_files()).args(args).stdout(Stdio::piped()).spawn()?;
    let (send, receive) = oneshot::channel();
    std::thread::spawn(move || {
        // It prints the path and exits 0, or exits 1 on cancel.
        let picked = child.wait_with_output().ok().filter(|out| out.status.success()).and_then(|out| {
            let mut bytes = out.stdout;
            if bytes.last() == Some(&b'\n') {
                bytes.pop();
            }
            (!bytes.is_empty()).then(|| path_from(bytes))
        });
        let _ = send.send(picked);
    });
    Ok(receive)
}

/// `zyme-files` beside this app's executable (`/usr/bin` when installed,
/// `target/debug` in development), or else wherever `PATH` finds it.
fn zyme_files() -> PathBuf {
    let name = format!("zyme-files{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

#[cfg(unix)]
fn path_from(bytes: Vec<u8>) -> PathBuf {
    PathBuf::from(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(bytes))
}

#[cfg(not(unix))]
fn path_from(bytes: Vec<u8>) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(&bytes).into_owned())
}
