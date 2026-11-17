//! What a wire dragged by hand means, apart from any drawing or writing: a
//! wire pressed out of one port and let go of over a node (or over nothing)
//! becomes one change to one app's entry in `io.json`, or is refused.
//!
//! - **App → folder:** from an app's left port, the folder is its input;
//!   from its right port, its output.
//! - **App → app:** an output port onto another app (or that app's input
//!   port onto the first), and the reading app's input becomes the other's
//!   current output folder. The folder node stays between them.
//! - **Folder → app:** the reverse of app → folder, from a folder's right
//!   port (as an input) or its left (as an output).
//! - **App → nothing:** a new folder, named first, for that input or output.
//!
//! Refused, so the wire snaps back: an input for an app with no input, an
//! app → app wire from an app whose output is unlinked (there's no folder
//! to read), and folder → folder (a wire never copies or moves a file).
//! Let go of over the
//! node it started from, or a folder's wire let go of over nothing, isn't a
//! wire at all.
//!
//! An app may use one folder both ways, whichever wire made it so: its
//! input pointed at its own output, or its output at its own input, end in
//! the same state, so one rule allows both ([269], #469; the layout breaks
//! the cycle).
//!
//! An app has one input and one output, so a new wire is a new value for
//! the entry, and the old wire goes. A wire selected and removed takes the
//! value out instead, unlinking the app (`main.rs`; not a dragged wire). Whether the app is possible doesn't
//! change what a wire means; it only changes how it's written (`main.rs`).

use std::fmt;
use std::path::{Path, PathBuf};

use zyme_io::Role;

use crate::graph::{Graph, Node, NodeKey, Port, Side};

/// What letting go of a wire does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Points `app`'s `role` at `folder`.
    Set { app: String, role: Role, folder: PathBuf },
    /// Let go of over empty space: a new folder for `app`'s `role`, once
    /// it has a name.
    NewFolder { app: String, role: Role },
    /// Not allowed: the wire snaps back.
    Refused(Refusal),
    /// Not a wire: let go of where it started, or a folder's over nothing.
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// An input wire to an app that takes none.
    NoInput,
    /// An app that has no output to read from, or whose output is
    /// unlinked.
    NoOutput,
    /// A folder wired to a folder: no app to change.
    FolderToFolder,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refusal::NoInput => "that app takes no input",
            Refusal::NoOutput => "that app saves into no folder",
            Refusal::FolderToFolder => "a wire joins an app and a folder",
        })
    }
}

/// The role a wire from an app's `side` sets: left is its input.
pub fn role(side: Side) -> Role {
    match side {
        Side::Left => Role::Input,
        Side::Right => Role::Output,
    }
}

/// A wire pressed out of `from` and let go of over node `onto` (None:
/// over empty space).
pub fn plan(graph: &Graph, from: Port, onto: Option<usize>) -> Plan {
    let Some(start) = graph.nodes.get(from.node) else { return Plan::Nothing };
    let Some(onto) = onto else {
        return match &start.key {
            NodeKey::App(app) => Plan::NewFolder { app: app.clone(), role: role(from.side) },
            NodeKey::Folder(_) => Plan::Nothing,
        };
    };
    if onto == from.node {
        return Plan::Nothing;
    }
    let Some(target) = graph.nodes.get(onto) else { return Plan::Nothing };
    let (app, role, folder) = match (&start.key, &target.key, from.side) {
        (NodeKey::App(app), NodeKey::Folder(folder), side) => (app, role(side), folder.clone()),
        // An output onto the app that will read it, or an input onto the
        // app it will read from: the reader's input is the writer's output.
        (NodeKey::App(writer), NodeKey::App(reader), Side::Right)
        | (NodeKey::App(reader), NodeKey::App(writer), Side::Left) => {
            let Some(output) = folder_of(graph, writer, Role::Output) else {
                return Plan::Refused(Refusal::NoOutput);
            };
            (reader, Role::Input, output.to_owned())
        }
        (NodeKey::Folder(folder), NodeKey::App(app), Side::Right) => (app, Role::Input, folder.clone()),
        (NodeKey::Folder(folder), NodeKey::App(app), Side::Left) => (app, Role::Output, folder.clone()),
        (NodeKey::Folder(_), NodeKey::Folder(_), _) => return Plan::Refused(Refusal::FolderToFolder),
    };
    match check(graph, app, role) {
        Ok(()) => Plan::Set { app: app.clone(), role, folder },
        Err(refusal) => Plan::Refused(refusal),
    }
}

/// Whether `app`'s `role` may be pointed at a folder: checked when a wire
/// is let go of, and again for a new folder once it's named. Any folder
/// will do for a role the app has, its own other folder included.
pub fn check(graph: &Graph, app: &str, role: Role) -> Result<(), Refusal> {
    let node = app_node(graph, app);
    match role {
        Role::Input if !node.is_some_and(|node| node.inlet) => Err(Refusal::NoInput),
        Role::Output if !node.is_some_and(|node| node.outlet) => Err(Refusal::NoOutput),
        _ => Ok(()),
    }
}

/// `app`'s node.
pub fn app_node<'a>(graph: &'a Graph, app: &str) -> Option<&'a Node> {
    graph.nodes.iter().find(|node| matches!(&node.key, NodeKey::App(slug) if slug == app))
}

/// The folder `app`'s `role` is wired to, as drawn (a possible app's default).
pub fn folder_of<'a>(graph: &'a Graph, app: &str, role: Role) -> Option<&'a Path> {
    let wire = graph.wires.iter().find(|wire| wire.app == app && wire.role == role)?;
    let folder = match role {
        Role::Input => wire.from,
        Role::Output => wire.to,
    };
    match &graph.nodes[folder].key {
        NodeKey::Folder(path) => Some(path),
        NodeKey::App(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::{entries, find, real};

    /// Promise: /Zyme → /Promise; Shotgun: /Zyme → /Shotgun; Viz: no input,
    /// → /Viz.
    fn graph() -> Graph {
        real(
            &entries(&[
                ("promise", Some("/Zyme"), "/Promise"),
                ("shotgun", Some("/Zyme"), "/Shotgun"),
                ("viz", None, "/Viz"),
            ]),
            None,
        )
    }

    fn app(graph: &Graph, slug: &str) -> usize {
        find(graph, &NodeKey::App(slug.into())).expect(slug)
    }

    fn folder(graph: &Graph, path: &str) -> usize {
        find(graph, &NodeKey::Folder(path.into())).expect(path)
    }

    fn port(node: usize, side: Side) -> Port {
        Port { node, side }
    }

    fn set(app: &str, role: Role, folder: &str) -> Plan {
        Plan::Set { app: app.into(), role, folder: folder.into() }
    }

    #[test]
    fn an_app_port_onto_a_folder_sets_that_folder() {
        let g = graph();
        let promise = app(&g, "promise");
        let plan = plan(&g, port(promise, Side::Left), Some(folder(&g, "/Shotgun")));
        assert_eq!(plan, set("promise", Role::Input, "/Shotgun"));
        let to_viz = super::plan(&g, port(promise, Side::Right), Some(folder(&g, "/Viz")));
        assert_eq!(to_viz, set("promise", Role::Output, "/Viz"), "a folder shared with Viz's output");
    }

    #[test]
    fn an_app_onto_an_app_reads_its_output() {
        let g = graph();
        let (promise, shotgun) = (app(&g, "promise"), app(&g, "shotgun"));
        // Shotgun's input dragged onto Promise, or Promise's output onto Shotgun.
        assert_eq!(plan(&g, port(shotgun, Side::Left), Some(promise)), set("shotgun", Role::Input, "/Promise"));
        assert_eq!(plan(&g, port(promise, Side::Right), Some(shotgun)), set("shotgun", Role::Input, "/Promise"));
        // Viz has no input, but its output can feed Promise.
        let viz = app(&g, "viz");
        assert_eq!(plan(&g, port(viz, Side::Right), Some(promise)), set("promise", Role::Input, "/Viz"));
    }

    #[test]
    fn a_folder_port_onto_an_app_is_the_reverse() {
        let g = graph();
        let shotgun = app(&g, "shotgun");
        let promise_out = folder(&g, "/Promise");
        assert_eq!(plan(&g, port(promise_out, Side::Right), Some(shotgun)), set("shotgun", Role::Input, "/Promise"));
        assert_eq!(plan(&g, port(promise_out, Side::Left), Some(shotgun)), set("shotgun", Role::Output, "/Promise"));
    }

    #[test]
    fn empty_space_asks_for_a_new_folder() {
        let g = graph();
        let promise = app(&g, "promise");
        assert_eq!(
            plan(&g, port(promise, Side::Right), None),
            Plan::NewFolder { app: "promise".into(), role: Role::Output }
        );
        assert_eq!(
            plan(&g, port(promise, Side::Left), None),
            Plan::NewFolder { app: "promise".into(), role: Role::Input }
        );
        assert_eq!(plan(&g, port(folder(&g, "/Zyme"), Side::Right), None), Plan::Nothing, "a folder makes no folder");
        assert_eq!(plan(&g, port(promise, Side::Right), Some(promise)), Plan::Nothing, "let go where it started");
    }

    #[test]
    fn refusals() {
        let g = graph();
        let (promise, viz) = (app(&g, "promise"), app(&g, "viz"));
        // An input wire to Viz, which takes none: from Promise's output, or a folder's.
        assert_eq!(plan(&g, port(promise, Side::Right), Some(viz)), Plan::Refused(Refusal::NoInput));
        assert_eq!(plan(&g, port(folder(&g, "/Zyme"), Side::Right), Some(viz)), Plan::Refused(Refusal::NoInput));
        assert_eq!(check(&g, "viz", Role::Input), Err(Refusal::NoInput));
        // Folder to folder, either way round.
        let zyme = folder(&g, "/Zyme");
        assert_eq!(plan(&g, port(zyme, Side::Right), Some(folder(&g, "/Viz"))), Plan::Refused(Refusal::FolderToFolder));
        assert_eq!(plan(&g, port(zyme, Side::Left), Some(folder(&g, "/Viz"))), Plan::Refused(Refusal::FolderToFolder));
    }

    #[test]
    fn an_app_may_use_one_folder_both_ways() {
        let g = graph();
        let promise = app(&g, "promise");
        let zyme = folder(&g, "/Zyme");
        // Its output set to its own input, from either end of the wire.
        assert_eq!(plan(&g, port(promise, Side::Right), Some(zyme)), set("promise", Role::Output, "/Zyme"));
        assert_eq!(plan(&g, port(zyme, Side::Left), Some(promise)), set("promise", Role::Output, "/Zyme"));
        // And its input set to its own output: the same state, the same rule.
        assert_eq!(
            plan(&g, port(promise, Side::Left), Some(folder(&g, "/Promise"))),
            set("promise", Role::Input, "/Promise")
        );
    }
}
