//! Input and output folders: Files as a view onto `<config>/zyme/io.json`
//! (`zyme_io::config`), beside an app's own settings and Nodes, as
//! the library was ([35]; `decisions-log.md`, 23 October 2026).
//!
//! A folder that's some app's input or output carries an `in` or `out`
//! badge after its name, in the listing (your own folders only) and in the
//! sidebar; hovering one lists the apps. Its right-click menu, and the
//! inspector with nothing selected, offer "Use as input for ▸" and "Use as
//! output for ▸": every app in the file (only those that take an input, for
//! input: whose entry has one, or whose `.desktop` file declares one, so an
//! input unlinked in Nodes can be set again here; [`Watch::takes`]), the one
//! already there checked. Choosing one writes that one field
//! through [`Watch::set`], read afresh, so whatever else changed meanwhile
//! is kept. Under the places, the folders the file names that aren't inside
//! `~/Zyme` are listed, each with its badge, so an input on the Desktop is
//! one click away. Nothing of the file is kept by Files: it's followed on
//! the window's one-second tick (one `stat` when it hasn't changed). Never
//! while picking or saving: those windows have no [`Watch`].

use std::path::{Path, PathBuf};

use zyme_io::{Role, Watch};

use crate::ZMenuItem;
use crate::inspector::own_folder;

pub struct Roles {
    /// The user's `io.json`, or a scratch one in tests. `None` while picking
    /// or saving, and without a config folder.
    pub watch: Option<Watch>,
    /// The home folder: badges in the listing are for your own folders.
    pub home: Option<PathBuf>,
    /// `~/Zyme`: the sidebar lists the folders outside it.
    pub zyme: Option<PathBuf>,
}

impl Roles {
    pub fn new(zyme: Option<PathBuf>) -> Self {
        Roles { watch: None, home: dirs::home_dir(), zyme }
    }

    /// Reads `io.json` again if it changed. True when an entry did.
    pub fn refresh(&mut self) -> bool {
        self.watch.as_mut().is_some_and(Watch::refresh)
    }

    /// Whether `dir` is one of your own folders (under home, outside hidden
    /// folders), where the listing shows badges and the menus offer roles.
    pub fn own(&self, dir: &Path) -> bool {
        self.watch.is_some() && self.home.as_deref().is_some_and(|home| own_folder(dir, home))
    }

    /// The apps whose input (or output) is `dir`, by name, a line each, as
    /// the badge's hover and the inspector say them: "Input for Promise".
    /// Empty when there are none.
    pub fn said(&self, dir: &Path, role: Role) -> String {
        let Some(watch) = &self.watch else { return String::new() };
        let word = match role {
            Role::Input => "Input",
            Role::Output => "Output",
        };
        watch
            .entries()
            .iter()
            .filter(|(_, folders)| match role {
                Role::Input => folders.input.as_deref() == Some(dir),
                Role::Output => folders.output.as_deref() == Some(dir),
            })
            .map(|(slug, _)| format!("{word} for {}", app_name(slug)))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Whether "Use as input (or output) for ▸" has any app to list.
    pub fn has_apps(&self, role: Role) -> bool {
        self.watch.as_ref().is_some_and(|watch| watch.entries().keys().any(|slug| watch.takes(slug, role)))
    }

    /// The apps "Use as input for ▸" (only those that take one) or "Use as
    /// output for ▸" lists for `dir`, each id its slug, the one already
    /// there checked.
    pub fn apps(&self, dir: &Path, role: Role) -> Vec<ZMenuItem> {
        let Some(watch) = &self.watch else { return Vec::new() };
        watch
            .entries()
            .iter()
            .filter(|(slug, _)| watch.takes(slug, role))
            .map(|(slug, folders)| {
                let folder = match role {
                    Role::Input => &folders.input,
                    Role::Output => &folders.output,
                };
                let here = folder.as_deref() == Some(dir);
                ZMenuItem {
                    id: slug.as_str().into(),
                    label: app_name(slug).into(),
                    shortcut: if here { "✓".into() } else { Default::default() },
                    enabled: true,
                    ..Default::default()
                }
            })
            .collect()
    }

    /// "Use as input (or output) for ▸ <app>": points that app's entry at
    /// `dir`, and changes nothing else in the file. What went wrong, said.
    pub fn set(&mut self, slug: &str, role: Role, dir: PathBuf) -> Result<(), String> {
        let Some(watch) = &mut self.watch else { return Err("there's no config folder for io.json".to_owned()) };
        watch.set(slug, role, dir).map_err(|err| format!("can't change {}: {err}", watch.config().file().display()))
    }

    /// The folders the file names that aren't inside `~/Zyme`, each once,
    /// in order of path: the sidebar's section.
    pub fn elsewhere(&self) -> Vec<PathBuf> {
        let Some(watch) = &self.watch else { return Vec::new() };
        let mut folders: Vec<PathBuf> = watch
            .entries()
            .values()
            .flat_map(|folders| folders.input.iter().chain(&folders.output))
            .filter(|dir| self.zyme.as_deref().is_none_or(|zyme| !dir.starts_with(zyme)))
            .cloned()
            .collect();
        folders.sort();
        folders.dedup();
        folders
    }
}

/// An app's name from its slug, as menus and hovers show it: `promise` is
/// Promise, `brush-designer` Brush designer. `zyme-io`'s, which names its
/// default output after it.
pub use zyme_io::app_name;

/// The role a window callback names: "input", else output.
pub fn role(name: &str) -> Role {
    if name == "input" { Role::Input } else { Role::Output }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_names() {
        assert_eq!(app_name("promise"), "Promise");
        assert_eq!(app_name("brush-designer"), "Brush designer");
        assert_eq!(app_name(""), "");
    }

    #[test]
    fn the_folders_outside_zyme_are_listed_once() {
        let dir = std::env::temp_dir().join(format!("zyme-files-roles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let zyme = dir.join("Zyme");
        let config = zyme_io::Config::at(dir.join("config/zyme/io.json"), zyme.clone());
        assert!(config.join("promise", true).1.is_none());
        assert!(config.join("brush-designer", true).1.is_none());
        let desktop = dir.join("Desktop/refs");
        let mut roles = Roles::new(Some(zyme));
        assert!(roles.elsewhere().is_empty(), "no watch, nothing listed");
        roles.watch = Some(Watch::new(config));
        // The default outputs are in Home, beside ~/Zyme ([241]).
        assert_eq!(roles.elsewhere(), [dir.join("Brush designer"), dir.join("Promise")]);
        roles.set("promise", Role::Input, desktop.clone()).expect("set");
        roles.set("brush-designer", Role::Output, desktop.clone()).expect("set");
        assert_eq!(roles.elsewhere(), [desktop.clone(), dir.join("Promise")]);
        assert_eq!(roles.said(&desktop, Role::Input), "Input for Promise");
        assert_eq!(roles.said(&desktop, Role::Output), "Output for Brush designer");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An entry with a folder taken out (Nodes' wire removed): its badge
    /// goes, the menus still list the app, unchecked, and choosing one
    /// sets it again.
    #[test]
    fn an_unlinked_folder_can_be_set_again() {
        let dir = std::env::temp_dir().join(format!("zyme-files-roles-unlinked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let zyme = dir.join("Zyme");
        let config = zyme_io::Config::at(dir.join("config/zyme/io.json"), zyme.clone());
        assert!(config.join("z", true).1.is_none());
        let declared = vec![zyme_io::installed::Declared { slug: "z".into(), input: true, output: true }];
        let mut watch = Watch::declaring(config, declared);
        watch.unset("z", Role::Input).expect("unset");
        watch.unset("z", Role::Output).expect("unset");
        let mut roles = Roles::new(Some(zyme.clone()));
        roles.watch = Some(watch);
        assert_eq!(roles.said(&zyme, Role::Input), "", "no badge");
        assert!(roles.elsewhere().is_empty());
        for role in [Role::Input, Role::Output] {
            assert!(roles.has_apps(role));
            let items = roles.apps(&zyme, role);
            assert_eq!(items.iter().map(|item| item.label.as_str()).collect::<Vec<_>>(), ["Z"]);
            assert!(items[0].shortcut.is_empty(), "not checked: it's set nowhere");
        }
        roles.set("z", Role::Input, zyme.clone()).expect("set again");
        roles.set("z", Role::Output, dir.join("Out")).expect("set again");
        assert_eq!(roles.said(&zyme, Role::Input), "Input for Z");
        assert_eq!(roles.apps(&zyme, Role::Input)[0].shortcut, "✓");
        assert_eq!(roles.elsewhere(), [dir.join("Out")]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
