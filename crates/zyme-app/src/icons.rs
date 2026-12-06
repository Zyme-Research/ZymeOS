//! The Plain icons (4 December 2026, `core/tight-bevel.md` §3.4), shared by
//! both looks, as Rust knows them:
//! which names have a drawn icon. The drawing is Slint's
//! (`@zyme/icons.slint`: `ZIcon`, and `ZIcons` with the same lists); the
//! SVGs they are drawn from are `ui/icons/apps/` and `ui/icons/tools/`, and
//! Zyme's logo is `ui/icons/logo.svg` ([352], `ZIcon { name: "logo" }`, the
//! shell's start key; the corner mark draws the same path).
//!
//! An app names its icon in its `.desktop` file (`X-Zyme-Icon=z`, beside
//! `X-Zyme-Glyph`). The shell draws the icon where [`is_app`] knows the
//! name, and the glyph otherwise.

/// The app icons, by name: an SVG's base name in `ui/icons/apps/`.
pub const APPS: [&str; 21] = [
    "z",
    "files",
    "brushes",
    "terminal",
    "deck",
    "docs",
    "gallery",
    "hello",
    "impress",
    "look",
    "matte",
    "nodes",
    "orb",
    "promise",
    "settings",
    "shotgun",
    "viz",
    "write",
    "lite",
    "upscaler",
    "installer",
];

/// The canvas tools' icons, with the key that picks each on Z's and
/// Promise's tool bars (`ZIcons.tool`): an SVG's base name in
/// `ui/icons/tools/`.
pub const TOOLS: [(&str, &str); 9] = [
    ("V", "move"),
    ("B", "blur"),
    ("D", "noise"),
    ("E", "erase"),
    ("S", "smudge"),
    ("G", "warp"),
    ("Q", "select"),
    ("U", "shape"),
    ("P", "brush"),
];

/// Whether `name` is an app icon that `ZIcon` draws.
pub fn is_app(name: &str) -> bool {
    APPS.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn ui() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/ui"))
    }

    /// The SVGs' base names in one folder, sorted.
    fn svgs(kind: &str) -> Vec<String> {
        let dir = ui().join("icons").join(kind);
        let mut names: Vec<String> = fs::read_dir(&dir)
            .unwrap_or_else(|_| panic!("{} reads", dir.display()))
            .filter_map(Result::ok)
            .filter_map(|entry| entry.path().file_stem().and_then(|stem| stem.to_str()).map(str::to_owned))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_lists_name_every_svg_and_nothing_else() {
        let mut apps: Vec<String> = APPS.iter().map(|&name| name.to_owned()).collect();
        apps.sort();
        assert_eq!(apps, svgs("apps"));
        let mut tools: Vec<String> = TOOLS.iter().map(|&(_, name)| name.to_owned()).collect();
        tools.sort();
        assert_eq!(tools, svgs("tools"));
        assert!(is_app("brushes") && is_app("deck") && !is_app("move"));
    }

    /// `icons.slint` draws each SVG's own paths: every `d` is there as
    /// written, but a transformed group's (baked into its points) and the two dotted rings, which Slint can't dash and the
    /// file writes out as dots. Each name and key is in `ZIcons` too.
    #[test]
    fn icons_slint_draws_the_svgs() {
        let slint = fs::read_to_string(ui().join("icons.slint")).expect("icons.slint reads");
        let all = APPS.iter().map(|&name| ("apps", name)).chain(TOOLS.iter().map(|&(_, name)| ("tools", name)));
        for (kind, name) in all {
            let svg = fs::read_to_string(ui().join(format!("icons/{kind}/{name}.svg"))).expect("svg reads");
            assert!(slint.contains(&format!("// {kind}/{name}.svg")), "{name} has its layers");
            assert!(slint.contains(&format!("name == \"{name}\" ?")), "{name} has its index");
            assert!(!svg.contains("#E9E9E3"), "{name}'s ink is currentColor, so it follows a theme");
            if svg.contains("transform=") {
                // Baked into the points (`build/gen-icons`): Deck's fan.
                continue;
            }
            for path in svg.split("<path").skip(1) {
                let d = path.split("d=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a d");
                if path.contains("stroke-dasharray") {
                    continue;
                }
                assert!(slint.contains(&format!("commands: \"{d}\"")), "{name}: a path isn't drawn as the SVG has it");
            }
        }
        for (key, name) in TOOLS {
            assert!(slint.contains(&format!("key == \"{key}\" ? \"{name}\"")), "{key} picks {name}");
        }
    }

    /// The logo ([352]) is one ink path, drawn as written by `ZIcon` (the
    /// start key) and by the corner mark, which keeps its own copy.
    #[test]
    fn the_logo_is_drawn_from_logo_svg_by_the_icon_and_the_corner_mark() {
        let svg = fs::read_to_string(ui().join("icons/logo.svg")).expect("logo.svg reads");
        assert!(!svg.contains("#E9E9E3"), "its ink is currentColor");
        let d = svg.split("d=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a d");
        let slint = fs::read_to_string(ui().join("icons.slint")).expect("icons.slint reads");
        assert!(slint.contains("// logo.svg") && slint.contains("name == \"logo\" ?"));
        assert!(slint.contains(&format!("commands: \"{d}\"")), "ZIcon draws logo.svg's path");
        let mark = fs::read_to_string(ui().join("corner-mark.slint")).expect("corner-mark.slint reads");
        assert!(mark.contains(&format!("\"{d}\"")), "the corner mark draws logo.svg's path");
        assert!(!is_app("logo"), "not an app's icon");
    }
}
