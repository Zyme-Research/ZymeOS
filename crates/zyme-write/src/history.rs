//! A tab's undo and redo, kept by Write rather than by the `TextInput`
//! ([261]).
//!
//! The widget's own undo can't make Replace all one step: it records only
//! single inserts and removals, and a text set from outside wipes it. So the
//! page reports every edit (typing, cut, paste, IME) as its whole text, the
//! history takes the difference from the text before as one edit, and
//! undo, redo, replace and replace all hand the page its new text. Typing
//! runs together as the widget's did: inserts one after another, until a
//! new line, are one step; so are deletions one after another.

/// One step: at byte `at`, `removed` gave way to `inserted`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Edit {
    at: usize,
    removed: String,
    inserted: String,
    /// Typed (and so may run on with the next typed edit), rather than a
    /// replace, which is a step of its own.
    typed: bool,
}

/// The most steps kept; the oldest go first.
const STEPS: usize = 1000;

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    /// The last step mustn't take the next typed edit into it: an undo or
    /// redo came between.
    sealed: bool,
}

impl History {
    /// `old` became `new`: typed (`typed`), or by a replace, which is one
    /// step whatever it changed. Clears what could be redone.
    pub fn record(&mut self, old: &str, new: &str, typed: bool) {
        let Some(edit) = diff(old, new, typed) else { return };
        self.redo.clear();
        let sealed = std::mem::take(&mut self.sealed);
        if let Some(last) = self.undo.last_mut().filter(|_| !sealed)
            && run_on(last, &edit)
        {
            return;
        }
        self.undo.push(edit);
        if self.undo.len() > STEPS {
            self.undo.remove(0);
        }
    }

    /// Takes the last step back from `text`: the text before it, and where
    /// the caret goes (after what came back).
    pub fn undo(&mut self, text: &str) -> Option<(String, usize)> {
        let edit = self.undo.pop()?;
        let back = splice(text, edit.at, edit.inserted.len(), &edit.removed)?;
        let caret = edit.at + edit.removed.len();
        self.redo.push(edit);
        self.sealed = true;
        Some((back, caret))
    }

    /// Does the last step undone again.
    pub fn redo(&mut self, text: &str) -> Option<(String, usize)> {
        let edit = self.redo.pop()?;
        let again = splice(text, edit.at, edit.removed.len(), &edit.inserted)?;
        let caret = edit.at + edit.inserted.len();
        self.undo.push(edit);
        self.sealed = true;
        Some((again, caret))
    }
}

/// `text` with `len` bytes at `at` replaced by `with`; `None` if that isn't
/// a span of it (the history and the text have parted, which they don't).
fn splice(text: &str, at: usize, len: usize, with: &str) -> Option<String> {
    let (head, rest) = (text.get(..at)?, text.get(at..)?);
    let tail = rest.get(len..)?;
    Some([head, with, tail].concat())
}

/// The one span where `old` and `new` differ, as an edit.
fn diff(old: &str, new: &str, typed: bool) -> Option<Edit> {
    if old == new {
        return None;
    }
    let mut head = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(head) || !new.is_char_boundary(head) {
        head -= 1;
    }
    let most = old.len().min(new.len()) - head;
    let mut tail = old.bytes().rev().zip(new.bytes().rev()).take(most).take_while(|(a, b)| a == b).count();
    while !old.is_char_boundary(old.len() - tail) || !new.is_char_boundary(new.len() - tail) {
        tail -= 1;
    }
    Some(Edit {
        at: head,
        removed: old[head..old.len() - tail].to_owned(),
        inserted: new[head..new.len() - tail].to_owned(),
        typed,
    })
}

/// Takes `edit` into `last` where typing runs on; whether it did.
fn run_on(last: &mut Edit, edit: &Edit) -> bool {
    if !last.typed || !edit.typed {
        return false;
    }
    let inserting = last.removed.is_empty() && edit.removed.is_empty();
    let deleting = last.inserted.is_empty() && edit.inserted.is_empty();
    if inserting
        && edit.at == last.at + last.inserted.len()
        && !last.inserted.ends_with('\n')
        && !edit.inserted.contains('\n')
    {
        last.inserted.push_str(&edit.inserted);
        return true;
    }
    if deleting && edit.at + edit.removed.len() == last.at {
        // Backspace: the deletion grows leftwards.
        last.removed.insert_str(0, &edit.removed);
        last.at = edit.at;
        return true;
    }
    if deleting && edit.at == last.at {
        // Delete: it grows rightwards.
        last.removed.push_str(&edit.removed);
        return true;
    }
    false
}
