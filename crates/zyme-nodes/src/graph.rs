//! The graph `io.json` describes, apart from any drawing: one node per app,
//! one per folder however many apps use it, and a wire for each input
//! (folder → app) and each output (app → folder).
//!
//! Every installed app that declares a folder in its `.desktop` file
//! (`zyme_io::installed`) is a node too, before it has joined `io.json`:
//! a **possible** node, wired to the default folders it would get (`~/Zyme`
//! in, `~/<App>` out). Possible is a property of the model, not of drawing,
//! so wiring by hand can commit a possible app (write its entry) as it does
//! a real one. A folder only possible apps use, and that isn't on disk, is
//! possible too rather than missing: nothing is made until an app is used.
//!
//! Every folder has both ports, whichever way apps use it so far: a folder
//! is somewhere a wire can start or end either way (its right port feeds an
//! app, its left takes one's output), so an output folder can be pulled
//! straight on into the next app. A port no wire uses is drawn quieter
//! ([`Graph::wired`]). An app has a port for each folder it takes, linked
//! or not: an input if its entry has one or its declaration says so, an
//! output always once it has an entry (joining gives every app one). A
//! role whose wire was removed is unlinked, its port free and no wire to
//! it (17 November 2026), so it can be wired again.
//!
//! A folder can be on the graph with no app using it: one added from empty
//! space (Add folder…, [271]), listed in Nodes' own `nodes.json`. It's a
//! real folder node, both ports free, until it's wired or removed; one that
//! has since gone from disk is missing, in the alarm hue, as a real app's
//! folder that isn't there is.
//!
//! Wires leave a node by its right-hand port and arrive at the next one's
//! left-hand port. Ports are named things here ([`Port`]) rather than just
//! where a wire happens to end, so a wire drawn by hand starts from one
//! (`crate::wiring`): a wire knows which app and which of its folders
//! ([`Role`]) it stands for, which is all `zyme_io::Watch::set` needs.
//!
//! Folders nest, and nesting changes what an app reads ([281]): an input is
//! read with its subfolders, except any the walk leaves out
//! (`zyme_io::Config::skipped`: every app's output and Z's shape library,
//! and a dot folder, as `zyme_io::images` walks). So a folder on the graph
//! that lies inside another folder on it is joined to its nearest such
//! parent ([`Inside`]), saying whether the parent's readers draw its
//! pictures or skip them. That's not a wire: nothing is written by it, and
//! it has no ports. Only folders already on the graph are joined; paths are
//! compared as `io.json` writes them, so a folder reached by two spellings
//! (a symlink) is two nodes and not joined.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use zyme_io::config::Entries;
use zyme_io::installed::Declared;
use zyme_io::{Config, Role};

/// What a node stands for. Saved positions are keyed by it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKey {
    /// An app, by its slug in `io.json`.
    App(String),
    /// A folder, by its path exactly as `io.json` writes it.
    Folder(PathBuf),
}

/// Which side of a node a port is on. Wires arrive on the left and leave on
/// the right, so a chain reads left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// One end a wire can attach to: a side of a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Port {
    pub node: usize,
    pub side: Side,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub key: NodeKey,
    /// The app's name, or the folder's.
    pub title: String,
    /// Under a folder's name, its path (`~` for the home folder). Empty for
    /// an app.
    pub detail: String,
    /// A port on the left: an app with an input, and every folder.
    pub inlet: bool,
    /// A port on the right: an app with an output, and every folder.
    pub outlet: bool,
    /// A folder a real app uses whose path doesn't exist (drawn in the
    /// alarm hue).
    pub missing: bool,
    /// An app installed but not in `io.json`, or a folder only such apps
    /// would use that isn't there yet: shown as what would be, written
    /// nowhere.
    pub possible: bool,
}

impl Node {
    pub fn is_app(&self) -> bool {
        matches!(self.key, NodeKey::App(_))
    }
}

/// From one node's right port to another's left: folder → app for an
/// input, app → folder for an output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wire {
    pub from: usize,
    pub to: usize,
    /// The app whose entry this wire is.
    pub app: String,
    /// Which of its folders.
    pub role: Role,
    /// The app is possible: this is the default it would get on joining.
    pub possible: bool,
}

impl Wire {
    pub fn start(&self) -> Port {
        Port { node: self.from, side: Side::Right }
    }

    pub fn end(&self) -> Port {
        Port { node: self.to, side: Side::Left }
    }
}

/// A folder node inside another folder node: a containment line from the
/// child to its nearest parent on the graph, never a wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inside {
    pub child: usize,
    pub parent: usize,
    /// The parent's readers leave the child's pictures out.
    pub skipped: bool,
    /// Why, as the line says it ("it is Promise's output"); empty when
    /// it's read with its parent.
    pub why: String,
}

impl Inside {
    /// What the line says, hovered or the child hovered: "Inside ~/Zyme,
    /// and read with it", or "Inside ~/Zyme, but skipped: it is Promise's
    /// output".
    pub fn says(&self, graph: &Graph) -> String {
        self.line(graph, "Inside")
    }

    /// The same from the parent's side, naming the child: "~/Zyme/Promise
    /// is inside ~/Zyme, but skipped: …".
    fn held(&self, graph: &Graph) -> String {
        self.line(graph, &format!("{} is inside", graph.nodes[self.child].detail))
    }

    fn line(&self, graph: &Graph, lead: &str) -> String {
        let parent = &graph.nodes[self.parent].detail;
        if self.skipped {
            format!("{lead} {parent}, but skipped: {}", self.why)
        } else {
            format!("{lead} {parent}, and read with it")
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Graph {
    /// Apps first, by slug, then folders, by path.
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
    /// Each folder inside another on the graph, joined to its nearest.
    pub inside: Vec<Inside>,
}

/// One app's folders as the graph draws them: its entry, or for a possible
/// app the defaults its declaration would give it; and which it takes,
/// linked or not.
struct App {
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    takes_input: bool,
    has_output: bool,
    possible: bool,
}

impl Graph {
    /// The graph of `entries`, with every app in `declared` that isn't in
    /// them as a possible node on `config`'s default folders, and a node
    /// for every folder in `added` whether or not an app uses it. `home` is
    /// the folder shown as `~` under a folder's name.
    pub fn new<'a>(
        entries: &Entries,
        declared: &[Declared],
        config: &Config,
        added: impl IntoIterator<Item = &'a Path>,
        home: Option<&Path>,
    ) -> Graph {
        let declares_input = |slug: &str| declared.iter().any(|app| app.slug == slug && app.input);
        let mut apps: BTreeMap<&str, App> = entries
            .iter()
            .map(|(slug, folders)| {
                let app = App {
                    input: folders.input.clone(),
                    output: folders.output.clone(),
                    takes_input: folders.input.is_some() || declares_input(slug),
                    has_output: true,
                    possible: false,
                };
                (slug.as_str(), app)
            })
            .collect();
        for app in declared {
            apps.entry(&app.slug).or_insert_with(|| App {
                input: app.input.then(|| config.default_input()),
                output: app.output.then(|| config.default_output(&app.slug)),
                takes_input: app.input,
                has_output: app.output,
                possible: true,
            });
        }

        let mut nodes: Vec<Node> = apps
            .iter()
            .map(|(slug, app)| Node {
                key: NodeKey::App((*slug).to_owned()),
                title: app_name(slug),
                detail: String::new(),
                inlet: app.takes_input,
                outlet: app.has_output,
                missing: false,
                possible: app.possible,
            })
            .collect();

        // One node per folder, however many apps use it, and whichever way;
        // whether any real app (one in `io.json`) uses it.
        let mut folders: BTreeMap<&Path, bool> = BTreeMap::new();
        for app in apps.values() {
            for folder in [&app.input, &app.output].into_iter().flatten() {
                *folders.entry(folder).or_default() |= !app.possible;
            }
        }
        // A folder added by hand is real: the person chose it, so if it has
        // gone from disk that's an alarm, not something that would be.
        for folder in added {
            folders.insert(folder, true);
        }
        let first_folder = nodes.len();
        let mut index = BTreeMap::new();
        for (i, (path, by_real)) in folders.into_iter().enumerate() {
            index.insert(path, first_folder + i);
            let absent = !path.is_dir();
            nodes.push(Node {
                key: NodeKey::Folder(path.to_owned()),
                title: folder_name(path),
                detail: pretty(path, home),
                // Both ports, used or not ([269], #469).
                inlet: true,
                outlet: true,
                missing: absent && by_real,
                possible: absent && !by_real,
            });
        }

        let mut wires = Vec::new();
        for (node, (slug, app)) in apps.iter().enumerate() {
            let wire = |from, to, role| Wire { from, to, app: (*slug).to_owned(), role, possible: app.possible };
            if let Some(input) = &app.input {
                wires.push(wire(index[input.as_path()], node, Role::Input));
            }
            if let Some(output) = &app.output {
                wires.push(wire(node, index[output.as_path()], Role::Output));
            }
        }
        // What an input walk leaves out, as `Config::skipped` has it: the
        // real apps' outputs (a possible app's isn't in io.json yet) and
        // the shape library.
        let outputs: Vec<(&str, &Path)> =
            entries.iter().filter_map(|(slug, folders)| Some((slug.as_str(), folders.output.as_deref()?))).collect();
        let shapes = config.home().join(zyme_io::SHAPES);
        let inside = nesting(&nodes, &outputs, &shapes, home);
        Graph { nodes, wires, inside }
    }

    /// What hovering node `index` says: its own containment line, then
    /// each of the folders inside it, naming them; "" for none.
    pub fn hover(&self, index: usize) -> String {
        let own = self.inside.iter().filter(|inside| inside.child == index).map(|inside| inside.says(self));
        let held = self.inside.iter().filter(|inside| inside.parent == index).map(|inside| inside.held(self));
        own.chain(held).collect::<Vec<_>>().join("; ")
    }

    /// Whether a wire starts or ends at `port`: one that doesn't is drawn
    /// in the quieter token.
    pub fn wired(&self, port: Port) -> bool {
        self.wires.iter().any(|wire| wire.start() == port || wire.end() == port)
    }

    /// Whether any folder's existence differs from when the graph was made.
    pub fn missing_changed(&self) -> bool {
        self.nodes.iter().any(|node| match &node.key {
            NodeKey::Folder(path) => (node.missing || node.possible) == path.is_dir(),
            NodeKey::App(_) => false,
        })
    }
}

/// Every folder node lying inside another, joined to the nearest (the
/// longest path that holds it), and whether the walk from there skips it.
fn nesting(nodes: &[Node], outputs: &[(&str, &Path)], shapes: &Path, home: Option<&Path>) -> Vec<Inside> {
    let folders: Vec<(usize, &Path)> = nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| match &node.key {
            NodeKey::Folder(path) => Some((index, path.as_path())),
            NodeKey::App(_) => None,
        })
        .collect();
    folders
        .iter()
        .filter_map(|&(child, path)| {
            let (parent, holder) = folders
                .iter()
                .filter(|(_, holder)| *holder != path && path.starts_with(holder))
                .max_by_key(|(_, holder)| holder.components().count())?;
            let why = skipped_by(holder, path, outputs, shapes, home);
            Some(Inside { child, parent: *parent, skipped: why.is_some(), why: why.unwrap_or_default() })
        })
        .collect()
}

/// Why a walk of `parent` leaves `child` out, or None if it reads it: the
/// first folder on the way down (the child included) that is hidden, an
/// app's output or the shape library, as `zyme_io::images` checks them.
fn skipped_by(
    parent: &Path,
    child: &Path,
    outputs: &[(&str, &Path)],
    shapes: &Path,
    home: Option<&Path>,
) -> Option<String> {
    let mut at = parent.to_path_buf();
    for part in child.strip_prefix(parent).ok()?.components() {
        at.push(part);
        let owners: Vec<String> =
            outputs.iter().filter(|(_, output)| *output == at).map(|(slug, _)| app_name(slug)).collect();
        let reason = if part.as_os_str().to_string_lossy().starts_with('.') {
            "hidden".to_owned()
        } else if !owners.is_empty() {
            format!("{}'s output", owners.join("'s and "))
        } else if at == shapes {
            "Z's shape library".to_owned()
        } else {
            continue;
        };
        let what = if at == child { "it".to_owned() } else { pretty(&at, home) };
        return Some(format!("{what} is {reason}"));
    }
    None
}

/// An app's name from its slug, as Files' menus show it: `promise`
/// is Promise, `brush-designer` Brush designer. `zyme-io`'s, which names
/// its default output after it.
pub use zyme_io::app_name;

/// A folder's own name; the root has none, so its path stands in.
fn folder_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// A path as shown: the home folder as `~`, as Promise's settings show it.
pub fn pretty(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use zyme_io::Folders;

    pub(crate) fn entries(list: &[(&str, Option<&str>, &str)]) -> Entries {
        list.iter()
            .map(|(slug, input, output)| {
                ((*slug).to_owned(), Folders { input: input.map(PathBuf::from), output: Some(PathBuf::from(output)) })
            })
            .collect()
    }

    /// `entries` alone: no app declared beyond them.
    pub(crate) fn real(entries: &Entries, home: Option<&Path>) -> Graph {
        Graph::new(entries, &[], &config("/h"), [], home)
    }

    /// A config whose Home is `home`: `~/Zyme` in, `~/<App>` out.
    fn config(home: &str) -> Config {
        let home = Path::new(home);
        Config::at(home.join(".config/zyme/io.json"), home.join("Zyme"))
    }

    fn declared(slug: &str, input: bool, output: bool) -> Declared {
        Declared { slug: slug.to_owned(), input, output }
    }

    pub(crate) fn find(graph: &Graph, key: &NodeKey) -> Option<usize> {
        graph.nodes.iter().position(|node| node.key == *key)
    }

    #[test]
    fn app_names_come_from_slugs() {
        assert_eq!(app_name("promise"), "Promise");
        assert_eq!(app_name("brush-designer"), "Brush designer");
        assert_eq!(app_name("a_b"), "A b");
        assert_eq!(app_name(""), "");
    }

    #[test]
    fn promise_by_default() {
        let graph = real(&entries(&[("promise", Some("/h/Zyme"), "/h/Zyme/Promise")]), Some(Path::new("/h")));
        let titles: Vec<_> = graph.nodes.iter().map(|node| node.title.as_str()).collect();
        assert_eq!(titles, ["Promise", "Zyme", "Promise"]);
        assert_eq!(graph.nodes[1].detail, "~/Zyme");
        assert_eq!(graph.nodes[2].detail, "~/Zyme/Promise", "the folder named after its app, told apart by its path");
        assert!(graph.nodes[1].missing, "/h/Zyme isn't there");
        assert!(!graph.nodes[0].missing);
        let promise = &graph.nodes[0];
        assert!(promise.inlet && promise.outlet);
        // ~/Zyme → Promise → ~/Zyme/Promise.
        assert_eq!(graph.wires[0], Wire { from: 1, to: 0, app: "promise".into(), role: Role::Input, possible: false });
        assert_eq!(graph.wires[1], Wire { from: 0, to: 2, app: "promise".into(), role: Role::Output, possible: false });
        assert_eq!(graph.wires[0].end(), Port { node: 0, side: Side::Left });
        assert_eq!(graph.wires[1].start(), Port { node: 0, side: Side::Right });
        // ~/Zyme only feeds and ~/Zyme/Promise only receives, but every
        // folder has both ports; the one no wire uses is drawn quieter.
        assert!(graph.nodes[1].inlet && graph.nodes[1].outlet);
        assert!(graph.nodes[2].inlet && graph.nodes[2].outlet);
        assert!(graph.wired(Port { node: 1, side: Side::Right }));
        assert!(!graph.wired(Port { node: 1, side: Side::Left }));
        assert!(graph.wired(Port { node: 2, side: Side::Left }));
        assert!(!graph.wired(Port { node: 2, side: Side::Right }), "an output folder's right port is free");
    }

    #[test]
    fn an_app_with_no_input_has_no_left_port() {
        let graph = real(&entries(&[("brush-designer", None, "/o")]), None);
        let app = &graph.nodes[0];
        assert_eq!(app.title, "Brush designer");
        assert!(!app.inlet && app.outlet);
        assert_eq!(graph.wires.len(), 1);
        assert_eq!(graph.nodes[1].detail, "/o");
    }

    #[test]
    fn an_unlinked_app_keeps_its_ports_and_has_no_wire() {
        // Z declares an input and its entry has none: unlinked, not an app
        // that takes none. Promise's output was taken out.
        let installed = [declared("z", true, true)];
        let mut joined = entries(&[("z", Some("/in"), "/h/Z"), ("promise", Some("/in"), "/h/Promise")]);
        joined.get_mut("z").expect("z").input = None;
        joined.get_mut("promise").expect("promise").output = None;
        let graph = Graph::new(&joined, &installed, &config("/h"), [], None);
        let z = find(&graph, &NodeKey::App("z".into())).expect("z");
        let promise = find(&graph, &NodeKey::App("promise".into())).expect("promise");
        assert!(graph.nodes[z].inlet && graph.nodes[z].outlet, "both ports still there");
        assert!(!graph.wired(Port { node: z, side: Side::Left }), "free, to be wired again");
        assert!(graph.nodes[promise].inlet && graph.nodes[promise].outlet);
        assert!(!graph.wired(Port { node: promise, side: Side::Right }));
        let wires: Vec<_> = graph.wires.iter().map(|wire| (wire.app.as_str(), wire.role)).collect();
        assert_eq!(wires, [("promise", Role::Input), ("z", Role::Output)]);
        assert!(find(&graph, &NodeKey::Folder("/h/Promise".into())).is_none(), "no one uses it now");
    }

    #[test]
    fn a_shared_folder_is_one_node() {
        let graph = real(
            &entries(&[("a", Some("/in"), "/a_out"), ("b", Some("/in"), "/a_out"), ("c", Some("/a_out"), "/c_out")]),
            None,
        );
        let folders: Vec<_> =
            graph.nodes.iter().filter(|node| !node.is_app()).map(|node| node.title.as_str()).collect();
        assert_eq!(folders, ["a_out", "c_out", "in"]);
        let shared = find(&graph, &NodeKey::Folder("/in".into())).expect("one node for /in");
        assert_eq!(graph.wires.iter().filter(|wire| wire.from == shared).count(), 2);
        // An output of two apps and an input of a third: ports both sides.
        let a_out = find(&graph, &NodeKey::Folder("/a_out".into())).expect("a_out");
        assert!(graph.nodes[a_out].inlet && graph.nodes[a_out].outlet);
        assert_eq!(graph.wires.iter().filter(|wire| wire.to == a_out).count(), 2);
        assert_eq!(graph.wires.iter().filter(|wire| wire.from == a_out).count(), 1);
    }

    #[test]
    fn installed_apps_are_possible_on_their_defaults() {
        // A fresh home: nothing in io.json, nothing on disk.
        let installed = [declared("promise", true, true), declared("viz", false, true)];
        let graph = Graph::new(&Entries::new(), &installed, &config("/h"), [], Some(Path::new("/h")));
        let shown: Vec<_> = graph.nodes.iter().map(|node| (node.title.as_str(), node.detail.as_str())).collect();
        assert_eq!(
            shown,
            [("Promise", ""), ("Viz", ""), ("Promise", "~/Promise"), ("Viz", "~/Viz"), ("Zyme", "~/Zyme")]
        );
        assert!(graph.nodes.iter().all(|node| node.possible), "every node is what would be");
        assert!(graph.nodes.iter().all(|node| !node.missing), "a default not made yet isn't an alarm");
        assert!(graph.wires.iter().all(|wire| wire.possible));
        // Viz has no input: no left port and one wire; Promise has both.
        assert!(!graph.nodes[1].inlet && graph.nodes[1].outlet);
        assert!(graph.nodes[0].inlet && graph.nodes[0].outlet);
        let wires: Vec<_> = graph.wires.iter().map(|wire| (wire.from, wire.to, wire.role)).collect();
        assert_eq!(wires, [(4, 0, Role::Input), (0, 2, Role::Output), (1, 3, Role::Output)]);
    }

    #[test]
    fn declarations_beside_a_partial_io_json() {
        // Promise has joined and been pointed at /in; Z and Viz are only
        // installed. Brush designer is in io.json without being declared.
        let installed = [declared("promise", true, true), declared("viz", false, true), declared("z", true, true)];
        let joined = entries(&[("promise", Some("/in"), "/h/Promise"), ("brush-designer", None, "/h/Brushes")]);
        let graph = Graph::new(&joined, &installed, &config("/h"), [], Some(Path::new("/h")));
        let apps: Vec<_> =
            graph.nodes.iter().filter(|node| node.is_app()).map(|node| (node.title.as_str(), node.possible)).collect();
        assert_eq!(apps, [("Brush designer", false), ("Promise", false), ("Viz", true), ("Z", true)]);

        let node = |path: &str| &graph.nodes[find(&graph, &NodeKey::Folder(path.into())).expect(path)];
        // Real apps' folders that aren't there are missing, as before.
        assert!(node("/in").missing && !node("/in").possible);
        assert!(node("/h/Promise").missing && !node("/h/Promise").possible);
        // Only possible apps use these: possible, not missing.
        for path in ["/h/Zyme", "/h/Z", "/h/Viz"] {
            assert!(node(path).possible && !node(path).missing, "{path}");
        }
        // Promise's entry wins over its declaration: no wire from ~/Zyme to it.
        let promise = find(&graph, &NodeKey::App("promise".into())).expect("promise");
        let zyme = find(&graph, &NodeKey::Folder("/h/Zyme".into())).expect("~/Zyme");
        assert!(!graph.wires.iter().any(|wire| wire.from == zyme && wire.to == promise));
        let possible: Vec<_> = graph.wires.iter().filter(|wire| wire.possible).map(|wire| wire.app.as_str()).collect();
        assert_eq!(possible, ["viz", "z", "z"]);
    }

    #[test]
    fn a_default_folder_used_by_a_real_app_is_real() {
        // Z has joined with the defaults; Promise would share its input.
        let installed = [declared("promise", true, true), declared("z", true, true)];
        let joined = entries(&[("z", Some("/h/Zyme"), "/h/Z")]);
        let graph = Graph::new(&joined, &installed, &config("/h"), [], None);
        let index = find(&graph, &NodeKey::Folder("/h/Zyme".into())).expect("~/Zyme");
        let zyme = &graph.nodes[index];
        assert!(!zyme.possible && zyme.missing, "Z reads it, so its absence is an alarm");
        let feeds: Vec<_> = graph.wires.iter().filter(|wire| wire.from == index).map(|wire| wire.possible).collect();
        assert_eq!(feeds, [true, false], "a possible wire to Promise beside Z's real one");
    }

    #[test]
    fn a_folder_added_is_a_node_with_no_wires() {
        let joined = entries(&[("z", Some("/h/Zyme"), "/h/Z")]);
        let added = [Path::new("/h/Pictures/refs"), Path::new("/h/Zyme")];
        let graph = Graph::new(&joined, &[], &config("/h"), added, Some(Path::new("/h")));
        let folders: Vec<_> =
            graph.nodes.iter().filter(|node| !node.is_app()).map(|node| node.detail.as_str()).collect();
        assert_eq!(folders, ["~/Pictures/refs", "~/Z", "~/Zyme"], "one node for ~/Zyme, added and used");
        let refs = find(&graph, &NodeKey::Folder("/h/Pictures/refs".into())).expect("refs");
        let node = &graph.nodes[refs];
        assert!(node.inlet && node.outlet, "both ports, to be wired to any app");
        assert!(
            !graph.wired(Port { node: refs, side: Side::Left }) && !graph.wired(Port { node: refs, side: Side::Right })
        );
        assert!(node.missing && !node.possible, "not on disk: an alarm, as a real app's folder");
        assert_eq!(graph.wires.len(), 2);
    }

    /// Each containment as "child in parent", by path, and what it says.
    fn nested(graph: &Graph) -> Vec<(String, String)> {
        let path = |index: usize| graph.nodes[index].detail.clone();
        graph
            .inside
            .iter()
            .map(|inside| (format!("{} in {}", path(inside.child), path(inside.parent)), inside.says(graph)))
            .collect()
    }

    #[test]
    fn a_folder_is_joined_to_its_nearest_parent_on_the_graph() {
        // Three nested: ~/Zyme, ~/Zyme/a, ~/Zyme/a/b; and ~/Zyme2 beside,
        // which only shares a prefix of letters, not a folder.
        let joined = entries(&[("z", Some("/h/Zyme"), "/h/Z")]);
        let added = [Path::new("/h/Zyme/a"), Path::new("/h/Zyme/a/b"), Path::new("/h/Zyme2")];
        let graph = Graph::new(&joined, &[], &config("/h"), added, Some(Path::new("/h")));
        assert_eq!(
            nested(&graph),
            [
                ("~/Zyme/a in ~/Zyme".to_owned(), "Inside ~/Zyme, and read with it".to_owned()),
                ("~/Zyme/a/b in ~/Zyme/a".to_owned(), "Inside ~/Zyme/a, and read with it".to_owned()),
            ],
            "b to a, its nearest, not to ~/Zyme"
        );
        assert!(graph.inside.iter().all(|inside| !inside.skipped));
        // The middle one says both its own line and the one it holds.
        let a = find(&graph, &NodeKey::Folder("/h/Zyme/a".into())).expect("a");
        assert_eq!(graph.hover(a), "Inside ~/Zyme, and read with it; ~/Zyme/a/b is inside ~/Zyme/a, and read with it");
        let z = find(&graph, &NodeKey::Folder("/h/Z".into())).expect("~/Z");
        assert_eq!(graph.hover(z), "", "nothing holds it and it holds nothing");
    }

    #[test]
    fn an_apps_output_inside_an_input_is_skipped() {
        // Z reads ~/Zyme, Promise saves into ~/Zyme/Promise.
        let joined = entries(&[("z", Some("/h/Zyme"), "/h/Z"), ("promise", Some("/h/Zyme"), "/h/Zyme/Promise")]);
        let added = [Path::new("/h/Zyme/refs"), Path::new("/h/Zyme/shapes"), Path::new("/h/Zyme/.cache/x")];
        let graph = Graph::new(&joined, &[], &config("/h"), added, Some(Path::new("/h")));
        assert_eq!(
            nested(&graph),
            [
                (
                    "~/Zyme/.cache/x in ~/Zyme".to_owned(),
                    "Inside ~/Zyme, but skipped: ~/Zyme/.cache is hidden".to_owned()
                ),
                (
                    "~/Zyme/Promise in ~/Zyme".to_owned(),
                    "Inside ~/Zyme, but skipped: it is Promise's output".to_owned()
                ),
                ("~/Zyme/refs in ~/Zyme".to_owned(), "Inside ~/Zyme, and read with it".to_owned()),
                (
                    "~/Zyme/shapes in ~/Zyme".to_owned(),
                    "Inside ~/Zyme, but skipped: it is Z's shape library".to_owned()
                ),
            ]
        );
        let skipped: Vec<bool> = graph.inside.iter().map(|inside| inside.skipped).collect();
        assert_eq!(skipped, [true, true, false, true]);
        // An output two apps share names both.
        let shared = entries(&[("z", Some("/h/Zyme"), "/h/Zyme/out"), ("promise", None, "/h/Zyme/out")]);
        let graph = real(&shared, Some(Path::new("/h")));
        assert_eq!(nested(&graph)[0].1, "Inside ~/Zyme, but skipped: it is Promise's and Z's output");
    }

    #[test]
    fn unrelated_folders_have_no_line() {
        let graph = real(&entries(&[("promise", Some("/h/Zyme"), "/h/Promise"), ("z", Some("/in"), "/h/Z")]), None);
        assert!(graph.inside.is_empty(), "{:?}", graph.inside);
    }

    #[test]
    fn a_folder_made_is_seen_whether_missing_or_possible() {
        let dir = std::env::temp_dir().join(format!("zyme-nodes-graph-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.to_string_lossy().into_owned();
        let graph = Graph::new(&Entries::new(), &[declared("viz", false, true)], &config(&home), [], None);
        assert!(!graph.missing_changed());
        std::fs::create_dir_all(dir.join("Viz")).expect("make ~/Viz");
        assert!(graph.missing_changed(), "a possible folder made on disk is redrawn");
        let again = Graph::new(&Entries::new(), &[declared("viz", false, true)], &config(&home), [], None);
        let viz = &again.nodes[1];
        assert!(!viz.possible && !viz.missing, "there now, though Viz hasn't joined");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
