//! The windows already open when the mode changes ([355]): tiled on the way
//! into Tiled mode, floated on the way out, through Wayfire's IPC socket.
//!
//! *Why the session does this and not the plugin:* Wayfire 0.9's
//! `simple-tile` (trixie) tiles a window when it opens, and only then. Its
//! `init` attaches nothing already open, so loading it alone would leave the
//! open windows floating until they were closed and opened again. And its
//! `fini` drops its trees without giving a tiled window back the moves and
//! resizes tiling took from it (`set_allowed_actions(VIEW_ALLOW_WS_CHANGE)`,
//! put back only when a window is detached), so unloading it alone would
//! leave those windows stuck where they were. Its IPC method
//! `simple-tile/set-layout` does both properly: given a workspace's tree of
//! view ids it tiles those views, and it detaches every view it had there
//! that the tree leaves out, giving each its moves back. So the follower
//! ([`Regenerate`](crate::wayfire::Regenerate)):
//!
//! - **into Tiled:** writes the config with the plugin, waits for Wayfire
//!   to load it (its method answers), then sets each workspace's tree to
//!   the windows on it, oldest on the left, side by side, as the plugin
//!   would have placed them opening one by one;
//! - **out of Tiled:** first sets every workspace's tree to an empty one,
//!   so every window floats again where it is, then writes the config
//!   without the plugin, and Wayfire unloads it.
//!
//! Which windows tile is the plugin's own rule (`can_tile_view`): mapped
//! toplevels with no parent and not of one fixed size; a minimised or
//! sticky one is left floating. A window counts on the workspace its middle
//! is on, as the shell reckons it (`zyme-shell`'s `workspaces.rs`).
//!
//! The socket is the `ipc` plugin's, named by `$WAYFIRE_SOCKET`; a message
//! either way is a 4-byte length in the host's byte order, then JSON. The
//! methods are `ipc-rules`' (`window-rules/list-wsets`, `list-outputs`,
//! `list-views`) and `simple-tile`'s (`get-layout`, `set-layout`), as
//! Wayfire 0.9.0 has them. **Not yet seen in a running session.**

use std::collections::BTreeMap;
use std::io;

use serde_json::{Value, json};

/// The windows open, told to tile or float as the mode changes.
pub trait Windows: std::fmt::Debug {
    /// Every window floats again. Called before the config without
    /// `simple-tile` is written, while the plugin is still loaded.
    fn float_all(&mut self) -> io::Result<()>;
    /// Every window that can tile is tiled. Called after the config with
    /// `simple-tile` is written.
    fn tile_all(&mut self) -> io::Result<()>;
}

/// One workspace's tiling: the windows on it, left to right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The workspace set (an output's workspaces), as Wayfire indexes it.
    pub wset: u64,
    pub x: u64,
    pub y: u64,
    /// View ids, oldest first. Empty floats every window there.
    pub views: Vec<u64>,
}

impl Layout {
    /// `simple-tile/set-layout`'s data: the windows side by side, each an
    /// equal share (Wayfire's `vertical-split` lays its children along the
    /// width).
    pub fn request(&self) -> Value {
        let children: Vec<Value> = self.views.iter().map(|id| json!({"weight": 1, "view-id": id})).collect();
        json!({
            "wset-index": self.wset,
            "workspace": {"x": self.x, "y": self.y},
            "layout": {"vertical-split": children},
        })
    }
}

/// A workspace set from `list-wsets`: its index, its output and grid.
struct Wset {
    index: u64,
    output: Option<u64>,
    current: (i64, i64),
    grid: (i64, i64),
}

fn wsets(list: &Value) -> Vec<Wset> {
    let Some(list) = list.as_array() else { return Vec::new() };
    list.iter()
        .filter_map(|wset| {
            let workspace = wset.get("workspace")?;
            let number = |key: &str| workspace.get(key).and_then(Value::as_i64);
            Some(Wset {
                index: wset.get("index")?.as_u64()?,
                output: wset.get("output-id").and_then(Value::as_u64),
                current: (number("x")?, number("y")?),
                grid: (number("grid_width")?.max(1), number("grid_height")?.max(1)),
            })
        })
        .collect()
}

/// Every workspace of every set with an empty tree: every window floats.
pub fn floated(list_wsets: &Value) -> Vec<Layout> {
    let mut layouts = Vec::new();
    for wset in wsets(list_wsets) {
        for x in 0..wset.grid.0 {
            for y in 0..wset.grid.1 {
                let (Ok(x), Ok(y)) = (u64::try_from(x), u64::try_from(y)) else { continue };
                layouts.push(Layout { wset: wset.index, x, y, views: Vec::new() });
            }
        }
    }
    layouts
}

/// Whether simple-tile would tile `view` as it opened (`can_tile_view` and
/// `tile_by_default = all`), and it's somewhere one workspace's tree can
/// hold it.
fn tiles(view: &Value) -> bool {
    let text = |key: &str| view.get(key).and_then(Value::as_str);
    let flag = |key: &str| view.get(key).and_then(Value::as_bool).unwrap_or(false);
    let size = |key: &str| {
        let size = view.get(key)?;
        Some((size.get("width")?.as_i64()?, size.get("height")?.as_i64()?))
    };
    let fixed = match (size("min-size"), size("max-size")) {
        (Some(min), Some(max)) => min == max && min.0 > 0 && min.1 > 0,
        _ => false,
    };
    text("role") == Some("toplevel")
        && text("type") == Some("toplevel")
        && flag("mapped")
        && !flag("minimized")
        && !flag("sticky")
        && view.get("parent").and_then(Value::as_i64) == Some(-1)
        && !fixed
}

/// The open windows' tiling: each workspace that has a window that can
/// tile, with those windows oldest first. Read from `list-wsets`,
/// `list-outputs` and `list-views`; a view's geometry is relative to its
/// output's current workspace, the others laid out a screen apart.
pub fn tiled(list_wsets: &Value, list_outputs: &Value, list_views: &Value) -> Vec<Layout> {
    let outputs: BTreeMap<u64, (i64, i64)> = list_outputs
        .as_array()
        .map(|outputs| {
            outputs
                .iter()
                .filter_map(|output| {
                    let geometry = output.get("geometry")?;
                    let width = geometry.get("width")?.as_i64().filter(|width| *width > 0)?;
                    let height = geometry.get("height")?.as_i64().filter(|height| *height > 0)?;
                    Some((output.get("id")?.as_u64()?, (width, height)))
                })
                .collect()
        })
        .unwrap_or_default();
    let views = list_views.as_array().map(Vec::as_slice).unwrap_or_default();
    let mut layouts = Vec::new();
    for wset in wsets(list_wsets) {
        // A set with no output has no screen to tile on.
        let Some(&(width, height)) = wset.output.and_then(|id| outputs.get(&id)) else { continue };
        let mut placed: BTreeMap<(i64, i64), Vec<u64>> = BTreeMap::new();
        for view in views.iter().filter(|view| tiles(view)) {
            if view.get("wset-index").and_then(Value::as_u64) != Some(wset.index) {
                continue;
            }
            let (Some(id), Some(geometry)) = (view.get("id").and_then(Value::as_u64), view.get("geometry")) else {
                continue;
            };
            let number = |key: &str| geometry.get(key).and_then(Value::as_i64);
            let (Some(left), Some(top), Some(span), Some(rise)) =
                (number("x"), number("y"), number("width"), number("height"))
            else {
                continue;
            };
            let x = (wset.current.0 + (left + span / 2).div_euclid(width)).clamp(0, wset.grid.0 - 1);
            let y = (wset.current.1 + (top + rise / 2).div_euclid(height)).clamp(0, wset.grid.1 - 1);
            placed.entry((x, y)).or_default().push(id);
        }
        for ((x, y), mut ids) in placed {
            let (Ok(x), Ok(y)) = (u64::try_from(x), u64::try_from(y)) else { continue };
            ids.sort_unstable();
            layouts.push(Layout { wset: wset.index, x, y, views: ids });
        }
    }
    layouts
}

#[cfg(unix)]
pub use socket::Wayfire;

/// Off Linux there's no Wayfire: no windows to move.
#[cfg(not(unix))]
#[derive(Debug, Clone)]
pub struct Wayfire;

#[cfg(not(unix))]
impl Wayfire {
    pub fn from_env() -> Option<Wayfire> {
        None
    }
}

#[cfg(not(unix))]
impl Windows for Wayfire {
    fn float_all(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn tile_all(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(unix)]
mod socket {
    use std::io::{self, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};

    use super::{Layout, Windows, floated, tiled};

    /// A message longer than Wayfire's own limit (1 MiB) is refused.
    const MAX_MESSAGE: usize = 1 << 20;

    /// What's waited for on one request before Wayfire counts as gone.
    const PATIENCE: Duration = Duration::from_secs(2);

    /// How long the plugin is given to load after the config naming it is
    /// written: Wayfire sees the file within a frame or two; this is slack.
    pub(super) const LOADING: Duration = Duration::from_secs(5);

    /// How often a plugin still loading is asked again.
    const AGAIN: Duration = Duration::from_millis(100);

    /// Wayfire's IPC socket.
    #[derive(Debug, Clone)]
    pub struct Wayfire {
        socket: PathBuf,
    }

    impl Wayfire {
        /// The session's socket, from `$WAYFIRE_SOCKET` (set by the `ipc`
        /// plugin for what Wayfire starts). `None` outside the session.
        pub fn from_env() -> Option<Wayfire> {
            Some(Wayfire { socket: PathBuf::from(std::env::var_os("WAYFIRE_SOCKET")?) })
        }

        fn connect(&self) -> io::Result<UnixStream> {
            let stream = UnixStream::connect(&self.socket)?;
            stream.set_read_timeout(Some(PATIENCE))?;
            stream.set_write_timeout(Some(PATIENCE))?;
            Ok(stream)
        }
    }

    impl Windows for Wayfire {
        fn float_all(&mut self) -> io::Result<()> {
            float_over(&mut self.connect()?)
        }

        fn tile_all(&mut self) -> io::Result<()> {
            tile_over(&mut self.connect()?, LOADING)
        }
    }

    /// Writes one message: its length, then its JSON.
    pub(super) fn send(stream: &mut impl Write, message: &Value) -> io::Result<()> {
        let body = serde_json::to_vec(message)?;
        let length =
            u32::try_from(body.len()).ok().filter(|_| body.len() <= MAX_MESSAGE).ok_or(io::ErrorKind::InvalidInput)?;
        stream.write_all(&length.to_ne_bytes())?;
        stream.write_all(&body)?;
        stream.flush()
    }

    /// Reads one message.
    pub(super) fn receive(stream: &mut impl Read) -> io::Result<Value> {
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

    fn set(stream: &mut (impl Read + Write), layouts: &[Layout]) -> io::Result<()> {
        for layout in layouts {
            call(stream, "simple-tile/set-layout", layout.request())?;
        }
        Ok(())
    }

    /// Every workspace's tree emptied: every window floats where it is.
    pub(super) fn float_over(stream: &mut (impl Read + Write)) -> io::Result<()> {
        let wsets = call(stream, "window-rules/list-wsets", json!({}))?;
        set(stream, &floated(&wsets))
    }

    /// Waits up to `loading` for simple-tile to answer, then tiles the open
    /// windows.
    pub(super) fn tile_over(stream: &mut (impl Read + Write), loading: Duration) -> io::Result<()> {
        let wsets = call(stream, "window-rules/list-wsets", json!({}))?;
        let Some(first) = wsets.as_array().and_then(|list| list.first()).and_then(|wset| wset.get("index")).cloned()
        else {
            return Ok(());
        };
        let asked = Instant::now();
        let probe = json!({"wset-index": first, "workspace": {"x": 0, "y": 0}});
        while let Err(err) = call(stream, "simple-tile/get-layout", probe.clone()) {
            if asked.elapsed() >= loading {
                return Err(io::Error::other(format!("simple-tile didn't load: {err}")));
            }
            std::thread::sleep(AGAIN);
        }
        let outputs = call(stream, "window-rules/list-outputs", json!({}))?;
        let views = call(stream, "window-rules/list-views", json!({}))?;
        set(stream, &tiled(&wsets, &outputs, &views))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wset(index: u64, output: i64, current: i64) -> Value {
        json!({"index": index, "output-id": output, "workspace": {"x": current, "y": 0, "grid_width": 5, "grid_height": 1}})
    }

    fn view(id: u64, wset: u64, x: i64) -> Value {
        json!({
            "id": id, "role": "toplevel", "type": "toplevel", "mapped": true, "minimized": false,
            "sticky": false, "parent": -1, "wset-index": wset,
            "geometry": {"x": x, "y": 40, "width": 800, "height": 600},
            "min-size": {"width": 0, "height": 0}, "max-size": {"width": 0, "height": 0},
        })
    }

    fn outputs() -> Value {
        json!([{"id": 1, "geometry": {"x": 0, "y": 0, "width": 1920, "height": 1080}}])
    }

    #[test]
    fn the_open_windows_tile_on_their_workspaces_oldest_on_the_left() {
        let wsets = json!([wset(1, 1, 0)]);
        // Two on the first workspace (the newer listed first), one on the
        // third (two screens to the right), one straddling the edge with its
        // middle on the second.
        let views = json!([view(7, 1, 300), view(3, 1, 100), view(9, 1, 2 * 1920 + 50), view(4, 1, 1920 - 300)]);
        let layouts = tiled(&wsets, &outputs(), &views);
        assert_eq!(
            layouts,
            [
                Layout { wset: 1, x: 0, y: 0, views: vec![3, 7] },
                Layout { wset: 1, x: 1, y: 0, views: vec![4] },
                Layout { wset: 1, x: 2, y: 0, views: vec![9] },
            ]
        );
        assert_eq!(
            layouts[0].request(),
            json!({
                "wset-index": 1,
                "workspace": {"x": 0, "y": 0},
                "layout": {"vertical-split": [{"weight": 1, "view-id": 3}, {"weight": 1, "view-id": 7}]},
            })
        );
    }

    #[test]
    fn the_current_workspace_counts_and_the_grid_bounds_it() {
        // On workspace 4, a window a screen to the left is on 3, and one
        // far off the grid is on the last.
        let wsets = json!([wset(1, 1, 3)]);
        let views = json!([view(1, 1, -1920 + 100), view(2, 1, 9 * 1920)]);
        let layouts = tiled(&wsets, &outputs(), &views);
        assert_eq!(
            layouts.iter().map(|layout| (layout.x, layout.views.clone())).collect::<Vec<_>>(),
            [(2, vec![1]), (4, vec![2])]
        );
    }

    #[test]
    fn only_what_the_plugin_would_tile_is_tiled() {
        let with = |key: &str, value: Value| {
            let mut view = view(5, 1, 100);
            view[key] = value;
            view
        };
        let views = json!([
            with("parent", json!(2)),
            with("minimized", json!(true)),
            with("sticky", json!(true)),
            with("mapped", json!(false)),
            with("type", json!("panel")),
            with("role", json!("desktop-environment")),
            with("wset-index", json!(2)),
            with("min-size", json!({"width": 400, "height": 300})),
        ]);
        let mut fixed = view(6, 1, 100);
        fixed["min-size"] = json!({"width": 400, "height": 300});
        fixed["max-size"] = json!({"width": 400, "height": 300});
        let mut all = views.as_array().cloned().unwrap_or_default();
        all.push(fixed);
        let layouts = tiled(&json!([wset(1, 1, 0)]), &outputs(), &Value::Array(all));
        assert_eq!(layouts, [Layout { wset: 1, x: 0, y: 0, views: vec![5] }], "a minimum size alone still tiles");

        // A set with no output, or an output Wayfire describes oddly, tiles
        // nothing.
        assert!(tiled(&json!([wset(1, -1, 0)]), &outputs(), &json!([view(1, 1, 0)])).is_empty());
        assert!(tiled(&json!([wset(1, 1, 0)]), &json!([{"id": 1}]), &json!([view(1, 1, 0)])).is_empty());
        assert!(tiled(&json!({}), &json!(null), &json!(7)).is_empty());
    }

    #[test]
    fn floating_empties_every_workspace_of_every_set() {
        let layouts = floated(&json!([wset(1, 1, 2), wset(2, -1, 0)]));
        assert_eq!(layouts.len(), 10);
        assert!(layouts.iter().all(|layout| layout.views.is_empty()));
        assert_eq!(layouts[0].request()["layout"], json!({"vertical-split": []}));
        assert_eq!((layouts[9].wset, layouts[9].x, layouts[9].y), (2, 4, 0));
    }

    #[cfg(unix)]
    mod socket {
        use std::os::unix::net::UnixStream;
        use std::sync::mpsc;
        use std::time::Duration;

        use super::*;
        use crate::tiling::socket::{float_over, receive, send, tile_over};

        /// A Wayfire on the other end: answers each request with `answer`,
        /// and reports each method asked, with its data.
        fn wayfire(
            mut end: UnixStream,
            answer: impl Fn(&str, &Value) -> Value + Send + 'static,
        ) -> mpsc::Receiver<(String, Value)> {
            let (asked, heard) = mpsc::channel();
            std::thread::spawn(move || {
                while let Ok(message) = receive(&mut end) {
                    let method = message["method"].as_str().unwrap_or_default().to_owned();
                    let reply = answer(&method, &message["data"]);
                    if asked.send((method, message["data"].clone())).is_err() || send(&mut end, &reply).is_err() {
                        break;
                    }
                }
            });
            heard
        }

        fn lists(method: &str) -> Option<Value> {
            match method {
                "window-rules/list-wsets" => Some(json!([wset(1, 1, 0)])),
                "window-rules/list-outputs" => Some(outputs()),
                "window-rules/list-views" => Some(json!([view(4, 1, 0), view(2, 1, 900)])),
                _ => None,
            }
        }

        #[test]
        fn into_tiled_waits_for_the_plugin_then_tiles_the_open_windows() {
            let (mut follower, compositor) = UnixStream::pair().expect("a pair");
            let probes = std::sync::atomic::AtomicUsize::new(0);
            let heard = wayfire(compositor, move |method, _| {
                if let Some(list) = lists(method) {
                    return list;
                }
                match method {
                    // Still loading for the first two asks.
                    "simple-tile/get-layout" if probes.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < 2 => {
                        json!({"error": "No such method found!"})
                    }
                    _ => json!({"result": "ok"}),
                }
            });
            tile_over(&mut follower, Duration::from_secs(5)).expect("tiled");
            let asked: Vec<(String, Value)> = heard.try_iter().collect();
            let methods: Vec<&str> = asked.iter().map(|(method, _)| method.as_str()).collect();
            assert_eq!(
                methods,
                [
                    "window-rules/list-wsets",
                    "simple-tile/get-layout",
                    "simple-tile/get-layout",
                    "simple-tile/get-layout",
                    "window-rules/list-outputs",
                    "window-rules/list-views",
                    "simple-tile/set-layout",
                ]
            );
            let layout = &asked[6].1;
            assert_eq!(layout, &Layout { wset: 1, x: 0, y: 0, views: vec![2, 4] }.request());
        }

        #[test]
        fn a_plugin_that_never_loads_is_an_error_not_a_hang() {
            let (mut follower, compositor) = UnixStream::pair().expect("a pair");
            let _heard = wayfire(compositor, |method, _| {
                lists(method).unwrap_or_else(|| json!({"error": "No such method found!"}))
            });
            let err = tile_over(&mut follower, Duration::from_millis(250)).expect_err("never loads");
            assert!(err.to_string().contains("simple-tile didn't load"), "{err}");
        }

        #[test]
        fn out_of_tiled_empties_every_workspace() {
            let (mut follower, compositor) = UnixStream::pair().expect("a pair");
            let heard = wayfire(compositor, |method, _| lists(method).unwrap_or_else(|| json!({"result": "ok"})));
            float_over(&mut follower).expect("floated");
            let asked: Vec<(String, Value)> = heard.try_iter().collect();
            assert_eq!(asked[0].0, "window-rules/list-wsets");
            let set: Vec<&Value> =
                asked.iter().filter(|(method, _)| method == "simple-tile/set-layout").map(|(_, data)| data).collect();
            assert_eq!(set.len(), 5, "each of the five workspaces");
            assert!(set.iter().all(|data| data["layout"] == json!({"vertical-split": []})));
        }

        #[test]
        fn wayfires_error_stops_the_change() {
            let (mut follower, compositor) = UnixStream::pair().expect("a pair");
            let _heard = wayfire(compositor, |method, _| {
                lists(method)
                    .unwrap_or_else(|| json!({"result": "error", "error": "Cannot tile pending-unmapped views!"}))
            });
            let err = float_over(&mut follower).expect_err("refused");
            assert!(err.to_string().contains("pending-unmapped"), "{err}");
        }
    }
}
