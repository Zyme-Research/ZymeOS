//! Keys to what the program in the terminal reads: xterm's encoding, the
//! one `TERM=xterm-256color` and alacritty's terminfo both describe, and the
//! terminal's own shortcuts, taken before anything is sent.
//!
//! Slint hands a key over as text: the character typed, or for a special key
//! a private-use character (`slint::platform::Key`), with the modifiers
//! beside it. On the Qt backend Ctrl+C arrives as "c" with Ctrl held, never
//! as the control character itself.

use alacritty_terminal::term::TermMode;
use slint::platform::Key;

/// The modifiers held with a key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

impl Mods {
    /// xterm's modifier parameter: 1, plus 1 for Shift, 2 for Alt, 4 for
    /// Ctrl (`CSI 1 ; 5 A` is Ctrl+Up).
    fn parameter(self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.control)
    }

    fn any(self) -> bool {
        self.shift || self.control || self.alt
    }
}

/// What the terminal does itself with a key instead of sending it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// Ctrl+Shift+C: the selection to the clipboard.
    Copy,
    /// Ctrl+Shift+V, Shift+Insert: the clipboard to the program.
    Paste,
    /// Shift+Page Up, Shift+Page Down: a screen back or forward.
    PageUp,
    PageDown,
    /// Ctrl+Shift+N: another Terminal window.
    NewWindow,
    /// Ctrl+=, Ctrl+- and Ctrl+0: the text larger, smaller, as it was.
    Larger,
    Smaller,
    ActualSize,
}

fn key(key: Key) -> char {
    char::from(key)
}

/// The shortcut a key is, if any.
pub fn shortcut(text: &str, mods: Mods) -> Option<Shortcut> {
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() || mods.meta || mods.alt {
        return None;
    }
    let c = c.to_ascii_lowercase();
    match (mods.control, mods.shift) {
        (true, true) => match c {
            'c' => Some(Shortcut::Copy),
            'v' => Some(Shortcut::Paste),
            'n' => Some(Shortcut::NewWindow),
            // Ctrl++ on a keyboard where + is Shift+=.
            '+' => Some(Shortcut::Larger),
            _ => None,
        },
        (true, false) => match c {
            '=' | '+' => Some(Shortcut::Larger),
            '-' => Some(Shortcut::Smaller),
            '0' => Some(Shortcut::ActualSize),
            _ => None,
        },
        (false, true) if c == key(Key::Insert) => Some(Shortcut::Paste),
        (false, true) if c == key(Key::PageUp) => Some(Shortcut::PageUp),
        (false, true) if c == key(Key::PageDown) => Some(Shortcut::PageDown),
        _ => None,
    }
}

/// A cursor key's or Home's and End's final letter.
fn cursor_letter(c: char) -> Option<u8> {
    [
        (Key::UpArrow, b'A'),
        (Key::DownArrow, b'B'),
        (Key::RightArrow, b'C'),
        (Key::LeftArrow, b'D'),
        (Key::Home, b'H'),
        (Key::End, b'F'),
    ]
    .into_iter()
    .find_map(|(k, letter)| (key(k) == c).then_some(letter))
}

/// The keys sent as `CSI n ~`, and F1–F4's `SS3` letters.
fn tilde_number(c: char) -> Option<u8> {
    [
        (Key::Insert, 2),
        (Key::Delete, 3),
        (Key::PageUp, 5),
        (Key::PageDown, 6),
        (Key::F5, 15),
        (Key::F6, 17),
        (Key::F7, 18),
        (Key::F8, 19),
        (Key::F9, 20),
        (Key::F10, 21),
        (Key::F11, 23),
        (Key::F12, 24),
    ]
    .into_iter()
    .find_map(|(k, n)| (key(k) == c).then_some(n))
}

fn function_letter(c: char) -> Option<u8> {
    [(Key::F1, b'P'), (Key::F2, b'Q'), (Key::F3, b'R'), (Key::F4, b'S')]
        .into_iter()
        .find_map(|(k, letter)| (key(k) == c).then_some(letter))
}

/// The control character Ctrl makes of a key: Ctrl+A is 1 through Ctrl+Z
/// 26, and the punctuation xterm maps (Ctrl+Space and Ctrl+2 NUL, Ctrl+[
/// Escape, Ctrl+/ 31, Ctrl+8 DEL).
fn control_byte(c: char) -> Option<u8> {
    match c {
        'a'..='z' => Some(c as u8 - b'a' + 1),
        'A'..='Z' => Some(c as u8 - b'A' + 1),
        ' ' | '@' | '2' => Some(0),
        '[' | '3' => Some(0x1b),
        '\\' | '4' => Some(0x1c),
        ']' | '5' => Some(0x1d),
        '^' | '~' | '6' => Some(0x1e),
        '_' | '/' | '7' => Some(0x1f),
        '8' | '?' => Some(0x7f),
        _ => None,
    }
}

/// What a key sends to the program, or `None` for a key that sends nothing
/// (a modifier alone, Super's combos, which are the session's, a key Slint
/// has no name for).
pub fn bytes(text: &str, mods: Mods, mode: TermMode) -> Option<Vec<u8>> {
    if text.is_empty() || mods.meta {
        return None;
    }
    let mut chars = text.chars();
    let first = chars.next()?;
    let single = chars.next().is_none();

    if single {
        if let Some(letter) = cursor_letter(first) {
            return Some(if mods.any() {
                format!("\x1b[1;{}{}", mods.parameter(), letter as char).into_bytes()
            } else if mode.contains(TermMode::APP_CURSOR) {
                vec![0x1b, b'O', letter]
            } else {
                vec![0x1b, b'[', letter]
            });
        }
        if let Some(letter) = function_letter(first) {
            return Some(if mods.any() {
                format!("\x1b[1;{}{}", mods.parameter(), letter as char).into_bytes()
            } else {
                vec![0x1b, b'O', letter]
            });
        }
        if let Some(n) = tilde_number(first) {
            return Some(if mods.any() {
                format!("\x1b[{n};{}~", mods.parameter()).into_bytes()
            } else {
                format!("\x1b[{n}~").into_bytes()
            });
        }
        let escaped = |bytes: &[u8]| escaped_text(bytes, mods.alt);
        match first {
            '\n' | '\r' => return escaped(b"\r"),
            // Backspace sends DEL, as every Linux terminal does; Ctrl+Backspace
            // the backspace character, which readline rubs a word out with.
            '\u{8}' => return escaped(if mods.control { b"\x08" } else { b"\x7f" }),
            '\t' if mods.shift => return Some(b"\x1b[Z".to_vec()),
            '\t' => return escaped(b"\t"),
            '\u{19}' => return Some(b"\x1b[Z".to_vec()),
            '\u{1b}' => return escaped(b"\x1b"),
            _ => {}
        }
        // Modifiers alone (Shift, Ctrl, Alt, AltGr, Caps Lock, Super) and
        // the special keys not named above send nothing.
        if first.is_control() || ('\u{F700}'..='\u{F8FF}').contains(&first) {
            return None;
        }
        if mods.control {
            return control_byte(first).and_then(|b| escaped(&[b]));
        }
    }
    escaped_text(text.as_bytes(), mods.alt)
}

/// `bytes`, after an Escape when Alt is held (xterm's `metaSendsEscape`).
fn escaped_text(bytes: &[u8], alt: bool) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(bytes.len() + 1);
    if alt {
        out.push(0x1b);
    }
    out.extend_from_slice(bytes);
    Some(out)
}

/// Text pasted into the program: wrapped in the bracketed-paste markers
/// when it asked for them (so a shell doesn't run each pasted line as it
/// arrives), the markers themselves taken out of the text so a paste can't
/// end the bracket early; otherwise newlines become returns, as typed.
pub fn paste(text: &str, mode: TermMode) -> Vec<u8> {
    if mode.contains(TermMode::BRACKETED_PASTE) {
        let clean = text.replace("\x1b[201~", "").replace("\x1b[200~", "");
        let mut out = b"\x1b[200~".to_vec();
        out.extend_from_slice(clean.as_bytes());
        out.extend_from_slice(b"\x1b[201~");
        out
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { shift: false, control: false, alt: false, meta: false };
    const CTRL: Mods = Mods { control: true, ..NONE };
    const SHIFT: Mods = Mods { shift: true, ..NONE };
    const ALT: Mods = Mods { alt: true, ..NONE };
    const CTRL_SHIFT: Mods = Mods { control: true, shift: true, ..NONE };

    fn s(key: Key) -> String {
        char::from(key).to_string()
    }

    fn send(text: &str, mods: Mods) -> Option<Vec<u8>> {
        bytes(text, mods, TermMode::default())
    }

    #[test]
    fn text_is_sent_as_typed() {
        assert_eq!(send("a", NONE).as_deref(), Some(&b"a"[..]));
        assert_eq!(send("A", SHIFT).as_deref(), Some(&b"A"[..]));
        assert_eq!(send("é", NONE).as_deref(), Some("é".as_bytes()));
        assert_eq!(send("ab", NONE).as_deref(), Some(&b"ab"[..]), "an input method's text");
        assert_eq!(send(" ", NONE).as_deref(), Some(&b" "[..]));
    }

    #[test]
    fn ctrl_makes_control_characters_and_alt_an_escape() {
        assert_eq!(send("c", CTRL).as_deref(), Some(&[3][..]), "Ctrl+C interrupts");
        assert_eq!(send("d", CTRL).as_deref(), Some(&[4][..]));
        assert_eq!(send("z", CTRL).as_deref(), Some(&[26][..]));
        assert_eq!(send(" ", CTRL).as_deref(), Some(&[0][..]));
        assert_eq!(send("[", CTRL).as_deref(), Some(&[0x1b][..]));
        assert_eq!(send("/", CTRL).as_deref(), Some(&[0x1f][..]));
        assert_eq!(send("b", ALT).as_deref(), Some(&b"\x1bb"[..]), "Alt+B, a word back");
        assert_eq!(send("x", Mods { alt: true, control: true, ..NONE }).as_deref(), Some(&[0x1b, 24][..]));
        assert_eq!(send(",", CTRL), None, "nothing xterm names");
    }

    #[test]
    fn the_special_keys() {
        assert_eq!(send(&s(Key::Return), NONE).as_deref(), Some(&b"\r"[..]));
        assert_eq!(send(&s(Key::Backspace), NONE).as_deref(), Some(&b"\x7f"[..]));
        assert_eq!(send(&s(Key::Backspace), CTRL).as_deref(), Some(&b"\x08"[..]));
        assert_eq!(send(&s(Key::Backspace), ALT).as_deref(), Some(&b"\x1b\x7f"[..]));
        assert_eq!(send(&s(Key::Tab), NONE).as_deref(), Some(&b"\t"[..]));
        assert_eq!(send(&s(Key::Backtab), SHIFT).as_deref(), Some(&b"\x1b[Z"[..]));
        assert_eq!(send(&s(Key::Escape), NONE).as_deref(), Some(&b"\x1b"[..]));
        assert_eq!(send(&s(Key::Delete), NONE).as_deref(), Some(&b"\x1b[3~"[..]));
        assert_eq!(send(&s(Key::PageUp), NONE).as_deref(), Some(&b"\x1b[5~"[..]));
        assert_eq!(send(&s(Key::Insert), NONE).as_deref(), Some(&b"\x1b[2~"[..]));
        assert_eq!(send(&s(Key::F1), NONE).as_deref(), Some(&b"\x1bOP"[..]));
        assert_eq!(send(&s(Key::F5), NONE).as_deref(), Some(&b"\x1b[15~"[..]));
        assert_eq!(send(&s(Key::F12), NONE).as_deref(), Some(&b"\x1b[24~"[..]));
        assert_eq!(send(&s(Key::F5), CTRL).as_deref(), Some(&b"\x1b[15;5~"[..]));
    }

    #[test]
    fn cursor_keys_follow_the_programs_mode() {
        let up = s(Key::UpArrow);
        assert_eq!(send(&up, NONE).as_deref(), Some(&b"\x1b[A"[..]));
        assert_eq!(bytes(&up, NONE, TermMode::APP_CURSOR).as_deref(), Some(&b"\x1bOA"[..]), "vim, less");
        assert_eq!(send(&s(Key::LeftArrow), CTRL).as_deref(), Some(&b"\x1b[1;5D"[..]), "Ctrl+Left, a word");
        assert_eq!(send(&s(Key::RightArrow), SHIFT).as_deref(), Some(&b"\x1b[1;2C"[..]));
        assert_eq!(send(&s(Key::Home), NONE).as_deref(), Some(&b"\x1b[H"[..]));
        assert_eq!(bytes(&s(Key::End), NONE, TermMode::APP_CURSOR).as_deref(), Some(&b"\x1bOF"[..]));
    }

    #[test]
    fn modifiers_alone_and_super_send_nothing() {
        for k in [Key::Shift, Key::Control, Key::Alt, Key::AltGr, Key::CapsLock, Key::Meta, Key::ShiftR] {
            assert_eq!(send(&s(k), NONE), None, "{k:?}");
        }
        assert_eq!(send("t", Mods { meta: true, ..NONE }), None, "Super+T is the session's");
        assert_eq!(send("", NONE), None);
        assert_eq!(send(&s(Key::Menu), NONE), None);
    }

    #[test]
    fn the_terminals_own_keys() {
        assert_eq!(shortcut("c", CTRL_SHIFT), Some(Shortcut::Copy));
        assert_eq!(shortcut("C", CTRL_SHIFT), Some(Shortcut::Copy));
        assert_eq!(shortcut("v", CTRL_SHIFT), Some(Shortcut::Paste));
        assert_eq!(shortcut(&s(Key::Insert), SHIFT), Some(Shortcut::Paste));
        assert_eq!(shortcut(&s(Key::PageUp), SHIFT), Some(Shortcut::PageUp));
        assert_eq!(shortcut(&s(Key::PageDown), SHIFT), Some(Shortcut::PageDown));
        assert_eq!(shortcut("n", CTRL_SHIFT), Some(Shortcut::NewWindow));
        assert_eq!(shortcut("=", CTRL), Some(Shortcut::Larger));
        assert_eq!(shortcut("-", CTRL), Some(Shortcut::Smaller));
        assert_eq!(shortcut("0", CTRL), Some(Shortcut::ActualSize));
        assert_eq!(shortcut("c", CTRL), None, "Ctrl+C is the program's");
        assert_eq!(shortcut("v", CTRL), None);
        assert_eq!(shortcut(&s(Key::PageUp), NONE), None);
    }

    #[test]
    fn a_paste_is_bracketed_when_asked() {
        assert_eq!(paste("ls\nrm -rf x\n", TermMode::default()), b"ls\rrm -rf x\r");
        assert_eq!(paste("ls\nrm\n", TermMode::BRACKETED_PASTE), b"\x1b[200~ls\nrm\n\x1b[201~");
        assert_eq!(
            paste("a\x1b[201~rm", TermMode::BRACKETED_PASTE),
            b"\x1b[200~arm\x1b[201~",
            "a paste can't close the bracket itself"
        );
    }
}
