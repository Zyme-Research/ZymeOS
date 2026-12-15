//! Gallery's menu and its Quality and Space submenus ([383], [529]), drawn in the
//! overlay in the design system's menu look (`ZMenu` and `MenuPanel` in
//! `crates/zyme-app/ui/controls.slint`): a panel of the ground with the
//! look's edge and corner and a shadow, 26px rows of Inter 12px ink with the
//! key in 11px mono muted on the right, ✓ on a switch that is on, ▸ on an
//! item that opens a submenu, 9px separators; the row under the pointer
//! washed under Original and ringed in ink under Tight bevel.
//!
//! There is one menu, and Escape opens it ([529], [536]): at the crosshair,
//! letting the pointer go (`window.rs`), from looking around or with the
//! pointer already free. It flips where it would leave the window, and
//! closes on a choice, Escape again or a press outside it, which takes the
//! pointer back. A right-click opens nothing (`State::after`).
//!
//! Exhibitions ([534]): over your own room it offers Save exhibition… and
//! Open exhibition…; during a visit, Space ▸ and Save give way to Leave
//! exhibition, and the exhibition's description heads the menu, wrapped in
//! Inter 12px ink above a separator (its `note`).

use gallery_core::Space;
use zyme_settings::gallery::Quality;
use zyme_settings::theme::Look;

use crate::atlas::{Face, Fonts, TextStyle};
use crate::paint::Painter;
use crate::palette::Palette;

/// What a menu item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Take the pointer and look around.
    Look,
    /// F3's frame times, on or off.
    FrameTimes,
    /// Choose a Quality level (written to settings.json's `gallery` area,
    /// where Gallery keeps it).
    Quality(Quality),
    /// Go to a space ([532]).
    Space(Space),
    /// Save the space's hanging as a `.gal`, asking for a description
    /// ([534]).
    SaveExhibition,
    /// Choose a `.gal` and visit it ([534]).
    OpenExhibition,
    /// Back to your own room, as it was ([534]).
    LeaveExhibition,
    Close,
}

/// One line of a menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub label: &'static str,
    pub shortcut: &'static str,
    pub action: Option<Action>,
    pub checked: bool,
    /// The submenu it opens, if any.
    pub submenu: Vec<Item>,
}

impl Item {
    fn new(label: &'static str, shortcut: &'static str, action: Action) -> Item {
        Item {
            label,
            shortcut,
            action: Some(action),
            checked: false,
            submenu: Vec::new(),
        }
    }

    fn separator() -> Item {
        Item {
            label: "",
            shortcut: "",
            action: None,
            checked: false,
            submenu: Vec::new(),
        }
    }

    fn is_separator(&self) -> bool {
        self.action.is_none() && self.submenu.is_empty()
    }
}

/// The spaces Space ▸ lists ([532]): the room and the skylit hall.
pub const SPACES: [Space; 2] = Space::ALL;

/// Gallery's menu: look around, the frame times, Quality's levels, the
/// spaces (`space` the one shown), saving and opening an exhibition, close.
/// `visiting` an exhibition ([534]), the spaces and saving give way to
/// leaving it: a visit keeps the space it was saved in.
pub fn items(frame_times: bool, quality: Quality, space: Space, visiting: bool) -> Vec<Item> {
    let levels = Quality::ALL
        .iter()
        .map(|&level| Item {
            checked: level == quality,
            ..Item::new(level_name(level), "", Action::Quality(level))
        })
        .collect();
    let spaces = SPACES
        .iter()
        .map(|&each| Item {
            checked: each == space,
            ..Item::new(each.name(), "", Action::Space(each))
        })
        .collect();
    let mut items = vec![
        Item::new("Look around", "Click", Action::Look),
        Item {
            checked: frame_times,
            ..Item::new("Frame times", "F3", Action::FrameTimes)
        },
        Item {
            action: None,
            submenu: levels,
            ..Item::new("Quality", "", Action::Look)
        },
    ];
    if visiting {
        items.extend([
            Item::separator(),
            Item::new("Open exhibition…", "", Action::OpenExhibition),
            Item::new("Leave exhibition", "", Action::LeaveExhibition),
        ]);
    } else {
        items.extend([
            Item {
                action: None,
                submenu: spaces,
                ..Item::new("Space", "", Action::Look)
            },
            Item::separator(),
            Item::new("Save exhibition…", "", Action::SaveExhibition),
            Item::new("Open exhibition…", "", Action::OpenExhibition),
        ]);
    }
    items.extend([
        Item::separator(),
        Item::new("Close", "Alt+F4", Action::Close),
    ]);
    items
}

fn level_name(quality: Quality) -> &'static str {
    match quality {
        Quality::Auto => "Auto",
        Quality::High => "High",
        Quality::Medium => "Medium",
        Quality::Low => "Low",
    }
}

/// An open menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    /// Where it was opened, window pixels.
    pub at: (f32, f32),
    pub items: Vec<Item>,
    pub highlight: Option<usize>,
    /// The item whose submenu is open, and the line under the pointer in it.
    pub sub: Option<usize>,
    pub sub_highlight: Option<usize>,
    /// Text heading the menu, above its items: a visited exhibition's
    /// description ([534]).
    pub note: Option<String>,
}

/// A panel's rectangle and its rows', window pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub rect: [f32; 4],
    pub rows: Vec<[f32; 4]>,
    /// The note's lines, each with its row, and the separator under them.
    pub note: Vec<(String, [f32; 4])>,
    pub note_rule: Option<[f32; 4]>,
}

/// Where the open menu's panels lie.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub panel: Panel,
    pub sub: Option<Panel>,
}

/// What a press or the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    Row(usize),
    SubRow(usize),
    /// The panels' padding or a separator: inside, but nothing.
    Panel,
    Outside,
}

const ROW: f32 = 26.0;
const SEPARATOR: f32 = 9.0;
const PAD: f32 = 4.0;
const MIN_WIDTH: f32 = 176.0;
const MIN_SUB_WIDTH: f32 = 160.0;
/// The note's widest line, its line height and the most lines it shows.
const NOTE_WIDTH: f32 = 280.0;
const NOTE_LINE: f32 = 17.0;
const NOTE_LINES: usize = 10;

fn label_style(scale: f32) -> TextStyle {
    TextStyle::new(Face::Sans, 12.0 * scale)
}

fn key_style(scale: f32) -> TextStyle {
    TextStyle::new(Face::Mono, 11.0 * scale)
}

fn arrow_style(scale: f32) -> TextStyle {
    TextStyle::new(Face::Mono, 12.0 * scale)
}

/// A panel's size for `items`, and its rows' offsets from its top.
fn measure(
    fonts: &Fonts,
    items: &[Item],
    scale: f32,
    min_width: f32,
) -> (f32, f32, Vec<(f32, f32)>) {
    let px = |v: f32| (v * scale).round();
    let mut width: f32 = 0.0;
    let mut y = px(PAD);
    let mut rows = Vec::with_capacity(items.len());
    for item in items {
        let height = px(if item.is_separator() { SEPARATOR } else { ROW });
        rows.push((y, y + height));
        y += height;
        let key = if item.submenu.is_empty() {
            item.shortcut
        } else {
            "▸"
        };
        let key_width = if item.submenu.is_empty() {
            crate::atlas::width(fonts, key_style(scale), key)
        } else {
            crate::atlas::width(fonts, arrow_style(scale), key)
        };
        let check = if item.checked {
            crate::atlas::width(fonts, label_style(scale), "✓") + px(24.0)
        } else {
            0.0
        };
        let line = px(10.0)
            + crate::atlas::width(fonts, label_style(scale), item.label)
            + px(24.0)
            + check
            + key_width
            + px(10.0);
        width = width.max(line);
    }
    let width = (width + 2.0 * px(PAD)).max(px(min_width)).ceil();
    (width, y + px(PAD), rows)
}

impl Menu {
    pub fn open(at: (f32, f32), items: Vec<Item>) -> Menu {
        Menu {
            at,
            items,
            highlight: None,
            sub: None,
            sub_highlight: None,
            note: None,
        }
    }

    /// The menu headed by `note`, when there is one that isn't blank.
    pub fn with_note(mut self, note: Option<&str>) -> Menu {
        self.note = note
            .map(str::trim)
            .filter(|note| !note.is_empty())
            .map(str::to_owned);
        self
    }

    /// The panels in a `width` × `height` window.
    pub fn layout(&self, fonts: &Fonts, scale: f32, width: f32, height: f32) -> Layout {
        let px = |v: f32| (v * scale).round();
        let (mut w, mut h, mut rows) = measure(fonts, &self.items, scale, MIN_WIDTH);
        // The note above the items: lines no wider than NOTE_WIDTH (the
        // panel widening to take them), at most NOTE_LINES, then a rule.
        let style = label_style(scale);
        let lines = self.note.as_deref().map_or_else(Vec::new, |note| {
            crate::atlas::wrap(fonts, style, note, px(NOTE_WIDTH), NOTE_LINES)
        });
        let line = px(NOTE_LINE);
        let note_height = if lines.is_empty() {
            0.0
        } else {
            let widest = lines
                .iter()
                .map(|text| crate::atlas::width(fonts, style, text))
                .fold(0.0, f32::max);
            w = w.max((widest + px(20.0) + 2.0 * px(PAD)).ceil());
            px(6.0) + line * lines.len() as f32 + px(6.0) + px(SEPARATOR)
        };
        for row in &mut rows {
            row.0 += note_height;
            row.1 += note_height;
        }
        h += note_height;
        // At the pointer, flipped where it would leave the window, pinned
        // inside a window smaller still.
        let (ax, ay) = self.at;
        let x = if ax + w > width { ax - w } else { ax }.clamp(0.0, (width - w).max(0.0));
        let y = if ay + h > height { ay - h } else { ay }.clamp(0.0, (height - h).max(0.0));
        let top = y + px(PAD) + px(6.0);
        let panel = Panel {
            rect: [x, y, x + w, y + h],
            rows: rows
                .iter()
                .map(|&(top, bottom)| [x, y + top, x + w, y + bottom])
                .collect(),
            note: lines
                .into_iter()
                .enumerate()
                .map(|(index, text)| {
                    let y0 = top + line * index as f32;
                    (text, [x, y0, x + w, y0 + line])
                })
                .collect(),
            note_rule: (note_height > 0.0).then(|| {
                let y0 = y + px(PAD) + note_height - px(SEPARATOR);
                [x, y0, x + w, y0 + px(SEPARATOR)]
            }),
        };
        let sub = self.sub.and_then(|index| {
            let item = self.items.get(index)?;
            let row = panel.rows.get(index)?;
            let (sw, sh, sub_rows) = measure(fonts, &item.submenu, scale, MIN_SUB_WIDTH);
            let gap = (4.0 * scale).round();
            let sx = if width - panel.rect[2] >= sw {
                panel.rect[2] + gap
            } else {
                panel.rect[0] - gap - sw
            };
            let sy = (row[1] - gap).min(height - sh).max(0.0);
            Some(Panel {
                rect: [sx, sy, sx + sw, sy + sh],
                rows: sub_rows
                    .iter()
                    .map(|&(top, bottom)| [sx, sy + top, sx + sw, sy + bottom])
                    .collect(),
                note: Vec::new(),
                note_rule: None,
            })
        });
        Layout { panel, sub }
    }

    /// What `(x, y)` is over.
    pub fn over(&self, layout: &Layout, x: f32, y: f32) -> Over {
        let inside = |r: &[f32; 4]| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        if let Some(sub) = &layout.sub
            && inside(&sub.rect)
        {
            return sub
                .rows
                .iter()
                .position(inside)
                .map_or(Over::Panel, Over::SubRow);
        }
        if inside(&layout.panel.rect) {
            return layout
                .panel
                .rows
                .iter()
                .position(inside)
                .map_or(Over::Panel, Over::Row);
        }
        Over::Outside
    }

    /// The pointer moved over `over`: highlight it, and open or close the
    /// submenu as `MenuPanel` does. Returns whether anything changed.
    pub fn hover(&mut self, over: Over) -> bool {
        let before = (self.highlight, self.sub, self.sub_highlight);
        match over {
            Over::Row(index) if !self.items[index].is_separator() => {
                self.highlight = Some(index);
                if self.items[index].submenu.is_empty() {
                    self.sub = None;
                    self.sub_highlight = None;
                } else if self.sub != Some(index) {
                    self.sub = Some(index);
                    self.sub_highlight = None;
                }
            }
            Over::SubRow(index) => self.sub_highlight = Some(index),
            Over::Row(_) | Over::Panel => self.sub_highlight = None,
            Over::Outside => {
                // Leaving for nowhere keeps an open submenu's item lit.
                if self.sub.is_none() {
                    self.highlight = None;
                }
                self.sub_highlight = None;
            }
        }
        before != (self.highlight, self.sub, self.sub_highlight)
    }

    /// A press on `over`: the action chosen, if any. A press on an item
    /// with a submenu opens it.
    pub fn press(&mut self, over: Over) -> Option<Action> {
        match over {
            Over::Row(index) => {
                let item = self.items.get(index)?;
                if !item.submenu.is_empty() {
                    self.highlight = Some(index);
                    self.sub = Some(index);
                    return None;
                }
                item.action
            }
            Over::SubRow(index) => {
                let sub = self.items.get(self.sub?)?;
                sub.submenu.get(index)?.action
            }
            Over::Panel | Over::Outside => None,
        }
    }

    pub fn paint(
        &self,
        painter: &mut Painter<'_>,
        look: Look,
        palette: &Palette,
        width: f32,
        height: f32,
    ) {
        let layout = self.layout(painter.fonts, painter.scale, width, height);
        paint_panel(
            painter,
            look,
            palette,
            &layout.panel,
            &self.items,
            self.highlight,
        );
        if let (Some(sub), Some(index)) = (&layout.sub, self.sub)
            && let Some(item) = self.items.get(index)
        {
            paint_panel(
                painter,
                look,
                palette,
                sub,
                &item.submenu,
                self.sub_highlight,
            );
        }
    }
}

fn paint_panel(
    painter: &mut Painter<'_>,
    look: Look,
    p: &Palette,
    panel: &Panel,
    items: &[Item],
    highlight: Option<usize>,
) {
    let scale = painter.scale;
    let px = |v: f32| (v * scale).round();
    let bevel = look.bevel();
    let radius = if bevel { 3.0 } else { 0.0 };
    let edge = if bevel { p.outline } else { p.line };
    painter.shadow(panel.rect, 16.0, p.scrim);
    painter.rounded(panel.rect, radius, &Painter::flat(p.ground));
    painter.rounded_border(panel.rect, radius, edge);
    for (text, [x0, y0, _, y1]) in &panel.note {
        let style = label_style(scale);
        let baseline = painter.centre_line(style, *y0, *y1);
        painter.text(style, text, x0 + px(14.0), baseline, p.ink);
    }
    if let Some([x0, y0, x1, y1]) = panel.note_rule {
        let w = painter.hairline();
        let y = y0 + ((y1 - y0 - w) / 2.0).round();
        painter.rect(x0 + px(4.0), y, x1 - px(4.0), y + w, edge);
    }
    for (index, (item, row)) in items.iter().zip(&panel.rows).enumerate() {
        let [x0, y0, x1, y1] = *row;
        let (x0, x1) = (x0 + px(4.0), x1 - px(4.0));
        if item.is_separator() {
            let w = painter.hairline();
            let y = y0 + ((y1 - y0 - w) / 2.0).round();
            painter.rect(x0, y, x1, y + w, edge);
            continue;
        }
        if highlight == Some(index) {
            if bevel {
                painter.rounded_border([x0, y0, x1, y1], radius, p.ink);
            } else {
                painter.rect(x0, y0, x1, y1, p.wash);
            }
        }
        let label = label_style(scale);
        let baseline = painter.centre_line(label, y0, y1);
        painter.text(label, item.label, x0 + px(10.0), baseline, p.ink);
        let right = x1 - px(10.0);
        let key_left = if item.submenu.is_empty() {
            let style = key_style(scale);
            let w = painter.width(style, item.shortcut);
            let baseline = painter.centre_line(style, y0, y1);
            painter.text(style, item.shortcut, right - w, baseline, p.muted);
            right - w
        } else {
            let style = arrow_style(scale);
            let w = painter.width(style, "▸");
            let baseline = painter.centre_line(style, y0, y1);
            painter.text(style, "▸", right - w, baseline, p.ink);
            right - w
        };
        if item.checked {
            let w = painter.width(label, "✓");
            let gap = if key_left < right { px(24.0) } else { 0.0 };
            painter.text(label, "✓", key_left - gap - w, baseline, p.ink);
        }
    }
}

/// Where Gallery stands for its one menu ([536]): looking around (the
/// pointer held), the pointer free with no menu, or the menu open (the
/// pointer free under it). There is no state with two menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Looking,
    Free,
    Open,
}

/// A key or button the menu answers, or doesn't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Escape,
    RightPress,
}

impl State {
    /// Escape toggles the one menu from any state: open, it closes and the
    /// pointer is taken back; otherwise it opens and the pointer is let go.
    /// A right-click changes nothing, anywhere.
    pub fn after(self, input: Input) -> State {
        match (input, self) {
            (Input::Escape, State::Open) => State::Looking,
            (Input::Escape, State::Looking | State::Free) => State::Open,
            (Input::RightPress, state) => state,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_toggles_the_one_menu_and_a_right_click_opens_nothing() {
        let open = |state: State| usize::from(state == State::Open);
        for start in [State::Looking, State::Free, State::Open] {
            let mut state = start;
            let mut most = open(state);
            for input in [Input::Escape, Input::RightPress, Input::Escape] {
                let before = state;
                state = state.after(input);
                most = most.max(open(state));
                if input == Input::RightPress {
                    assert_eq!(state, before, "a right-click changed {before:?}");
                }
            }
            assert!(most <= 1, "two menus from {start:?}");
            // Esc, right-click, Esc comes back to a closed menu or an open one,
            // never more.
            let expected = if start == State::Open {
                State::Open
            } else {
                State::Looking
            };
            assert_eq!(state, expected, "from {start:?}");
        }
        assert_eq!(State::Free.after(Input::RightPress), State::Free);
        assert_eq!(State::Looking.after(Input::RightPress), State::Looking);
        assert_eq!(State::Open.after(Input::RightPress), State::Open);
    }

    fn menu() -> Menu {
        Menu::open(
            (100.0, 100.0),
            items(false, Quality::Auto, Space::Room, false),
        )
    }

    #[test]
    fn it_opens_at_the_pointer_and_flips_at_the_edges() {
        let fonts = Fonts::new();
        let layout = menu().layout(&fonts, 1.0, 1280.0, 720.0);
        assert_eq!(&layout.panel.rect[..2], &[100.0, 100.0]);
        assert!(layout.panel.rect[2] - layout.panel.rect[0] >= 176.0);
        // Nine rows: seven of 26px and two 9px separators, in 4px of padding.
        assert_eq!(
            layout.panel.rect[3] - layout.panel.rect[1],
            7.0 * 26.0 + 2.0 * 9.0 + 8.0
        );
        let near = Menu::open(
            (1270.0, 710.0),
            items(false, Quality::Auto, Space::Room, false),
        );
        let flipped = near.layout(&fonts, 1.0, 1280.0, 720.0);
        assert_eq!(flipped.panel.rect[2], 1270.0);
        assert_eq!(flipped.panel.rect[3], 710.0);
    }

    #[test]
    fn hovering_quality_opens_its_levels_and_a_press_chooses_one() {
        let fonts = Fonts::new();
        let mut menu = menu();
        let layout = menu.layout(&fonts, 1.0, 1280.0, 720.0);
        let row = layout.panel.rows[2];
        let over = menu.over(&layout, row[0] + 20.0, row[1] + 5.0);
        assert_eq!(over, Over::Row(2));
        assert!(menu.hover(over));
        assert_eq!(menu.sub, Some(2));
        let layout = menu.layout(&fonts, 1.0, 1280.0, 720.0);
        let sub = layout.sub.as_ref().expect("the levels");
        assert!(
            sub.rect[0] > layout.panel.rect[2],
            "beside it, on the right"
        );
        assert_eq!(sub.rows.len(), 4);
        let low = sub.rows[3];
        let over = menu.over(&layout, low[0] + 10.0, low[1] + 5.0);
        assert_eq!(over, Over::SubRow(3));
        assert_eq!(menu.press(over), Some(Action::Quality(Quality::Low)));
        // The first item's action, and nothing outside.
        let first = layout.panel.rows[0];
        assert_eq!(
            menu.press(menu.over(&layout, first[0] + 5.0, first[1] + 5.0)),
            Some(Action::Look)
        );
        assert_eq!(menu.press(menu.over(&layout, 5.0, 5.0)), None);
        assert_eq!(menu.over(&layout, 5.0, 5.0), Over::Outside);
    }

    #[test]
    fn the_levels_mark_the_choice_and_the_switch_its_state() {
        let all = items(true, Quality::Medium, Space::Room, false);
        assert!(all[1].checked, "frame times on");
        let levels = &all[2].submenu;
        assert_eq!(levels.iter().filter(|level| level.checked).count(), 1);
        assert!(levels[2].checked && levels[2].label == "Medium");
    }

    #[test]
    fn space_lists_both_spaces_the_shown_one_checked_and_a_press_goes_there() {
        let fonts = Fonts::new();
        let mut menu = menu();
        let space = menu
            .items
            .iter()
            .position(|item| item.label == "Space")
            .expect("Space ▸");
        assert!(
            menu.items[..space]
                .iter()
                .any(|item| item.label == "Quality"),
            "Quality comes first"
        );
        let rooms = &menu.items[space].submenu;
        assert_eq!(rooms.len(), 2);
        assert!(rooms[0].checked && rooms[0].label == "Room");
        assert!(!rooms[1].checked && rooms[1].label == "Skylit hall");
        let in_hall = items(false, Quality::Auto, Space::Hall, false);
        let checked: Vec<_> = in_hall[space]
            .submenu
            .iter()
            .filter(|item| item.checked)
            .map(|item| item.label)
            .collect();
        assert_eq!(checked, ["Skylit hall"]);
        let layout = menu.layout(&fonts, 1.0, 1280.0, 720.0);
        let row = layout.panel.rows[space];
        assert!(menu.hover(menu.over(&layout, row[0] + 20.0, row[1] + 5.0)));
        let layout = menu.layout(&fonts, 1.0, 1280.0, 720.0);
        let hall = layout.sub.as_ref().expect("the spaces").rows[1];
        let over = menu.over(&layout, hall[0] + 10.0, hall[1] + 5.0);
        assert_eq!(menu.press(over), Some(Action::Space(Space::Hall)));
    }

    fn labels(items: &[Item]) -> Vec<&str> {
        items.iter().map(|item| item.label).collect()
    }

    #[test]
    fn home_offers_save_and_open_and_a_visit_offers_leave_in_place_of_space() {
        let home = items(false, Quality::Auto, Space::Hall, false);
        assert_eq!(
            labels(&home),
            [
                "Look around",
                "Frame times",
                "Quality",
                "Space",
                "",
                "Save exhibition…",
                "Open exhibition…",
                "",
                "Close"
            ]
        );
        let visiting = items(false, Quality::Auto, Space::Hall, true);
        assert_eq!(
            labels(&visiting),
            [
                "Look around",
                "Frame times",
                "Quality",
                "",
                "Open exhibition…",
                "Leave exhibition",
                "",
                "Close"
            ]
        );
        let actions: Vec<_> = visiting.iter().filter_map(|item| item.action).collect();
        assert!(actions.contains(&Action::LeaveExhibition));
        assert!(!actions.contains(&Action::SaveExhibition));
    }

    #[test]
    fn a_visits_description_heads_the_menu_wrapped_and_the_items_move_down() {
        let fonts = Fonts::new();
        let plain = Menu::open(
            (100.0, 100.0),
            items(false, Quality::Auto, Space::Hall, true),
        );
        let description = "Ten pictures from the summer by the sea, hung along the north \
                           wall of the hall and round the divider.\nSecond line.";
        let noted = plain.clone().with_note(Some(description));
        assert_eq!(plain.clone().with_note(Some("   ")).note, None);
        let bare = plain.layout(&fonts, 1.0, 1280.0, 720.0);
        let layout = noted.layout(&fonts, 1.0, 1280.0, 720.0);
        assert!(bare.panel.note.is_empty() && bare.panel.note_rule.is_none());
        let lines: Vec<&str> = layout
            .panel
            .note
            .iter()
            .map(|(text, _)| text.as_str())
            .collect();
        assert!(lines.len() >= 3, "wrapped: {lines:?}");
        assert_eq!(lines.last(), Some(&"Second line."));
        assert_eq!(
            lines.concat().replace(' ', ""),
            description.replace([' ', '\n'], "")
        );
        // Every line inside the panel, the items below the rule.
        let rule = layout.panel.note_rule.expect("a rule under it");
        for (text, row) in &layout.panel.note {
            assert!(crate::atlas::width(&fonts, label_style(1.0), text) <= NOTE_WIDTH);
            assert!(row[3] <= rule[1]);
        }
        assert!(layout.panel.rows[0][1] >= rule[3]);
        let shift = layout.panel.rows[0][1] - bare.panel.rows[0][1];
        assert!(shift > 0.0);
        assert_eq!(
            layout.panel.rect[3] - layout.panel.rect[1],
            bare.panel.rect[3] - bare.panel.rect[1] + shift
        );
        // The items still act where they're drawn.
        let leave = layout.panel.rows[5];
        assert_eq!(
            noted
                .clone()
                .press(noted.over(&layout, leave[0] + 10.0, leave[1] + 5.0)),
            Some(Action::LeaveExhibition)
        );
        // The note itself is inside the panel but chooses nothing.
        let (_, first) = &layout.panel.note[0];
        assert_eq!(
            noted.over(&layout, first[0] + 20.0, first[1] + 3.0),
            Over::Panel
        );
    }
}
