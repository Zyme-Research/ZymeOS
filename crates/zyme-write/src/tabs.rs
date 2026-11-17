//! The window's files as tabs, and closing them: a changed one is asked
//! about through the close sheet first.
//!
//! Closing the window (its close button, or the session's Power off asking
//! every window to close) closes the tabs in turn: each changed one is shown
//! and asked about, Save or Don't save closes it and asks about the next, and
//! when none is left the window goes. Cancel stops there, keeping what's
//! left open.

use std::fs;
use std::path::Path;

use crate::doc::{Doc, Refusal};

/// What a close asked for comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The tab under [`Tabs::asking`] is changed: show the close sheet.
    Ask,
    /// Done: a tab closed, nothing left to ask about.
    Closed,
    /// The window was closing and every tab has gone: let it go.
    Quit,
}

/// Every file open in the window, the one shown, and a close under way.
#[derive(Debug)]
pub struct Tabs {
    pub docs: Vec<Doc>,
    /// The tab shown.
    pub current: usize,
    /// The tab the close sheet is asking about.
    pub asking: Option<usize>,
    /// The window is closing, tab by tab.
    pub closing_window: bool,
    next_id: i32,
}

impl Default for Tabs {
    fn default() -> Self {
        Self::new()
    }
}

impl Tabs {
    /// One untitled tab.
    pub fn new() -> Self {
        let mut tabs = Self { docs: Vec::new(), current: 0, asking: None, closing_window: false, next_id: 0 };
        tabs.add_untitled();
        tabs
    }

    fn id(&mut self) -> i32 {
        self.next_id += 1;
        self.next_id
    }

    /// The tab shown.
    pub fn doc(&self) -> &Doc {
        &self.docs[self.current]
    }

    /// The tab with this id, if it's still open.
    pub fn by_id(&mut self, id: i32) -> Option<&mut Doc> {
        self.docs.iter_mut().find(|doc| doc.id == id)
    }

    /// New (Ctrl+T): an untitled tab after the last, shown.
    pub fn add_untitled(&mut self) {
        let id = self.id();
        self.docs.push(Doc::untitled(id));
        self.current = self.docs.len() - 1;
    }

    /// Opens `path` in a tab and shows it. A file already open goes to its
    /// tab; a blank untitled tab shown is taken over rather than kept beside.
    pub fn open(&mut self, path: &Path) -> Result<(), Refusal> {
        let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        if let Some(at) = self.docs.iter().position(|doc| doc.path.as_deref() == Some(real.as_path())) {
            self.current = at;
            return Ok(());
        }
        let id = self.id();
        let doc = Doc::open(id, path)?;
        if self.doc().blank() {
            self.docs[self.current] = doc;
        } else {
            self.docs.push(doc);
            self.current = self.docs.len() - 1;
        }
        Ok(())
    }

    /// A path named on the command line: opened, or, where nothing is there
    /// yet, an empty tab that Save makes it. Refused as [`Tabs::open`] refuses.
    pub fn open_or_create(&mut self, path: &Path) -> Result<(), Refusal> {
        if fs::symlink_metadata(path).is_ok() {
            return self.open(path);
        }
        let id = self.id();
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let doc = Doc::to_be(id, path);
        if self.doc().blank() {
            self.docs[self.current] = doc;
        } else {
            self.docs.push(doc);
            self.current = self.docs.len() - 1;
        }
        Ok(())
    }

    /// Ctrl+Tab, or with Shift back: the next tab along, round to the first.
    pub fn cycle(&mut self, back: bool) {
        let count = self.docs.len();
        self.current = if back { (self.current + count - 1) % count } else { (self.current + 1) % count };
    }

    /// Shows tab `at`, if there is one.
    pub fn select(&mut self, at: usize) {
        if at < self.docs.len() {
            self.current = at;
        }
    }

    /// Ctrl+W, or a tab's ×: a changed tab is asked about first.
    pub fn close_tab(&mut self, at: usize) -> Step {
        self.cancel();
        if at >= self.docs.len() {
            return Step::Closed;
        }
        if self.docs[at].changed() {
            self.current = at;
            self.asking = Some(at);
            Step::Ask
        } else {
            self.remove(at);
            Step::Closed
        }
    }

    /// The window was asked to close: each changed tab in turn.
    pub fn close_window(&mut self) -> Step {
        self.cancel();
        self.closing_window = true;
        self.next_in_window_close()
    }

    /// The tab asked about has been saved (Save) or isn't to be (Don't
    /// save): it closes, and a window closing asks about the next.
    pub fn answered(&mut self) -> Step {
        if let Some(at) = self.asking.take() {
            self.remove(at);
        }
        if self.closing_window { self.next_in_window_close() } else { Step::Closed }
    }

    /// Nothing more closes. The sheet's Cancel needn't say so (its Save and
    /// Don't save cancel it first too): each close starts from here.
    pub fn cancel(&mut self) {
        self.asking = None;
        self.closing_window = false;
    }

    fn next_in_window_close(&mut self) -> Step {
        match self.docs.iter().position(Doc::changed) {
            Some(at) => {
                self.current = at;
                self.asking = Some(at);
                Step::Ask
            }
            None => Step::Quit,
        }
    }

    /// Takes tab `at` away; the last one going leaves an untitled tab.
    fn remove(&mut self, at: usize) {
        self.docs.remove(at);
        if self.docs.is_empty() {
            self.add_untitled();
        } else if self.current > at || self.current >= self.docs.len() {
            self.current = self.current.saturating_sub(1);
        }
    }
}
