//! The window: one GTK window holding one WebKitGTK web view on the server,
//! and nothing else. No address bar, tabs or menus (a GTK window has none),
//! no right-click menu (so no Back or Reload), no new windows (WebKit opens
//! none unless asked), and no way to another page: a navigation off the
//! server's address is refused. Pointer lock, the first-person look, is
//! allowed; every other permission (camera, notifications) is refused.
//!
//! WebKitGTK (`libwebkit2gtk-4.1-0`, GTK 3) is opened at run time
//! (`libloading`) rather than linked, so building and testing the workspace
//! needs neither it nor its headers: `zbuild check` and CI stay the four
//! cargo lines. The package depends on it by name instead. The dozen calls
//! here are its stable C API.
//!
//! Closing the window first navigates the page away (`about:blank`), so it
//! fires `pagehide` and the page sends its last save of the room
//! (`persistence.js`'s beacon), then quits a moment later.

use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_ulong, c_void};
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use libloading::Library;

/// The window's title, and the start menu's name.
const TITLE: &str = "Gallery (web)";

/// The Wayland app_id (GTK takes it from the program name): the
/// `.desktop` file's name, so the shell matches the window to its entry.
const APP_ID: &str = "zyme-gallery-web";

/// The library, by its soname: GTK, GObject and GLib come with it, and
/// their functions are found through it.
const WEBKIT: &str = "libwebkit2gtk-4.1.so.0";

/// How long after the page has gone the process waits for its last save.
const LAST_SAVE_MS: c_uint = 1500;

type Object = *mut c_void;
type Gboolean = c_int;
type GType = usize;

/// Fetches each named symbol from the library into a struct of plain
/// function pointers, which stay valid as long as `_library` is kept.
macro_rules! api {
    ($($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        struct Api {
            _library: Library,
            $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
        }

        impl Api {
            fn open() -> Result<Api, libloading::Error> {
                // SAFETY: WebKitGTK's initialisers are safe to run; each
                // symbol is cast to the signature its C header declares.
                unsafe {
                    let library = Library::new(WEBKIT)?;
                    $(let $name = *library.get(concat!(stringify!($name), "\0").as_bytes())?;)*
                    Ok(Api { _library: library, $($name,)* })
                }
            }
        }
    };
}

api! {
    g_set_prgname: fn(*const c_char);
    gtk_init_check: fn(*mut c_int, *mut c_void) -> Gboolean;
    gtk_window_new: fn(c_int) -> Object;
    gtk_window_set_title: fn(Object, *const c_char);
    gtk_window_set_default_size: fn(Object, c_int, c_int);
    gtk_container_add: fn(Object, Object);
    gtk_widget_show_all: fn(Object);
    gtk_widget_hide: fn(Object);
    gtk_main: fn();
    gtk_main_quit: fn();
    g_signal_connect_data: fn(Object, *const c_char, *const c_void, *mut c_void, *const c_void, c_int) -> c_ulong;
    g_timeout_add: fn(c_uint, *const c_void, *mut c_void) -> c_uint;
    g_type_check_instance_is_a: fn(Object, GType) -> Gboolean;
    webkit_web_view_new: fn() -> Object;
    webkit_web_view_get_settings: fn(Object) -> Object;
    webkit_web_view_load_uri: fn(Object, *const c_char);
    webkit_settings_set_enable_webgl: fn(Object, Gboolean);
    webkit_navigation_policy_decision_get_navigation_action: fn(Object) -> Object;
    webkit_navigation_action_get_request: fn(Object) -> Object;
    webkit_uri_request_get_uri: fn(Object) -> *const c_char;
    webkit_policy_decision_ignore: fn(Object);
    webkit_permission_request_allow: fn(Object);
    webkit_permission_request_deny: fn(Object);
    webkit_pointer_lock_permission_request_get_type: fn() -> GType;
}

/// What the signal handlers need, set once before the window opens.
struct App {
    api: Api,
    /// `http://127.0.0.1:<port>/`: the only pages it shows.
    base: String,
    window: AtomicPtr<c_void>,
    view: AtomicPtr<c_void>,
    closing: AtomicBool,
}

static APP: OnceLock<App> = OnceLock::new();

/// `WEBKIT_POLICY_DECISION_TYPE_RESPONSE`: types below it are navigations
/// (into this view, or a new window), whose decision is a navigation one.
const DECISION_RESPONSE: c_int = 2;

/// Opens the window on `url` and returns when it's closed.
pub fn run(url: &str) -> Result<(), String> {
    let api = Api::open().map_err(|err| {
        format!("Gallery (web) needs WebKitGTK (the package libwebkit2gtk-4.1-0) to open its window: {err}")
    })?;
    let app = App {
        api,
        base: url.to_owned(),
        window: AtomicPtr::new(ptr::null_mut()),
        view: AtomicPtr::new(ptr::null_mut()),
        closing: AtomicBool::new(false),
    };
    let app = APP.get_or_init(|| app);
    let api = &app.api;
    let title = text(TITLE);
    let app_id = text(APP_ID);
    let page = text(url);
    // SAFETY: GTK is used from this thread only, after a successful
    // gtk_init_check, with objects it made; the handlers' signatures are
    // the ones each signal is documented with.
    unsafe {
        (api.g_set_prgname)(app_id.as_ptr());
        if (api.gtk_init_check)(ptr::null_mut(), ptr::null_mut()) == 0 {
            return Err("couldn't open a display for the window".to_owned());
        }
        let window = (api.gtk_window_new)(0);
        (api.gtk_window_set_title)(window, title.as_ptr());
        (api.gtk_window_set_default_size)(window, 1280, 800);
        let view = (api.webkit_web_view_new)();
        (api.webkit_settings_set_enable_webgl)((api.webkit_web_view_get_settings)(view), 1);
        app.window.store(window, Ordering::Relaxed);
        app.view.store(view, Ordering::Relaxed);
        connect(api, window, c"delete-event", on_delete as *const c_void);
        connect(api, view, c"decide-policy", on_decide as *const c_void);
        connect(api, view, c"context-menu", on_context_menu as *const c_void);
        connect(api, view, c"permission-request", on_permission as *const c_void);
        (api.gtk_container_add)(window, view);
        (api.webkit_web_view_load_uri)(view, page.as_ptr());
        (api.gtk_widget_show_all)(window);
        (api.gtk_main)();
    }
    Ok(())
}

/// A C string of text with no NUL in it (the title, the id, a loopback URL).
fn text(text: &str) -> CString {
    CString::new(text).unwrap_or_default()
}

/// # Safety
/// `object` is a live GObject and `handler` an `extern "C"` fn with the
/// signal's signature.
unsafe fn connect(api: &Api, object: Object, signal: &CStr, handler: *const c_void) {
    // SAFETY: as above; no data or destroy notify, default flags.
    unsafe {
        (api.g_signal_connect_data)(object, signal.as_ptr(), handler, ptr::null_mut(), ptr::null(), 0);
    }
}

/// The window's close: hide it, send the page away so it saves, quit soon.
unsafe extern "C" fn on_delete(_window: Object, _event: *mut c_void, _data: *mut c_void) -> Gboolean {
    let Some(app) = APP.get() else { return 0 };
    if app.closing.swap(true, Ordering::Relaxed) {
        return 1;
    }
    let blank = text("about:blank");
    // SAFETY: on GTK's thread, with the window and view `run` made.
    unsafe {
        (app.api.gtk_widget_hide)(app.window.load(Ordering::Relaxed));
        (app.api.webkit_web_view_load_uri)(app.view.load(Ordering::Relaxed), blank.as_ptr());
        (app.api.g_timeout_add)(LAST_SAVE_MS, on_quit as *const c_void, ptr::null_mut());
    }
    1
}

unsafe extern "C" fn on_quit(_data: *mut c_void) -> Gboolean {
    if let Some(app) = APP.get() {
        // SAFETY: on GTK's thread, inside gtk_main.
        unsafe { (app.api.gtk_main_quit)() };
    }
    0
}

/// Navigations stay on the server (and `about:blank` once closing); every
/// other is refused. Responses are left to WebKit.
unsafe extern "C" fn on_decide(_view: Object, decision: Object, kind: c_int, _data: *mut c_void) -> Gboolean {
    let Some(app) = APP.get() else { return 0 };
    if kind >= DECISION_RESPONSE {
        return 0;
    }
    // SAFETY: a navigation decision, as `kind` says; the URI is borrowed
    // from the request for this call.
    unsafe {
        let action = (app.api.webkit_navigation_policy_decision_get_navigation_action)(decision);
        let request = (app.api.webkit_navigation_action_get_request)(action);
        let uri = (app.api.webkit_uri_request_get_uri)(request);
        let uri = if uri.is_null() { "" } else { CStr::from_ptr(uri).to_str().unwrap_or_default() };
        if allowed(&app.base, uri, app.closing.load(Ordering::Relaxed)) {
            return 0;
        }
        (app.api.webkit_policy_decision_ignore)(decision);
    }
    1
}

/// Whether the view may go to `uri`.
fn allowed(base: &str, uri: &str, closing: bool) -> bool {
    uri.starts_with(base) || uri == base.trim_end_matches('/') || (closing && uri == "about:blank")
}

/// No right-click menu: it would offer Back, Reload and the like.
unsafe extern "C" fn on_context_menu(
    _view: Object,
    _menu: Object,
    _event: *mut c_void,
    _hit: Object,
    _data: *mut c_void,
) -> Gboolean {
    1
}

/// Pointer lock is allowed; anything else the page asks for is refused.
unsafe extern "C" fn on_permission(_view: Object, request: Object, _data: *mut c_void) -> Gboolean {
    let Some(app) = APP.get() else { return 0 };
    // SAFETY: `request` is the signal's WebKitPermissionRequest.
    unsafe {
        let pointer_lock = (app.api.webkit_pointer_lock_permission_request_get_type)();
        if (app.api.g_type_check_instance_is_a)(request, pointer_lock) != 0 {
            (app.api.webkit_permission_request_allow)(request);
        } else {
            (app.api.webkit_permission_request_deny)(request);
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn only_the_server_and_blank_on_closing_are_allowed() {
        let base = "http://127.0.0.1:4100/";
        assert!(allowed(base, "http://127.0.0.1:4100/", false));
        assert!(allowed(base, "http://127.0.0.1:4100", false));
        assert!(allowed(base, "http://127.0.0.1:4100/assets/index.js", false));
        assert!(!allowed(base, "http://127.0.0.1:41000/", false));
        assert!(!allowed(base, "https://example.com/", false));
        assert!(!allowed(base, "about:blank", false));
        assert!(allowed(base, "about:blank", true));
    }
}
