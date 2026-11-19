//! The grid as the window draws it: each line of the screen a list of runs,
//! neighbouring cells with one look joined into one piece of text, so a line
//! is a handful of Slint elements and not one per cell (`apps/terminal.md`,
//! "Drawing the grid"). Pure: from a `Term` to plain data, tested headless;
//! `main` turns a line that changed into the window's model.

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::CursorShape;

use crate::palette::{self, Paint};

/// How a run of cells looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub fg: Paint,
    pub bg: Paint,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub dim: bool,
}

/// Neighbouring cells of one look, as one piece of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The first cell's column.
    pub column: usize,
    /// How many cells it covers (a wide character is two).
    pub cells: usize,
    pub text: String,
    pub look: Look,
}

/// The cursor where the runs don't draw it: as a bar, a line under the cell,
/// or a box while the window hasn't the keyboard. A block cursor in a
/// focused window is the cell drawn inverted, in the runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    None,
    Beam,
    Underline,
    Hollow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub line: usize,
    pub column: usize,
    pub mark: Mark,
}

/// The screen as drawn: one list of runs per line, top first, and the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub lines: Vec<Vec<Run>>,
    pub cursor: Cursor,
}

/// The selection and the cursor, inverted as a Zyme text field's selection
/// is: ground on ink (foot.ini's `selection-*` and `[cursor] color`).
const INVERTED: (Paint, Paint) = (Paint::Ground, Paint::Ink);

/// Whether a character is drawn by the embedded JetBrains Mono, so it can
/// share a run with its neighbours: Latin, Greek and Cyrillic, the
/// punctuation, arrows, maths, box drawing, blocks and shapes, and the
/// private-use glyphs powerline prompts use. Anything else comes from a
/// fallback font whose advance needn't be a cell's, so it gets a run of its
/// own and can't push the rest of the line out of its columns. Braille
/// (U+2800–28FF, btop's graphs) is not in JetBrains Mono.
fn in_mono(c: char) -> bool {
    matches!(c,
        '\u{0020}'..='\u{04FF}'
        | '\u{1E00}'..='\u{1EFF}'
        | '\u{2000}'..='\u{27FF}'
        | '\u{2900}'..='\u{2BFF}'
        | '\u{E000}'..='\u{E0FF}')
}

/// The screen of `term` as drawn, `focused` saying whether the window has
/// the keyboard (a block cursor is hollow without it).
pub fn frame<T: EventListener>(term: &Term<T>, focused: bool) -> Frame {
    let content = term.renderable_content();
    let offset = content.display_offset;
    let selection = content.selection;
    let colors = content.colors;
    let screen_lines = term.screen_lines();
    let columns = term.columns();

    // The cursor's line on screen, if it's on screen (scrolled back, it may
    // not be).
    let cursor_point = content.cursor.point;
    let cursor_line = usize::try_from(cursor_point.line.0 + offset as i32).ok().filter(|&line| line < screen_lines);
    let (block, mark) = match content.cursor.shape {
        CursorShape::Hidden => (false, Mark::None),
        CursorShape::Block if focused => (true, Mark::None),
        CursorShape::Block | CursorShape::HollowBlock => (false, Mark::Hollow),
        CursorShape::Beam => (false, Mark::Beam),
        CursorShape::Underline => (false, Mark::Underline),
    };
    let cursor = Cursor {
        line: cursor_line.unwrap_or(0),
        column: cursor_point.column.0,
        mark: if cursor_line.is_some() { mark } else { Mark::None },
    };

    let grid = term.grid();
    let mut lines = Vec::with_capacity(screen_lines);
    for screen_line in 0..screen_lines {
        let line = Line(screen_line as i32 - offset as i32);
        let row = &grid[line];
        let mut runs: Vec<Run> = Vec::new();
        for column in 0..columns {
            let cell = &row[Column(column)];
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            let point = Point::new(line, Column(column));
            let mut look = look_of(cell, colors);
            if selection.is_some_and(|range| range.contains(point))
                || (block && cursor_line == Some(screen_line) && cursor_point.column.0 == column)
            {
                (look.fg, look.bg) = INVERTED;
            }
            let c = if cell.flags.intersects(Flags::HIDDEN | Flags::LEADING_WIDE_CHAR_SPACER) { ' ' } else { cell.c };
            let cells = if cell.flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
            let joins = cells == 1 && in_mono(c);
            match runs.last_mut() {
                Some(run) if joins && run.look == look && run.column + run.cells == column && run_joins(run) => {
                    run.text.push(c);
                    run.cells += 1;
                }
                _ => runs.push(Run { column, cells, text: c.to_string(), look }),
            }
            if let (Some(run), Some(marks)) = (runs.last_mut(), cell.zerowidth()) {
                run.text.extend(marks);
            }
        }
        runs.retain_mut(|run| !trim(run));
        lines.push(runs);
    }
    Frame { lines, cursor }
}

/// Whether a run can take more cells: not if it is a lone fallback glyph.
fn run_joins(run: &Run) -> bool {
    run.cells == run.text.chars().count() && run.text.chars().all(in_mono)
}

fn look_of(cell: &Cell, colors: &alacritty_terminal::term::color::Colors) -> Look {
    let flags = cell.flags;
    let mut fg = palette::foreground(cell.fg, colors);
    let mut bg = palette::background(cell.bg, colors);
    if flags.contains(Flags::INVERSE) {
        (fg, bg) = (palette::solid(bg), fg);
    }
    Look {
        fg,
        bg,
        bold: flags.contains(Flags::BOLD),
        italic: flags.contains(Flags::ITALIC),
        underline: flags.intersects(Flags::ALL_UNDERLINES),
        strike: flags.contains(Flags::STRIKEOUT),
        dim: flags.contains(Flags::DIM),
    }
}

/// Drops the spaces at a run's end where they'd draw nothing (no
/// background, no line through or under them); true when nothing is left,
/// so a blank stretch of screen costs no element at all.
fn trim(run: &mut Run) -> bool {
    if run.look.bg != Paint::Clear || run.look.underline || run.look.strike {
        return false;
    }
    let kept = run.text.trim_end_matches(' ').len();
    let dropped = run.text.len() - kept;
    run.text.truncate(kept);
    run.cells -= dropped;
    run.text.is_empty()
}

/// How many columns and lines fit in `width` × `height` with cells of
/// `cell_width` × `cell_height`, at least 2 × 1 so the emulator always has
/// a grid. Partial cells at the right and bottom are left as margin.
pub fn fit(width: f32, height: f32, cell_width: f32, cell_height: f32) -> (usize, usize) {
    let count = |room: f32, cell: f32, least: usize| {
        if cell > 0.0 && room.is_finite() && room > 0.0 { ((room / cell).floor() as usize).max(least) } else { least }
    };
    (count(width, cell_width, 2), count(height, cell_height, 1))
}

/// The cell under a point in the grid's own coordinates, clamped to the
/// grid, and whether the point is in the cell's right half (a selection
/// that starts there leaves the cell out).
pub fn cell_at(
    x: f32,
    y: f32,
    cell_width: f32,
    cell_height: f32,
    columns: usize,
    lines: usize,
) -> (usize, usize, bool) {
    let index = |at: f32, cell: f32, count: usize| {
        if cell > 0.0 && at > 0.0 { ((at / cell) as usize).min(count.saturating_sub(1)) } else { 0 }
    };
    let column = index(x, cell_width, columns);
    let line = index(y, cell_height, lines);
    let right = cell_width > 0.0 && x - column as f32 * cell_width > cell_width / 2.0;
    (line, column, right)
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::index::Side;
    use alacritty_terminal::selection::{Selection, SelectionType};
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::term::{Config, TermMode};
    use alacritty_terminal::vte::ansi::Processor;

    use super::*;

    fn term(columns: usize, lines: usize, bytes: &[u8]) -> Term<VoidListener> {
        let mut term = Term::new(Config::default(), &TermSize::new(columns, lines), VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, bytes);
        term
    }

    fn texts(frame: &Frame, line: usize) -> Vec<&str> {
        frame.lines[line].iter().map(|run| run.text.as_str()).collect()
    }

    #[test]
    fn plain_text_is_one_run_a_line_and_blanks_cost_nothing() {
        let frame = frame(&term(20, 3, b"hello world\r\n\r\nlast"), false);
        assert_eq!(texts(&frame, 0), ["hello world"]);
        assert!(frame.lines[1].is_empty(), "a blank line is no runs");
        assert_eq!(frame.lines[2][0].column, 0);
        assert_eq!(frame.lines[2][0].cells, 4);
        assert_eq!(frame.lines[0][0].look.fg, Paint::Ink);
        assert_eq!(frame.lines[0][0].look.bg, Paint::Clear);
    }

    #[test]
    fn colours_and_styles_split_runs() {
        // "a", red bold "b", 256-colour "c" on truecolour, inverse "d".
        let frame = frame(&term(20, 1, b"a\x1b[1;31mb\x1b[0;38;5;196;48;2;1;2;3mc\x1b[0;7md\x1b[0m"), false);
        let runs = &frame.lines[0];
        assert_eq!(texts(&frame, 0), ["a", "b", "c", "d"]);
        assert!(runs[1].look.bold);
        assert_eq!(runs[1].look.fg, Paint::Rgb(0xa9, 0xff, 0x00), "red is the alarm");
        assert_eq!(runs[2].look.fg, Paint::Rgb(255, 0, 0));
        assert_eq!(runs[2].look.bg, Paint::Rgb(1, 2, 3));
        assert_eq!((runs[3].look.fg, runs[3].look.bg), (Paint::Ground, Paint::Ink), "inverse video");
        assert_eq!(runs.iter().map(|r| r.column).collect::<Vec<_>>(), [0, 1, 2, 3]);
    }

    #[test]
    fn a_background_keeps_its_spaces() {
        let frame = frame(&term(10, 1, b"\x1b[44m   \x1b[0m  "), false);
        assert_eq!(texts(&frame, 0), ["   "]);
        assert_eq!(frame.lines[0][0].cells, 3);
    }

    #[test]
    fn wide_and_fallback_characters_stand_alone() {
        // A wide CJK character, then braille (a fallback font's), then text.
        let frame = frame(&term(20, 1, "a漢b⣿⣿c".as_bytes()), false);
        assert_eq!(texts(&frame, 0), ["a", "漢", "b", "⣿", "⣿", "c"]);
        let columns: Vec<_> = frame.lines[0].iter().map(|r| (r.column, r.cells)).collect();
        assert_eq!(columns, [(0, 1), (1, 2), (3, 1), (4, 1), (5, 1), (6, 1)]);
        // Box drawing is JetBrains Mono's own, so it joins.
        let frame = super::frame(&term(10, 1, "┌──┐".as_bytes()), false);
        assert_eq!(texts(&frame, 0), ["┌──┐"]);
    }

    #[test]
    fn the_cursor_is_an_inverted_cell_or_a_mark() {
        let t = term(10, 2, b"ab");
        let focused = frame(&t, true);
        assert_eq!(texts(&focused, 0), ["ab", " "], "the cell under the cursor, inverted");
        assert_eq!((focused.lines[0][1].look.fg, focused.lines[0][1].look.bg), INVERTED);
        assert_eq!(focused.cursor, Cursor { line: 0, column: 2, mark: Mark::None });
        let away = frame(&t, false);
        assert_eq!(texts(&away, 0), ["ab"]);
        assert_eq!(away.cursor.mark, Mark::Hollow, "a box without the keyboard");
        // A program asks for a bar (DECSCUSR 6), as vim's insert mode does.
        let beam = frame(&term(10, 2, b"ab\x1b[6 q"), true);
        assert_eq!(beam.cursor.mark, Mark::Beam);
        // Hidden (DECTCEM off), as btop and less hide it.
        let hidden = frame(&term(10, 2, b"ab\x1b[?25l"), true);
        assert_eq!(texts(&hidden, 0), ["ab"]);
        assert_eq!(hidden.cursor.mark, Mark::None);
    }

    #[test]
    fn the_alternate_screen_comes_and_goes() {
        let mut t = term(10, 2, b"shell");
        let mut parser: Processor = Processor::new();
        parser.advance(&mut t, b"\x1b[?1049h\x1b[Hvim");
        assert!(t.mode().contains(TermMode::ALT_SCREEN));
        assert_eq!(texts(&frame(&t, false), 0), ["vim"]);
        parser.advance(&mut t, b"\x1b[?1049l");
        assert_eq!(texts(&frame(&t, false), 0), ["shell"], "the shell's screen back as it was");
    }

    #[test]
    fn scrolled_back_shows_the_history() {
        let mut t = term(10, 2, b"one\r\ntwo\r\nthree\r\nfour");
        assert_eq!(texts(&frame(&t, false), 0), ["three"]);
        t.scroll_display(alacritty_terminal::grid::Scroll::Delta(2));
        let back = frame(&t, true);
        assert_eq!(texts(&back, 0), ["one"]);
        assert_eq!(texts(&back, 1), ["two"]);
        assert_eq!(back.cursor.mark, Mark::None, "the cursor is off screen");
    }

    #[test]
    fn a_selection_is_inverted_and_copies_its_text() {
        let mut t = term(20, 2, b"hello world\r\nsecond line");
        let mut selection = Selection::new(SelectionType::Simple, Point::new(Line(0), Column(6)), Side::Left);
        selection.update(Point::new(Line(1), Column(5)), Side::Right);
        t.selection = Some(selection);
        let f = frame(&t, false);
        assert_eq!(
            texts(&f, 0),
            ["hello", "world         "],
            "the space before is blank screen, the rest of the line selected"
        );
        assert_eq!((f.lines[0][1].look.fg, f.lines[0][1].look.bg), INVERTED);
        assert_eq!(texts(&f, 1), ["second", " line"]);
        assert_eq!(t.selection_to_string().as_deref(), Some("world\nsecond"));
        // A double-click's word.
        t.selection = Some(Selection::new(SelectionType::Semantic, Point::new(Line(1), Column(8)), Side::Left));
        assert_eq!(t.selection_to_string().as_deref(), Some("line"));
    }

    #[test]
    fn the_grid_fits_the_room() {
        assert_eq!(fit(840.0, 510.0, 8.4, 17.0), (100, 30));
        assert_eq!(fit(845.0, 515.0, 8.4, 17.0), (100, 30), "partial cells are margin");
        assert_eq!(fit(0.0, 0.0, 8.4, 17.0), (2, 1), "never less than 2 × 1");
        assert_eq!(fit(100.0, 100.0, 0.0, 0.0), (2, 1), "before the font is measured");
        assert_eq!(fit(f32::INFINITY, 10.0, 8.0, 10.0), (2, 1));
    }

    #[test]
    fn a_point_finds_its_cell() {
        assert_eq!(cell_at(0.0, 0.0, 8.0, 16.0, 80, 24), (0, 0, false));
        assert_eq!(cell_at(13.0, 17.0, 8.0, 16.0, 80, 24), (1, 1, true));
        assert_eq!(cell_at(11.0, 17.0, 8.0, 16.0, 80, 24), (1, 1, false));
        assert_eq!(cell_at(-5.0, -5.0, 8.0, 16.0, 80, 24), (0, 0, false), "clamped above and left");
        assert_eq!(cell_at(9999.0, 9999.0, 8.0, 16.0, 80, 24), (23, 79, true), "and below and right");
    }
}
