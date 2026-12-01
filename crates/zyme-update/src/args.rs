//! The command line, read strictly. Exactly a verb, then `--json` or nothing:
//! no package names, paths or apt options reach apt-get from the caller, so
//! the one thing `zyme-update` can be made to do is update. The sudoers
//! drop-in names these four forms and no other.

use std::ffi::OsString;

pub const USAGE: &str = "\
Usage: zyme-update check [--json]
       zyme-update apply [--json]

Updates Zyme OS: Zyme's packages and Debian's together.

  check    refreshes the package lists and says what would change
           (exit 0: nothing to update, 10: updates waiting)
  apply    installs them, keeping your changed settings files
  --json   says it as JSON a window can read, one object a line

It takes nothing else. Run it with sudo; no password is asked.
Exit 1 when apt fails, 2 on a usage error.
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Check,
    Apply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub verb: Verb,
    pub json: bool,
}

/// The arguments after the program's name; `Err` is the line said above the
/// usage text.
pub fn parse(args: &[OsString]) -> Result<Command, String> {
    let words: Vec<&str> = args
        .iter()
        .map(|arg| arg.to_str().ok_or_else(|| format!("not a word zyme-update takes: {}", arg.to_string_lossy())))
        .collect::<Result<_, _>>()?;
    let (verb, rest) = match words.split_first() {
        None => return Err("say check or apply".to_owned()),
        Some((&"check", rest)) => (Verb::Check, rest),
        Some((&"apply", rest)) => (Verb::Apply, rest),
        Some((word, _)) => return Err(format!("not a word zyme-update takes: {word}")),
    };
    match rest {
        [] => Ok(Command { verb, json: false }),
        ["--json"] => Ok(Command { verb, json: true }),
        [word, ..] => Err(format!("{} takes only --json, not {word}", verb.word())),
    }
}

impl Verb {
    pub fn word(self) -> &'static str {
        match self {
            Verb::Check => "check",
            Verb::Apply => "apply",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_words(words: &[&str]) -> Result<Command, String> {
        parse(&words.iter().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn the_four_forms_are_taken() {
        assert_eq!(parse_words(&["check"]), Ok(Command { verb: Verb::Check, json: false }));
        assert_eq!(parse_words(&["check", "--json"]), Ok(Command { verb: Verb::Check, json: true }));
        assert_eq!(parse_words(&["apply"]), Ok(Command { verb: Verb::Apply, json: false }));
        assert_eq!(parse_words(&["apply", "--json"]), Ok(Command { verb: Verb::Apply, json: true }));
    }

    #[test]
    fn anything_extra_is_refused() {
        for words in [
            &[][..],
            &["--json"],
            &["--json", "check"],
            &["check", "--json", "--json"],
            &["apply", "hello"],
            &["apply", "--json", "hello"],
            &["check", "-o", "Dir::Etc::SourceList=/tmp/evil.list"],
            &["apply", "-o", "APT::Get::Assume-Yes=true"],
            &["install", "hello"],
            &["upgrade"],
            &["Check"],
            &["--help"],
            &["check", ""],
            &["apply", "/tmp/hello.deb"],
        ] {
            assert!(parse_words(words).is_err(), "{words:?} should be refused");
        }
    }

    #[test]
    fn a_word_that_is_not_text_is_refused() {
        use std::os::unix::ffi::OsStringExt;
        let args = [OsString::from("check"), OsString::from_vec(vec![0xff, 0xfe])];
        assert!(parse(&args).is_err());
    }

    #[test]
    fn the_sudoers_drop_in_names_exactly_the_forms_taken() {
        let sudoers = include_str!("../sudoers");
        let rule = sudoers.lines().find(|line| !line.starts_with('#') && !line.is_empty()).expect("a rule");
        let (who, commands) = rule.split_once("NOPASSWD:").expect("a NOPASSWD rule");
        assert_eq!(who.trim(), "%sudo ALL=(root)");
        for command in commands.split(',') {
            let words: Vec<&str> = command.split_whitespace().collect();
            assert_eq!(words[0], "/usr/sbin/zyme-update");
            assert!(parse_words(&words[1..]).is_ok(), "{command} should be a form zyme-update takes");
        }
        assert_eq!(commands.split(',').count(), 4);
    }
}
