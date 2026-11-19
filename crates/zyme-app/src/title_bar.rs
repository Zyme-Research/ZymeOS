//! Zyme's own title bar ([317], `core/title-bar.md`): a Zyme app draws its
//! title bar in Slint, as ordinary UI, while Settings ▸ Background & Themes'
//! switch says so, and the compositor draws none on it. Off, the default,
//! nothing changes: Wayfire draws the bar, as it does for every other window.
//!
//! ```json
//! "title_bars": { "apps_draw": true }
//! ```
//!
//! Absent, `false` or not a bool is off (`zyme_settings::title_bars`, which
//! this mirrors: that crate links this one, so it can't be linked back).
//!
//! **What does what.** `@zyme`'s `AppWindow` draws the bar, the border and
//! the resize margins' cursors whenever its window is frameless (Slint's
//! `no-frame`), and moves the window with Slint's `WindowMoveArea`, which on
//! the Qt backend asks Qt to (`QWindow::startSystemMove`); its buttons set
//! the window's `minimized` and `maximized` and call its `close()`, which
//! runs the app's `close-requested` as Wayfire's close did. What the markup
//! can't do is here:
//!
//! - **The switch.** [`theme::follow`](crate::theme::follow), which every
//!   app calls once for its window before it shows, turns the bar on when
//!   the switch is ([`fit`]); `AppWindow` is then frameless. Read once: a
//!   window keeps the bar it opened with, and Settings says so under the
//!   switch.
//! - **The focus.** The bar is washed while another window has the focus.
//!   Slint knows (Qt tells it), but the markup has no name for it, so
//!   [`show`] binds a hidden element of `AppWindow`'s to Slint's own record.
//!
//! Both go through that hidden element, `AppWindow`'s first touch area,
//! which nothing else touches: an app's own window type is generated for
//! it, so this crate can't name the app's properties, only Slint's items.
//! - **Resizing.** Slint's Qt backend has no call for it, so a few lines of
//!   C++ do it through Qt (the `qt` feature, `cfg(zyme_qt)`): one event
//!   filter on the application sees a press inside [`MARGIN`] of a frameless
//!   window's edge and calls `QWindow::startSystemResize` on that window, the
//!   one the press came to, so no window has to be looked up. On winit (the
//!   fallback) Slint does it itself, through `resize-border-width`.
//!
//! Slint's items and its record of the focus are reached through
//! `i-slint-core`, pinned to the Slint release, as the `testing` module's
//! are: Slint's public API gives neither.

use std::fs;
use std::path::Path;
use std::pin::Pin;

use i_slint_core::item_tree::ItemRc;
use i_slint_core::items::TouchArea;
use i_slint_core::window::WindowInner;
use slint::ComponentHandle;

/// The area's name in `settings.json`.
pub const AREA: &str = "title_bars";

/// The resize margin inside each edge, in logical pixels: `TitleBar.margin`
/// in `@zyme/theme.slint`, where the cursors are.
pub const MARGIN: f64 = 4.0;

/// How far along an edge a corner reaches: `TitleBar.corner`.
pub const CORNER: f64 = 12.0;

/// Whether a settings file has the apps draw their own title bars: off when
/// the file, the area or the field is missing or isn't a bool.
pub fn stored(file: &Path) -> bool {
    fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|settings| settings.get(AREA)?.get("apps_draw")?.as_bool())
        .unwrap_or(false)
}

/// Gives `window` the bar the settings in `file` ask for: what
/// [`theme::follow`](crate::theme::follow) does before the window shows.
/// Off, the window is left as it was made.
pub(crate) fn fit(window: &(impl ComponentHandle + 'static), file: Option<&Path>) {
    if file.is_some_and(stored) {
        show(window, true);
    }
}

/// Draws Zyme's title bar on `window` (frameless, the bar, the border and
/// the margins), or takes it off again. For [`fit`], and for a test, which
/// checks a window both ways (`testing::assert_fits_at_minimum`). Does
/// nothing to a window not on `AppWindow`.
pub fn show(window: &(impl ComponentHandle + 'static), on: bool) {
    let weak = window.as_weak();
    let on_app_window = with_state(window, |state| {
        state.pressed.set(on);
        if on {
            // The focus, bound to Slint's record of it: lasts as long as
            // the window, and setting it again only replaces it.
            state.has_hover.set_binding(move || {
                weak.upgrade().is_some_and(|window| WindowInner::from_pub(window.window()).active())
            });
        }
    })
    .is_some();
    if on && on_app_window {
        #[cfg(zyme_qt)]
        qt::resize_from_margins();
    }
}

/// Whether `window` draws Zyme's title bar now.
pub fn shown(window: &impl ComponentHandle) -> bool {
    with_state(window, |state| state.pressed()).unwrap_or(false)
}

/// Runs `f` on `AppWindow`'s hidden `state` touch area, its first:
/// `pressed` is whether the bar is on, `has-hover` whether the window has
/// the focus (the comment on it in `@zyme/theme.slint` says why a touch
/// area). `None` for a window not on `AppWindow`.
pub(crate) fn with_state<R>(window: &impl ComponentHandle, f: impl FnOnce(Pin<&TouchArea>) -> R) -> Option<R> {
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    let mut child = root.first_child();
    while let Some(item) = child {
        if let Some(touch) = item.downcast::<TouchArea>() {
            return Some(f(touch.as_pin_ref()));
        }
        child = item.next_sibling();
    }
    None
}

/// Which edges a press at `x`, `y` in a window `width` × `height` resizes
/// from, as Qt's `Qt::Edges` bits (top 1, left 2, right 4, bottom 8): none
/// outside the margins. A corner takes the two edges it joins, within
/// [`CORNER`] of it along either.
pub fn edges(x: f64, y: f64, width: f64, height: f64) -> u32 {
    const TOP: u32 = 1;
    const LEFT: u32 = 2;
    const RIGHT: u32 = 4;
    const BOTTOM: u32 = 8;
    let side = |at: f64, length: f64, low: u32, high: u32, reach: f64| {
        if at < reach {
            low
        } else if at >= length - reach {
            high
        } else {
            0
        }
    };
    let vertical = side(y, height, TOP, BOTTOM, MARGIN);
    let horizontal = side(x, width, LEFT, RIGHT, MARGIN);
    match (vertical, horizontal) {
        (0, 0) => 0,
        (0, horizontal) => horizontal | side(y, height, TOP, BOTTOM, CORNER),
        (vertical, 0) => vertical | side(x, width, LEFT, RIGHT, CORNER),
        (vertical, horizontal) => vertical | horizontal,
    }
}

/// The C++: resizing through Qt, which Slint's Qt backend can't ask for.
#[cfg(zyme_qt)]
mod qt {
    use cpp::cpp;

    cpp! {{
        #include <QtCore/QEvent>
        #include <QtCore/QObject>
        #include <QtGui/QGuiApplication>
        #include <QtGui/QMouseEvent>
        #include <QtGui/QTabletEvent>
        #include <QtGui/QWindow>

        // Sees every press in the application before its window does. One
        // that lands inside the margin of a frameless top-level window (one
        // drawing Zyme's bar), not maximised or full screen, starts Qt's
        // resize from that edge and goes no further.
        struct ZymeResizeFilter : QObject {
            using QObject::QObject;

            bool eventFilter(QObject *object, QEvent *event) override {
                QPointF at;
                if (event->type() == QEvent::MouseButtonPress) {
                    auto *mouse = static_cast<QMouseEvent *>(event);
                    if (mouse->button() != Qt::LeftButton)
                        return false;
        #if QT_VERSION >= QT_VERSION_CHECK(6, 0, 0)
                    at = mouse->position();
        #else
                    at = mouse->localPos();
        #endif
                } else if (event->type() == QEvent::TabletPress) {
        #if QT_VERSION >= QT_VERSION_CHECK(6, 0, 0)
                    at = static_cast<QTabletEvent *>(event)->position();
        #else
                    at = static_cast<QTabletEvent *>(event)->posF();
        #endif
                } else {
                    return false;
                }
                if (!object->isWindowType())
                    return false;
                auto *window = static_cast<QWindow *>(object);
                if (window->type() != Qt::Window || !(window->flags() & Qt::FramelessWindowHint))
                    return false;
                if (window->windowStates() & (Qt::WindowMaximized | Qt::WindowFullScreen))
                    return false;
                qreal x = at.x();
                qreal y = at.y();
                qreal width = window->width();
                qreal height = window->height();
                unsigned int edges = rust!(Zyme_resizeEdges [x: f64 as "qreal", y: f64 as "qreal", width: f64 as "qreal", height: f64 as "qreal"] -> u32 as "unsigned int" {
                    super::edges(x, y, width, height)
                });
                if (edges == 0)
                    return false;
                return window->startSystemResize(Qt::Edges(edges));
            }
        };
    }}

    /// Puts the filter on the application, once for the process; nothing
    /// before Qt's application exists (Slint makes it with the first window).
    pub(super) fn resize_from_margins() {
        cpp!(unsafe [] {
            static ZymeResizeFilter *filter = nullptr;
            if (!filter && qApp) {
                filter = new ZymeResizeFilter(qApp);
                qApp->installEventFilter(filter);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_off_until_switched_on() {
        let dir = std::env::temp_dir().join(format!("zyme-app-title-bar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        let file = dir.join("settings.json");
        let read = |json: &str| {
            fs::write(&file, json).expect("write");
            stored(&file)
        };
        assert!(read(r#"{"title_bars": {"apps_draw": true}}"#));
        for off in [
            r#"{"title_bars": {"apps_draw": false}}"#,
            r#"{"title_bars": {"apps_draw": "yes"}}"#,
            r#"{"title_bars": {}}"#,
            r#"{"transparency": {"windows_blur": true}}"#,
            "not json",
        ] {
            assert!(!read(off), "{off}");
        }
        assert!(!stored(&dir.join("missing.json")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_press_resizes_only_inside_the_margins() {
        let (w, h) = (400.0, 300.0);
        assert_eq!(edges(200.0, 150.0, w, h), 0, "the middle");
        assert_eq!(edges(200.0, 4.0, w, h), 0, "just under the top margin: the bar");
        assert_eq!(edges(200.0, 0.0, w, h), 1, "top");
        assert_eq!(edges(0.0, 150.0, w, h), 2, "left");
        assert_eq!(edges(399.0, 150.0, w, h), 4, "right");
        assert_eq!(edges(200.0, 296.5, w, h), 8, "bottom");
        assert_eq!(edges(1.0, 1.0, w, h), 1 | 2, "top left");
        assert_eq!(edges(10.0, 2.0, w, h), 1 | 2, "along the top, within a corner of the left");
        assert_eq!(edges(2.0, 10.0, w, h), 1 | 2, "along the left, within a corner of the top");
        assert_eq!(edges(13.0, 2.0, w, h), 1, "past the corner: top alone");
        assert_eq!(edges(395.0, 290.0, w, h), 0, "inside both margins");
        assert_eq!(edges(397.0, 290.0, w, h), 4 | 8, "bottom right");
        assert_eq!(edges(390.0, 299.0, w, h), 4 | 8);
        assert_eq!(edges(2.0, 295.0, w, h), 2 | 8, "bottom left");
        assert_eq!(edges(398.0, 5.0, w, h), 1 | 4, "top right");
    }
}
