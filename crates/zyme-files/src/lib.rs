//! What other Zyme programs share with the file browser: how a folder is
//! read, ordered and labelled (`listing`), and what is done to the files in
//! it (`ops`: new folders, renames, copy and move). The shell's desktop uses
//! both on `~/Desktop`, so the desktop and `zyme-files` agree on what a
//! folder holds and on how a name is made free.

pub mod listing;
pub mod ops;
