//! The compositor's window list, through `wlr-foreign-toplevel-management`.
//!
//! This is the thin Linux platform layer for the taskbar (`CONTEXT.md` §4.2):
//! the compositor tells the shell which windows exist, which app each belongs
//! to and which one has focus, and the shell can ask it to focus one. It works
//! on any wlroots-style compositor (Hyprland on the dev host, Wayfire
//! in the session). Where the protocol is missing (macOS, Windows, X11, GNOME)
//! `watch` returns `None` and the shell falls back to tracking its own children.
//!
//! The listener runs on its own Wayland connection and thread, separate from
//! the shell's window, so the UI never blocks on the compositor.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::{
    self as handle, ZwlrForeignToplevelHandleV1,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::{
    self as manager, ZwlrForeignToplevelManagerV1,
};

/// One window, as the taskbar needs it ([391]: a cell for each).
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    /// Which window it is, for as long as it's open, so its cell keeps it:
    /// here the order the compositor announced it in (the protocol gives a
    /// handle no number), Wayfire's view id in `workspaces.rs`, the process
    /// id for one of the shell's own children. The oldest is the lowest.
    pub id: u64,
    pub app_id: String,
    /// Its title, for the cell's hover tag; "" where it has none.
    pub title: String,
    pub activated: bool,
}

struct Tracked {
    handle: ZwlrForeignToplevelHandleV1,
    /// What the compositor has confirmed with `done`.
    current: Option<Window>,
    /// Changes since the last `done`.
    pending: Window,
}

type Windows = Arc<Mutex<Vec<Tracked>>>;

fn lock(windows: &Windows) -> MutexGuard<'_, Vec<Tracked>> {
    // A panic elsewhere can't leave the list half-written, so keep using it.
    windows.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The shell's handle on the window list.
pub struct WindowList {
    connection: Connection,
    seat: WlSeat,
    windows: Windows,
}

impl WindowList {
    /// Raises and focuses the window with this id, while it's open.
    pub fn activate(&self, id: u64) {
        let windows = lock(&self.windows);
        if let Some(window) = windows.iter().find(|window| window.current.as_ref().is_some_and(|w| w.id == id)) {
            window.handle.activate(&self.seat);
            if let Err(err) = self.connection.flush() {
                eprintln!("zyme-shell: could not reach the compositor: {err}");
            }
        }
    }
}

impl WindowList {
    /// Asks every window but those of `except` to close, as its own close
    /// button would: an app with unsaved work can ask first (Power off and
    /// Restart, `power.rs`).
    pub fn close_all(&self, except: &str) {
        for window in lock(&self.windows).iter() {
            if window.current.as_ref().is_some_and(|current| current.app_id != except) {
                window.handle.close();
            }
        }
        if let Err(err) = self.connection.flush() {
            eprintln!("zyme-shell: could not reach the compositor: {err}");
        }
    }

    /// How many windows are open, not counting those of `except`.
    pub fn open(&self, except: &str) -> usize {
        lock(&self.windows)
            .iter()
            .filter(|window| window.current.as_ref().is_some_and(|current| current.app_id != except))
            .count()
    }
}

struct Listener {
    windows: Windows,
    /// The id the next window announced gets.
    next: u64,
    on_change: Box<dyn Fn(Vec<Window>) + Send>,
}

impl Listener {
    fn changed(&self) {
        let windows = lock(&self.windows);
        (self.on_change)(windows.iter().filter_map(|window| window.current.clone()).collect());
    }
}

/// Starts listening, or returns `None` when the compositor doesn't offer the
/// window list. `on_change` runs on the listener's thread with every window,
/// oldest first, each time one opens, closes or changes.
pub fn watch(on_change: impl Fn(Vec<Window>) + Send + 'static) -> Option<WindowList> {
    let connection = Connection::connect_to_env().ok()?;
    let (globals, mut queue) = registry_queue_init::<Listener>(&connection).ok()?;
    let qh = queue.handle();
    let manager: ZwlrForeignToplevelManagerV1 = globals.bind(&qh, 1..=3, ()).ok()?;
    let seat: WlSeat = globals.bind(&qh, 1..=1, ()).ok()?;

    let windows = Windows::default();
    let mut listener = Listener { windows: Arc::clone(&windows), next: 1, on_change: Box::new(on_change) };
    std::thread::spawn(move || {
        // Owns the manager so the subscription lives as long as the thread.
        let _manager = manager;
        while queue.blocking_dispatch(&mut listener).is_ok() {}
        eprintln!("zyme-shell: lost the compositor's window list");
    });
    Some(WindowList { connection, seat, windows })
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for Listener {
    fn event(
        listener: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let manager::Event::Toplevel { toplevel } = event {
            let id = listener.next;
            listener.next += 1;
            lock(&listener.windows).push(Tracked {
                handle: toplevel,
                current: None,
                pending: Window { id, app_id: String::new(), title: String::new(), activated: false },
            });
        }
    }

    event_created_child!(Listener, ZwlrForeignToplevelManagerV1, [
        manager::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for Listener {
    fn event(
        listener: &mut Self,
        proxy: &ZwlrForeignToplevelHandleV1,
        event: handle::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let mut windows = lock(&listener.windows);
        let Some(index) = windows.iter().position(|window| window.handle == *proxy) else { return };
        let window = &mut windows[index];
        match event {
            handle::Event::AppId { app_id } => window.pending.app_id = app_id,
            handle::Event::Title { title } => window.pending.title = title,
            handle::Event::State { state } => {
                window.pending.activated = state
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|bytes| u32::from_ne_bytes(*bytes) == handle::State::Activated as u32);
            }
            handle::Event::Done => {
                // A `done` can confirm nothing new, so only a real change
                // (a title's too, which the hover tag shows) is passed on.
                if window.current.as_ref() == Some(&window.pending) {
                    return;
                }
                window.current = Some(window.pending.clone());
                drop(windows);
                listener.changed();
            }
            handle::Event::Closed => {
                windows.remove(index).handle.destroy();
                drop(windows);
                listener.changed();
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Listener {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlSeat, ()> for Listener {
    fn event(_: &mut Self, _: &WlSeat, _: <WlSeat as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
