//! Nodes: every app's input and output folders, as `io.json` sets
//! them (`zyme_io::config`), drawn as a node graph. One node per app, one per
//! folder however many apps use it, and a hairline wire for each input
//! (folder → app) and output (app → folder), so a chain like `~/Zyme` →
//! Promise → `~/Promise` → another app reads left to right.
//!
//! Every installed app that declares folders in its `.desktop` file
//! (`zyme_io::installed`, read once on opening) is shown from the start: one
//! not yet in `io.json` is a possible node on the defaults it would get,
//! drawn fainter. Showing it writes nothing.
//!
//! The graph is the file system's wiring, and it's edited by hand: a wire
//! dragged out of a port and let go of over a folder, another app or empty
//! space (`wiring`) is written to `io.json` there and then through
//! `Watch::set`, with no Apply, and every app follows as it already does.
//! Wiring a possible app commits it: its entry is written. An app has one
//! input and one output, so a new wire replaces the old one: while it's in
//! flight the wire it would replace is drawn quieter and the status line
//! says what letting go would do, and once it's let go, what changed and
//! what it replaced. A wire can be removed too (17 November 2026): a click
//! picks it (drawn in ink), and Delete, Backspace or its right-click menu's
//! Remove wire takes that folder out of the app's entry through
//! `Watch::unset`, leaving the app unlinked, its port free to be wired
//! again. Nodes is a map that can be rewired: nothing runs in
//! it. A folder can be put on it from empty space too ([271]): a double-click
//! there, its right-click menu or the toolbar's Add folder… opens Files'
//! folder picker in Home, and the folder chosen is a node where the click
//! was, wired to nothing, listed in `nodes.json` so it stays between runs
//! until its right-click Remove from Nodes. Dragging a node
//! moves it; where nodes were put is the app's own setting (`positions`),
//! and a node never put anywhere is placed by the automatic layout
//! (`layout`). A folder inside another on the graph is joined to it by a
//! dotted containment line ([281]), broken at the parent's end when the
//! parent's readers skip it; hovering the line or either folder says which.
//! The view zooms and pans over the graph (`camera`): the
//! pointer is read through it, so dragging and wiring work at any zoom,
//! and it's kept beside the positions when the window closes. The graph
//! itself (`graph`) knows nothing of drawing.
//!
//! `io.json` is followed once a second through `zyme_io::Watch`, as
//! Files does: a change made in Promise or Files shows within one. On the
//! same tick each folder's pictures are counted off the UI thread
//! (`counts`), and a folder double-clicked opens in Files.

slint::include_modules!();

mod camera;
mod counts;
mod graph;
mod layout;
mod positions;
mod wiring;

#[cfg(test)]
mod window_tests;

use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, VecModel};
use zyme_io::installed::{self, Declared};
use zyme_io::{Config, Role, Watch};

use camera::Camera;
use counts::Counts;
use graph::{Graph, Inside, Node, NodeKey, Port, Side, Wire};
use layout::Point;
use positions::Positions;
use wiring::Plan;

/// A wire being drawn out of a port, under the pointer.
struct Flight {
    from: Port,
    /// The port's middle, where the wire is fixed.
    start: Point,
    /// The pointer, in the graph's coordinates.
    at: Point,
    /// The node under the pointer, marked as taking the wire or refusing it.
    onto: Option<usize>,
    /// The wire letting go would replace, drawn quieter meanwhile.
    replacing: Option<usize>,
}

/// A wire let go of over empty space, waiting for its new folder's name.
struct Naming {
    app: String,
    role: Role,
    /// Where it was let go of: the new folder is put there.
    at: Point,
}

/// How a node under a wire in flight is drawn.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    None,
    Takes,
    Refuses,
}

struct Nodes {
    /// `io.json`. None without a home folder: an empty graph.
    watch: Option<Watch>,
    /// The installed apps that declare folders, joined or not.
    declared: Vec<Declared>,
    /// Shown as `~` under a folder's name.
    home: Option<PathBuf>,
    graph: Graph,
    /// Each node's top left, in the graph's coordinates (before the camera).
    points: Vec<Point>,
    /// The zoom and pan.
    camera: Camera,
    /// Where the pan was when a drag of the view started.
    pan_from: [f32; 2],
    /// The zoom when a pinch started.
    pinch_from: f32,
    /// Where nodes were put by hand, and the file that keeps them.
    saved: Positions,
    file: Option<PathBuf>,
    /// Each real folder's pictures, counted off the UI thread.
    counts: Counts,
    /// The node being dragged, put down if the graph changes under it.
    dragging: Option<usize>,
    /// The wire being drawn by hand, dropped if the graph changes under it.
    flight: Option<Flight>,
    /// The wire picked by a click, by the app and role it stands for, so it
    /// stays picked when the graph is rebuilt around it.
    selected: Option<(String, Role)>,
    naming: Option<Naming>,
    /// The added folder whose right-click menu (Remove from Nodes) is open.
    menu_folder: Option<PathBuf>,
    /// The status line: what a wire in flight would do, what one let go of
    /// did, or why it was refused.
    status: String,
    nodes: Rc<VecModel<NodeView>>,
    wires: Rc<VecModel<WireView>>,
    /// Each folder's containment line to the folder holding it, as
    /// `graph.inside`.
    lines: Rc<VecModel<LineView>>,
    /// The wire in flight: none, or one.
    flights: Rc<VecModel<WireView>>,
}

impl Nodes {
    fn new(watch: Option<Watch>, declared: Vec<Declared>, file: Option<PathBuf>, home: Option<PathBuf>) -> Nodes {
        let saved = file.as_deref().map(Positions::load).unwrap_or_default();
        let camera = saved.view().unwrap_or_default();
        let mut view = Nodes {
            watch,
            declared,
            home,
            graph: Graph::default(),
            points: Vec::new(),
            camera,
            pan_from: camera.pan,
            pinch_from: camera.zoom,
            saved,
            file,
            counts: Counts::default(),
            dragging: None,
            flight: None,
            selected: None,
            naming: None,
            menu_folder: None,
            status: String::new(),
            nodes: Rc::new(VecModel::default()),
            wires: Rc::new(VecModel::default()),
            lines: Rc::new(VecModel::default()),
            flights: Rc::new(VecModel::default()),
        };
        view.rebuild();
        view.counts.start(view.counted());
        view
    }

    /// The graph from `io.json` as last read and the declared apps, every
    /// node at its saved place or else the automatic layout's.
    fn rebuild(&mut self) {
        // The models are about to be replaced, and the drag with them.
        if let Some(index) = self.dragging {
            self.put(index);
        }
        // Its ports may have gone or moved: the wire in flight snaps back.
        self.flight = None;
        self.flights.set_vec(Vec::new());
        let added = self.saved.added().iter().map(PathBuf::as_path);
        self.graph = self
            .watch
            .as_ref()
            .map(|watch| Graph::new(watch.entries(), &self.declared, watch.config(), added, self.home.as_deref()))
            .unwrap_or_default();
        let auto = layout::arrange(&self.graph);
        self.points =
            self.graph.nodes.iter().zip(auto).map(|(node, auto)| self.saved.get(&node.key).unwrap_or(auto)).collect();
        let nodes: Vec<NodeView> =
            (0..self.graph.nodes.len()).filter_map(|index| self.view(index, Mark::None)).collect();
        self.nodes.set_vec(nodes);
        // A picked wire whose app no longer has it is let go of.
        if self.selected_wire().is_none() {
            self.selected = None;
        }
        let wires: Vec<WireView> = self.graph.wires.iter().map(|wire| self.wire_view(wire, false)).collect();
        self.wires.set_vec(wires);
        let lines: Vec<LineView> = self.graph.inside.iter().map(|inside| line_view(&self.points, inside)).collect();
        self.lines.set_vec(lines);
    }

    /// What the containment line nearest `at` on the screen says, within a
    /// wire's reach (`layout::WIRE_REACH` screen pixels), or "".
    fn line_at(&self, at: Point) -> String {
        let at = self.camera.to_graph(at);
        let reach = layout::WIRE_REACH / self.camera.zoom;
        self.graph
            .inside
            .iter()
            .filter_map(|inside| Some((inside, layout::containment_distance(&self.points, inside, at)?)))
            .filter(|(_, distance)| *distance <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(inside, _)| inside.says(&self.graph))
            .unwrap_or_default()
    }

    /// `wire` as drawn at its nodes' places; `replaced` while a wire in
    /// flight would replace it.
    fn wire_view(&self, wire: &Wire, replaced: bool) -> WireView {
        let selected = self.selected.as_ref().is_some_and(|(app, role)| wire.app == *app && wire.role == *role);
        wire_view(&self.points, wire, replaced, selected)
    }

    /// The picked wire's index, while the graph still has it.
    fn selected_wire(&self) -> Option<usize> {
        let (app, role) = self.selected.as_ref()?;
        self.graph.wires.iter().position(|wire| wire.app == *app && wire.role == *role && !wire.possible)
    }

    /// The real wire nearest `at` on the screen, within reach of a click
    /// (`layout::WIRE_REACH` screen pixels at any zoom), or a possible
    /// one there: `Err` with its app, which has nothing written to remove.
    fn wire_at(&self, at: Point) -> Option<Result<usize, String>> {
        let at = self.camera.to_graph(at);
        let reach = layout::WIRE_REACH / self.camera.zoom;
        let (index, wire) = self
            .graph
            .wires
            .iter()
            .enumerate()
            .map(|(index, wire)| (index, wire, layout::wire_distance(&self.points, wire.start(), wire.end(), at)))
            .filter(|(_, _, distance)| *distance <= reach)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(index, wire, _)| (index, wire))?;
        Some(if wire.possible { Err(wire.app.clone()) } else { Ok(index) })
    }

    /// A click at `at` on the screen, off every node: the wire there is
    /// picked, or, with none there, whatever was picked is let go of. A
    /// possible app's wire can't be picked: nothing is written to remove.
    fn click(&mut self, at: Point) {
        let before = self.selected_wire();
        self.selected = None;
        match self.wire_at(at) {
            Some(Ok(index)) => {
                let wire = &self.graph.wires[index];
                self.selected = Some((wire.app.clone(), wire.role));
                let (name, role) = (graph::app_name(&wire.app), wire.role.name());
                self.status = format!("{name}'s {role} wire: Delete or Backspace removes it");
            }
            Some(Err(app)) => {
                self.status = format!("{} hasn't joined: there's no wire written to remove", graph::app_name(&app));
            }
            None => self.status.clear(),
        }
        self.redraw_wire(before);
        self.redraw_wire(self.selected_wire());
    }

    /// Escape: the picked wire let go of.
    fn deselect(&mut self) {
        let before = self.selected_wire();
        if self.selected.take().is_some() {
            self.status.clear();
        }
        self.redraw_wire(before);
    }

    /// A right-click at `at` on the screen, off every node: the wire there
    /// is picked and its menu (Remove wire) should open. False with no
    /// real wire there.
    fn menu_at(&mut self, at: Point) -> bool {
        self.click(at);
        self.selected.is_some()
    }

    /// Delete, Backspace or Remove wire: the picked wire's folder is taken
    /// out of its app's entry, written there and then with no Apply. The
    /// app is unlinked for that role, as if none had been chosen; its port
    /// stays, free, to be wired again.
    fn remove_selected(&mut self) {
        let Some(index) = self.selected_wire() else { return };
        let wire = &self.graph.wires[index];
        let (app, role) = (wire.app.clone(), wire.role);
        let was = wiring::folder_of(&self.graph, &app, role).map(|folder| self.pretty(folder));
        self.selected = None;
        let Some(watch) = self.watch.as_mut() else { return };
        let name = graph::app_name(&app);
        self.status = match watch.unset(&app, role) {
            Ok(()) => match was {
                Some(was) => format!("{name} no longer {} {was}", says(role).1),
                None => format!("{name}'s {} is unlinked", role.name()),
            },
            Err(e) => {
                eprintln!("zyme-nodes: can't unlink {app}'s {}: {e}", role.name());
                format!("Can't remove {name}'s wire: {e}")
            }
        };
        self.rebuild();
    }

    /// Wire `index` drawn again, picked or not.
    fn redraw_wire(&self, index: Option<usize>) {
        let Some((index, wire)) = index.and_then(|index| Some((index, self.graph.wires.get(index)?))) else {
            return;
        };
        self.wires.set_row_data(index, self.wire_view(wire, false));
    }

    /// Node `index` as drawn, at its place, with its count.
    fn view(&self, index: usize, mark: Mark) -> Option<NodeView> {
        let (node, &at) = (self.graph.nodes.get(index)?, self.points.get(index)?);
        let count = match &node.key {
            NodeKey::Folder(path) if !node.missing && !node.possible => self.counts.get(path),
            _ => None,
        };
        let wired = |side| self.graph.wired(Port { node: index, side });
        let view = node_view(node, at, mark, count, [wired(Side::Left), wired(Side::Right)]);
        Some(NodeView { inside: self.graph.hover(index).into(), ..view })
    }

    /// The folders whose pictures are counted: the real ones, there on disk.
    /// A possible or missing folder shows no count.
    fn counted(&self) -> Vec<PathBuf> {
        self.graph
            .nodes
            .iter()
            .filter(|node| !node.missing && !node.possible)
            .filter_map(|node| match &node.key {
                NodeKey::Folder(path) => Some(path.clone()),
                NodeKey::App(_) => None,
            })
            .collect()
    }

    /// The one-second tick: `io.json` changed, or a folder came or went;
    /// the last count taken and the next started.
    fn follow(&mut self) {
        let changed = self.watch.as_mut().is_some_and(Watch::refresh);
        if changed || self.graph.missing_changed() {
            self.rebuild();
        }
        if self.counts.collect() {
            self.recount_rows();
        }
        self.counts.start(self.counted());
    }

    /// The folders' rows redrawn with their counts, keeping any mark.
    fn recount_rows(&self) {
        for (index, node) in self.graph.nodes.iter().enumerate() {
            if node.is_app() {
                continue;
            }
            let Some(row) = self.nodes.row_data(index) else { continue };
            let mark = if row.takes {
                Mark::Takes
            } else if row.refuses {
                Mark::Refuses
            } else {
                Mark::None
            };
            if let Some(view) = self.view(index, mark) {
                self.nodes.set_row_data(index, view);
            }
        }
    }

    /// Node `index` double-clicked: a folder that's there opens in Files.
    /// A folder that isn't, or an app, does nothing.
    fn open(&self, index: usize) {
        let Some(NodeKey::Folder(folder)) = self.graph.nodes.get(index).map(|node| &node.key) else { return };
        if !folder.is_dir() {
            return;
        }
        if let Err(e) = open_in_files(folder) {
            eprintln!("zyme-nodes: can't open {} in Files: {e}", folder.display());
        }
    }

    /// Node `index` moved by (`dx`, `dy`) screen pixels under the pointer;
    /// its wires follow. It moves the zoom's share of that in the graph, so
    /// it stays under the hand.
    fn drag(&mut self, index: usize, dx: f32, dy: f32) {
        let (dx, dy) = self.camera.to_graph_distance(dx, dy);
        let Some(at) = self.points.get_mut(index) else { return };
        at.x += dx;
        at.y += dy;
        self.dragging = Some(index);
        if let Some(view) = self.view(index, Mark::None) {
            self.nodes.set_row_data(index, view);
        }
        for (row, wire) in self.graph.wires.iter().enumerate() {
            if wire.from == index || wire.to == index {
                self.wires.set_row_data(row, self.wire_view(wire, false));
            }
        }
        for (row, inside) in self.graph.inside.iter().enumerate() {
            if inside.child == index || inside.parent == index {
                self.lines.set_row_data(row, line_view(&self.points, inside));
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

    /// Re-arrange: every saved position forgotten, everything laid out
    /// again, and fitted to a view `view` in size.
    fn rearrange(&mut self, view: (f32, f32)) {
        self.dragging = None;
        self.saved.clear();
        self.rebuild();
        self.fit(view);
        self.save();
    }

    /// Every node framed in a view `view` in size: the `0` key, View ▸ Fit.
    fn fit(&mut self, view: (f32, f32)) {
        self.camera.fit(&self.points, view);
    }

    /// 100%, keeping the middle of a view `view` in size where it is: the
    /// `1` key, View ▸ Actual size.
    fn actual_size(&mut self, view: (f32, f32)) {
        self.camera.zoom_at(Point { x: view.0 / 2.0, y: view.1 / 2.0 }, 1.0);
    }

    /// A wheel step over the graph at `at`, by (`dx`, `dy`) as Slint gives
    /// it: with Ctrl/Cmd it zooms toward the cursor, else it pans (Shift
    /// turns a mouse's vertical wheel sideways).
    fn wheel(&mut self, at: Point, dx: f32, dy: f32, control: bool, shift: bool) {
        if control {
            self.camera.wheel(at, dy);
        } else if shift && dx == 0.0 {
            self.camera.scroll(dy, 0.0);
        } else {
            self.camera.scroll(dx, dy);
        }
    }

    /// A drag of the view starts (empty space, the middle button, Space).
    fn start_pan(&mut self) {
        self.pan_from = self.camera.pan;
    }

    /// The view dragged (`dx`, `dy`) from where it was pressed.
    fn pan(&mut self, dx: f32, dy: f32) {
        self.camera.pan(self.pan_from, dx, dy);
    }

    fn start_pinch(&mut self) {
        self.pinch_from = self.camera.zoom;
    }

    /// A pinch at `at`, `scale` times since it started.
    fn pinch(&mut self, at: Point, scale: f32) {
        if scale.is_finite() && scale > 0.0 {
            self.camera.zoom_at(at, self.pinch_from * scale);
        }
    }

    /// The window closing: the zoom and pan are kept for the next run.
    fn close(&mut self) {
        if self.saved.set_view(self.camera) {
            self.save();
        }
    }

    /// A wire pressed out of node `index`'s right port (else its left).
    fn start_wire(&mut self, index: usize, right: bool) {
        let side = if right { Side::Right } else { Side::Left };
        let Some(&node) = self.points.get(index) else { return };
        let start = layout::port_point(node, side);
        let flight = Flight { from: Port { node: index, side }, start, at: start, onto: None, replacing: None };
        self.flights.set_vec(vec![flight_view(&flight)]);
        self.flight = Some(flight);
        self.status.clear();
    }

    /// The pointer is (`dx`, `dy`) screen pixels from where the wire was
    /// pressed out: the wire follows it, and the node under it shows whether
    /// it would take it. The camera is the only thing between the two.
    fn move_wire(&mut self, dx: f32, dy: f32) {
        let Some(flight) = self.flight.as_mut() else { return };
        // The pointer on the screen: the port's place there, plus the offset.
        let port = self.camera.to_screen(flight.start);
        flight.at = self.camera.to_graph(Point { x: port.x + dx, y: port.y + dy });
        let onto = layout::hit(&self.points, flight.at, self.camera.reach());
        let before = std::mem::replace(&mut flight.onto, onto);
        self.flights.set_row_data(0, flight_view(flight));
        if before == onto {
            return;
        }
        let (from, unmark) = (flight.from, flight.replacing);
        let plan = wiring::plan(&self.graph, from, onto);
        let mark = match plan {
            Plan::Set { .. } => Mark::Takes,
            Plan::Refused(_) => Mark::Refuses,
            Plan::NewFolder { .. } | Plan::Nothing => Mark::None,
        };
        let replacing = match &plan {
            Plan::Set { app, role, folder } => self.replaced(app, *role, folder),
            _ => None,
        };
        if let Some(flight) = self.flight.as_mut() {
            flight.replacing = replacing;
        }
        self.status = self.would(&plan);
        self.mark(before, Mark::None);
        self.mark(onto, mark);
        self.quiet(unmark, false);
        self.quiet(replacing, true);
    }

    /// The wire `app`'s `role` has now, if pointing it at `folder` would
    /// replace it: an app has one input and one output.
    fn replaced(&self, app: &str, role: Role, folder: &Path) -> Option<usize> {
        let index = self.graph.wires.iter().position(|wire| wire.app == app && wire.role == role)?;
        (wiring::folder_of(&self.graph, app, role) != Some(folder)).then_some(index)
    }

    /// Wire `index` drawn quieter (the one a wire in flight would replace),
    /// or as it is.
    fn quiet(&self, index: Option<usize>, replaced: bool) {
        let Some((index, wire)) = index.and_then(|index| Some((index, self.graph.wires.get(index)?))) else {
            return;
        };
        self.wires.set_row_data(index, self.wire_view(wire, replaced));
    }

    /// `path` as a folder node shows it: the home folder as `~`.
    fn pretty(&self, path: &Path) -> String {
        graph::pretty(path, self.home.as_deref())
    }

    /// What letting go of the wire here would do, in the ports' words.
    fn would(&self, plan: &Plan) -> String {
        match plan {
            Plan::Set { app, role, folder } => {
                let (name, shown) = (graph::app_name(app), self.pretty(folder));
                if wiring::folder_of(&self.graph, app, *role) == Some(folder.as_path()) {
                    format!("{name} already {} {shown}", says(*role).1)
                } else {
                    format!("{name} will {} {shown}", says(*role).0)
                }
            }
            Plan::NewFolder { app, role } => {
                format!("A new folder for {}'s {}", graph::app_name(app), role.name())
            }
            Plan::Refused(refusal) => format!("Refused: {refusal}"),
            Plan::Nothing => String::new(),
        }
    }

    fn mark(&self, index: Option<usize>, mark: Mark) {
        let Some(index) = index else { return };
        if let Some(view) = self.view(index, mark) {
            self.nodes.set_row_data(index, view);
        }
    }

    /// The wire let go of: written there and then, refused (it snaps back),
    /// or, over empty space, the question its new folder's name answers
    /// ("Promise's output").
    fn drop_wire(&mut self) -> Option<String> {
        let flight = self.flight.take()?;
        self.flights.set_vec(Vec::new());
        self.mark(flight.onto, Mark::None);
        self.quiet(flight.replacing, false);
        self.status.clear();
        match wiring::plan(&self.graph, flight.from, flight.onto) {
            Plan::Set { app, role, folder } => {
                if let Err(e) = self.wire(&app, role, &folder) {
                    eprintln!("zyme-nodes: can't wire {app} to {}: {e}", folder.display());
                    self.status = format!("Can't wire {}: {e}", graph::app_name(&app));
                }
                None
            }
            Plan::NewFolder { app, role } => {
                let ask = format!("{}'s {}", graph::app_name(&app), role.name());
                self.naming = Some(Naming { app, role, at: flight.at });
                Some(ask)
            }
            Plan::Refused(refusal) => {
                self.status = format!("Refused: {refusal}");
                None
            }
            Plan::Nothing => None,
        }
    }

    /// The new folder named: made in Home (beside `~/Zyme`, where the
    /// default outputs are) and wired. A name that can't be, or a folder
    /// the wire would be refused, is the error and the question stays.
    fn name_folder(&mut self, name: &str) -> Result<(), String> {
        let (Some(_), Some(watch)) = (&self.naming, &self.watch) else { return Ok(()) };
        let name = zyme_filing::ops::check_name(name)?;
        let home = watch.config().home();
        let folder = home.parent().unwrap_or(home).join(name);
        self.wire_new(&folder)
    }

    /// What the strip's Choose a folder… asks for: the picker's title, and
    /// the wire it's for, so a folder chosen after the question changed
    /// wires nothing.
    fn choosing(&self) -> Option<(String, (String, Role))> {
        let naming = self.naming.as_ref()?;
        let title = format!("A folder for {}'s {}", graph::app_name(&naming.app), naming.role.name());
        Some((title, (naming.app.clone(), naming.role)))
    }

    /// The folder chosen in Files for the wire let go of over empty space,
    /// anywhere on disk: wired, and put where the wire was let go of, as a
    /// named one is. Nothing if the question is no longer `asked`.
    fn choose_folder(&mut self, asked: &(String, Role), folder: &Path) -> Result<(), String> {
        match &self.naming {
            Some(naming) if naming.app == asked.0 && naming.role == asked.1 => self.wire_new(folder),
            _ => Ok(()),
        }
    }

    /// The question's wire to `folder`, named or chosen: put where the
    /// wire was let go of, and wired. A refused one is the error and the
    /// question stays.
    fn wire_new(&mut self, folder: &Path) -> Result<(), String> {
        let Some(naming) = &self.naming else { return Ok(()) };
        let (app, role, at) = (naming.app.clone(), naming.role, naming.at);
        wiring::check(&self.graph, &app, role).map_err(|refusal| refusal.to_string())?;
        // Put where the wire was let go of: an input's right port there,
        // an output's left, unless the folder is on the graph already.
        let key = NodeKey::Folder(folder.to_owned());
        if !self.graph.nodes.iter().any(|node| node.key == key) {
            let left = match role {
                Role::Input => at.x - layout::NODE_WIDTH,
                Role::Output => at.x,
            };
            if self.saved.set(&key, Point { x: left, y: at.y - layout::NODE_HEIGHT / 2.0 }) {
                self.save();
            }
        }
        self.wire(&app, role, folder).map_err(|e| e.to_string())?;
        self.naming = None;
        Ok(())
    }

    /// Add folder…: `folder`, chosen in Files, put on the graph with its
    /// middle at `at` (in the graph) and listed in `nodes.json`, so it stays
    /// between runs, wired or not. Both its ports are free, to be wired to
    /// any app. A folder already on the graph isn't added twice: the view
    /// moves to show it, in the middle of a view `view` in size.
    fn add_folder(&mut self, folder: PathBuf, at: Point, view: (f32, f32)) {
        let shown = self.pretty(&folder);
        let key = NodeKey::Folder(folder);
        if let Some(index) = self.graph.nodes.iter().position(|node| node.key == key) {
            let top_left = self.points[index];
            let middle = Point { x: top_left.x + layout::NODE_WIDTH / 2.0, y: top_left.y + layout::NODE_HEIGHT / 2.0 };
            self.camera.centre_on(middle, view);
            self.status = format!("{shown} is on the graph already");
            return;
        }
        if self.watch.is_none() {
            return;
        }
        self.saved.set(&key, Point { x: at.x - layout::NODE_WIDTH / 2.0, y: at.y - layout::NODE_HEIGHT / 2.0 });
        let NodeKey::Folder(folder) = key else { return };
        self.saved.add(folder);
        self.save();
        self.status = format!("Added {shown}: wire it to an app");
        self.rebuild();
    }

    /// A right-click on node `index`: an added folder no wire uses gets its
    /// menu (Remove from Nodes); one an app uses says why it has none.
    /// False for every other node, which has no menu.
    fn node_menu(&mut self, index: usize) -> bool {
        self.menu_folder = None;
        let Some(NodeKey::Folder(folder)) = self.graph.nodes.get(index).map(|node| &node.key) else { return false };
        if !self.saved.added().contains(folder) {
            return false;
        }
        let wired = [Side::Left, Side::Right].into_iter().any(|side| self.graph.wired(Port { node: index, side }));
        if wired {
            self.status = format!("{} is used by an app, so it stays while it's wired", self.pretty(folder));
            return false;
        }
        self.menu_folder = Some(folder.clone());
        true
    }

    /// Remove from Nodes: the folder whose menu was open is taken off the
    /// added list and leaves the graph. The folder on disk is untouched,
    /// and its place is kept, as every place whose node has gone is. One an
    /// app has started using meanwhile stays.
    fn remove_folder(&mut self) {
        let Some(folder) = self.menu_folder.take() else { return };
        let key = NodeKey::Folder(folder.clone());
        let used = self.graph.nodes.iter().position(|node| node.key == key).is_some_and(|index| {
            [Side::Left, Side::Right].into_iter().any(|side| self.graph.wired(Port { node: index, side }))
        });
        let shown = self.pretty(&folder);
        if used {
            self.status = format!("{shown} is used by an app, so it stays while it's wired");
            return;
        }
        if self.saved.remove(&folder) {
            self.save();
        }
        self.status = format!("{shown} removed from Nodes; the folder itself is untouched");
        self.rebuild();
    }

    fn cancel_naming(&mut self) {
        self.naming = None;
    }

    /// Points `app`'s `role` at `folder`, making the folder if it isn't
    /// there. A possible app is committed first: its entry is written at
    /// the defaults it was drawn on. Its other default folder is left to be
    /// made when it first runs, as it always is. The status line says what
    /// changed, and what the new wire replaced ("Z now reads from
    /// ~/Promise, not ~/Zyme").
    fn wire(&mut self, app: &str, role: Role, folder: &Path) -> io::Result<()> {
        wiring::check(&self.graph, app, role).map_err(|refusal| io::Error::other(refusal.to_string()))?;
        let was = wiring::folder_of(&self.graph, app, role).map(|was| (was == folder, self.pretty(was)));
        let (name, now) = (graph::app_name(app), self.pretty(folder));
        let Some(watch) = self.watch.as_mut() else { return Ok(()) };
        let commit = wiring::app_node(&self.graph, app).filter(|node| node.possible).map(|node| node.inlet);
        fs::create_dir_all(folder)?;
        if let Some(takes_input) = commit {
            let defaults = watch.config().defaults(app, takes_input);
            watch.config().change(|entries| {
                entries.entry(app.to_owned()).or_insert(defaults);
            })?;
        }
        watch.set(app, role, folder.to_owned())?;
        self.status = match was {
            Some((true, _)) => format!("{name} already {} {now}", says(role).1),
            Some((false, was)) => format!("{name} now {} {now}, not {was}", says(role).1),
            None => format!("{name} now {} {now}", says(role).1),
        };
        // Allowed, but said plainly.
        if let Some(folders) = watch.entries().get(app)
            && let Some(overlap) =
                zyme_io::overlap_notice(&name, folders, |path| graph::pretty(path, self.home.as_deref()))
        {
            self.status = format!("{}. {overlap}", self.status);
        }
        self.rebuild();
        Ok(())
    }

    /// Writes the positions, and the view as it is now.
    fn save(&mut self) {
        self.saved.set_view(self.camera);
        let Some(file) = &self.file else { return };
        if let Err(e) = self.saved.save(file) {
            eprintln!("zyme-nodes: can't save {}: {e}", file.display());
        }
    }
}

/// What a wire for `role` does, as the ports say it: "read from" and
/// "reads from" for an input, "save into" and "saves into" for an output.
fn says(role: Role) -> (&'static str, &'static str) {
    match role {
        Role::Input => ("read from", "reads from"),
        Role::Output => ("save into", "saves into"),
    }
}

/// `zyme-files` on `folder`, as the desktop's launcher opens it: the one
/// beside this executable (`/usr/bin` when installed, `target/debug` in
/// development), or else wherever `PATH` finds it. Waited for on a thread of
/// its own, so it's never left a zombie.
fn open_in_files(folder: &Path) -> io::Result<()> {
    let name = format!("zyme-files{}", std::env::consts::EXE_SUFFIX);
    let program = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name));
    let mut child = Command::new(program).arg(folder).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// A folder's count as its path line shows it: the number in full, as
/// Files writes its counts ("1204"), or nothing.
fn count_label(count: Option<usize>) -> String {
    count.map(|n| n.to_string()).unwrap_or_default()
}

/// Node `node` as drawn; `wired` says whether a wire uses its left and its
/// right port (one that's unused is drawn quieter).
fn node_view(node: &Node, at: Point, mark: Mark, count: Option<usize>, wired: [bool; 2]) -> NodeView {
    NodeView {
        title: node.title.as_str().into(),
        detail: node.detail.as_str().into(),
        count: count_label(count).into(),
        x: at.x,
        y: at.y,
        is_app: node.is_app(),
        inlet: node.inlet,
        outlet: node.outlet,
        inlet_wired: wired[0],
        outlet_wired: wired[1],
        missing: node.missing,
        possible: node.possible,
        takes: mark == Mark::Takes,
        refuses: mark == Mark::Refuses,
        inside: Default::default(),
    }
}

/// `inside`'s containment line as drawn; nothing while its boxes overlap.
fn line_view(points: &[Point], inside: &Inside) -> LineView {
    layout::containment(points, inside).map_or_else(LineView::default, |line| LineView {
        x: line.at.x,
        y: line.at.y,
        width: line.width,
        height: line.height,
        commands: line.commands.into(),
    })
}

/// The wire in flight, from its port to the pointer: an output's leaves
/// the port, an input's arrives at it.
fn flight_view(flight: &Flight) -> WireView {
    let curve = match flight.from.side {
        Side::Right => layout::curve_between(flight.start, flight.at),
        Side::Left => layout::curve_between(flight.at, flight.start),
    };
    WireView {
        x: curve.at.x,
        y: curve.at.y,
        width: curve.width,
        height: curve.height,
        commands: curve.commands.into(),
        possible: false,
        replaced: false,
        selected: false,
    }
}

/// `wire` as drawn; `replaced` while a wire in flight would replace it,
/// `selected` while it's picked.
fn wire_view(points: &[Point], wire: &Wire, replaced: bool, selected: bool) -> WireView {
    let curve = layout::curve(points, wire.start(), wire.end());
    WireView {
        x: curve.at.x,
        y: curve.at.y,
        width: curve.width,
        height: curve.height,
        commands: curve.commands.into(),
        possible: wire.possible,
        replaced,
        selected,
    }
}

/// The camera onto the window: Slint zooms and pans the graph's own
/// coordinates with these, so a pan or a zoom touches no model.
fn show_camera(app: &App, camera: &Camera) {
    app.set_zoom(camera.zoom);
    app.set_pan_x(camera.pan[0]);
    app.set_pan_y(camera.pan[1]);
    app.set_paths(camera.paths());
}

/// The status line, as the view last left it.
fn show_status(app: &slint::Weak<App>, view: &RefCell<Nodes>) {
    if let Some(app) = app.upgrade() {
        app.set_status(view.borrow().status.as_str().into());
    }
}

/// The graph view's size, as Slint last laid it out.
fn view_size(app: &App) -> (f32, f32) {
    (app.get_view_width(), app.get_view_height())
}

/// A change to the camera, made through the view with the window at hand.
type CameraChange<'a> = &'a dyn Fn(&mut Nodes, &App);

/// What a callback that changes the camera calls: the change, then the
/// camera shown.
fn camera_change(app: &App, view: &Rc<RefCell<Nodes>>) -> impl Fn(CameraChange) + use<> {
    let (weak, view) = (app.as_weak(), Rc::clone(view));
    move |change| {
        let Some(app) = weak.upgrade() else { return };
        let mut view = view.borrow_mut();
        change(&mut view, &app);
        show_camera(&app, &view.camera);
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
    // The declarations, read once: the graph's possible apps, and which
    // apps take an input whose entry has none (unlinked) for the watch.
    let declared = installed::declared();
    let watch = Config::open().map(|config| Watch::declaring(config, declared.clone()));
    let view = Nodes::new(watch, declared, Positions::path(), std::env::home_dir());
    app.set_node_width(layout::NODE_WIDTH);
    app.set_node_height(layout::NODE_HEIGHT);
    app.set_nodes(ModelRc::from(Rc::clone(&view.nodes)));
    app.set_wires(ModelRc::from(Rc::clone(&view.wires)));
    app.set_lines(ModelRc::from(Rc::clone(&view.lines)));
    app.set_flight(ModelRc::from(Rc::clone(&view.flights)));
    show_camera(&app, &view.camera);
    let view = Rc::new(RefCell::new(view));

    let c = Rc::clone(&view);
    app.on_node_dragged(move |index, dx, dy| {
        if let Ok(index) = usize::try_from(index) {
            c.borrow_mut().drag(index, dx, dy);
        }
    });
    let c = Rc::clone(&view);
    app.on_node_opened(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.borrow().open(index);
        }
    });
    let c = Rc::clone(&view);
    app.on_node_dropped(move |index| {
        if let Ok(index) = usize::try_from(index) {
            c.borrow_mut().put(index);
        }
    });
    let change = camera_change(&app, &view);
    app.on_rearrange(move || change(&|view, app| view.rearrange(view_size(app))));
    let change = camera_change(&app, &view);
    app.on_fit(move || change(&|view, app| view.fit(view_size(app))));
    let change = camera_change(&app, &view);
    app.on_actual_size(move || change(&|view, app| view.actual_size(view_size(app))));
    let change = camera_change(&app, &view);
    app.on_wheel(move |x, y, dx, dy, control, shift| {
        change(&|view, _| view.wheel(Point { x, y }, dx, dy, control, shift));
    });
    let c = Rc::clone(&view);
    app.on_pan_started(move || c.borrow_mut().start_pan());
    let change = camera_change(&app, &view);
    app.on_panned(move |dx, dy| change(&|view, _| view.pan(dx, dy)));
    let c = Rc::clone(&view);
    app.on_pinch_started(move || c.borrow_mut().start_pinch());
    let change = camera_change(&app, &view);
    app.on_pinched(move |x, y, scale| change(&|view, _| view.pinch(Point { x, y }, scale)));

    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_wire_started(move |index, right| {
        if let Ok(index) = usize::try_from(index) {
            c.borrow_mut().start_wire(index, right);
            show_status(&weak, &c);
        }
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_wire_moved(move |dx, dy| {
        c.borrow_mut().move_wire(dx, dy);
        show_status(&weak, &c);
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_wire_dropped(move || {
        let ask = c.borrow_mut().drop_wire();
        show_status(&weak, &c);
        if let (Some(ask), Some(app)) = (ask, weak.upgrade()) {
            app.set_naming_text("New folder".into());
            app.set_naming_error("".into());
            app.set_naming(ask.into());
        }
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_name_accepted(move |name| {
        let named = c.borrow_mut().name_folder(&name);
        show_status(&weak, &c);
        let Some(app) = weak.upgrade() else { return };
        match named {
            Ok(()) => app.set_naming("".into()),
            Err(e) => app.set_naming_error(e.into()),
        }
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_choose_folder(move || {
        let (Some((title, asked)), Some(home)) = (c.borrow().choosing(), c.borrow().home.clone()) else { return };
        let (c, weak) = (Rc::clone(&c), weak.clone());
        let _ = slint::spawn_local(async move {
            let Some(folder) = zyme_app::pick_folder_in(&title, &home).await else { return };
            let chosen = c.borrow_mut().choose_folder(&asked, &folder);
            show_status(&weak, &c);
            let Some(app) = weak.upgrade() else { return };
            match chosen {
                Ok(()) if c.borrow().naming.is_none() => app.set_naming("".into()),
                Ok(()) => {}
                Err(e) => app.set_naming_error(e.into()),
            }
        });
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_name_cancelled(move || {
        c.borrow_mut().cancel_naming();
        if let Some(app) = weak.upgrade() {
            app.set_naming("".into());
        }
    });

    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_canvas_clicked(move |x, y| {
        c.borrow_mut().click(Point { x, y });
        show_status(&weak, &c);
    });
    let c = Rc::clone(&view);
    app.on_line_at(move |x, y| c.borrow().line_at(Point { x, y }).into());
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_wire_menu(move |x, y| {
        let open = c.borrow_mut().menu_at(Point { x, y });
        show_status(&weak, &c);
        open
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_remove_wire(move || {
        c.borrow_mut().remove_selected();
        show_status(&weak, &c);
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_add_folder(move |x, y| {
        let (at, home) = {
            let view = c.borrow();
            (view.camera.to_graph(Point { x, y }), view.home.clone())
        };
        let Some(home) = home else { return };
        let (c, weak) = (Rc::clone(&c), weak.clone());
        let _ = slint::spawn_local(async move {
            let Some(folder) = zyme_app::pick_folder_in("Add a folder to Nodes", &home).await else { return };
            let Some(app) = weak.upgrade() else { return };
            let mut view = c.borrow_mut();
            view.add_folder(folder, at, view_size(&app));
            show_camera(&app, &view.camera);
            app.set_status(view.status.as_str().into());
        });
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_node_menu(move |index| {
        let open = usize::try_from(index).is_ok_and(|index| c.borrow_mut().node_menu(index));
        show_status(&weak, &c);
        open
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_remove_folder(move || {
        c.borrow_mut().remove_folder();
        show_status(&weak, &c);
    });
    let c = Rc::clone(&view);
    let weak = app.as_weak();
    app.on_deselect(move || {
        c.borrow_mut().deselect();
        show_status(&weak, &c);
    });

    let timer = slint::Timer::default();
    let c = Rc::clone(&view);
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || c.borrow_mut().follow());

    app.run()?;
    view.borrow_mut().close();
    Ok(())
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
                Some(Watch::declaring(self.config.clone(), declared.clone())),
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

        again.rearrange((1040.0, 556.0));
        assert_eq!(at(&again, &promise), layout::arrange(&again.graph)[1], "promise is after other");
        let saved = Positions::load(&scratch.dir.join("config/zyme/nodes.json"));
        assert_eq!((saved.get(&promise), saved.get(&default)), (None, None));
        assert_eq!(saved.view(), Some(again.camera), "fitted, and the fit kept");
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
    fn index(view: &Nodes, key: &NodeKey) -> usize {
        view.graph.nodes.iter().position(|node| node.key == *key).expect("node")
    }

    /// The middle of `key`'s box, where a wire is let go of.
    fn middle(view: &Nodes, key: &NodeKey) -> Point {
        let at = at(view, key);
        Point { x: at.x + layout::NODE_WIDTH / 2.0, y: at.y + layout::NODE_HEIGHT / 2.0 }
    }

    /// A wire drawn out of `from`'s right port (else its left) and let go
    /// of at `to`, in the graph: the pointer's offsets are on the screen,
    /// at the camera's zoom.
    fn draw_wire(view: &mut Nodes, from: &NodeKey, right: bool, to: Point) -> Option<String> {
        let node = index(view, from);
        view.start_wire(node, right);
        let side = if right { Side::Right } else { Side::Left };
        let start = layout::port_point(view.points[node], side);
        let zoom = view.camera.zoom;
        view.move_wire((to.x - start.x) * zoom / 2.0, (to.y - start.y) * zoom / 2.0);
        view.move_wire((to.x - start.x) * zoom, (to.y - start.y) * zoom);
        view.drop_wire()
    }

    fn app(slug: &str) -> NodeKey {
        NodeKey::App(slug.into())
    }

    #[test]
    fn shotgun_reads_promises_output() {
        let scratch = Scratch::new("app-to-app");
        let _ = scratch.config.join("promise", true);
        let _ = scratch.config.join("shotgun", true);
        let mut view = scratch.open();
        assert_eq!(wires(&view), ["Zyme → Promise", "Promise → Promise", "Zyme → Shotgun", "Shotgun → Shotgun"]);

        // Shotgun's input, pressed out and held over Promise: Promise takes it.
        let shotgun = index(&view, &app("shotgun"));
        let promise = index(&view, &app("promise"));
        view.start_wire(shotgun, false);
        assert_eq!(view.flights.row_count(), 1);
        let start = layout::port_point(view.points[shotgun], Side::Left);
        let over = middle(&view, &app("promise"));
        view.move_wire(over.x - start.x, over.y - start.y);
        assert!(view.nodes.row_data(promise).expect("promise").takes);
        assert_eq!(view.drop_wire(), None);
        assert_eq!(view.flights.row_count(), 0);
        assert!(!view.nodes.row_data(promise).expect("promise").takes, "unmarked when let go");

        // Written there and then; the folder node stays between them, and
        // Shotgun's old input wire has gone.
        let entries = scratch.config.read().expect("io.json");
        assert_eq!(entries["shotgun"].input, Some(scratch.dir.join("Promise")));
        assert_eq!(entries["shotgun"].output, Some(scratch.dir.join("Shotgun")));
        assert_eq!(entries["promise"].input, Some(scratch.dir.join("Zyme")), "Promise is let be");
        assert_eq!(wires(&view), ["Zyme → Promise", "Promise → Promise", "Promise → Shotgun", "Shotgun → Shotgun"]);
        // Shotgun follows as it does any change: its own view of io.json.
        let (shotgun_io, _) = scratch.config.join("shotgun", true);
        assert_eq!(shotgun_io.input().map(|input| input.folder), Some(scratch.dir.join("Promise")));

        // And the other way: Promise's output dropped on a folder sets it.
        let zyme = NodeKey::Folder(scratch.dir.join("Zyme"));
        let to = middle(&view, &NodeKey::Folder(scratch.dir.join("Shotgun")));
        assert_eq!(draw_wire(&mut view, &app("promise"), true, to), None);
        assert_eq!(scratch.config.read().expect("io.json")["promise"].output, Some(scratch.dir.join("Shotgun")));
        assert!(view.graph.nodes.iter().any(|node| node.key == zyme));
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn a_new_folder_in_one_gesture() {
        let scratch = Scratch::new("new-folder");
        let _ = scratch.config.join("promise", true);
        let mut view = scratch.open();
        let promise = middle(&view, &app("promise"));
        let empty = Point { x: promise.x + 600.0, y: promise.y + 300.0 };
        assert_eq!(draw_wire(&mut view, &app("promise"), true, empty).as_deref(), Some("Promise's output"));
        let before = scratch.config.read().expect("io.json");

        // A name that can't be keeps the question.
        assert_eq!(view.name_folder("a/b"), Err("a name can't contain a slash".to_owned()));
        assert_eq!(scratch.config.read().expect("io.json"), before);

        view.name_folder(" Prints ").expect("named");
        assert_eq!(view.status, "Promise now saves into ~/Prints, not ~/Promise");
        let prints = scratch.dir.join("Prints");
        assert!(prints.is_dir(), "made in Home, beside ~/Zyme");
        assert_eq!(scratch.config.read().expect("io.json")["promise"].output, Some(prints.clone()));
        assert_eq!(wires(&view), ["Zyme → Promise", "Promise → Prints"]);
        // Put where the wire was let go of, its left port under the pointer.
        let key = NodeKey::Folder(prints);
        assert_eq!(at(&view, &key), Point { x: empty.x, y: empty.y - layout::NODE_HEIGHT / 2.0 });
        assert!(view.naming.is_none());

        // Cancelled, nothing is made.
        let elsewhere = Point { x: empty.x, y: empty.y + 400.0 };
        assert!(draw_wire(&mut view, &app("promise"), false, elsewhere).is_some());
        view.cancel_naming();
        assert_eq!(view.name_folder("Unused"), Ok(()));
        assert!(!scratch.dir.join("Unused").exists());
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn wiring_a_possible_app_commits_it() {
        let scratch = Scratch::new("commit");
        let declared = |slug: &str, input| Declared { slug: slug.to_owned(), input, output: true };
        let mut view = scratch.open_with(vec![declared("promise", true), declared("viz", false)]);
        assert!(!scratch.config.file().exists());

        // Promise's input onto Viz: Promise reads ~/Viz.
        let viz = middle(&view, &app("viz"));
        assert_eq!(draw_wire(&mut view, &app("promise"), false, viz), None);
        let entries = scratch.config.read().expect("io.json");
        assert_eq!(entries.keys().collect::<Vec<_>>(), ["promise"], "Viz stays possible");
        assert_eq!(entries["promise"].input, Some(scratch.dir.join("Viz")));
        assert_eq!(entries["promise"].output, Some(scratch.dir.join("Promise")), "its default output");
        assert!(scratch.dir.join("Viz").is_dir(), "the folder it's wired to is made");
        assert!(!scratch.dir.join("Promise").exists(), "the other waits until Promise runs");
        assert!(!scratch.dir.join("Zyme").exists());

        let possible = |view: &Nodes, key: &NodeKey| view.graph.nodes[index(view, key)].possible;
        assert!(!possible(&view, &app("promise")));
        assert!(possible(&view, &app("viz")));
        assert!(!possible(&view, &NodeKey::Folder(scratch.dir.join("Viz"))), "it's there now");
        assert_eq!(wires(&view), ["Viz → Promise", "Promise → Promise", "Viz → Viz"]);
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn a_refused_wire_snaps_back_and_writes_nothing() {
        let scratch = Scratch::new("refused");
        let _ = scratch.config.join("promise", true);
        let _ = scratch.config.join("viz", false);
        let mut view = scratch.open();
        let io = fs::read_to_string(scratch.config.file()).expect("io.json");

        // Promise's output onto Viz, which takes no input: marked refused.
        let viz = index(&view, &app("viz"));
        let promise = index(&view, &app("promise"));
        view.start_wire(promise, true);
        let start = layout::port_point(view.points[promise], Side::Right);
        let over = middle(&view, &app("viz"));
        view.move_wire(over.x - start.x, over.y - start.y);
        assert!(view.nodes.row_data(viz).expect("viz").refuses);
        assert_eq!(view.drop_wire(), None);
        assert!(!view.nodes.row_data(viz).expect("viz").refuses);

        assert_eq!(view.status, "Refused: that app takes no input");

        // Folder to folder: a wire never copies or moves a file.
        let zyme = NodeKey::Folder(scratch.dir.join("Zyme"));
        let promise_out = middle(&view, &NodeKey::Folder(scratch.dir.join("Promise")));
        assert_eq!(draw_wire(&mut view, &zyme, true, promise_out), None);
        assert_eq!(view.status, "Refused: a wire joins an app and a folder");
        // Let go of over the node it started from.
        let own = middle(&view, &app("promise"));
        assert_eq!(draw_wire(&mut view, &app("promise"), true, own), None);
        assert_eq!(fs::read_to_string(scratch.config.file()).expect("io.json"), io);
        assert_eq!(view.flights.row_count(), 0);
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    /// On a fresh home, the output folder Promise would get has a right
    /// port of its own, and a wire pulled from it onto Shotgun makes
    /// Shotgun read it, saying what it replaced.
    #[test]
    fn an_output_folder_feeds_the_next_app() {
        let scratch = Scratch::new("both-ports");
        let declared = |slug: &str| Declared { slug: slug.to_owned(), input: true, output: true };
        let mut view = scratch.open_with(vec![declared("promise"), declared("shotgun")]);
        let promise_out = NodeKey::Folder(scratch.dir.join("Promise"));
        let out = index(&view, &promise_out);
        let row = view.nodes.row_data(out).expect("~/Promise");
        assert!(row.inlet && row.outlet, "both ports, though only Promise's output uses it");
        assert!(row.inlet_wired && !row.outlet_wired, "the free one is drawn quieter");

        // Pressed out of its right port and held over Shotgun: Shotgun would
        // read from it, and its input wire from ~/Zyme is drawn quieter.
        let shotgun = index(&view, &app("shotgun"));
        view.start_wire(out, true);
        let start = layout::port_point(view.points[out], Side::Right);
        let over = middle(&view, &app("shotgun"));
        view.move_wire(over.x - start.x, over.y - start.y);
        assert!(view.nodes.row_data(shotgun).expect("shotgun").takes);
        assert_eq!(view.status, "Shotgun will read from ~/Promise");
        let old = view.graph.wires.iter().position(|wire| wire.app == "shotgun" && wire.role == Role::Input);
        let old = old.expect("Shotgun's input wire");
        assert!(view.wires.row_data(old).expect("wire").replaced);
        assert_eq!(view.wires.iter().filter(|wire| wire.replaced).count(), 1);

        // Let go: written to io.json, and the replaced wire said out loud.
        assert_eq!(view.drop_wire(), None);
        let entries = scratch.config.read().expect("io.json");
        assert_eq!(entries["shotgun"].input, Some(scratch.dir.join("Promise")));
        assert_eq!(view.status, "Shotgun now reads from ~/Promise, not ~/Zyme");
        assert!(view.wires.iter().all(|wire| !wire.replaced));
        let row = view.nodes.row_data(index(&view, &promise_out)).expect("~/Promise");
        assert!(row.inlet_wired && row.outlet_wired);
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    /// An app's output set to its own input is allowed, as its input set to
    /// its own output always was.
    #[test]
    fn an_app_saves_into_the_folder_it_reads() {
        let scratch = Scratch::new("own-input");
        let _ = scratch.config.join("promise", true);
        let mut view = scratch.open();
        let zyme = middle(&view, &NodeKey::Folder(scratch.dir.join("Zyme")));
        assert_eq!(draw_wire(&mut view, &app("promise"), true, zyme), None);
        let entries = scratch.config.read().expect("io.json");
        assert_eq!(entries["promise"].output, Some(scratch.dir.join("Zyme")));
        assert_eq!(entries["promise"].input, Some(scratch.dir.join("Zyme")));
        assert_eq!(
            view.status,
            "Promise now saves into ~/Zyme, not ~/Promise. Promise's input and output are both ~/Zyme."
        );
        assert_eq!(wires(&view), ["Zyme → Promise", "Promise → Zyme"]);
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    /// Zoomed out and panned: a node dragged stays under the hand, a wire
    /// lands where the pointer is, and both are kept at 100% coordinates.
    #[test]
    fn dragging_and_wiring_at_another_zoom() {
        let scratch = Scratch::new("zoomed");
        let _ = scratch.config.join("promise", true);
        let _ = scratch.config.join("shotgun", true);
        let mut view = scratch.open();
        let promise = index(&view, &app("promise"));
        let before = view.points[promise];

        // Ctrl + wheel, twice, toward a point; then a plain wheel pans.
        view.wheel(Point { x: 300.0, y: 200.0 }, 0.0, -120.0, true, false);
        view.wheel(Point { x: 300.0, y: 200.0 }, 0.0, -120.0, true, false);
        let zoom = view.camera.zoom;
        assert!(zoom < 0.7, "{zoom}");
        let pan = view.camera.pan;
        view.wheel(Point { x: 300.0, y: 200.0 }, 0.0, 40.0, false, false);
        assert_eq!(view.camera.pan, [pan[0], pan[1] + 40.0]);
        assert_eq!(view.camera.zoom, zoom, "a plain wheel doesn't zoom");

        // 30 screen pixels is 30 / zoom in the graph: the node stays under
        // the hand, and is saved where it is at 100%.
        let screen = view.camera.to_screen(before);
        view.drag(promise, 30.0, -12.0);
        let moved = view.points[promise];
        let under = view.camera.to_screen(moved);
        assert!((under.x - screen.x - 30.0).abs() < 1e-3 && (under.y - screen.y + 12.0).abs() < 1e-3);
        view.put(promise);
        let saved = Positions::load(&scratch.dir.join("config/zyme/nodes.json"));
        assert_eq!(saved.get(&app("promise")), Some(Point { x: moved.x.round(), y: moved.y.round() }));

        // Shotgun's input onto Promise, the pointer moved in screen pixels.
        let shotgun = index(&view, &app("shotgun"));
        view.start_wire(shotgun, false);
        let port = view.camera.to_screen(layout::port_point(view.points[shotgun], Side::Left));
        let over = view.camera.to_screen(middle(&view, &app("promise")));
        view.move_wire(over.x - port.x, over.y - port.y);
        assert_eq!(view.flight.as_ref().and_then(|flight| flight.onto), Some(promise));
        assert!(view.nodes.row_data(promise).expect("promise").takes);
        assert_eq!(view.drop_wire(), None);
        assert_eq!(scratch.config.read().expect("io.json")["shotgun"].input, Some(scratch.dir.join("Promise")));
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    /// Each folder's row as (title, count), the count waited for.
    fn counted(view: &mut Nodes) -> Vec<(String, String)> {
        view.counts.finish();
        view.recount_rows();
        view.nodes
            .iter()
            .filter(|node| !node.is_app)
            .map(|node| (node.title.to_string(), node.count.to_string()))
            .collect()
    }

    #[test]
    fn folders_show_their_pictures_and_follow_them() {
        let scratch = Scratch::new("counts");
        let _ = scratch.config.join("promise", true);
        let zyme = scratch.dir.join("Zyme");
        for name in ["a.png", "b.jpg", "notes.txt", ".dot.png"] {
            fs::write(zyme.join(name), b"").expect("file");
        }
        let declared = |slug: &str, input| Declared { slug: slug.to_owned(), input, output: true };
        let mut view = scratch.open_with(vec![declared("viz", false)]);
        // ~/Promise is empty, ~/Viz only possible: no count.
        let row = |title: &str, count: &str| (title.to_owned(), count.to_owned());
        assert_eq!(counted(&mut view), [row("Promise", "0"), row("Viz", ""), row("Zyme", "2")]);

        // A picture added shows on a later tick.
        fs::write(zyme.join("c.webp"), b"").expect("file");
        view.follow();
        assert_eq!(counted(&mut view), [row("Promise", "0"), row("Viz", ""), row("Zyme", "3")]);

        // Pointed at a folder that isn't there: missing, no count, and a
        // double-click on it does nothing.
        let refs = scratch.dir.join("Refs");
        Watch::new(scratch.config.clone()).set("promise", Role::Input, refs.clone()).expect("set");
        view.follow();
        assert_eq!(counted(&mut view), [row("Promise", "0"), row("Refs", ""), row("Viz", "")]);
        let missing = index(&view, &NodeKey::Folder(refs.clone()));
        assert!(view.nodes.row_data(missing).expect("Refs").missing);
        view.open(missing);
        assert!(!refs.exists(), "nothing made, nothing opened");
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn the_view_is_fitted_and_kept_between_runs() {
        let scratch = Scratch::new("view");
        for slug in ["promise", "shotgun", "matte", "z", "viz"] {
            let _ = scratch.config.join(slug, slug != "viz");
        }
        let mut view = scratch.open();
        assert_eq!(view.camera, Camera::default(), "nothing kept yet");

        // A window smaller than the graph: fitted, every node inside it.
        let window = (480.0, 300.0);
        view.fit(window);
        assert!(view.camera.zoom < 1.0);
        for &at in &view.points {
            let a = view.camera.to_screen(at);
            let b = view.camera.to_screen(Point { x: at.x + layout::NODE_WIDTH, y: at.y + layout::NODE_HEIGHT });
            assert!(a.x >= 0.0 && a.y >= 0.0 && b.x <= window.0 && b.y <= window.1, "{a:?} {b:?}");
        }
        view.actual_size(window);
        assert_eq!(view.camera.zoom, 1.0);

        // A pinch from where it started, then closed: the next run opens
        // there, with nothing written to io.json.
        view.start_pinch();
        view.pinch(Point { x: 100.0, y: 100.0 }, 0.5);
        view.pinch(Point { x: 100.0, y: 100.0 }, 0.6);
        assert!((view.camera.zoom - 0.6).abs() < 1e-6);
        view.start_pan();
        view.pan(-40.0, 25.0);
        view.pan(-50.0, 20.0);
        let camera = view.camera;
        let io = fs::read_to_string(scratch.config.file()).expect("io.json");
        view.close();
        assert_eq!(scratch.open().camera, camera);
        assert_eq!(fs::read_to_string(scratch.config.file()).expect("io.json"), io);
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    /// The screen point a click lands on to pick `app`'s `role` wire: the
    /// middle of its curve.
    fn on_wire(view: &Nodes, app: &str, role: Role) -> Point {
        let wire = view.graph.wires.iter().find(|wire| wire.app == app && wire.role == role).expect("the wire");
        let (a, b) = (
            layout::port_point(view.points[wire.from], Side::Right),
            layout::port_point(view.points[wire.to], Side::Left),
        );
        view.camera.to_screen(Point { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 })
    }

    /// The issue's own case: Z's input wire picked and Deleted takes the
    /// input out of Z's entry; Z started again doesn't put it back and its
    /// draw has nothing; Z's input port wired to a folder sets it again.
    #[test]
    fn a_wire_removed_leaves_the_app_unlinked() {
        let scratch = Scratch::new("remove");
        let z = Declared { slug: "z".into(), input: true, output: true };
        let _ = scratch.config.join("z", true);
        let mut view = scratch.open_with(vec![z]);
        assert_eq!(wires(&view), ["Zyme → Z", "Z → Z"]);

        // A click on the wire picks it, drawn in ink.
        view.click(on_wire(&view, "z", Role::Input));
        let picked = view.selected_wire().expect("picked");
        assert!(view.wires.row_data(picked).expect("wire").selected);
        assert_eq!(view.wires.iter().filter(|wire| wire.selected).count(), 1);
        assert_eq!(view.status, "Z's input wire: Delete or Backspace removes it");

        // Delete: written at once, the output let be.
        view.remove_selected();
        let entries = scratch.config.read().expect("io.json");
        assert_eq!(entries["z"].input, None);
        assert_eq!(entries["z"].output, Some(scratch.dir.join("Z")));
        assert_eq!(view.status, "Z no longer reads from ~/Zyme");
        assert_eq!(wires(&view), ["Z → Z"], "~/Zyme has gone with its last wire");
        // Its port is still there, free.
        let row = view.nodes.row_data(index(&view, &app("z"))).expect("z");
        assert!(row.inlet && !row.inlet_wired);
        assert!(view.selected.is_none() && view.wires.iter().all(|wire| !wire.selected));

        // Z started again doesn't put it back; its random draw has nothing.
        let (z_io, error) = scratch.config.join("z", true);
        assert!(error.is_none());
        assert_eq!(z_io.input(), None, "Z says it has no input folder");
        assert_eq!(scratch.config.read().expect("io.json")["z"].input, None);

        // Wired again from its free port onto a folder.
        let refs = scratch.dir.join("Refs");
        let _ = scratch.config.join("other", true);
        Watch::new(scratch.config.clone()).set("other", Role::Output, refs.clone()).expect("set");
        view.follow();
        let to = middle(&view, &NodeKey::Folder(refs.clone()));
        assert_eq!(draw_wire(&mut view, &app("z"), false, to), None);
        assert_eq!(scratch.config.read().expect("io.json")["z"].input, Some(refs));
        assert_eq!(view.status, "Z now reads from ~/Refs");
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn an_output_wire_removed_by_its_menu_and_set_again() {
        let scratch = Scratch::new("remove-output");
        let _ = scratch.config.join("promise", true);
        let mut view = scratch.open();
        // A right-click on the wire picks it and opens the menu; Remove wire.
        assert!(view.menu_at(on_wire(&view, "promise", Role::Output)));
        view.remove_selected();
        assert_eq!(scratch.config.read().expect("io.json")["promise"].output, None);
        assert_eq!(view.status, "Promise no longer saves into ~/Promise");
        assert_eq!(wires(&view), ["Zyme → Promise"]);
        let row = view.nodes.row_data(index(&view, &app("promise"))).expect("promise");
        assert!(row.outlet && !row.outlet_wired, "its output port stays, free");

        // Nothing to read from it now: an app → app wire is refused.
        let _ = scratch.config.join("shotgun", true);
        view.follow();
        let shotgun = middle(&view, &app("shotgun"));
        assert_eq!(draw_wire(&mut view, &app("promise"), true, shotgun), None);
        assert_eq!(view.status, "Refused: that app saves into no folder");

        // Its port dropped on empty space asks for a new folder, as always.
        let empty = Point { x: shotgun.x + 600.0, y: shotgun.y + 300.0 };
        assert_eq!(draw_wire(&mut view, &app("promise"), true, empty).as_deref(), Some("Promise's output"));
        view.name_folder("Prints").expect("named");
        assert_eq!(scratch.config.read().expect("io.json")["promise"].output, Some(scratch.dir.join("Prints")));
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    /// [281]'s case: Z reads ~/Zyme and Promise saves into ~/Zyme/Promise,
    /// so a dotted line marked skipped joins the two folders and its hover
    /// names Promise; a folder added inside ~/Zyme that's no app's output is
    /// joined and read with it. Nothing moves for either.
    #[test]
    fn a_folder_inside_another_is_joined_and_says_whether_its_read() {
        let scratch = Scratch::new("inside");
        let _ = scratch.config.join("z", true);
        let _ = scratch.config.join("promise", true);
        let promise_out = scratch.dir.join("Zyme/Promise");
        Watch::new(scratch.config.clone()).set("promise", Role::Output, promise_out.clone()).expect("set");
        let mut view = scratch.open();
        let zyme = NodeKey::Folder(scratch.dir.join("Zyme"));
        let promise = NodeKey::Folder(promise_out);
        let laid_out = view.points.clone();
        assert_eq!(view.lines.row_count(), 1);
        let line = &view.graph.inside[0];
        assert_eq!((line.child, line.parent), (index(&view, &promise), index(&view, &zyme)));
        assert!(line.skipped);
        assert_eq!(laid_out, layout::arrange(&view.graph), "the layout is the wires' alone");
        let says = "Inside ~/Zyme, but skipped: it is Promise's output";
        assert!(!view.lines.row_data(0).expect("line").commands.is_empty(), "drawn");
        assert_eq!(view.nodes.row_data(index(&view, &promise)).expect("row").inside, says);
        assert_eq!(
            view.nodes.row_data(index(&view, &zyme)).expect("row").inside,
            "~/Zyme/Promise is inside ~/Zyme, but skipped: it is Promise's output".to_string()
        );
        // Hovered on the line itself, halfway along, at another zoom.
        view.camera.zoom_at(Point { x: 100.0, y: 100.0 }, 0.5);
        let (from, to) = layout::containment_ends(&view.points, &view.graph.inside[0]).expect("drawn");
        let half = view.camera.to_screen(Point { x: (from.x + to.x) / 2.0, y: (from.y + to.y) / 2.0 });
        assert_eq!(view.line_at(half), says);
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let across = 40.0 / (dx * dx + dy * dy).sqrt();
        assert_eq!(view.line_at(Point { x: half.x - dy * across, y: half.y + dx * across }), "", "off the line");

        // A folder added inside ~/Zyme, no app's output: read with it.
        let refs = scratch.dir.join("Zyme/refs");
        fs::create_dir_all(&refs).expect("refs");
        view.add_folder(refs.clone(), Point { x: 300.0, y: 700.0 }, (1040.0, 556.0));
        let refs = NodeKey::Folder(refs);
        assert_eq!(view.lines.row_count(), 2);
        assert_eq!(view.nodes.row_data(index(&view, &refs)).expect("row").inside, "Inside ~/Zyme, and read with it");
        let ends = |view: &Nodes| {
            let row = view.graph.inside.iter().position(|inside| inside.child == index(view, &refs)).expect("line");
            view.lines.row_data(row).expect("line")
        };
        // Dragged, its line follows.
        let before = ends(&view);
        view.drag(index(&view, &refs), 40.0, 0.0);
        assert_ne!(ends(&view), before);
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    /// The issue's own case: ~/Pictures/refs chosen from empty space is a
    /// node there with no wires, still there after Nodes is reopened, and
    /// a wire from it to Z sets Z's input. Added again, it isn't doubled.
    #[test]
    fn a_folder_added_from_empty_space() {
        let scratch = Scratch::new("add-folder");
        let z = Declared { slug: "z".into(), input: true, output: true };
        let _ = scratch.config.join("z", true);
        let mut view = scratch.open_with(vec![z.clone()]);
        let io = fs::read_to_string(scratch.config.file()).expect("io.json");
        let refs = scratch.dir.join("Pictures/refs");
        fs::create_dir_all(&refs).expect("refs");
        let key = NodeKey::Folder(refs.clone());

        let there = Point { x: 900.0, y: 400.0 };
        view.add_folder(refs.clone(), there, (1040.0, 556.0));
        assert_eq!(view.status, "Added ~/Pictures/refs: wire it to an app");
        let node = index(&view, &key);
        assert_eq!(middle(&view, &key), there, "where the click was");
        let row = view.nodes.row_data(node).expect("refs");
        assert!(row.inlet && row.outlet && !row.inlet_wired && !row.outlet_wired && !row.missing);
        assert_eq!(wires(&view), ["Zyme → Z", "Z → Z"], "no wires");
        assert_eq!(fs::read_to_string(scratch.config.file()).expect("io.json"), io, "never io.json");
        let json: serde_json::Value =
            serde_json::from_slice(&fs::read(scratch.dir.join("config/zyme/nodes.json")).expect("nodes.json"))
                .expect("json");
        assert_eq!(json["added"][0].as_str(), refs.to_str());

        // Kept between runs, and through a tick.
        let mut view = scratch.open_with(vec![z]);
        view.follow();
        assert_eq!(middle(&view, &key), there);
        let nodes = view.graph.nodes.len();

        // Added again: not twice; the view moves to show it.
        view.add_folder(refs.clone(), Point { x: -800.0, y: -800.0 }, (1000.0, 600.0));
        assert_eq!(view.graph.nodes.len(), nodes);
        assert_eq!(view.camera.to_screen(middle(&view, &key)), Point { x: 500.0, y: 300.0 });
        assert_eq!(middle(&view, &key), there, "not moved");
        assert_eq!(view.status, "~/Pictures/refs is on the graph already");
        // So is a folder an app already uses.
        let before = view.graph.nodes.len();
        view.add_folder(scratch.dir.join("Zyme"), there, (1000.0, 600.0));
        assert_eq!(view.graph.nodes.len(), before);
        assert!(Positions::load(&scratch.dir.join("config/zyme/nodes.json")).added().len() == 1);

        // A wire from its right port to Z sets Z's input.
        let to = middle(&view, &app("z"));
        assert_eq!(draw_wire(&mut view, &key, true, to), None);
        assert_eq!(scratch.config.read().expect("io.json")["z"].input, Some(refs.clone()));
        assert_eq!(view.status, "Z now reads from ~/Pictures/refs, not ~/Zyme");

        // Wired, it can't be removed from Nodes; its menu says why.
        let node = index(&view, &key);
        assert!(!view.node_menu(node));
        assert_eq!(view.status, "~/Pictures/refs is used by an app, so it stays while it's wired");
        // An app has no menu, nor a folder that wasn't added.
        assert!(!view.node_menu(index(&view, &app("z"))));
        assert!(!view.node_menu(index(&view, &NodeKey::Folder(scratch.dir.join("Z")))));
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn an_added_folder_removed_from_nodes() {
        let scratch = Scratch::new("remove-folder");
        let _ = scratch.config.join("promise", true);
        let mut view = scratch.open();
        let refs = scratch.dir.join("refs");
        fs::create_dir_all(&refs).expect("refs");
        fs::write(refs.join("a.png"), b"").expect("picture");
        view.add_folder(refs.clone(), Point { x: 600.0, y: 300.0 }, (1040.0, 556.0));
        let key = NodeKey::Folder(refs.clone());

        // Unwired: its menu opens, and Remove from Nodes takes it off.
        assert!(view.node_menu(index(&view, &key)));
        view.remove_folder();
        assert!(view.graph.nodes.iter().all(|node| node.key != key));
        assert_eq!(view.status, "~/refs removed from Nodes; the folder itself is untouched");
        assert!(refs.join("a.png").is_file(), "the folder on disk is untouched");
        let saved = Positions::load(&scratch.dir.join("config/zyme/nodes.json"));
        assert!(saved.added().is_empty());
        assert!(scratch.open().graph.nodes.iter().all(|node| node.key != key), "gone after a reopen too");

        // Deleted on disk while added: drawn missing, in the alarm hue.
        view.add_folder(refs.clone(), Point { x: 600.0, y: 300.0 }, (1040.0, 556.0));
        fs::remove_dir_all(&refs).expect("delete");
        view.follow();
        assert!(view.nodes.row_data(index(&view, &key)).expect("refs").missing);
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    /// A wire let go of over empty space, its folder chosen in Files rather
    /// than named: wired, and put where the wire was let go of.
    #[test]
    fn a_wire_dropped_on_empty_space_wired_to_a_chosen_folder() {
        let scratch = Scratch::new("choose-folder");
        let _ = scratch.config.join("promise", true);
        let mut view = scratch.open();
        let promise = middle(&view, &app("promise"));
        let empty = Point { x: promise.x + 600.0, y: promise.y + 300.0 };
        assert_eq!(draw_wire(&mut view, &app("promise"), false, empty).as_deref(), Some("Promise's input"));
        let (title, asked) = view.choosing().expect("asking");
        assert_eq!(title, "A folder for Promise's input");

        // Anywhere on disk, not only in Home's top.
        let chosen = scratch.dir.join("Pictures/refs");
        fs::create_dir_all(&chosen).expect("refs");
        // A folder chosen for a question since cancelled wires nothing.
        assert_eq!(view.choose_folder(&("other".into(), Role::Input), &chosen), Ok(()));
        assert!(view.naming.is_some());
        view.choose_folder(&asked, &chosen).expect("wired");
        assert!(view.naming.is_none());
        assert_eq!(scratch.config.read().expect("io.json")["promise"].input, Some(chosen.clone()));
        assert_eq!(view.status, "Promise now reads from ~/Pictures/refs, not ~/Zyme");
        // An input's right port where the wire was let go of.
        let key = NodeKey::Folder(chosen);
        assert_eq!(at(&view, &key), Point { x: empty.x - layout::NODE_WIDTH, y: empty.y - layout::NODE_HEIGHT / 2.0 });
        assert!(view.choosing().is_none());
        // Not added to Nodes' list: it's on the graph because Promise uses it.
        assert!(Positions::load(&scratch.dir.join("config/zyme/nodes.json")).added().is_empty());
        let _ = fs::remove_dir_all(&scratch.dir);
    }

    #[test]
    fn a_click_off_every_wire_lets_go_and_a_possible_wire_cant_be_picked() {
        let scratch = Scratch::new("pick");
        let _ = scratch.config.join("promise", true);
        let viz = Declared { slug: "viz".into(), input: false, output: true };
        let mut view = scratch.open_with(vec![viz]);
        let io = fs::read_to_string(scratch.config.file()).expect("io.json");

        view.click(on_wire(&view, "promise", Role::Input));
        assert!(view.selected.is_some());
        // Escape, or a click on empty space, lets it go.
        view.deselect();
        assert!(view.selected.is_none());
        view.click(on_wire(&view, "promise", Role::Input));
        view.click(Point { x: -5000.0, y: -5000.0 });
        assert!(view.selected.is_none() && view.wires.iter().all(|wire| !wire.selected));
        // Delete with nothing picked does nothing.
        view.remove_selected();

        // Viz hasn't joined: its wire is what it would get, not written.
        view.click(on_wire(&view, "viz", Role::Output));
        assert!(view.selected.is_none());
        assert_eq!(view.status, "Viz hasn't joined: there's no wire written to remove");
        assert!(!view.menu_at(on_wire(&view, "viz", Role::Output)));
        view.remove_selected();
        assert_eq!(fs::read_to_string(scratch.config.file()).expect("io.json"), io);

        // Picked, it stays picked when io.json changes around it.
        view.click(on_wire(&view, "promise", Role::Input));
        let _ = scratch.config.join("shotgun", true);
        view.follow();
        let picked = view.selected_wire().expect("still picked");
        assert_eq!(view.graph.wires[picked].app, "promise");
        assert!(view.wires.row_data(picked).expect("wire").selected);
        let _ = fs::remove_dir_all(&scratch.dir);
    }
}
