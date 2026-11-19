//! What colour a cell is painted: the theme's ground and ink for the
//! defaults, so a new theme moves them live, and the 16 ANSI colours carried
//! over from foot's `foot.ini` (the desktop's greys, with red, the one hue,
//! kept for alarms); the 256-colour cube and truecolour as programs ask.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

/// A cell's colour as the window paints it: the theme's own ([`Paint::Ink`],
/// [`Paint::Ground`]), followed live, nothing at all (the window's ground
/// shows through, so a see-through window stays see-through), or a colour of
/// its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// Nothing painted: the window's own ground. Only ever a background.
    Clear,
    /// `Theme.ink`.
    Ink,
    /// `Theme.ground`, solid.
    Ground,
    /// A colour the program named.
    Rgb(u8, u8, u8),
}

const fn rgb(hex: u32) -> Rgb {
    Rgb { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8 }
}

/// Black, red, green, yellow, blue, magenta, cyan, white, then the bright
/// eight: `regular0`–`7` and `bright0`–`7` of the foot.ini Terminal shipped
/// until [316]. Every colour is a grey between ground and ink except red,
/// which is the alarm (`Theme.alarm`).
pub const ANSI: [Rgb; 16] = [
    rgb(0x4a4a46),
    rgb(0xa9ff00),
    rgb(0xe9e9e3),
    rgb(0xc9c9c2),
    rgb(0xb3b3ac),
    rgb(0xa1a19a),
    rgb(0xd6d6cf),
    rgb(0xc9c9c2),
    rgb(0x8f8f88),
    rgb(0xa9ff00),
    rgb(0xffffff),
    rgb(0xe9e9e3),
    rgb(0xd6d6cf),
    rgb(0xc9c9c2),
    rgb(0xf2f2ee),
    rgb(0xffffff),
];

/// xterm's 256 colours past the first 16: a 6 × 6 × 6 cube (16–231), then a
/// ramp of 24 greys (232–255).
pub fn xterm(index: u8) -> Rgb {
    match index {
        0..=15 => ANSI[usize::from(index)],
        16..=231 => {
            let i = index - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            Rgb { r: level(i / 36), g: level(i / 6 % 6), b: level(i % 6) }
        }
        232..=255 => {
            let v = 8 + 10 * (index - 232);
            Rgb { r: v, g: v, b: v }
        }
    }
}

/// An indexed colour, with what a program set it to (OSC 4) first.
fn indexed(index: u8, colors: &Colors) -> Paint {
    let rgb = colors[usize::from(index)].unwrap_or_else(|| xterm(index));
    Paint::Rgb(rgb.r, rgb.g, rgb.b)
}

/// A named colour the theme owns (`Foreground`, `Background`), unless a
/// program set it (OSC 10, 11).
fn themed(named: NamedColor, colors: &Colors, theme: Paint) -> Paint {
    colors[named].map_or(theme, |rgb| Paint::Rgb(rgb.r, rgb.g, rgb.b))
}

/// A cell's text colour.
pub fn foreground(color: Color, colors: &Colors) -> Paint {
    match color {
        Color::Spec(rgb) => Paint::Rgb(rgb.r, rgb.g, rgb.b),
        Color::Indexed(index) => indexed(index, colors),
        Color::Named(named) => named_paint(named, colors, true),
    }
}

/// A cell's background: the window's own ground unless the cell has one.
pub fn background(color: Color, colors: &Colors) -> Paint {
    match color {
        Color::Spec(rgb) => Paint::Rgb(rgb.r, rgb.g, rgb.b),
        Color::Indexed(index) => indexed(index, colors),
        Color::Named(named) => named_paint(named, colors, false),
    }
}

fn named_paint(named: NamedColor, colors: &Colors, text: bool) -> Paint {
    let index = named as usize;
    if index < 16 {
        // `index < 16`, so it fits.
        return indexed(index as u8, colors);
    }
    match named {
        NamedColor::Background => themed(named, colors, if text { Paint::Ground } else { Paint::Clear }),
        // The dim ones are their plain colours: dimming is the cell's flag,
        // drawn as a fainter ink (`screen`).
        NamedColor::DimBlack => indexed(0, colors),
        NamedColor::DimRed => indexed(1, colors),
        NamedColor::DimGreen => indexed(2, colors),
        NamedColor::DimYellow => indexed(3, colors),
        NamedColor::DimBlue => indexed(4, colors),
        NamedColor::DimMagenta => indexed(5, colors),
        NamedColor::DimCyan => indexed(6, colors),
        NamedColor::DimWhite => indexed(7, colors),
        // Foreground, the cursor's, the bright and dim foregrounds: ink.
        _ => themed(NamedColor::Foreground, colors, Paint::Ink),
    }
}

/// A paint as the opposite side of the cell takes it (inverse video, SGR 7):
/// the window's own ground becomes the solid ground.
pub fn solid(paint: Paint) -> Paint {
    match paint {
        Paint::Clear => Paint::Ground,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sixteen_are_foots_greys_and_red_is_the_alarm() {
        let colors = Colors::default();
        assert_eq!(foreground(Color::Named(NamedColor::Red), &colors), Paint::Rgb(0xa9, 0xff, 0x00));
        assert_eq!(foreground(Color::Named(NamedColor::BrightRed), &colors), Paint::Rgb(0xa9, 0xff, 0x00));
        assert_eq!(foreground(Color::Named(NamedColor::Black), &colors), Paint::Rgb(0x4a, 0x4a, 0x46));
        assert_eq!(foreground(Color::Indexed(15), &colors), Paint::Rgb(0xff, 0xff, 0xff));
        for (i, colour) in ANSI.iter().enumerate() {
            let grey = colour.r == colour.g && colour.g.abs_diff(colour.b) <= 7;
            assert!(grey || i == 1 || i == 9, "colour {i} is a grey");
        }
    }

    #[test]
    fn the_defaults_are_the_themes() {
        let colors = Colors::default();
        assert_eq!(foreground(Color::Named(NamedColor::Foreground), &colors), Paint::Ink);
        assert_eq!(background(Color::Named(NamedColor::Background), &colors), Paint::Clear);
        assert_eq!(foreground(Color::Named(NamedColor::Background), &colors), Paint::Ground, "text in the ground");
        assert_eq!(solid(Paint::Clear), Paint::Ground);
    }

    #[test]
    fn a_program_can_set_them() {
        let mut colors = Colors::default();
        colors[NamedColor::Background] = Some(rgb(0x102030));
        colors[3] = Some(rgb(0x010203));
        assert_eq!(background(Color::Named(NamedColor::Background), &colors), Paint::Rgb(0x10, 0x20, 0x30));
        assert_eq!(foreground(Color::Indexed(3), &colors), Paint::Rgb(1, 2, 3));
    }

    #[test]
    fn the_256_cube_ramp_and_truecolour() {
        let colors = Colors::default();
        assert_eq!(xterm(16), rgb(0x000000));
        assert_eq!(xterm(196), rgb(0xff0000));
        assert_eq!(xterm(231), rgb(0xffffff));
        assert_eq!(xterm(67), rgb(0x5f87af));
        assert_eq!(xterm(232), rgb(0x080808));
        assert_eq!(xterm(255), rgb(0xeeeeee));
        assert_eq!(foreground(Color::Indexed(196), &colors), Paint::Rgb(255, 0, 0));
        assert_eq!(foreground(Color::Spec(rgb(0x123456)), &colors), Paint::Rgb(0x12, 0x34, 0x56));
        assert_eq!(background(Color::Spec(rgb(0x123456)), &colors), Paint::Rgb(0x12, 0x34, 0x56));
    }
}
