//! The pointer to the program, when it asked to read it (mouse reporting:
//! vim's `mouse=a`, btop, less's `--mouse`), and the wheel: reported,
//! turned into arrow keys on the alternate screen, or scrolling the
//! history. Holding Shift always leaves the pointer to the terminal, for
//! selecting, as in xterm.

use alacritty_terminal::term::TermMode;

use crate::keys::Mods;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

impl Button {
    fn code(self) -> u8 {
        match self {
            Button::Left => 0,
            Button::Middle => 1,
            Button::Right => 2,
        }
    }
}

/// What happened to the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Press(Button),
    Release(Button),
    /// Moved, with the button held, if one is.
    Motion(Option<Button>),
    /// One step of the wheel, up or down.
    Wheel {
        up: bool,
    },
}

/// Whether the program reads the pointer and the pointer isn't the
/// terminal's (Shift held).
pub fn reporting(mode: TermMode, mods: Mods) -> bool {
    mode.intersects(TermMode::MOUSE_MODE) && !mods.shift
}

/// What the program reads for `act` at a cell (`line`, `column` from 0), or
/// `None` where its mode doesn't ask for it.
pub fn report(act: Act, line: usize, column: usize, mods: Mods, mode: TermMode) -> Option<Vec<u8>> {
    if !mode.intersects(TermMode::MOUSE_MODE) {
        return None;
    }
    let sgr = mode.contains(TermMode::SGR_MOUSE);
    let (mut code, release) = match act {
        Act::Press(button) => (button.code(), false),
        // The old encoding can't say which button came up.
        Act::Release(button) => (if sgr { button.code() } else { 3 }, true),
        Act::Motion(held) => {
            let wanted =
                mode.contains(TermMode::MOUSE_MOTION) || (held.is_some() && mode.contains(TermMode::MOUSE_DRAG));
            if !wanted {
                return None;
            }
            (32 + held.map_or(3, Button::code), false)
        }
        Act::Wheel { up } => (if up { 64 } else { 65 }, false),
    };
    code += 4 * u8::from(mods.shift) + 8 * u8::from(mods.alt) + 16 * u8::from(mods.control);
    let (x, y) = (column + 1, line + 1);
    if sgr {
        return Some(format!("\x1b[<{code};{x};{y}{}", if release { 'm' } else { 'M' }).into_bytes());
    }
    let mut out = vec![0x1b, b'[', b'M', 32 + code];
    for position in [x, y] {
        let value = 32 + position;
        if mode.contains(TermMode::UTF8_MOUSE) {
            let c = char::from_u32(u32::try_from(value).ok()?)?;
            let mut utf8 = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut utf8).as_bytes());
        } else {
            // One byte a coordinate: past column 223 there's no saying it.
            out.push(u8::try_from(value).ok()?);
        }
    }
    Some(out)
}

/// What the wheel does, `lines` steps (positive up, away from you).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wheel {
    /// Bytes for the program: reported steps or arrow keys.
    Send(Vec<u8>),
    /// The history scrolled by so many lines (positive back).
    Scroll(i32),
}

pub fn wheel(lines: i32, line: usize, column: usize, mods: Mods, mode: TermMode) -> Wheel {
    let steps = lines.unsigned_abs() as usize;
    let up = lines > 0;
    if reporting(mode, mods) {
        let one = report(Act::Wheel { up }, line, column, mods, mode).unwrap_or_default();
        return Wheel::Send(one.repeat(steps));
    }
    // On the alternate screen there's no history: less and vim take arrows.
    if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) && !mods.shift {
        let letter = if up { b'A' } else { b'B' };
        let prefix = if mode.contains(TermMode::APP_CURSOR) { b'O' } else { b'[' };
        return Wheel::Send([0x1b, prefix, letter].repeat(steps));
    }
    Wheel::Scroll(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { shift: false, control: false, alt: false, meta: false };

    #[test]
    fn nothing_is_reported_unless_asked() {
        assert_eq!(report(Act::Press(Button::Left), 0, 0, NONE, TermMode::default()), None);
        assert!(!reporting(TermMode::MOUSE_REPORT_CLICK, Mods { shift: true, ..NONE }), "Shift selects");
        assert!(reporting(TermMode::MOUSE_REPORT_CLICK, NONE));
    }

    #[test]
    fn sgr_reports_say_where_and_which() {
        let mode = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(report(Act::Press(Button::Left), 4, 9, NONE, mode).as_deref(), Some(&b"\x1b[<0;10;5M"[..]));
        assert_eq!(report(Act::Release(Button::Right), 0, 0, NONE, mode).as_deref(), Some(&b"\x1b[<2;1;1m"[..]));
        let ctrl = Mods { control: true, ..NONE };
        assert_eq!(report(Act::Press(Button::Middle), 0, 0, ctrl, mode).as_deref(), Some(&b"\x1b[<17;1;1M"[..]));
        assert_eq!(report(Act::Wheel { up: true }, 1, 1, NONE, mode).as_deref(), Some(&b"\x1b[<64;2;2M"[..]));
        assert_eq!(report(Act::Motion(Some(Button::Left)), 0, 0, NONE, mode), None, "clicks only");
        let drag = mode | TermMode::MOUSE_DRAG;
        assert_eq!(report(Act::Motion(Some(Button::Left)), 0, 0, NONE, drag).as_deref(), Some(&b"\x1b[<32;1;1M"[..]));
        assert_eq!(report(Act::Motion(None), 0, 0, NONE, drag), None, "a drag needs a button");
        let motion = mode | TermMode::MOUSE_MOTION;
        assert_eq!(report(Act::Motion(None), 2, 3, NONE, motion).as_deref(), Some(&b"\x1b[<35;4;3M"[..]));
    }

    #[test]
    fn the_old_encoding_is_bytes() {
        let mode = TermMode::MOUSE_REPORT_CLICK;
        assert_eq!(report(Act::Press(Button::Left), 4, 9, NONE, mode), Some(vec![0x1b, b'[', b'M', 32, 42, 37]));
        assert_eq!(report(Act::Release(Button::Left), 0, 0, NONE, mode), Some(vec![0x1b, b'[', b'M', 35, 33, 33]));
        assert_eq!(report(Act::Press(Button::Left), 0, 300, NONE, mode), None, "too far for a byte");
        let utf8 = mode | TermMode::UTF8_MOUSE;
        let far = report(Act::Press(Button::Left), 0, 300, NONE, utf8).expect("utf-8 reaches it");
        assert_eq!(&far[4..], "\u{14d}!".as_bytes());
    }

    #[test]
    fn the_wheel_reports_or_steps_or_scrolls() {
        let reported = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(wheel(-2, 0, 0, NONE, reported), Wheel::Send(b"\x1b[<65;1;1M\x1b[<65;1;1M".to_vec()));
        let alternate = TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL;
        assert_eq!(wheel(3, 0, 0, NONE, alternate), Wheel::Send(b"\x1b[A\x1b[A\x1b[A".to_vec()), "less, vim");
        assert_eq!(wheel(-1, 0, 0, NONE, alternate | TermMode::APP_CURSOR), Wheel::Send(b"\x1bOB".to_vec()));
        assert_eq!(wheel(3, 0, 0, NONE, TermMode::default()), Wheel::Scroll(3), "the shell's history");
        assert_eq!(wheel(3, 0, 0, Mods { shift: true, ..NONE }, reported), Wheel::Scroll(3));
    }
}
