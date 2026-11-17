//! Find and replace ([261]): plain text, case-insensitive unless the bar's
//! case switch is on. Offsets are UTF-8 byte offsets, as `TextInput`'s are,
//! so a match selects as it is.
//!
//! Matches are taken from the start of the text without overlapping ("aa"
//! in "aaaa" is two), so next, previous, the count and replace all agree on
//! the same list.

use std::ops::Range;

/// Every match of `needle` in `text`, in order, none overlapping. An empty
/// needle matches nothing.
pub fn matches(text: &str, needle: &str, case: bool) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    if needle.is_empty() {
        return found;
    }
    let mut from = 0;
    while from < text.len() {
        match match_at(text, from, needle, case) {
            Some(end) => {
                found.push(from..end);
                from = end;
            }
            None => from += text[from..].chars().next().map_or(1, char::len_utf8),
        }
    }
    found
}

/// Where a match of `needle` starting at `at` ends, if one does.
fn match_at(text: &str, at: usize, needle: &str, case: bool) -> Option<usize> {
    let mut hay = text[at..].char_indices();
    for wanted in needle.chars() {
        let (_, got) = hay.next()?;
        if !same(got, wanted, case) {
            return None;
        }
    }
    Some(hay.next().map_or(text.len(), |(offset, _)| at + offset))
}

/// Two characters alike: exactly with the case switch on, by their lower
/// case without it (so "É" finds "é").
fn same(a: char, b: char, case: bool) -> bool {
    a == b || (!case && a.to_lowercase().eq(b.to_lowercase()))
}

/// The match next after `from` (one starting there counts), round to the
/// first; with its place in the list.
pub fn next(found: &[Range<usize>], from: usize) -> Option<usize> {
    if found.is_empty() {
        return None;
    }
    Some(found.iter().position(|hit| hit.start >= from).unwrap_or(0))
}

/// The match before `before` (one must start before it), round to the
/// last; with its place in the list.
pub fn previous(found: &[Range<usize>], before: usize) -> Option<usize> {
    if found.is_empty() {
        return None;
    }
    Some(found.iter().rposition(|hit| hit.start < before).unwrap_or(found.len() - 1))
}

/// `text` with every one of `found` replaced by `with`.
pub fn replace_all(text: &str, found: &[Range<usize>], with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut kept = 0;
    for hit in found {
        out.push_str(&text[kept..hit.start]);
        out.push_str(with);
        kept = hit.end;
    }
    out.push_str(&text[kept..]);
    out
}
