//! What other Zyme programs share with the file browser: how a folder is
//! read, ordered and labelled (`listing`), and what is done to the files in
//! it (`ops`: new folders, renames, copy, move and trash). The shell's
//! desktop uses both on `~/Desktop`, so the desktop and `zyme-files` agree on
//! what a folder holds, how a name is made free and where a file goes when
//! it's thrown away. `clipboard` is the cut-and-copy both share, across
//! processes, so a file cut in one pastes in the other.
//!
//! And what Files and the library both know about pictures: their `tags`
//! (`.zyme-library.json` beside them), where each was fetched from
//! (`provenance`) and what each was made from (`lineage`). One copy, moved
//! here from the library as it merges into Files (`decisions-log.md`,
//! 2026-10-23); the library uses it until it's retired. So is `pull`,
//! fetching pictures from the server into a folder, by hand (the `pull`
//! feature, on by default; the desktop goes without).

pub mod clipboard;
pub mod lineage;
pub mod listing;
pub mod ops;
pub mod provenance;
#[cfg(feature = "pull")]
pub mod pull;
pub mod tags;
