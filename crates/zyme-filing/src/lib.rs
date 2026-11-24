//! What other Zyme programs share with the file browser, the shared half of
//! Files (`zyme-files` is the app): how a folder is read, ordered and
//! labelled (`listing`), and what is done to the files in it (`ops`: new
//! folders, renames, copy, move and trash). The shell's desktop uses both on
//! `~/Desktop`, so the desktop and `zyme-files` agree on what a folder
//! holds, how a name is made free and where a file goes when it's thrown
//! away. `look` hands a picture to Look (`zyme-look`), with the pictures to
//! step through in order; `opener` opens any other file in its default app
//! (text in Write, on Zyme OS). `clipboard` is the cut-and-copy both
//! share, across processes, so a file cut in one pastes in the other.
//!
//! And what Files knows about pictures: their `tags` (`.zyme-library.json`
//! beside them, the name kept from the retired library), where each was
//! fetched from (`provenance`), what each was made from (`lineage`) and what
//! each carries inside it, ComfyUI's and A1111's recipes among it (`metadata`).
//! Moved into Files from the library when it merged into Files
//! (`decisions-log.md`, 2026-10-23), and out of the app into this crate of
//! its own ([149]), so the desktop, Look, Viz and Z link no app. Pull,
//! fetching pictures from the server, stays in the app: Files is the one
//! program that links an HTTP client.
//!
//! And the drives plugged in (`drives`, [192]): listed, mounted and ejected
//! through udisks on Linux, the platform's thin layer, so Files and the
//! session's automounter (`zyme-session --follow`) share it.
//!
//! And which things are Zyme's own kinds of file (`kinds`, [266]): a piece,
//! a board, a brush, a folder with a role, so Files and the desktop both
//! offer "Show documentation" on exactly those.
//!
//! And the tag keys (`tag_keys`, [396]): which tag each number key 1–9 and
//! 0 is on, a key moving when it's given again, and the toggle a press is.

pub mod clipboard;
pub mod drives;
pub mod kinds;
pub mod lineage;
pub mod listing;
pub mod look;
pub mod metadata;
pub mod opener;
pub mod ops;
pub mod provenance;
pub mod tag_keys;
pub mod tags;
