//! What other Zyme programs share with the file browser: how a folder is
//! read, ordered and labelled (`listing`), and what is done to the files in
//! it (`ops`: new folders, renames, copy, move and trash). The shell's
//! desktop uses both on `~/Desktop`, so the desktop and `zyme-files` agree on
//! what a folder holds, how a name is made free and where a file goes when
//! it's thrown away. `clipboard` is the cut-and-copy both share, across
//! processes, so a file cut in one pastes in the other.

pub mod clipboard;
pub mod listing;
pub mod ops;
