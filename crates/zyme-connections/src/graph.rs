//! The graph `io.json` describes, apart from any drawing: one node per app,
//! one per folder however many apps use it, and a wire for each input
//! (folder → app) and each output (app → folder).
//!
//! Wires leave a node by its right-hand port and arrive at the next one's
//! left-hand port. Ports are named things here ([`Port`]) rather than just
//! where a wire happens to end, so wiring by hand can later start from one
//! and end on a folder: a wire knows which app and which of its folders
//! ([`Role`]) it stands for, which is all `zyme_io::Watch::set` needs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use zyme_io::Role;
use zyme_io::config::Entries;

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
    /// A port on the left: an app with an input, a folder that's an output.
    pub inlet: bool,
    /// A port on the right: an app with an output, a folder that's an input.
    pub outlet: bool,
    /// A folder whose path doesn't exist (drawn in the alarm hue).
    pub missing: bool,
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
}

impl Wire {
    pub fn start(&self) -> Port {
        Port { node: self.from, side: Side::Right }
    }

    pub fn end(&self) -> Port {
        Port { node: self.to, side: Side::Left }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Graph {
    /// Apps first, by slug, then folders, by path.
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
}

impl Graph {
    /// The graph of `entries`. `home` is the folder shown as `~` under a
    /// folder's name.
    pub fn new(entries: &Entries, home: Option<&Path>) -> Graph {
        let mut nodes: Vec<Node> = entries
            .iter()
            .map(|(slug, folders)| Node {
                key: NodeKey::App(slug.clone()),
                title: app_name(slug),
                detail: String::new(),
                inlet: folders.input.is_some(),
                outlet: true,
                missing: false,
            })
            .collect();

        // One node per folder, however many apps use it, and whichever way.
        let mut folders: BTreeMap<&Path, (bool, bool)> = BTreeMap::new();
        for entry in entries.values() {
            if let Some(input) = &entry.input {
                folders.entry(input).or_default().1 = true;
            }
            folders.entry(&entry.output).or_default().0 = true;
        }
        let first_folder = nodes.len();
        let mut index = BTreeMap::new();
        for (i, (path, (is_output, is_input))) in folders.into_iter().enumerate() {
            index.insert(path, first_folder + i);
            nodes.push(Node {
                key: NodeKey::Folder(path.to_owned()),
                title: folder_name(path),
                detail: pretty(path, home),
                inlet: is_output,
                outlet: is_input,
                missing: !path.is_dir(),
            });
        }

        let mut wires = Vec::new();
        for (app, (slug, entry)) in entries.iter().enumerate() {
            if let Some(input) = &entry.input {
                wires.push(Wire { from: index[input.as_path()], to: app, app: slug.clone(), role: Role::Input });
            }
            wires.push(Wire { from: app, to: index[entry.output.as_path()], app: slug.clone(), role: Role::Output });
        }
        Graph { nodes, wires }
    }

    /// Whether any folder's existence differs from when the graph was made.
    pub fn missing_changed(&self) -> bool {
        self.nodes.iter().any(|node| match &node.key {
            NodeKey::Folder(path) => node.missing == path.is_dir(),
            NodeKey::App(_) => false,
        })
    }
}

/// An app's name from its slug, as Files' menus show it: `promise`
/// is Promise, `brush-designer` Brush designer.
pub fn app_name(slug: &str) -> String {
    let words = slug.replace(['-', '_'], " ");
    let mut chars = words.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// A folder's own name; the root has none, so its path stands in.
fn folder_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// A path as shown: the home folder as `~`, as Promise's settings show it.
fn pretty(path: &Path, home: Option<&Path>) -> String {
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
                ((*slug).to_owned(), Folders { input: input.map(PathBuf::from), output: PathBuf::from(output) })
            })
            .collect()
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
        let graph = Graph::new(
            &entries(&[("promise", Some("/h/Zyme/Default"), "/h/Zyme/promise_output")]),
            Some(Path::new("/h")),
        );
        let titles: Vec<_> = graph.nodes.iter().map(|node| node.title.as_str()).collect();
        assert_eq!(titles, ["Promise", "Default", "promise_output"]);
        assert_eq!(graph.nodes[1].detail, "~/Zyme/Default");
        assert!(graph.nodes[1].missing, "/h/Zyme/Default isn't there");
        assert!(!graph.nodes[0].missing);
        let promise = &graph.nodes[0];
        assert!(promise.inlet && promise.outlet);
        // Default → Promise → promise_output.
        assert_eq!(graph.wires[0], Wire { from: 1, to: 0, app: "promise".into(), role: Role::Input });
        assert_eq!(graph.wires[1], Wire { from: 0, to: 2, app: "promise".into(), role: Role::Output });
        assert_eq!(graph.wires[0].end(), Port { node: 0, side: Side::Left });
        assert_eq!(graph.wires[1].start(), Port { node: 0, side: Side::Right });
        // Default only feeds; promise_output only receives.
        assert!(!graph.nodes[1].inlet && graph.nodes[1].outlet);
        assert!(graph.nodes[2].inlet && !graph.nodes[2].outlet);
    }

    #[test]
    fn an_app_with_no_input_has_no_left_port() {
        let graph = Graph::new(&entries(&[("brush-designer", None, "/o")]), None);
        let app = &graph.nodes[0];
        assert_eq!(app.title, "Brush designer");
        assert!(!app.inlet && app.outlet);
        assert_eq!(graph.wires.len(), 1);
        assert_eq!(graph.nodes[1].detail, "/o");
    }

    #[test]
    fn a_shared_folder_is_one_node() {
        let graph = Graph::new(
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
}
