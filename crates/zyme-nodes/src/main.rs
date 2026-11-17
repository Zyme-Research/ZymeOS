//! Nodes: every app's input and output folders, as `io.json` sets
//! them (`zyme_io::config`), drawn as a node graph. One node per app, one per
//! folder however many apps use it, and a hairline wire for each input
//! (folder → app) and output (app → folder), so a chain like `~/Zyme` →
//! Promise → `~/Promise` → another app reads left to right.
//!
//! Every installed app that declares folders in its `.desktop` file
//! (`zyme_io::installed`, read once on opening) is shown from the start: one
//! not yet in `io.json` is a possible node on the defaults it would get,
//! drawn fainter. Showing it writes nothing; it turns real when the app is
//! opened and joins.
//!
//! It only looks, for now: dragging a node moves it and dragging empty
//! space pans, but nothing here writes `io.json`. Where nodes were put is
//! the app's own setting (`positions`); a node never put anywhere is placed
//! by the automatic layout (`layout`). The graph itself (`graph`) knows
//! nothing of drawing and names its ports, so wiring by hand (a wire
//! dragged from a port to a folder, written through `Watch::set`) can be
//! added on top.
//!
//! `io.json` is followed once a second through `zyme_io::Watch`, as
//! Files does: a change made in Promise or Files shows within one.

slint::include_modules!();

mod graph;
mod layout;
mod positions;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, VecModel};
use zyme_io::installed::{self, Declared};
use zyme_io::{Config, Watch};

use graph::{Graph, Node, Wire};
use layout::Point;
use positions::Positions;

struct Nodes {
    /// `io.json`. None without a home folder: an empty graph.
    watch: Option<Watch>,
    /// The installed apps that declare folders, joined or not.
    declared: Vec<Declared>,
    /// Shown as `~` under a folder's name.
    home: Option<PathBuf>,
    graph: Graph,
    /// Each node's top left, as drawn (before the window's pan).
    points: Vec<Point>,
    /// Where nodes were put by hand, and the file that keeps them.
    saved: Positions,
    file: Option<PathBuf>,
    /// The node being dragged, put down if the graph changes under it.
    dragging: Option<usize>,
    nodes: Rc<VecModel<NodeView>>,
    wires: Rc<VecModel<WireView>>,
}

impl Nodes {
    fn new(watch: Option<Watch>, declared: Vec<Declared>, file: Option<PathBuf>, home: Option<PathBuf>) -> Nodes {
        let saved = file.as_deref().map(Positions::load).unwrap_or_default();
        let mut view = Nodes {
            watch,
            declared,
            home,
            graph: Graph::default(),
            points: Vec::new(),
            saved,
            file,
            dragging: None,
            nodes: Rc::new(VecModel::default()),
            wires: Rc::new(VecModel::default()),
        };
        view.rebuild();
        view
    }

    /// The graph from `io.json` as last read and the declared apps, every
    /// node at its saved place or else the automatic layout's.
    fn rebuild(&mut self) {
        // The models are about to be replaced, and the drag with them.
        if let Some(index) = self.dragging {
            self.put(index);
        }
        self.graph = self
            .watch
            .as_ref()
            .map(|watch| Graph::new(watch.entries(), &self.declared, watch.config(), self.home.as_deref()))
            .unwrap_or_default();
        let auto = layout::arrange(&self.graph);
        self.points =
            self.graph.nodes.iter().zip(auto).map(|(node, auto)| self.saved.get(&node.key).unwrap_or(auto)).collect();
        let nodes: Vec<NodeView> =
            self.graph.nodes.iter().zip(&self.points).map(|(node, &at)| node_view(node, at)).collect();
        self.nodes.set_vec(nodes);
        let wires: Vec<WireView> = self.graph.wires.iter().map(|wire| wire_view(&self.points, wire)).collect();
        self.wires.set_vec(wires);
    }

    /// The one-second tick: `io.json` changed, or a folder came or went.
    fn follow(&mut self) {
        let changed = self.watch.as_mut().is_some_and(Watch::refresh);
        if changed || self.graph.missing_changed() {
            self.rebuild();
        }
    }

    /// Node `index` moved by (`dx`, `dy`) under the pointer; its wires follow.
    fn drag(&mut self, index: usize, dx: f32, dy: f32) {
        let (Some(node), Some(at)) = (self.graph.nodes.get(index), self.points.get_mut(index)) else { return };
        at.x += dx;
        at.y += dy;
        self.dragging = Some(index);
        self.nodes.set_row_data(index, node_view(node, *at));
        for (row, wire) in self.graph.wires.iter().enumerate() {
            if wire.from == index || wire.to == index {
                self.wires.set_row_data(row, wire_view(&self.points, wire));
            }
        }
    }

    /// Node `index` let go of: it stays where it is, across restarts.
    fn put(&mut self, index: usize) {
        self.dragging = None;
        let (Some(node), Some(&at)) = (self.graph.nodes.get(index), self.points.get(index)) else { return };
        if self.saved.set(&node.key, at) {
            self.save();
        }
    }

    /// Re-arrange: every saved position forgotten, everything laid out again.
    fn rearrange(&mut self) {
        self.dragging = None;
        self.saved.clear();
        self.save();
        self.rebuild();
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        if let Err(e) = self.saved.save(file) {
            eprintln!("zyme-nodes: can't save {}: {e}", file.display());
        }
    }
}

fn node_view(node: &Node, at: Point) -> NodeView {
    NodeView {
        title: node.title.as_str().into(),
        detail: node.detail.as_str().into(),
        x: at.x,
        y: at.y,
        is_app: node.is_app(),
        inlet: node.inlet,
        outlet: node.outlet,
        missing: node.missing,
        possible: node.possible,
    }
}

fn wire_view(points: &[Point], wire: &Wire) -> WireView {
    let curve = layout::curve(points, wire.start(), wire.end());
    WireView {
        x: curve.at.x,
        y: curve.at.y,
        width: curve.width,
        height: curve.height,
        commands: curve.commands.into(),
        possible: wire.possible,
    }
}

fn main() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    let view =
        Nodes::new(Config::open().map(Watch::new), installed::declared(), Positions::path(), std::env::home_dir());
    app.set_node_width(layout::NODE_WIDTH);
    app.set_node_height(layout::NODE_HEIGHT);
    app.set_nodes(ModelRc::from(Rc::clone(&view.nodes)));
    app.set_wires(ModelRc::from(Rc::clone(&view.wires)));
    let view = Rc::new(RefCell::new(view));

    let c = Rc::clone(&view);
    app.on_node_dragged(move |index, dx, dy| {
        if let Ok(index) = usize::try_from(index) {
            c.borrow_mut().drag(index, dx, dy);
        }
    });
    let c = Rc::clone(&view);
    app.on_node_dropped(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.borrow_mut().put(index);
        }
    });
    let c = Rc::clone(&view);
    app.on_rearrange(move || c.borrow_mut().rearrange());

    let timer = slint::Timer::default();
    let c = Rc::clone(&view);
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || c.borrow_mut().follow());

    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use graph::NodeKey;
    use std::fs;
    use zyme_io::Role;

    struct Scratch {
        dir: PathBuf,
        config: Config,
    }

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-nodes-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch");
            let config = Config::at(dir.join("config/zyme/io.json"), dir.join("Zyme"));
            Scratch { dir, config }
        }

        fn open(&self) -> Nodes {
            self.open_with(Vec::new())
        }

        /// Opened with `declared` installed.
        fn open_with(&self, declared: Vec<Declared>) -> Nodes {
            Nodes::new(
                Some(Watch::new(self.config.clone())),
                declared,
                Some(self.dir.join("config/zyme/nodes.json")),
                Some(self.dir.clone()),
            )
        }
    }

    fn at(view: &Nodes, key: &NodeKey) -> Point {
        let index = view.graph.nodes.iter().position(|node| node.key == *key).expect("node");
        view.points[index]
    }

    /// Each wire as "from → to", by node title.
    fn wires(view: &Nodes) -> Vec<String> {
        let nodes = &view.graph.nodes;
        view.graph.wires.iter().map(|wire| format!("{} → {}", nodes[wire.from].title, nodes[wire.to].title)).collect()
    }

    #[test]
    fn promise_by_default_and_following_the_config() {
        let scratch = Scratch::new("default");
        let mut view = scratch.open();
        assert_eq!(view.nodes.row_count(), 0, "no apps yet");

        let (_promise, error) = scratch.config.join("promise", true);
        assert!(error.is_none());
        view.follow();
        assert_eq!(wires(&view), ["Zyme → Promise", "Promise → Promise"]);
        let shown: Vec<_> = view.nodes.iter().map(|node| (node.title.to_string(), node.detail.to_string())).collect();
        assert_eq!(shown[1], ("Promise".to_owned(), "~/Promise".to_owned()), "folders sort by path");
        assert_eq!(shown[2], ("Zyme".to_owned(), "~/Zyme".to_owned()));
        assert_eq!(view.wires.row_count(), 2);
        // Left to right.
        let default = at(&view, &NodeKey::Folder(scratch.dir.join("Zyme")));
        let promise = at(&view, &NodeKey::App("promise".into()));
        let output = at(&view, &NodeKey::Folder(scratch.dir.join("Promise")));
        assert!(default.x < promise.x && promise.x < output.x);

        // Pointed elsewhere (as the library's "Use as input for"): the wire
        // moves on the next tick, and the missing folder shows.
        let refs = scratch.dir.join("Zyme/Refs");
        Watch::new(scratch.config.clone()).set("promise", Role::Input, refs.clone()).expect("set");
        view.follow();
        assert_eq!(wires(&view), ["Refs → Promise", "Promise → Promise"]);
        // Folders sort by path: ~/Promise, then ~/Zyme/Refs.
        assert!(view.nodes.row_data(2).expect("Refs").missing);
        fs::create_dir_all(&refs).expect("make Refs");
        view.follow();
        assert!(!view.nodes.row_data(2).expect("Refs").missing, "a folder made is seen on the tick");
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn a_dragged_node_stays_put_and_rearrange_undoes_it() {
        let scratch = Scratch::new("drag");
        let (_promise, _) = scratch.config.join("promise", true);
        let promise = NodeKey::App("promise".into());
        let default = NodeKey::Folder(scratch.dir.join("Zyme"));
        let mut view = scratch.open();
        let auto = at(&view, &promise);
        let auto_default = at(&view, &default);

        view.drag(0, 30.0, 12.0);
        view.drag(0, 10.0, 8.0);
        let moved = Point { x: auto.x + 40.0, y: auto.y + 20.0 };
        assert_eq!(at(&view, &promise), moved);
        let row = view.nodes.row_data(0).expect("promise");
        assert_eq!((row.x, row.y), (moved.x, moved.y));
        // Its wires follow: the output's starts at its right-hand port.
        assert_eq!(view.wires.row_data(1).expect("wire").x, moved.x + layout::NODE_WIDTH - 1.0);
        view.put(0);

        // Across a restart; nothing written to io.json.
        let io = fs::read_to_string(scratch.config.file()).expect("io.json");
        let mut again = scratch.open();
        assert_eq!(at(&again, &promise), moved);
        assert_eq!(at(&again, &default), auto_default, "the rest still laid out automatically");
        assert_eq!(fs::read_to_string(scratch.config.file()).expect("io.json"), io);

        // Nodes coming and going keep the others where they were put.
        let (_other, _) = scratch.config.join("other", true);
        again.follow();
        assert_eq!(at(&again, &promise), moved);
        assert_eq!(again.graph.nodes.len(), 5);

        again.rearrange();
        assert_eq!(at(&again, &promise), layout::arrange(&again.graph)[1], "promise is after other");
        assert_eq!(Positions::load(&scratch.dir.join("config/zyme/nodes.json")), Positions::default());
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn a_graph_change_mid_drag_puts_the_node_down() {
        let scratch = Scratch::new("mid-drag");
        let (_promise, _) = scratch.config.join("promise", true);
        let mut view = scratch.open();
        let before = at(&view, &NodeKey::App("promise".into()));
        view.drag(0, 50.0, 0.0);
        let (_other, _) = scratch.config.join("other", false);
        view.follow();
        assert_eq!(at(&view, &NodeKey::App("promise".into())), Point { x: before.x + 50.0, y: before.y });
        assert_eq!(view.dragging, None);
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    /// Every file and folder under `dir`, relative, sorted.
    fn tree(dir: &std::path::Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut todo = vec![dir.to_owned()];
        while let Some(next) = todo.pop() {
            for entry in fs::read_dir(&next).into_iter().flatten().filter_map(Result::ok) {
                let path = entry.path();
                if path.is_dir() {
                    todo.push(path.clone());
                }
                found.push(path.strip_prefix(dir).map(PathBuf::from).unwrap_or(path));
            }
        }
        found.sort();
        found
    }

    #[test]
    fn installed_apps_show_as_possible_until_they_join() {
        let scratch = Scratch::new("possible");
        let declared = |slug: &str, input| Declared { slug: slug.to_owned(), input, output: true };
        let before = tree(&scratch.dir);
        let mut view = scratch.open_with(vec![declared("promise", true), declared("viz", false)]);
        view.follow();

        // On a fresh home, every declared app and its default folders.
        let shown: Vec<_> = view.nodes.iter().map(|node| (node.title.to_string(), node.possible)).collect();
        let expected = [("Promise", true), ("Viz", true), ("Promise", true), ("Viz", true), ("Zyme", true)];
        assert_eq!(shown, expected.map(|(title, possible)| (title.to_owned(), possible)));
        assert!(view.nodes.iter().all(|node| !node.missing));
        assert!(view.wires.iter().all(|wire| wire.possible));
        assert_eq!(wires(&view), ["Zyme → Promise", "Promise → Promise", "Viz → Viz"]);
        // Showing them wrote nothing: no io.json, no folder.
        assert!(!scratch.config.file().exists());
        assert_eq!(tree(&scratch.dir), before);

        // Promise is opened and joins: its node and folders turn real on
        // the next tick; Viz stays possible.
        let (_promise, error) = scratch.config.join("promise", true);
        assert!(error.is_none());
        view.follow();
        let shown: Vec<_> = view.nodes.iter().map(|node| (node.title.to_string(), node.possible)).collect();
        let expected = [("Promise", false), ("Viz", true), ("Promise", false), ("Viz", true), ("Zyme", false)];
        assert_eq!(shown, expected.map(|(title, possible)| (title.to_owned(), possible)));
        assert!(view.nodes.iter().all(|node| !node.missing), "the defaults were made on joining");
        let possible: Vec<_> = view.wires.iter().map(|wire| wire.possible).collect();
        assert_eq!(possible, [false, false, true]);
        let _ = fs::remove_dir_all(&scratch.dir);
    }
}
