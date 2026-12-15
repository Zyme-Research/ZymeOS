//! Zyme's session settings: what belongs to the session rather than to one
//! app (`CONTEXT.md` §4.2, 4 November 2026), in one file,
//! `<config>/zyme/settings.json` ([`store`]), and the user's Wayfire config
//! made from it over the packaged base ([`wayfire`]). The areas others
//! follow have their own typed sections: [`displays`], [`input`], [`keys`],
//! [`background`] (which `zyme-shell` draws), [`theme`] (the ground every
//! Zyme window, the shell and the title bars take), [`transparency`] (how
//! much of the desktop shows through the shell's bars), [`title_bars`]
//! (whether Zyme's apps draw their own title bars, [317]), [`taskbar`] (the apps
//! pinned to the shell's taskbar, which the shell writes and follows),
//! [`desktop`] (the apps pinned to the desktop as icons, likewise, [511]),
//! [`pull`] (where Files' Pull fetches from, which Files reads), [`tags`]
//! (which tag each of Files' number keys is on, which Files writes and
//! follows, [396]), [`mode`]
//! (Floating or Tiled mode, chosen in Hello's welcome or Settings, [341],
//! [355]; [`tiling`] tiles or floats the open windows when it changes), and
//! [`gallery`] (Gallery's Quality, which Gallery writes from its own menu
//! and follows: the first area that is an app's own, [309], [529]) and [`lite`] (Zyme Lite's Threads and the
//! engine it was told to fall back to, [404]).
//!
//! The library is portable: on macOS and Windows it just stores the file.
//! Only `zyme-session` turns settings into a compositor's config. The
//! Settings app (`src/main.rs`, the default `app` feature) is a view onto the
//! file, as Files and Nodes are onto `io.json`: each page writes its own
//! change and follows the rest.

pub mod background;
pub mod desktop;
pub mod displays;
pub mod gallery;
pub mod input;
pub mod keys;
pub mod lite;
pub mod mode;
pub mod pull;
pub mod store;
pub mod tags;
pub mod taskbar;
pub mod theme;
pub mod tiling;
pub mod title_bars;
pub mod transparency;
pub mod wayfire;

pub use store::{Follow, Settings, Store};
