//! The themes a round is dealt, one at random: plain words and short
//! phrases, open enough that five unrelated pictures can answer them.
//!
//! The list a host draws from is a file people can edit ([289]): plain
//! text, one prompt a line, [`FILE`] beside `impress.json`. The file is the
//! whole list; the 40 built in ([`THEMES`]) are what it's first made with,
//! and what's used when it's empty, missing or unreadable. Only the host's
//! file matters: a round's theme is sent to every player with the deal.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use zyme_io::Config;
use zyme_io::settings;

/// The prompts file's name, beside `impress.json` in the person's config.
pub const FILE: &str = "impress-prompts.txt";

/// The most characters a prompt keeps: a longer line is cut there, so one
/// pasted paragraph can't push the clock and Done off the top of the
/// building.
pub const MAX_PROMPT: usize = 80;

/// The built-in themes, in no order: what a new prompts file holds, and what
/// a round draws from when the file has nothing to give.
pub const THEMES: [&str; 40] = [
    "rain",
    "the night shift",
    "a quiet room",
    "lost and found",
    "heat",
    "the last day of summer",
    "machines",
    "a secret",
    "home",
    "falling",
    "the crowd",
    "something borrowed",
    "flood",
    "a long way down",
    "sleep",
    "the garden",
    "noise",
    "an empty stage",
    "teeth",
    "the weekend",
    "glass",
    "a map of nowhere",
    "fever",
    "after the party",
    "the sea",
    "a stranger",
    "rust",
    "the future",
    "small hours",
    "a portrait",
    "weather",
    "the city at dawn",
    "gold",
    "a broken promise",
    "animals",
    "inside out",
    "a holiday",
    "the end of the world",
    "smoke",
    "first love",
];

/// Where the prompts file is: [`FILE`] beside `impress.json`.
pub fn file(config: &Config) -> Option<PathBuf> {
    settings::beside(config.file(), crate::SLUG).map(|json| json.with_file_name(FILE))
}

/// The built-in themes as a list to draw from.
pub fn built_in() -> Vec<String> {
    THEMES.iter().map(|&theme| theme.to_owned()).collect()
}

/// The prompts in `text`: one a line, trimmed, blank lines skipped, a line
/// over [`MAX_PROMPT`] characters cut there.
pub fn parse(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.trim().chars().take(MAX_PROMPT).collect::<String>())
        .map(|line| line.trim_end().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// The list a host draws from: what `file` holds, or the built-ins when it
/// is empty, missing or can't be read (not UTF-8 among them). Read at each
/// deal, so a prompt written during a game is in the next round's draw.
pub fn list(file: &Path) -> Vec<String> {
    let written = fs::read_to_string(file).map(|text| parse(&text)).unwrap_or_default();
    if written.is_empty() { built_in() } else { written }
}

/// Makes the prompts file holding the built-in themes, one a line, if it
/// isn't there: what Settings opens the first time. A file already there is
/// left as it is, an empty one too (someone emptied it).
pub fn ensure(file: &Path) -> io::Result<()> {
    if file.exists() {
        return Ok(());
    }
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut text = THEMES.join("\n");
    text.push('\n');
    fs::write(file, text)
}

/// One of `list` at random, never `last` (the round before's) when the list
/// has another to give: the next round is a new theme. `None` from an empty
/// list.
pub fn pick(rng: &mut fastrand::Rng, list: &[String], last: Option<&str>) -> Option<String> {
    let others: Vec<&String> = list.iter().filter(|theme| Some(theme.as_str()) != last).collect();
    let from = if others.is_empty() { list.iter().collect() } else { others };
    (!from.is_empty()).then(|| from[rng.usize(..from.len())].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_theme_is_a_new_one() {
        let mut rng = fastrand::Rng::with_seed(3);
        let list = built_in();
        for _ in 0..200 {
            assert_ne!(pick(&mut rng, &list, Some("rain")).as_deref(), Some("rain"));
        }
        // A list of one has no other to give.
        let one = ["rain".to_owned()];
        assert_eq!(pick(&mut rng, &one, Some("rain")).as_deref(), Some("rain"));
        assert_eq!(pick(&mut rng, &[], None), None);
    }

    #[test]
    fn a_prompt_is_a_line_and_blank_lines_are_skipped() {
        let long = "x".repeat(MAX_PROMPT + 20);
        let text = format!("  wet paint \r\n\n   \nthe last bus\n{long}\n");
        let prompts = parse(&text);
        assert_eq!(prompts[..2], ["wet paint".to_owned(), "the last bus".to_owned()]);
        assert_eq!(prompts[2].chars().count(), MAX_PROMPT);
        assert_eq!(prompts.len(), 3);
    }

    #[test]
    fn the_file_is_the_whole_list_and_nothing_in_it_is_the_built_ins() {
        let dir = std::env::temp_dir().join(format!("zyme-impress-themes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("config").join(FILE);
        // Missing: the built-ins. Made the first time, holding them.
        assert_eq!(list(&file), built_in());
        ensure(&file).expect("made");
        assert_eq!(fs::read_to_string(&file).expect("read").lines().count(), THEMES.len());
        assert_eq!(list(&file), built_in());
        // Written: only what's in it. Never made over.
        fs::write(&file, "wet paint\n\nthe last bus\n").expect("write");
        ensure(&file).expect("left");
        assert_eq!(list(&file), ["wet paint".to_owned(), "the last bus".to_owned()]);
        // Empty, blank or unreadable: the built-ins.
        fs::write(&file, " \n\n").expect("write");
        assert_eq!(list(&file), built_in());
        fs::write(&file, [0xff, 0xfe, 0x00]).expect("write");
        assert_eq!(list(&file), built_in());
        let _ = fs::remove_dir_all(&dir);
    }
}
