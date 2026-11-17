//! A tab's lines, for the gutter ([261]). The gutter numbers each line once
//! and, with wrap on, makes its row as tall as the line wraps to, measured
//! by a hidden `Text` of the line in the text's font and width: `TextInput`
//! doesn't say where it wraps, but the same backend lays the same words out
//! the same way.
//!
//! An edit changes only the rows it touched, so the gutter's other rows
//! (and their measured heights) stay as they are.

use slint::{Model, SharedString, VecModel};

/// More lines than this coming or going at once (a big paste, a replace
/// all) and the rows are set afresh rather than one at a time.
const AFRESH: usize = 256;

/// The model's rows made `text`'s lines: a text ending in a new line has an
/// empty last line, numbered like any other.
pub fn sync(model: &VecModel<SharedString>, text: &str) {
    let lines: Vec<&str> = text.split('\n').collect();
    let old = model.row_count();
    let same = |at: usize, line: &str| model.row_data(at).is_some_and(|row| row == line);
    let head = (0..old.min(lines.len())).take_while(|&at| same(at, lines[at])).count();
    if head == old && head == lines.len() {
        return;
    }
    let most = old.min(lines.len()) - head;
    let tail = (0..most).take_while(|&back| same(old - 1 - back, lines[lines.len() - 1 - back])).count();
    let (gone, came) = (old - head - tail, lines.len() - head - tail);
    if gone.abs_diff(came) > AFRESH {
        model.set_vec(lines.into_iter().map(SharedString::from).collect::<Vec<_>>());
        return;
    }
    let kept = gone.min(came);
    let new = &lines[head..head + came];
    for (at, line) in (head..).zip(&new[..kept]) {
        model.set_row_data(at, (*line).into());
    }
    for _ in kept..gone {
        model.remove(head + kept);
    }
    for (at, line) in (head + kept..).zip(&new[kept..]) {
        model.insert(at, (*line).into());
    }
}
