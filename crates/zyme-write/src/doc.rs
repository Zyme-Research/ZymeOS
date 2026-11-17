//! One file in a tab: its text as edited, the text as last saved, and how
//! its bytes were written, so a save gives back what was opened.
//!
//! Only plain UTF-8 is opened. A file that isn't (or holds a NUL, as binary
//! files do) is refused, as is one over [`MAX_BYTES`]: a plain message beats
//! a file opened wrongly. Line endings are the file's own: a file whose every
//! line ends in CRLF is edited with LF and written back with CRLF; any other
//! file is edited as it is. A UTF-8 byte-order mark is kept the same way.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use slint::SharedString;

use crate::history::History;

/// The largest file opened: 1 MiB. Slint's `TextInput` lays the whole text
/// out again on each edit, and the core runs on cheap hardware (§2.10).
pub const MAX_BYTES: u64 = 1024 * 1024;

const BOM: &str = "\u{feff}";

/// Why a file wasn't opened, said plainly in the status line.
#[derive(Debug)]
pub enum Refusal {
    /// Not UTF-8, or holding a NUL: not plain text.
    NotText,
    /// Over [`MAX_BYTES`]; the size it is.
    TooLarge(u64),
    /// A folder, or something else that isn't a file.
    NotAFile,
    /// It couldn't be read.
    Unreadable(io::Error),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotText => write!(f, "it isn't plain UTF-8 text"),
            Self::TooLarge(bytes) => write!(
                f,
                "it's {:.1} MB, and Write opens files up to {} MB",
                *bytes as f64 / (1024.0 * 1024.0),
                MAX_BYTES / (1024 * 1024)
            ),
            Self::NotAFile => write!(f, "it isn't a file"),
            Self::Unreadable(err) => write!(f, "it couldn't be read ({err})"),
        }
    }
}

/// How the file's bytes were written, kept so a save writes them that way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Format {
    /// Every line ended in CRLF.
    pub crlf: bool,
    /// It began with a UTF-8 byte-order mark.
    pub bom: bool,
}

/// A tab's file.
#[derive(Debug)]
pub struct Doc {
    /// Which tab this is, whatever its place: the window's rows carry it.
    pub id: i32,
    /// Where it's saved; `None` until an untitled one is.
    pub path: Option<PathBuf>,
    /// The text as edited (LF line endings for a CRLF file).
    pub text: SharedString,
    /// The text as last opened or saved: the changed mark is the two differing.
    saved: SharedString,
    pub format: Format,
    /// Its undo and redo ([`History`]).
    pub history: History,
}

impl Doc {
    /// A new, empty, untitled file.
    pub fn untitled(id: i32) -> Self {
        Self {
            id,
            path: None,
            text: SharedString::new(),
            saved: SharedString::new(),
            format: Format::default(),
            history: History::default(),
        }
    }

    /// An empty file not made yet, which Save makes at `path`.
    pub fn to_be(id: i32, path: PathBuf) -> Self {
        Self { path: Some(path), ..Self::untitled(id) }
    }

    /// Reads `path`, or says why not.
    pub fn open(id: i32, path: &Path) -> Result<Self, Refusal> {
        let meta = fs::metadata(path).map_err(Refusal::Unreadable)?;
        if !meta.is_file() {
            return Err(Refusal::NotAFile);
        }
        if meta.len() > MAX_BYTES {
            return Err(Refusal::TooLarge(meta.len()));
        }
        let bytes = fs::read(path).map_err(Refusal::Unreadable)?;
        let (text, format) = decode(bytes)?;
        // The real path, so the same file opened twice by two names is one tab.
        let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let text = SharedString::from(text);
        Ok(Self { id, path: Some(path), saved: text.clone(), text, format, history: History::default() })
    }

    /// Whether it differs from what was last opened or saved.
    pub fn changed(&self) -> bool {
        self.text != self.saved
    }

    /// Untitled, and nothing typed: a tab an opened file may take over.
    pub fn blank(&self) -> bool {
        self.path.is_none() && self.text.is_empty()
    }

    /// What the tab says: the file's name, or "Untitled".
    pub fn name(&self) -> String {
        self.path
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(|| "Untitled".to_owned(), |name| name.to_string_lossy().into_owned())
    }

    /// The bytes a save writes.
    pub fn encode(&self) -> Vec<u8> {
        encode(&self.text, self.format)
    }

    /// Writes it to `path`, which becomes where it's saved.
    pub fn save_to(&mut self, path: &Path) -> io::Result<()> {
        fs::write(path, self.encode())?;
        self.path = Some(fs::canonicalize(path).unwrap_or_else(|_| path.to_owned()));
        self.saved = self.text.clone();
        Ok(())
    }
}

/// Bytes to the text edited and how they were written.
pub fn decode(bytes: Vec<u8>) -> Result<(String, Format), Refusal> {
    let text = String::from_utf8(bytes).map_err(|_| Refusal::NotText)?;
    if text.contains('\0') {
        return Err(Refusal::NotText);
    }
    let (bom, text) = match text.strip_prefix(BOM) {
        Some(rest) => (true, rest.to_owned()),
        None => (false, text),
    };
    let lines = text.matches('\n').count();
    let crlf = lines > 0 && text.matches("\r\n").count() == lines;
    let text = if crlf { text.replace("\r\n", "\n") } else { text };
    Ok((text, Format { crlf, bom }))
}

/// The text edited back to bytes, as `format` says they were.
pub fn encode(text: &str, format: Format) -> Vec<u8> {
    let mut out = String::with_capacity(text.len() + 3);
    if format.bom {
        out.push_str(BOM);
    }
    if format.crlf {
        // A CRLF pasted in stays one line ending, not two.
        out.push_str(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    } else {
        out.push_str(text);
    }
    out.into_bytes()
}
