//! The session's Keys sheet ([393]): every bind Settings ▸ Windows & keys
//! lists (`zyme_settings::keys::BINDS`), in its group, with the combination
//! `settings.json` holds for it now, else the base's: what `Keys::combo`
//! says, which is what Settings shows and the generated config binds. So a
//! bind changed in Settings shows changed the next time the shell reads the
//! file, with no restart.
//!
//! Two columns: the session's own keys and the launch keys on the left
//! (six and twenty rows), the workspaces', the windows' and a laptop's on
//! the right (ten, five and five), so the two stand about as tall (the left
//! five rows taller since [504]'s area keys) and the sheet fits a 768px
//! screen between the bars.

use slint::{ModelRc, SharedString, VecModel};
use zyme_settings::keys::{Group, Keys};

use crate::{KeyGroup, SessionKey};

/// The groups in each column, top to bottom: [`Group::ALL`]'s order, read
/// down the left column, then the right.
pub const COLUMNS: [&[Group]; 2] =
    [&[Group::Session, Group::Launch], &[Group::Workspaces, Group::Windows, Group::Laptop]];

/// One row: the combination as people read it (`Super+/`) and the bind's
/// name (`Keys sheet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub keys: String,
    pub what: &'static str,
}

/// One column's groups, each with its rows, as `keys` binds them.
pub fn column(keys: &Keys, groups: &[Group]) -> Vec<(Group, Vec<Row>)> {
    groups
        .iter()
        .map(|&group| {
            let rows = group.binds().map(|bind| Row { keys: keys.combo(bind).label(), what: bind.name }).collect();
            (group, rows)
        })
        .collect()
}

/// The same, for the UI.
pub fn model(keys: &Keys, groups: &[Group]) -> ModelRc<KeyGroup> {
    let groups: Vec<KeyGroup> = column(keys, groups)
        .into_iter()
        .map(|(group, rows)| {
            let rows: Vec<SessionKey> = rows
                .into_iter()
                .map(|row| SessionKey { keys: row.keys.into(), what: SharedString::from(row.what) })
                .collect();
            KeyGroup { title: group.title().into(), rows: ModelRc::new(VecModel::from(rows)) }
        })
        .collect();
    ModelRc::new(VecModel::from(groups))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zyme_settings::keys::{BINDS, Combo, bind};

    fn sheet(keys: &Keys) -> Vec<(Group, Vec<Row>)> {
        COLUMNS.iter().flat_map(|groups| column(keys, groups)).collect()
    }

    #[test]
    fn the_sheet_lists_every_session_bind_once_with_its_combination() {
        let keys = Keys::default();
        let rows: Vec<Row> = sheet(&keys).into_iter().flat_map(|(_, rows)| rows).collect();
        assert_eq!(rows.len(), BINDS.len(), "every bind, and nothing else");
        for bind in &BINDS {
            let shown: Vec<&Row> = rows.iter().filter(|row| row.what == bind.name).collect();
            assert_eq!(shown.len(), 1, "{} once", bind.id);
            assert_eq!(shown[0].keys, keys.combo(bind).label(), "{}'s combination is Settings'", bind.id);
        }
        let groups: Vec<Group> = sheet(&keys).into_iter().map(|(group, _)| group).collect();
        assert_eq!(groups, Group::ALL, "each group once, in order");
        let first = &sheet(&keys)[0];
        assert_eq!(first.0, Group::Session);
        assert_eq!(
            first.1,
            [
                Row { keys: "Super+Space".into(), what: "Start menu" },
                Row { keys: "Super+/".into(), what: "Keys sheet" },
                Row { keys: "Print".into(), what: "Screenshot" },
                Row { keys: "Super+Shift+S".into(), what: "Screenshot (second key)" },
                Row { keys: "Shift+Print".into(), what: "Area screenshot" },
                Row { keys: "Super+Shift+A".into(), what: "Area screenshot (second key)" }
            ]
        );
    }

    #[test]
    fn a_bind_changed_in_settings_shows_changed() {
        let mut keys = Keys::default();
        let files = bind("files").expect("a bind");
        keys.set("files", &Combo::parse("<super> <shift> KEY_F").expect("a combo"));
        keys.set("keys", &Combo::parse("<super> <alt> KEY_SLASH").expect("a combo"));
        let rows: Vec<Row> = sheet(&keys).into_iter().flat_map(|(_, rows)| rows).collect();
        let shown = |what: &str| rows.iter().find(|row| row.what == what).map(|row| row.keys.as_str());
        assert_eq!(shown(files.name), Some("Super+Shift+F"));
        assert_eq!(shown("Keys sheet"), Some("Super+Alt+/"));
        assert_eq!(shown("Open Terminal"), Some("Super+T"), "the rest the base's");
    }

    #[test]
    fn the_two_columns_stand_about_as_tall() {
        let keys = Keys::default();
        let height = |groups: &[Group]| column(&keys, groups).iter().map(|(_, rows)| rows.len() + 1).sum::<usize>();
        let (left, right) = (height(COLUMNS[0]), height(COLUMNS[1]));
        assert!(left.abs_diff(right) <= 5, "left {left}, right {right}");
    }
}
