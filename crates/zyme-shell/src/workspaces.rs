//! The session's five workspaces, through Wayfire's IPC socket.
//!
//! This is the thin Linux platform layer for the top bar's workspace cells and
//! the taskbar (`CONTEXT.md` §4.2), Wayfire's alone: the session's compositor
//! runs a 5 × 1 grid of workspaces (`vswitch`, bound to Super+1–5 and
//! Shift+Super+1–5 in the base config), and the shell asks it which workspace
//! is current, which window sits on which, and to switch.
//!
//! The socket is the `ipc` plugin's, named by `$WAYFIRE_SOCKET` (which the
//! plugin sets before `autostart` starts the shell). A message either way is
//! a 4-byte length in the host's byte order, then that many bytes of JSON;
//! a request is `{"method": …, "data": {…}}`. The methods are `ipc-rules`'
//! and `vswitch`'s, as Wayfire 0.9 (Debian trixie) has them:
//!
//! - `window-rules/events/watch` subscribes a connection to events; each one
//!   that can move a window between workspaces, switch the workspace or move
//!   focus makes the shell read everything again;
//! - `window-rules/get-focused-output` and `window-rules/list-views` are that
//!   read: the output's current workspace, its grid and size, and every view
//!   with its geometry, relative to the current workspace (Wayfire lays the
//!   other workspaces out beside it, a screen apart), its id and its title;
//! - `vswitch/set-workspace` switches (a top-bar cell clicked), and
//!   `window-rules/focus-view` raises and focuses a window by its id (a
//!   taskbar cell clicked: each cell is one view, [391]).
//!
//! Where there's no socket (Hyprland on the dev host, the window shape, the
//! contained world) `watch` returns `None` and the taskbar keeps to the
//! compositor's window list (`toplevels.rs`) or the shell's children.
//!
//! Events arrive on one connection, read by a thread of its own; the reads
//! and requests use others, so the UI never waits on the compositor.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use crate::toplevels::Window;

/// How many workspaces the session has: the base config's `vwidth`.
pub const COUNT: usize = 5;

/// A message longer than Wayfire's own limit (1 MiB) is refused.
const MAX_MESSAGE: usize = 1 << 20;

/// What's waited for on a request before the compositor counts as gone.
const PATIENCE: Duration = Duration::from_secs(2);

/// The events after which the shell reads the workspaces again. Not
/// `view-geometry-changed`: a window dragged about stays on its workspace,
/// and it would fire on every frame of the drag.
const EVENTS: [&str; 9] = [
    "view-mapped",
    "view-unmapped",
    "view-focused",
    "view-app-id-changed",
    "view-workspace-changed",
    "view-set-output",
    "wset-workspace-changed",
    "output-added",
    "output-removed",
];

/// A window's new title, for its cell's hover tag ([391]). Asked for apart
/// from `EVENTS`: were this Wayfire's `ipc-rules` without it, the watch is
/// made again without it, and a title is read with the next of the others.
const TITLE_EVENT: &str = "view-title-changed";

/// What the bar and the taskbar show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    /// The current workspace, from 0.
    pub current: usize,
    /// Which workspaces hold a window.
    pub occupied: [bool; COUNT],
    /// The current workspace's windows, oldest first.
    pub windows: Vec<Window>,
}

/// One window as Wayfire lists it.
#[derive(Debug, Clone, PartialEq)]
struct View {
    id: u64,
    app_id: String,
    title: String,
    activated: bool,
    /// From 0; `None` for a sticky view, which is on all of them.
    workspace: Option<usize>,
}

/// The output the bars are on, and what Wayfire last said about it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Desk {
    output: u64,
    current: usize,
    views: Vec<View>,
}

impl Desk {
    /// Reads `get-focused-output`'s `info` and `list-views`' array.
    fn read(output: &Value, views: &Value) -> Option<Desk> {
        let id = output.get("id")?.as_u64()?;
        let width = output.pointer("/geometry/width")?.as_i64().filter(|width| *width > 0)?;
        let x = output.pointer("/workspace/x")?.as_i64()?;
        let grid = output.pointer("/workspace/grid_width")?.as_i64()?.max(1);
        let views = views
            .as_array()?
            .iter()
            .filter(|view| {
                view.get("output-id").and_then(Value::as_u64) == Some(id)
                    && view.get("role").and_then(Value::as_str) == Some("toplevel")
                    && view.get("type").and_then(Value::as_str) == Some("toplevel")
                    && view.get("mapped").and_then(Value::as_bool) == Some(true)
            })
            .filter_map(|view| {
                let sticky = view.get("sticky").and_then(Value::as_bool).unwrap_or(false);
                let geometry = view.get("geometry")?;
                let left = geometry.get("x")?.as_i64()?;
                let span = geometry.get("width")?.as_i64()?;
                // The workspace its middle is on, as Wayfire's own
                // `get_view_main_workspace` reckons it.
                let column = (x + (left + span / 2).div_euclid(width)).clamp(0, grid - 1);
                Some(View {
                    id: view.get("id")?.as_u64()?,
                    app_id: view.get("app-id").and_then(Value::as_str).unwrap_or_default().to_owned(),
                    title: view.get("title").and_then(Value::as_str).unwrap_or_default().to_owned(),
                    activated: view.get("activated").and_then(Value::as_bool).unwrap_or(false),
                    workspace: (!sticky).then(|| usize::try_from(column).unwrap_or(0)),
                })
            })
            .collect();
        Some(Desk { output: id, current: usize::try_from(x).unwrap_or(0), views })
    }

    fn shown(&self) -> Shown {
        let mut occupied = [false; COUNT];
        for view in &self.views {
            if let Some(cell) = view.workspace.and_then(|workspace| occupied.get_mut(workspace)) {
                *cell = true;
            }
        }
        let mut here: Vec<&View> =
            self.views.iter().filter(|view| view.workspace.is_none_or(|w| w == self.current)).collect();
        here.sort_by_key(|view| view.id);
        let windows = here
            .iter()
            .map(|view| Window {
                id: view.id,
                app_id: view.app_id.clone(),
                title: view.title.clone(),
                activated: view.activated,
            })
            .collect();
        Shown { current: self.current, occupied, windows }
    }

    /// Whether view `id` is a window on the current workspace, as its cell
    /// was drawn from: one closed or moved away since is left alone.
    fn here(&self, id: u64) -> bool {
        self.views.iter().any(|view| view.id == id && view.workspace.is_none_or(|w| w == self.current))
    }
}

/// Writes one message: its length, then its JSON.
fn send(stream: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    let length =
        u32::try_from(body.len()).ok().filter(|_| body.len() <= MAX_MESSAGE).ok_or(io::ErrorKind::InvalidInput)?;
    stream.write_all(&length.to_ne_bytes())?;
    stream.write_all(&body)?;
    stream.flush()
}

/// Reads one message.
fn receive(stream: &mut impl Read) -> io::Result<Value> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = usize::try_from(u32::from_ne_bytes(length)).unwrap_or(usize::MAX);
    if length > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "a message longer than Wayfire sends"));
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}

/// Calls `method` and returns its answer, or Wayfire's `error` as one.
fn call(stream: &mut (impl Read + Write), method: &str, data: Value) -> io::Result<Value> {
    send(stream, &json!({ "method": method, "data": data }))?;
    let answer = receive(stream)?;
    match answer.get("error").and_then(Value::as_str) {
        Some(error) => Err(io::Error::other(format!("{method}: {error}"))),
        None => Ok(answer),
    }
}

/// Reads the workspaces afresh over `stream`.
fn read_desk(stream: &mut (impl Read + Write)) -> io::Result<Desk> {
    let output = call(stream, "window-rules/get-focused-output", json!({}))?;
    let views = call(stream, "window-rules/list-views", json!({}))?;
    output
        .get("info")
        .and_then(|info| Desk::read(info, &views))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no output, or one Wayfire described oddly"))
}

fn connect(socket: &PathBuf) -> io::Result<UnixStream> {
    let stream = UnixStream::connect(socket)?;
    stream.set_write_timeout(Some(PATIENCE))?;
    Ok(stream)
}

type Shared = Arc<Mutex<Desk>>;

fn lock(desk: &Shared) -> MutexGuard<'_, Desk> {
    // A panic elsewhere can't leave the desk half-written, so keep using it.
    desk.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The shell's handle on the workspaces.
pub struct Workspaces {
    socket: PathBuf,
    desk: Shared,
}

impl Workspaces {
    /// Switches to workspace `index` (from 0), as Super+number would.
    pub fn switch(&self, index: usize) {
        if index >= COUNT {
            return;
        }
        let output = lock(&self.desk).output;
        self.request("vswitch/set-workspace", json!({ "x": index, "y": 0, "output-id": output }));
    }

    /// Raises and focuses view `id`, a cell's own window ([391]), while
    /// it's on the current workspace.
    pub fn activate(&self, id: u64) {
        if lock(&self.desk).here(id) {
            self.request("window-rules/focus-view", json!({ "id": id }));
        }
    }

    /// Sends a request on a connection of its own, off the UI thread.
    fn request(&self, method: &'static str, data: Value) {
        let socket = self.socket.clone();
        std::thread::spawn(move || {
            let answered = connect(&socket).and_then(|mut stream| {
                stream.set_read_timeout(Some(PATIENCE))?;
                call(&mut stream, method, data)
            });
            if let Err(err) = answered {
                eprintln!("zyme-shell: the compositor didn't switch or focus: {err}");
            }
        });
    }
}

/// Subscribes `stream` to `EVENTS` and a title's change, or to `EVENTS`
/// alone where Wayfire refuses that one.
fn subscribe(stream: &mut (impl Read + Write)) -> io::Result<()> {
    let mut events = EVENTS.to_vec();
    events.push(TITLE_EVENT);
    call(stream, "window-rules/events/watch", json!({ "events": events }))
        .or_else(|_| call(stream, "window-rules/events/watch", json!({ "events": EVENTS })))
        .map(drop)
}

/// Starts following the workspaces, or returns `None` where Wayfire's IPC
/// isn't there. `on_change` runs on the follower's thread with what to show,
/// once at the start and whenever it changes.
pub fn watch(on_change: impl Fn(Shown) + Send + 'static) -> Option<Workspaces> {
    let socket = PathBuf::from(std::env::var_os("WAYFIRE_SOCKET")?);
    let started = (|| {
        let mut events = connect(&socket)?;
        events.set_read_timeout(Some(PATIENCE))?;
        subscribe(&mut events)?;
        // Events come when they come.
        events.set_read_timeout(None)?;
        let mut reads = connect(&socket)?;
        reads.set_read_timeout(Some(PATIENCE))?;
        let desk = read_desk(&mut reads)?;
        Ok::<_, io::Error>((events, reads, desk))
    })();
    let (mut events, mut reads, desk) = match started {
        Ok(started) => started,
        Err(err) => {
            eprintln!("zyme-shell: no workspaces from the compositor ({}): {err}", socket.display());
            return None;
        }
    };
    let mut shown = desk.shown();
    on_change(shown.clone());
    let shared = Shared::new(Mutex::new(desk));
    let following = Arc::clone(&shared);
    std::thread::spawn(move || {
        let lost = loop {
            match receive(&mut events) {
                Ok(event) if event.get("event").is_some() => {}
                Ok(_) => continue,
                Err(err) => break err,
            }
            let desk = match read_desk(&mut reads) {
                Ok(desk) => desk,
                Err(err) => break err,
            };
            let now = desk.shown();
            *lock(&following) = desk;
            if now != shown {
                shown = now;
                on_change(shown.clone());
            }
        };
        eprintln!("zyme-shell: lost the compositor's workspaces: {lost}");
    });
    Some(Workspaces { socket, desk: shared })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1920-wide output on workspace `x` of five.
    fn output(x: i64) -> Value {
        json!({
            "id": 1,
            "name": "Virtual-1",
            "geometry": { "x": 0, "y": 0, "width": 1920, "height": 1080 },
            "workarea": { "x": 0, "y": 44, "width": 1920, "height": 992 },
            "wset-index": 1,
            "workspace": { "x": x, "y": 0, "grid_width": 5, "grid_height": 1 }
        })
    }

    fn view(id: u64, app_id: &str, x: i64, activated: bool) -> Value {
        json!({
            "id": id,
            "app-id": app_id,
            "title": "",
            "geometry": { "x": x, "y": 100, "width": 800, "height": 600 },
            "output-id": 1,
            "role": "toplevel",
            "type": "toplevel",
            "mapped": true,
            "activated": activated,
            "sticky": false,
            "minimized": false
        })
    }

    fn app_ids(shown: &Shown) -> Vec<&str> {
        shown.windows.iter().map(|window| window.app_id.as_str()).collect()
    }

    #[test]
    fn a_window_is_on_the_workspace_its_middle_is_on() {
        // Current is 1 (the second); Wayfire lays the others out a screen
        // apart, relative to it.
        let views = json!([
            view(7, "zyme-z", 3 * 1920 + 100, false),
            view(3, "foot", 400, true),
            view(5, "zyme-files", -1920 + 1500, false),
            view(9, "zyme-write", -1920 + 1500 + 300, false),
        ]);
        let desk = Desk::read(&output(1), &views).expect("a desk");
        let shown = desk.shown();
        assert_eq!(shown.current, 1);
        // Files' middle is 20px short of the current one; Write's is on it.
        assert_eq!(shown.occupied, [true, true, false, false, true]);
        assert_eq!(app_ids(&shown), ["foot", "zyme-write"], "the current workspace's, oldest first");
        assert!(shown.windows[0].activated);
        assert!(!desk.here(7), "Z is on another workspace");
        assert!(desk.here(3));
    }

    /// Each of an app's windows here is one, by its view id and with its
    /// title ([391]), so each gets a cell of its own; one on another
    /// workspace is none of them.
    #[test]
    fn each_window_here_is_its_own_view_with_its_title() {
        let mut first = view(4, "foot", 200, false);
        first["title"] = json!("~/Zyme");
        let mut second = view(8, "foot", 300, true);
        second["title"] = json!("htop");
        let views = json!([second, view(2, "foot", 1920 + 100, false), first]);
        let desk = Desk::read(&output(0), &views).expect("a desk");
        let windows = desk.shown().windows;
        let seen: Vec<_> = windows.iter().map(|w| (w.id, w.title.as_str(), w.activated)).collect();
        assert_eq!(seen, [(4, "~/Zyme", false), (8, "htop", true)], "oldest first, not the next workspace's");
        assert!(desk.here(4) && desk.here(8) && !desk.here(2) && !desk.here(99));

        // Through the bar: two cells, each carrying its own view.
        let mut bar = crate::pins::Bar::default();
        bar.set_windows(windows);
        let cells: Vec<_> = bar.cells(&[]).iter().map(|c| (c.window.to_string(), c.tag.to_string())).collect();
        assert_eq!(cells, [("4".to_owned(), "~/Zyme".to_owned()), ("8".to_owned(), "htop".to_owned())]);
    }

    /// A cell clicked asks Wayfire to focus its own view, by id, and no
    /// other; a view gone from here is left alone.
    #[test]
    fn a_cell_raises_its_own_view() {
        let dir = std::env::temp_dir().join(format!("zyme-shell-focus-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        let socket = dir.join("wayfire.sock");
        let listener = std::os::unix::net::UnixListener::bind(&socket).expect("a socket");
        let views = json!([view(4, "foot", 200, true), view(8, "foot", 300, false), view(2, "foot", 1920, false)]);
        let desk = Desk::read(&output(0), &views).expect("a desk");
        let workspaces = Workspaces { socket, desk: Shared::new(Mutex::new(desk)) };

        workspaces.activate(2);
        workspaces.activate(8);
        let (mut end, _) = listener.accept().expect("the shell connects");
        let request = receive(&mut end).expect("a request");
        send(&mut end, &json!({ "result": "ok" })).expect("answered");
        assert_eq!(request["method"], "window-rules/focus-view");
        assert_eq!(request["data"]["id"], 8, "the second foot's own view, not the first's");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The watch asks for a title's change too, and asks again without it
    /// where Wayfire doesn't know that event.
    #[test]
    fn the_watch_asks_for_titles_where_wayfire_has_them() {
        for knows_titles in [true, false] {
            let (mut shell, compositor) = UnixStream::pair().expect("a pair");
            let asked = Arc::new(Mutex::new(Vec::new()));
            let log = Arc::clone(&asked);
            wayfire(compositor, move |_, data| {
                let events = data["events"].as_array().cloned().unwrap_or_default();
                let titled = events.contains(&json!(TITLE_EVENT));
                log.lock().expect("log").push(titled);
                if titled && !knows_titles {
                    json!({ "error": "Event not found: \"view-title-changed\"" })
                } else {
                    json!({ "result": "ok" })
                }
            });
            subscribe(&mut shell).expect("subscribed");
            let asked = asked.lock().expect("log").clone();
            assert_eq!(asked, if knows_titles { vec![true] } else { vec![true, false] });
        }
    }

    #[test]
    fn panels_other_outputs_and_unmapped_views_are_left_out_and_sticky_ones_are_everywhere() {
        let mut panel = view(1, "zyme-shell", 0, false);
        panel["type"] = json!("panel");
        panel["role"] = json!("desktop-environment");
        let mut elsewhere = view(2, "foot", 0, false);
        elsewhere["output-id"] = json!(2);
        let mut unmapped = view(3, "foot", 0, false);
        unmapped["mapped"] = json!(false);
        let mut sticky = view(4, "zyme-look", 2 * 1920, false);
        sticky["sticky"] = json!(true);
        let views = json!([panel, elsewhere, unmapped, sticky]);
        let shown = Desk::read(&output(0), &views).expect("a desk").shown();
        assert_eq!(shown.occupied, [false; COUNT], "a sticky window marks no workspace");
        assert_eq!(app_ids(&shown), ["zyme-look"]);
    }

    #[test]
    fn a_window_off_the_grid_counts_on_its_nearest_workspace() {
        let views = json!([view(1, "foot", 9 * 1920, false), view(2, "zyme-z", -3 * 1920, false)]);
        let shown = Desk::read(&output(4), &views).expect("a desk").shown();
        assert_eq!(shown.occupied, [false, true, false, false, true]);
    }

    #[test]
    fn an_output_wayfire_describes_oddly_is_no_desk() {
        assert_eq!(Desk::read(&Value::Null, &json!([])), None);
        let mut zero = output(0);
        zero["geometry"]["width"] = json!(0);
        assert_eq!(Desk::read(&zero, &json!([])), None);
    }

    #[test]
    fn messages_are_a_length_then_json() {
        let mut wire = Vec::new();
        send(&mut wire, &json!({ "method": "window-rules/list-views", "data": {} })).expect("sent");
        let length = u32::from_ne_bytes(wire[..4].try_into().expect("4 bytes"));
        assert_eq!(usize::try_from(length).expect("small"), wire.len() - 4);
        let back = receive(&mut wire.as_slice()).expect("read back");
        assert_eq!(back["method"], "window-rules/list-views");

        let mut huge = Vec::from(u32::MAX.to_ne_bytes());
        huge.extend_from_slice(b"{}");
        assert!(receive(&mut huge.as_slice()).is_err(), "longer than Wayfire sends");
    }

    /// A stand-in for Wayfire on the other end of a socket pair: answers each
    /// request with what `answer` gives for its method.
    fn wayfire(mut end: UnixStream, answer: impl Fn(&str, &Value) -> Value + Send + 'static) {
        std::thread::spawn(move || {
            while let Ok(request) = receive(&mut end) {
                let method = request["method"].as_str().unwrap_or_default().to_owned();
                if send(&mut end, &answer(&method, &request["data"])).is_err() {
                    break;
                }
            }
        });
    }

    #[test]
    fn the_desk_is_read_over_the_socket() {
        let (mut shell, compositor) = UnixStream::pair().expect("a pair");
        wayfire(compositor, |method, _| match method {
            "window-rules/get-focused-output" => json!({ "result": "ok", "info": output(2) }),
            "window-rules/list-views" => json!([view(1, "foot", 0, true), view(2, "zyme-z", -1920, false)]),
            _ => json!({ "error": "no such method" }),
        });
        let shown = read_desk(&mut shell).expect("read").shown();
        assert_eq!(shown.current, 2);
        assert_eq!(shown.occupied, [false, true, true, false, false]);
        assert_eq!(app_ids(&shown), ["foot"]);

        let refused = call(&mut shell, "vswitch/set-workspace", json!({})).expect_err("an error");
        assert_eq!(refused.to_string(), "vswitch/set-workspace: no such method");
    }
}
