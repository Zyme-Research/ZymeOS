//! The panel's model: what Tab opens, with no window. The panel itself is
//! drawn by Slint from the design system's widgets (`ui/app.slint`: the
//! controls as `ZSlider`s, the Folder row a `ZField`, the presets as rows),
//! and handed what's here; what a key or a press does to it is `orb.rs`'s.

use std::path::Path;

use crate::look::{Control, Look};

/// The longest a preset's name can be.
pub const NAME_MAX: usize = 20;
/// The Folder row's place among the rows the keys move over: after the
/// controls, before the presets.
pub const FOLDER_ROW: usize = Control::ALL.len();
/// Where the presets' rows begin.
pub const PRESETS_AT: usize = FOLDER_ROW + 1;

/// The panel's state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Panel {
    pub open: bool,
    /// The row the keys act on: a control, the Folder row, then the presets
    /// by name.
    pub selected: usize,
    /// A preset's name is being typed (in its field).
    pub naming: bool,
    /// The folder in use as the row shows it (`~` for home), empty for none.
    pub folder: String,
    /// A path is being typed on the Folder row.
    pub typing: bool,
    /// The typed path was refused: the row says so until it's edited.
    pub refused: bool,
}

/// One control as its slider shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub label: &'static str,
    pub value: f32,
    pub minimum: f32,
    pub maximum: f32,
    /// A slider of whole steps (the cell count, the seed, the drift).
    pub integer: bool,
}

/// The eight controls' rows for `look`, top to bottom.
pub fn rows(look: &Look) -> [Row; Control::ALL.len()] {
    Control::ALL.map(|control| {
        let (minimum, maximum, _) = control.range();
        Row { label: control.name(), value: look.get(control), minimum, maximum, integer: control.whole() }
    })
}

/// What was typed as a preset's name, as it's kept: trimmed, lower-case, at
/// most [`NAME_MAX`] characters; `None` for nothing.
pub fn preset_name(typed: &str) -> Option<String> {
    let name: String = typed.trim().to_lowercase().chars().take(NAME_MAX).collect();
    let name = name.trim_end().to_owned();
    (!name.is_empty()).then_some(name)
}

/// `path` as the Folder row shows it: `~` for the home folder and what's in
/// it.
pub fn tilde(path: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home {
        if path == home {
            return "~".to_owned();
        }
        if let Ok(rest) = path.strip_prefix(home) {
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

/// The folder's name from the Folder row's text ([`tilde`]'s): its last
/// step, `~` for home, `/` for the root, "" for none.
pub fn folder_name(folder: &str) -> &str {
    let name = folder.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    if name.is_empty() && folder.starts_with('/') { "/" } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_are_the_eight_controls_in_order_with_their_ranges() {
        let look = Look { lens: -2.0, seed: 12.0, ..Look::default() };
        let rows = rows(&look);
        // No ground: it is black, [362].
        assert_eq!(rows.map(|row| row.label), ["lens", "emboss", "width", "cells", "round", "gap", "seed", "orbit"]);
        for (row, control) in rows.iter().zip(Control::ALL) {
            let (minimum, maximum, _) = control.range();
            assert_eq!((row.value, row.minimum, row.maximum), (look.get(control), minimum, maximum));
            assert!(row.minimum <= row.value && row.value <= row.maximum, "{row:?}");
        }
        assert_eq!(rows.map(|row| row.integer), [false, false, false, true, false, false, true, true]);
        assert_eq!((rows[0].value, rows[6].value), (-2.0, 12.0));
        assert_eq!((FOLDER_ROW, PRESETS_AT), (8, 9));
    }

    #[test]
    fn a_preset_is_named_in_lower_case_and_not_too_long() {
        assert_eq!(preset_name("  Deep 1 ").as_deref(), Some("deep 1"));
        assert_eq!(preset_name("Ünïcode é").as_deref(), Some("ünïcode é"), "any letter the type has");
        assert_eq!(preset_name(&"x".repeat(30)).map(|name| name.chars().count()), Some(NAME_MAX));
        assert_eq!(
            preset_name("nineteen characters x").as_deref(),
            Some("nineteen characters"),
            "no space left at the cut"
        );
        assert_eq!(preset_name("   "), None);
        assert_eq!(preset_name(""), None);
    }

    #[test]
    fn a_path_is_shown_with_a_tilde() {
        let home = Path::new("/home/me");
        assert_eq!(tilde(home, Some(home)), "~");
        assert_eq!(tilde(&home.join("Pictures/Cats"), Some(home)), "~/Pictures/Cats");
        assert_eq!(tilde(Path::new("/home/mess"), Some(home)), "/home/mess", "not a prefix of the name");
        assert_eq!(tilde(Path::new("/srv/pics"), Some(home)), "/srv/pics");
        assert_eq!(tilde(Path::new("/srv/pics"), None), "/srv/pics");
    }

    #[test]
    fn a_folder_is_named_by_its_last_step() {
        assert_eq!(folder_name("~/Pictures/Cats"), "Cats");
        assert_eq!(folder_name("~/Pictures/a holiday/"), "a holiday");
        assert_eq!(folder_name("~"), "~");
        assert_eq!(folder_name("/srv/pics"), "pics");
        assert_eq!(folder_name("/"), "/");
        assert_eq!(folder_name(""), "");
    }
}
