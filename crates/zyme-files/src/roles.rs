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
//! one click away. A folder the file names that isn't on disk (trashed,
//! say) is listed there too, wherever it was, marked missing: its apps draw
//! nothing from it, and it's never swapped for `~/Zyme` ([543]). Clicking
//! it shows, in the inspector, which apps use it, with Unlink (takes it out
//! of their entries, [`Watch::unset`]) and Choose another… (points them
//! at another folder). Nothing of the file is kept by Files: it's followed on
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

    /// What to say when `slug`'s input and output are the same folder, or
    /// one is inside the other, as they now stand in the file. Allowed, so
    /// only said.
    pub fn overlap(&self, slug: &str) -> Option<String> {
        let folders = self.watch.as_ref()?.entries().get(slug)?;
        let home = self.home.as_deref();
        zyme_io::overlap_notice(&app_name(slug), folders, |path| {
            match home.and_then(|home| path.strip_prefix(home).ok()) {
                Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
                Some(rest) => format!("~/{}", rest.display()),
                None => path.display().to_string(),
            }
        })
    }

    /// The folders the file names that aren't inside `~/Zyme`, and those
    /// that are missing from disk wherever they were (`~/Zyme` itself
    /// included), each once, in order of path: the sidebar's section.
    pub fn elsewhere(&self) -> Vec<PathBuf> {
        let Some(watch) = &self.watch else { return Vec::new() };
        let mut folders: Vec<PathBuf> = watch
            .entries()
            .values()
            .flat_map(|folders| folders.input.iter().chain(&folders.output))
            .filter(|dir| self.zyme.as_deref().is_none_or(|zyme| !dir.starts_with(zyme)) || !dir.is_dir())
            .cloned()
            .collect();
        folders.sort();
        folders.dedup();
        folders
    }

    /// Every app and role the file points at `dir`.
    fn users(&self, dir: &Path) -> Vec<(String, Role)> {
        let Some(watch) = &self.watch else { return Vec::new() };
        let mut users = Vec::new();
        for (slug, folders) in watch.entries() {
            if folders.input.as_deref() == Some(dir) {
                users.push((slug.clone(), Role::Input));
            }
            if folders.output.as_deref() == Some(dir) {
                users.push((slug.clone(), Role::Output));
            }
        }
        users
    }

    /// Unlink: `dir` taken out of every entry that names it, as input or
    /// output ([`Watch::unset`]): those apps are unlinked for that role.
    /// What went wrong, said.
    pub fn unlink(&mut self, dir: &Path) -> Result<(), String> {
        let users = self.users(dir);
        let Some(watch) = &mut self.watch else { return Err("there's no config folder for io.json".to_owned()) };
        for (slug, role) in users {
            watch
                .unset(&slug, role)
                .map_err(|err| format!("can't change {}: {err}", watch.config().file().display()))?;
        }
        Ok(())
    }

    /// Choose another…: every entry that names `from`, as input or output,
    /// points at `to` instead. What went wrong, said.
    pub fn rewire(&mut self, from: &Path, to: &Path) -> Result<(), String> {
        for (slug, role) in self.users(from) {
            self.set(&slug, role, to.to_owned())?;
        }
        Ok(())
    }
}

/// An app's name from its slug, as menus and hovers show it: `promise` is
/// Promise, `brushes` Brushes. `zyme-io`'s, which names its
/// default output after it.
pub use zyme_io::app_name;

/// The role a window callback names: "input", else output.
pub fn role(name: &str) -> Role {
    if name == "input" { Role::Input } else { Role::Output }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wired folder that's gone is listed as missing, wherever it was;
    /// Unlink takes it out of every entry, Choose another… moves them.
    #[test]
    fn a_missing_folder_is_listed_and_can_be_unlinked_or_replaced() {
        let dir = std::env::temp_dir().join(format!("zyme-files-roles-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let zyme = dir.join("Zyme");
        std::fs::create_dir_all(zyme.join("refs")).expect("refs");
        let config = zyme_io::Config::at(dir.join("io.json"), zyme.clone());
        let (mut promise, _) = config.join("promise", true);
        promise.set_input(zyme.join("refs")).expect("set");
        let (mut z, _) = config.join("z", true);
        z.set_input(zyme.join("refs")).expect("set");
        let mut roles =
            Roles { watch: Some(Watch::declaring(config.clone(), Vec::new())), home: None, zyme: Some(zyme.clone()) };
        assert_eq!(roles.elsewhere(), [dir.join("Promise"), dir.join("Z")], "refs is in ~/Zyme, so not listed");

        std::fs::remove_dir_all(zyme.join("refs")).expect("trashed");
        assert_eq!(roles.elsewhere(), [dir.join("Promise"), dir.join("Z"), zyme.join("refs")]);
        assert!(!zyme.join("refs").exists(), "listing it makes nothing");

        let other = dir.join("other");
        roles.rewire(&zyme.join("refs"), &other).expect("rewired");
        let entries = config.read().expect("read");
        assert_eq!(
            (entries["promise"].input.as_deref(), entries["z"].input.as_deref()),
            (Some(other.as_path()), Some(other.as_path()))
        );
        roles.unlink(&other).expect("unlinked");
        let entries = config.read().expect("read");
        assert_eq!((entries["promise"].input.as_ref(), entries["z"].input.as_ref()), (None, None));
        assert_eq!(entries["promise"].output, Some(dir.join("Promise")), "the outputs are let be");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_names() {
        assert_eq!(app_name("promise"), "Promise");
        assert_eq!(app_name("brushes"), "Brushes");
        assert_eq!(app_name(""), "");
    }

    #[test]
    fn the_folders_outside_zyme_are_listed_once() {
        let dir = std::env::temp_dir().join(format!("zyme-files-roles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let zyme = dir.join("Zyme");
        let config = zyme_io::Config::at(dir.join("config/zyme/io.json"), zyme.clone());
        assert!(config.join("promise", true).1.is_none());
        assert!(config.join("brushes", true).1.is_none());
        let desktop = dir.join("Desktop/refs");
        let mut roles = Roles::new(Some(zyme));
        assert!(roles.elsewhere().is_empty(), "no watch, nothing listed");
        roles.watch = Some(Watch::new(config));
        // The default outputs are in Home, beside ~/Zyme ([241]).
        assert_eq!(roles.elsewhere(), [dir.join("Brushes"), dir.join("Promise")]);
        roles.set("promise", Role::Input, desktop.clone()).expect("set");
        roles.set("brushes", Role::Output, desktop.clone()).expect("set");
        assert_eq!(roles.elsewhere(), [desktop.clone(), dir.join("Promise")]);
        assert_eq!(roles.said(&desktop, Role::Input), "Input for Promise");
        assert_eq!(roles.said(&desktop, Role::Output), "Output for Brushes");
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
