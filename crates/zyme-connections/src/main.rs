//! Connections: every app's input and output folders, as `io.json` sets
//! them (`zyme_io::config`), drawn as a node graph. One node per app, one per
//! folder however many apps use it, and a hairline wire for each input
//! (folder → app) and output (app → folder), so a chain like `~/Zyme` →
//! Promise → `~/Promise` → another app reads left to right.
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
use zyme_io::{Config, Watch};

use graph::{Graph, Node, Wire};
use layout::Point;
use positions::Positions;

struct Connections {
    /// `io.json`. None without a home folder: an empty graph.
    watch: Option<Watch>,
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

impl Connections {
    fn new(watch: Option<Watch>, file: Option<PathBuf>, home: Option<PathBuf>) -> Connections {
        let saved = file.as_deref().map(Positions::load).unwrap_or_default();
        let mut connections = Connections {
            watch,
            home,
            graph: Graph::default(),
            points: Vec::new(),
            saved,
            file,
            dragging: None,
            nodes: Rc::new(VecModel::default()),
            wires: Rc::new(VecModel::default()),
        };
        connections.rebuild();
        connections
    }

    /// The graph from `io.json` as last read, every node at its saved place
    /// or else the automatic layout's.
    fn rebuild(&mut self) {
        // The models are about to be replaced, and the drag with them.
        if let Some(index) = self.dragging {
            self.put(index);
        }
        self.graph =
            self.watch.as_ref().map(|watch| Graph::new(watch.entries(), self.home.as_deref())).unwrap_or_default();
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
            eprintln!("zyme-connections: can't save {}: {e}", file.display());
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
    }
}

fn wire_view(points: &[Point], wire: &Wire) -> WireView {
    let curve = layout::curve(points, wire.start(), wire.end());
    WireView { x: curve.at.x, y: curve.at.y, width: curve.width, height: curve.height, commands: curve.commands.into() }
}

fn main() -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    let connections = Connections::new(Config::open().map(Watch::new), Positions::path(), std::env::home_dir());
    app.set_node_width(layout::NODE_WIDTH);
    app.set_node_height(layout::NODE_HEIGHT);
    app.set_nodes(ModelRc::from(Rc::clone(&connections.nodes)));
    app.set_wires(ModelRc::from(Rc::clone(&connections.wires)));
    let connections = Rc::new(RefCell::new(connections));

    let c = Rc::clone(&connections);
    app.on_node_dragged(move |index, dx, dy| {
        if let Ok(index) = usize::try_from(index) {
            c.borrow_mut().drag(index, dx, dy);
        }
    });
    let c = Rc::clone(&connections);
    app.on_node_dropped(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.borrow_mut().put(index);
        }
    });
    let c = Rc::clone(&connections);
    app.on_rearrange(move || c.borrow_mut().rearrange());

    let timer = slint::Timer::default();
    let c = Rc::clone(&connections);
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
            let dir = std::env::temp_dir().join(format!("zyme-connections-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch");
            let config = Config::at(dir.join("config/zyme/io.json"), dir.join("Zyme"));
            Scratch { dir, config }
        }

        fn open(&self) -> Connections {
            Connections::new(
                Some(Watch::new(self.config.clone())),
                Some(self.dir.join("config/zyme/connections.json")),
                Some(self.dir.clone()),
            )
        }
    }

    fn at(connections: &Connections, key: &NodeKey) -> Point {
        let index = connections.graph.nodes.iter().position(|node| node.key == *key).expect("node");
        connections.points[index]
    }

    /// Each wire as "from → to", by node title.
    fn wires(connections: &Connections) -> Vec<String> {
        let nodes = &connections.graph.nodes;
        connections
            .graph
            .wires
            .iter()
            .map(|wire| format!("{} → {}", nodes[wire.from].title, nodes[wire.to].title))
            .collect()
    }

    #[test]
    fn promise_by_default_and_following_the_config() {
        let scratch = Scratch::new("default");
        let mut connections = scratch.open();
        assert_eq!(connections.nodes.row_count(), 0, "no apps yet");

        let (_promise, error) = scratch.config.join("promise", true);
        assert!(error.is_none());
        connections.follow();
        assert_eq!(wires(&connections), ["Zyme → Promise", "Promise → Promise"]);
        let shown: Vec<_> =
            connections.nodes.iter().map(|node| (node.title.to_string(), node.detail.to_string())).collect();
        assert_eq!(shown[1], ("Promise".to_owned(), "~/Promise".to_owned()), "folders sort by path");
        assert_eq!(shown[2], ("Zyme".to_owned(), "~/Zyme".to_owned()));
        assert_eq!(connections.wires.row_count(), 2);
        // Left to right.
        let default = at(&connections, &NodeKey::Folder(scratch.dir.join("Zyme")));
        let promise = at(&connections, &NodeKey::App("promise".into()));
        let output = at(&connections, &NodeKey::Folder(scratch.dir.join("Promise")));
        assert!(default.x < promise.x && promise.x < output.x);

        // Pointed elsewhere (as the library's "Use as input for"): the wire
        // moves on the next tick, and the missing folder shows.
        let refs = scratch.dir.join("Zyme/Refs");
        Watch::new(scratch.config.clone()).set("promise", Role::Input, refs.clone()).expect("set");
        connections.follow();
        assert_eq!(wires(&connections), ["Refs → Promise", "Promise → Promise"]);
        // Folders sort by path: ~/Promise, then ~/Zyme/Refs.
        assert!(connections.nodes.row_data(2).expect("Refs").missing);
        fs::create_dir_all(&refs).expect("make Refs");
        connections.follow();
        assert!(!connections.nodes.row_data(2).expect("Refs").missing, "a folder made is seen on the tick");
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn a_dragged_node_stays_put_and_rearrange_undoes_it() {
        let scratch = Scratch::new("drag");
        let (_promise, _) = scratch.config.join("promise", true);
        let promise = NodeKey::App("promise".into());
        let default = NodeKey::Folder(scratch.dir.join("Zyme"));
        let mut connections = scratch.open();
        let auto = at(&connections, &promise);
        let auto_default = at(&connections, &default);

        connections.drag(0, 30.0, 12.0);
        connections.drag(0, 10.0, 8.0);
        let moved = Point { x: auto.x + 40.0, y: auto.y + 20.0 };
        assert_eq!(at(&connections, &promise), moved);
        let row = connections.nodes.row_data(0).expect("promise");
        assert_eq!((row.x, row.y), (moved.x, moved.y));
        // Its wires follow: the output's starts at its right-hand port.
        assert_eq!(connections.wires.row_data(1).expect("wire").x, moved.x + layout::NODE_WIDTH - 1.0);
        connections.put(0);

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
        assert_eq!(Positions::load(&scratch.dir.join("config/zyme/connections.json")), Positions::default());
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn a_graph_change_mid_drag_puts_the_node_down() {
        let scratch = Scratch::new("mid-drag");
        let (_promise, _) = scratch.config.join("promise", true);
        let mut connections = scratch.open();
        let before = at(&connections, &NodeKey::App("promise".into()));
        connections.drag(0, 50.0, 0.0);
        let (_other, _) = scratch.config.join("other", false);
        connections.follow();
        assert_eq!(at(&connections, &NodeKey::App("promise".into())), Point { x: before.x + 50.0, y: before.y });
        assert_eq!(connections.dragging, None);
        let _ = fs::remove_dir_all(&scratch.dir);
    }
}
