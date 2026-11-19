//! For an app's headless tests: the window at its minimum size, and whether
//! anything is cut off there (`core/app-feel.md` §3.15).
//!
//! A window stops at its minimum size, and nothing in it may be hidden behind
//! a window that small. [`assert_fits_at_minimum`] is the check: it sizes the
//! window to the minimum it reports and fails if anything it paints is drawn
//! outside it.
//!
//! An app asks for this module from its dev-dependencies, so none of it is in
//! the app that ships:
//!
//! ```toml
//! [dev-dependencies]
//! zyme-app = { workspace = true, features = ["testing"] }
//! i-slint-backend-testing.workspace = true
//! ```
//!
//! and its test makes the window on Slint's testing backend, puts it in the
//! state to check, and asks:
//!
//! ```ignore
//! #[test]
//! fn nothing_is_cut_off_at_the_minimum_size() {
//!     i_slint_backend_testing::init_no_event_loop();
//!     let app = App::new().expect("window");
//!     zyme_app::testing::assert_fits_at_minimum(&app);
//!     // And again in each state that shows more: a panel open, a sheet up.
//!     app.set_inspector_open(true);
//!     zyme_app::testing::assert_fits_at_minimum(&app);
//! }
//! ```
//!
//! The minimum is the one Slint hands the platform (Qt's `setMinimumSize`),
//! read again at each call, so a state that needs more room is checked at its
//! own minimum. What scrolls or is clipped inside the window is judged by
//! what shows: a row scrolled out of a `Flickable` is not cut off, a button
//! past the window's edge is. A failure names each thing and where it is; an
//! element's id (`App::save`) is in the name when the app's `.slint` is
//! compiled with debug info (`slint_build`'s `with_debug_info(true)`).
//!
//! The text is measured by the testing backend, not by the fonts, so the
//! sizes are not the ones on screen; what the check proves is the layout:
//! everything is placed inside the minimum the window reports.

use std::fmt;
use std::ops::ControlFlow;

use i_slint_core::item_tree::{ItemRc, ItemTreeRc, ParentItemTraversalMode};
use i_slint_core::items::{
    BasicBorderRectangle, BorderRectangle, Clip, ClippedImage, ComplexText, ImageItem, Opacity, Path, Rectangle,
    SimpleText, StyledTextItem, TextInput,
};
use i_slint_core::layout::Orientation;
use i_slint_core::lengths::{LogicalRect, LogicalSize as Size};
use i_slint_core::window::WindowInner;
use slint::{Brush, ComponentHandle, LogicalSize};

use crate::title_bar;

/// How far past the window's edge still counts as inside: under a pixel,
/// which is the rounding of the minimum to the whole pixels a window has.
const SLACK: f32 = 1.0;

/// The smallest size the window can be given, in logical pixels: what its
/// layouts need, or its own `min-width` and `min-height` where it sets them.
/// It is the size Slint hands the platform as the window's minimum, rounded
/// to whole pixels as Slint's Qt backend rounds it. A side is 0 where the
/// window has no minimum.
pub fn minimum_size(app: &impl ComponentHandle) -> LogicalSize {
    let window = WindowInner::from_pub(app.window());
    // What a frame does first: rows that come and go (`if`, `for`) are made
    // or dropped, so the layouts count the ones showing now.
    window.ensure_tree_instantiated();
    let tree = window.component();
    let tree = ItemTreeRc::borrow_pin(&tree);
    let side = |orientation| {
        let info = tree.as_ref().layout_info(orientation);
        info.min.min(info.max).round()
    };
    LogicalSize::new(side(Orientation::Horizontal), side(Orientation::Vertical))
}

/// Something the window paints that is drawn, at least in part, outside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Outside {
    /// What it is: its kind, its text where it has one, and its id where the
    /// `.slint` was compiled with debug info (`Text "Save" (App::save)`).
    pub what: String,
    /// Its left edge in the window, in logical pixels.
    pub x: f32,
    /// Its top edge in the window.
    pub y: f32,
    /// The width of what shows of it.
    pub width: f32,
    /// The height of what shows of it.
    pub height: f32,
}

impl fmt::Display for Outside {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { what, x, y, width, height } = self;
        write!(f, "{what} at {x}, {y}, {width} × {height}")
    }
}

/// Sizes the window to its minimum ([`minimum_size`]) and lists what it
/// paints outside itself there: text, pictures, paths, and rectangles with a
/// fill or a border, each cut to what its clipping parents (a `Flickable`, a
/// `clip: true`) let show. Empty when the window is sound. The window is left
/// at its minimum size.
///
/// What paints nothing is not looked at (a touch area may reach past the
/// edge), nor what is invisible, fully transparent, or in a popup.
pub fn outside_at_minimum(app: &impl ComponentHandle) -> Vec<Outside> {
    let minimum = minimum_size(app);
    app.window().set_size(minimum);
    let window = LogicalRect::from_size(Size::new(minimum.width, minimum.height)).inflate(SLACK, SLACK);
    let root = ItemRc::new_root(WindowInner::from_pub(app.window()).component());
    let mut outside = Vec::new();
    root.visit_descendants(|item| {
        if let Some(what) = painted(item)
            && let Some(shows) = shown(item)
            && !window.contains_rect(&shows)
        {
            outside.push(Outside {
                what: named(item, what),
                x: shows.origin.x,
                y: shows.origin.y,
                width: shows.size.width,
                height: shows.size.height,
            });
        }
        ControlFlow::<()>::Continue(())
    });
    outside
}

/// Fails unless the window has a minimum size and, sized to it, paints
/// nothing outside itself ([`outside_at_minimum`]), both as it is and with
/// Zyme's own title bar switched the other way ([`title_bar`], [317]), so
/// the bar's height is counted in every app's minimum whichever way
/// Settings has it. The window is left as it was, at its minimum size.
///
/// Call it on a window made on Slint's testing backend, once for each state
/// that shows more (the module's example).
#[track_caller]
pub fn assert_fits_at_minimum(app: &(impl ComponentHandle + 'static)) {
    let bar = title_bar::shown(app);
    assert_fits(app, bar);
    title_bar::show(app, !bar);
    assert_fits(app, !bar);
    title_bar::show(app, bar);
    app.window().set_size(minimum_size(app));
}

/// [`assert_fits_at_minimum`] as the window is now, with or without the bar.
#[track_caller]
fn assert_fits(app: &(impl ComponentHandle + 'static), bar: bool) {
    let with = if bar { ", with Zyme's title bar" } else { "" };
    let LogicalSize { width, height } = minimum_size(app);
    assert!(
        width >= 1.0 && height >= 1.0,
        "the window reports no minimum size{with} ({width} × {height}), so it can be dragged smaller than its \
         contents: build its root from layouts, on AppWindow"
    );
    let outside: Vec<String> = outside_at_minimum(app).iter().map(|outside| format!("  {outside}")).collect();
    assert!(
        outside.is_empty(),
        "at its minimum size{with}, {width} × {height}, the window cuts off:\n{}\n\
         Put each in the window's layouts, or in something that scrolls, so the minimum takes it in.",
        outside.join("\n")
    );
}

/// The item's place in the window, whatever clips it.
fn placed(item: &ItemRc) -> LogicalRect {
    let geometry = item.geometry();
    LogicalRect::new(item.map_to_window(geometry.origin), geometry.size)
}

/// What shows of the item: its place cut to every parent that clips, or
/// nothing where a parent hides it (`visible: false`, `opacity: 0`) or
/// clips it away.
fn shown(item: &ItemRc) -> Option<LogicalRect> {
    let mut shows = placed(item);
    let mut parent = item.parent_item(ParentItemTraversalMode::StopAtPopups);
    while let Some(ancestor) = parent {
        if hides(&ancestor) {
            return None;
        }
        if ancestor.borrow().as_ref().clips_children() {
            shows = shows.intersection(&placed(&ancestor))?;
        }
        parent = ancestor.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    (!shows.is_empty()).then_some(shows)
}

/// Whether nothing under the item is drawn: `visible: false` (which Slint
/// makes a clip of its own kind) or an opacity of 0.
fn hides(item: &ItemRc) -> bool {
    item.downcast::<Clip>().is_some_and(|clip| clip.as_pin_ref().is_visibility_clip() && clip.as_pin_ref().clip())
        || item.downcast::<Opacity>().is_some_and(|opacity| opacity.as_pin_ref().opacity() <= 0.0)
}

/// What the item paints, as a name for it, or nothing where it paints
/// nothing: an empty text, a rectangle with neither fill nor border, and
/// everything that only lays out, clips or takes input.
fn painted(item: &ItemRc) -> Option<String> {
    let text = |kind: &str, text: &str| (!text.is_empty()).then(|| format!("{kind} {text:?}"));
    let filled = |background: Brush| !background.is_transparent();
    let edged = |width: f32, colour: Brush| width > 0.0 && !colour.is_transparent();
    if let Some(item) = item.downcast::<SimpleText>() {
        text("Text", &item.as_pin_ref().text())
    } else if let Some(item) = item.downcast::<ComplexText>() {
        text("Text", &item.as_pin_ref().text())
    } else if let Some(item) = item.downcast::<TextInput>() {
        Some(format!("TextInput {:?}", item.as_pin_ref().text().as_str()))
    } else if item.downcast::<StyledTextItem>().is_some() {
        Some("StyledText".into())
    } else if item.downcast::<ImageItem>().is_some() || item.downcast::<ClippedImage>().is_some() {
        Some("Image".into())
    } else if item.downcast::<Path>().is_some() {
        Some("Path".into())
    } else if let Some(item) = item.downcast::<Rectangle>() {
        filled(item.as_pin_ref().background()).then(|| "Rectangle".into())
    } else if let Some(item) = item.downcast::<BasicBorderRectangle>() {
        let item = item.as_pin_ref();
        (filled(item.background()) || edged(item.border_width().get(), item.border_color())).then(|| "Rectangle".into())
    } else if let Some(item) = item.downcast::<BorderRectangle>() {
        let item = item.as_pin_ref();
        (filled(item.background()) || edged(item.border_width().get(), item.border_color())).then(|| "Rectangle".into())
    } else {
        None
    }
}

/// The name with the element's id after it, where the `.slint` was compiled
/// with debug info.
fn named(item: &ItemRc, what: String) -> String {
    let id = item
        .element_type_names_and_ids(0)
        .and_then(|elements| elements.into_iter().map(|(_, id)| id).find(|id| !id.is_empty()));
    match id {
        Some(id) => format!("{what} ({id})"),
        None => what,
    }
}

#[cfg(test)]
mod tests {
    use slint::ComponentHandle;

    use slint::LogicalSize;

    use super::{assert_fits_at_minimum, minimum_size, outside_at_minimum};

    slint::slint! {
        import { AppWindow } from "../ui/theme.slint";

        // Built from layouts, with everything a sound window may hold: rows
        // that scroll, a picture clipped to its frame, a hidden thing and a
        // transparent one out past the edge, a touch area reaching over it,
        // and a row that comes and goes.
        export component Sound inherits AppWindow {
            in property <bool> more;

            VerticalLayout {
                padding: 12px;
                spacing: 8px;

                Text { text: "A heading that takes its room"; }
                HorizontalLayout {
                    spacing: 8px;
                    Rectangle { min-width: 120px; min-height: 24px; background: #333; }
                    Rectangle { min-width: 180px; min-height: 24px; border-width: 1px; border-color: #999; }
                }
                if root.more: Rectangle { min-width: 420px; min-height: 40px; background: #555; }
                Flickable {
                    min-height: 60px;
                    content-height: 900px;
                    Rectangle { y: 700px; height: 100px; background: #777; }
                }
                Rectangle {
                    min-height: 40px;
                    clip: true;
                    Rectangle { x: -50px; width: 2000px; height: 2000px; background: #222; }
                }
            }
            Rectangle { x: 3000px; width: 50px; height: 50px; background: #f00; visible: false; }
            Rectangle { x: 3000px; width: 50px; height: 50px; background: #f00; opacity: 0; }
            TouchArea { x: -20px; width: root.width + 40px; }
        }

        // A layout, and beside it a label placed by hand past where the
        // layout ends: the minimum doesn't know of it.
        export component PlacedByHand inherits AppWindow {
            VerticalLayout {
                Rectangle { min-width: 300px; min-height: 200px; background: #333; }
            }
            Text { x: 340px; y: 20px; width: 80px; height: 16px; text: "Save"; }
        }

        // A minimum set by hand, smaller than what the layout needs.
        export component SetTooSmall inherits AppWindow {
            min-width: 200px;
            min-height: 100px;
            HorizontalLayout {
                Rectangle { min-width: 150px; background: #333; }
                Rectangle { min-width: 150px; background: #555; }
            }
        }

        // No layout at all: only AppWindow's floor holds it.
        export component NoLayout inherits AppWindow {
            Rectangle { x: 10px; y: 10px; width: 100px; height: 50px; background: #333; }
        }

        // A layout that needs less than the floor.
        export component Little inherits AppWindow {
            VerticalLayout {
                Rectangle { min-width: 50px; min-height: 20px; background: #333; }
            }
        }

        // A layout, something sized by default, and an overlay sized to
        // `parent` as a menu is.
        export component Overlaid inherits AppWindow {
            out property <length> filler-y: filler.absolute-position.y;
            out property <length> filler-height: filler.height;
            out property <length> overlay-y: overlay.absolute-position.y;
            out property <length> overlay-height: overlay.height;
            out property <length> app-height: root.bar-height;
            VerticalLayout {
                Rectangle { min-width: 300px; min-height: 200px; background: #333; }
            }
            filler := Rectangle { }
            overlay := Rectangle { width: parent.width; height: parent.height; }
        }

        // The same as NoLayout, not on AppWindow: nothing holds it.
        export component Bare inherits Window {
            Rectangle { x: 10px; y: 10px; width: 100px; height: 50px; background: #333; }
        }
    }

    /// A window made with no event loop and no display.
    fn window<App: ComponentHandle>(new: impl FnOnce() -> Result<App, slint::PlatformError>) -> App {
        i_slint_backend_testing::init_no_event_loop();
        new().expect("window")
    }

    #[test]
    fn a_window_built_from_layouts_reports_what_they_need() {
        let app = window(Sound::new);
        let minimum = minimum_size(&app);
        // The row of two: 120 + 8 + 180, inside 12 of padding each side.
        assert!(minimum.width >= 332.0, "{minimum:?}");
        // Padding, four gaps, and the rows' own minimums (24, 60, 40) under the heading.
        assert!(minimum.height >= 24.0 + 32.0 + 24.0 + 60.0 + 40.0, "{minimum:?}");
    }

    #[test]
    fn a_sound_window_passes() {
        let app = window(Sound::new);
        assert_eq!(outside_at_minimum(&app), []);
        assert_fits_at_minimum(&app);
        // And is left at its minimum.
        let size = app.window().size().to_logical(1.0);
        assert_eq!(size, minimum_size(&app));
    }

    #[test]
    fn the_minimum_follows_what_shows() {
        let app = window(Sound::new);
        let before = minimum_size(&app);
        assert_fits_at_minimum(&app);
        app.set_more(true);
        let after = minimum_size(&app);
        assert!(after.width >= 444.0 && after.height > before.height, "{before:?} then {after:?}");
        assert_fits_at_minimum(&app);
    }

    #[test]
    fn something_placed_past_the_layout_is_found() {
        let app = window(PlacedByHand::new);
        let outside = outside_at_minimum(&app);
        let [label] = outside.as_slice() else { panic!("one thing outside, not {outside:?}") };
        assert!(label.what.starts_with("Text \"Save\""), "{label}");
        assert_eq!((label.x, label.y, label.width, label.height), (340.0, 20.0, 80.0, 16.0));
    }

    #[test]
    #[should_panic(expected = "the window cuts off:\n  Text \"Save\"")]
    fn something_placed_past_the_layout_fails() {
        assert_fits_at_minimum(&window(PlacedByHand::new));
    }

    #[test]
    #[should_panic(expected = "at its minimum size, 200 × 100, the window cuts off")]
    fn a_minimum_set_smaller_than_the_layout_fails() {
        assert_fits_at_minimum(&window(SetTooSmall::new));
    }

    #[test]
    fn app_window_has_a_floor_under_a_window_with_no_layout() {
        let app = window(NoLayout::new);
        let minimum = minimum_size(&app);
        assert_eq!((minimum.width, minimum.height), (240.0, 160.0));
        assert_fits_at_minimum(&app);
    }

    #[test]
    fn the_floor_holds_a_layout_that_needs_less() {
        let app = window(Little::new);
        let minimum = minimum_size(&app);
        assert_eq!((minimum.width, minimum.height), (240.0, 160.0));
        assert_fits_at_minimum(&app);
    }

    #[test]
    fn the_title_bar_sits_over_the_app_and_counts_in_the_minimum() {
        let app = window(Overlaid::new);
        assert!(!crate::title_bar::shown(&app), "off until Settings says");
        let without = minimum_size(&app);
        assert_eq!((without.width, without.height), (300.0, 200.0));
        assert_eq!(app.get_app_height(), 0.0);

        crate::title_bar::show(&app, true);
        assert!(crate::title_bar::shown(&app));
        let with = minimum_size(&app);
        assert_eq!((with.width, with.height), (300.0, 220.0), "the bar's 20px on top");
        assert_eq!(app.get_app_height(), 20.0);
        app.window().set_size(LogicalSize::new(400.0, 300.0));
        assert_eq!(app.get_filler_y(), 20.0, "the app's own elements start under the bar");
        assert_eq!(app.get_filler_height(), 280.0, "and fill what's left of the window");
        // `parent` is resolved where it's written, so in an app's own
        // top-level element it's the whole window: sized so, the overlay is
        // centred on the app's room, the bar's height taller.
        assert_eq!((app.get_overlay_y(), app.get_overlay_height()), (10.0, 300.0));
        assert_fits_at_minimum(&app);
        assert!(crate::title_bar::shown(&app), "left as it was");

        crate::title_bar::show(&app, false);
        assert_eq!(minimum_size(&app), without, "off again: as it was made");
        assert_eq!(app.get_overlay_y(), 0.0);
    }

    #[test]
    fn the_title_bar_follows_the_focus() {
        use slint::platform::WindowEvent;
        let app = window(Overlaid::new);
        crate::title_bar::show(&app, true);
        let focused = || crate::title_bar::with_state(&app, |state| state.has_hover()).expect("on AppWindow");
        app.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
        assert!(focused());
        app.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
        assert!(!focused(), "washed while another window has the focus");
        app.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
        assert!(focused());
    }

    #[test]
    fn a_window_not_on_app_window_is_left_alone() {
        let app = window(Bare::new);
        crate::title_bar::show(&app, true);
        assert!(!crate::title_bar::shown(&app));
    }

    #[test]
    #[should_panic(expected = "the window reports no minimum size (0 × 0)")]
    fn a_window_with_no_minimum_fails() {
        assert_fits_at_minimum(&window(Bare::new));
    }
}
