//! The `"keys"` area ([148]): the session's key binds and where new windows
//! go, as Settings ▸ Windows & keys writes them.
//!
//! ```json
//! "keys": {
//!   "binds": { "start": "<super> KEY_SPACE", "files": "<super> <shift> KEY_F" },
//!   "placement": "cascade"
//! }
//! ```
//!
//! The binds are Wayfire's own, kept in its text form (`<super> KEY_E`).
//! Each lives where Wayfire reads it ([`BINDS`]): the start menu's (two binds,
//! Ctrl+Space and Super tapped alone ([216]), written as `binding_start`'s
//! alternatives, `<ctrl> KEY_SPACE | <super>`) and the
//! launch keys as `[command] binding_<name>` (the base keeps the
//! `command_<name>` they run), closing a window as `[core] close_top_view`
//! (two binds, Alt+F4 and Ctrl+Q ([215]), written as that one activator's
//! alternatives, `<alt> KEY_F4 | <ctrl> KEY_Q`),
//! Alt+Tab as `[fast-switcher] activate`, snapping a window to the left or
//! right half as `[grid] slot_l` and `slot_r` ([152]), and the five
//! workspaces' as `[vswitch] binding_<n>` (go there) and `with_win_<n>` (take
//! the focused window there) ([191]), and a laptop's brightness, volume and
//! mute keys as `[command] repeatable_binding_<name>` and `binding_mute`
//! ([200]). A bind not in `binds`
//! is the base's, so Restore defaults is an empty `binds`. The start menu is the
//! compositor's to bind (a layer-shell surface can't grab keys), so its bind
//! lives in the base's `[command]` and signals the shell; the page changes
//! the key, never what it runs.
//!
//! Keys are named by Linux input event codes (`KEY_E`): the key's place on
//! the keyboard, not the letter the layout gives it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::store::Settings;
use crate::wayfire::Overlay;

/// The area's name in `settings.json`.
pub const AREA: &str = "keys";

/// One of the session's binds: its id in `binds`, its name on the page,
/// and the section and key Wayfire reads it from, with the base's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bind {
    pub id: &'static str,
    pub name: &'static str,
    pub section: &'static str,
    pub key: &'static str,
    /// What the packaged base (`zyme-session`'s `wayfire.ini`) binds.
    pub default: &'static str,
}

/// The session's binds, in the page's order. The defaults are the base's
/// (a test holds them to it). Binds that share a section and key are that
/// key's alternatives, in this order ([`Keys::activator`]).
pub const BINDS: [Bind; 25] = [
    Bind { id: "start", name: "Start menu", section: "command", key: "binding_start", default: "<ctrl> KEY_SPACE" },
    // Super tapped alone ([216]): Wayfire fires it on Super's release when no
    // other key came while it was down, so the Super combos below don't.
    Bind {
        id: "start_second",
        name: "Start menu (second key)",
        section: "command",
        key: "binding_start",
        default: "<super>",
    },
    Bind { id: "close", name: "Close window", section: "core", key: "close_top_view", default: "<alt> KEY_F4" },
    Bind {
        id: "close_second",
        name: "Close window (second key)",
        section: "core",
        key: "close_top_view",
        default: "<ctrl> KEY_Q",
    },
    Bind { id: "switch", name: "Switch windows", section: "fast-switcher", key: "activate", default: "<alt> KEY_TAB" },
    Bind { id: "snap_left", name: "Snap left", section: "grid", key: "slot_l", default: "<super> KEY_LEFT" },
    Bind { id: "snap_right", name: "Snap right", section: "grid", key: "slot_r", default: "<super> KEY_RIGHT" },
    Bind { id: "files", name: "Open Files", section: "command", key: "binding_files", default: "<super> KEY_E" },
    Bind {
        id: "terminal",
        name: "Open Terminal",
        section: "command",
        key: "binding_terminal",
        default: "<super> KEY_T",
    },
    Bind { id: "z", name: "Open Z", section: "command", key: "binding_z", default: "<super> KEY_Z" },
    Bind { id: "workspace_1", name: "Workspace 1", section: "vswitch", key: "binding_1", default: "<super> KEY_1" },
    Bind { id: "workspace_2", name: "Workspace 2", section: "vswitch", key: "binding_2", default: "<super> KEY_2" },
    Bind { id: "workspace_3", name: "Workspace 3", section: "vswitch", key: "binding_3", default: "<super> KEY_3" },
    Bind { id: "workspace_4", name: "Workspace 4", section: "vswitch", key: "binding_4", default: "<super> KEY_4" },
    Bind { id: "workspace_5", name: "Workspace 5", section: "vswitch", key: "binding_5", default: "<super> KEY_5" },
    Bind { id: "send_1", name: "Window to 1", section: "vswitch", key: "with_win_1", default: "<super> <shift> KEY_1" },
    Bind { id: "send_2", name: "Window to 2", section: "vswitch", key: "with_win_2", default: "<super> <shift> KEY_2" },
    Bind { id: "send_3", name: "Window to 3", section: "vswitch", key: "with_win_3", default: "<super> <shift> KEY_3" },
    Bind { id: "send_4", name: "Window to 4", section: "vswitch", key: "with_win_4", default: "<super> <shift> KEY_4" },
    Bind { id: "send_5", name: "Window to 5", section: "vswitch", key: "with_win_5", default: "<super> <shift> KEY_5" },
    Bind {
        id: "brightness_up",
        name: "Brightness up",
        section: "command",
        key: "repeatable_binding_brightness_up",
        default: "KEY_BRIGHTNESSUP",
    },
    Bind {
        id: "brightness_down",
        name: "Brightness down",
        section: "command",
        key: "repeatable_binding_brightness_down",
        default: "KEY_BRIGHTNESSDOWN",
    },
    Bind {
        id: "volume_up",
        name: "Volume up",
        section: "command",
        key: "repeatable_binding_volume_up",
        default: "KEY_VOLUMEUP",
    },
    Bind {
        id: "volume_down",
        name: "Volume down",
        section: "command",
        key: "repeatable_binding_volume_down",
        default: "KEY_VOLUMEDOWN",
    },
    Bind { id: "mute", name: "Mute", section: "command", key: "binding_mute", default: "KEY_MUTE" },
];

/// The bind with this id.
pub fn bind(id: &str) -> Option<&'static Bind> {
    BINDS.iter().find(|bind| bind.id == id)
}

/// Where a new window opens: in the middle (the base's) or cascaded.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    #[default]
    Center,
    Cascade,
}

impl Placement {
    /// `[place] mode`'s value, as the page's buttons name it too.
    pub fn name(self) -> &'static str {
        match self {
            Placement::Center => "center",
            Placement::Cascade => "cascade",
        }
    }

    pub fn named(name: &str) -> Option<Placement> {
        [Placement::Center, Placement::Cascade].into_iter().find(|placement| placement.name() == name)
    }
}

/// The `"keys"` area.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    /// The binds changed, by id, in Wayfire's form; the rest are the base's.
    pub binds: BTreeMap<String, String>,
    /// `None`: the base's (`center`).
    pub placement: Option<Placement>,
}

impl Keys {
    /// The area as stored.
    pub fn read(settings: &Settings) -> Keys {
        settings.area(AREA)
    }

    /// The combo bound to `bind` now: the one chosen, else the base's.
    pub fn combo(&self, bind: &Bind) -> Combo {
        self.binds.get(bind.id).and_then(|text| Combo::parse(text)).unwrap_or_else(|| Combo::default_of(bind))
    }

    /// Whether `combo` may be bound to `id`: refused (with why) when another
    /// session bind has it or it would take a key from typing; allowed,
    /// perhaps with a warning, otherwise.
    pub fn check(&self, id: &str, combo: &Combo) -> Result<Option<String>, String> {
        let label = combo.label();
        if let Some(other) = BINDS.iter().find(|other| other.id != id && self.combo(other) == *combo) {
            return Err(format!("{label} is already {}.", other.name));
        }
        if !combo.mods.super_
            && !combo.mods.ctrl
            && !combo.mods.alt
            && !combo.is_function_key()
            && !combo.is_media_key()
        {
            return Err(format!("{label} would be taken from typing: hold Super, Ctrl or Alt with it."));
        }
        // A combo the base binds is the session's own (Ctrl+Space, Ctrl+Q).
        let the_bases = BINDS.iter().any(|bind| Combo::default_of(bind) == *combo);
        Ok((combo.apps_use_it() && !the_bases).then(|| {
            format!(
                "{label} is a key apps commonly use: the session will take it from them. Super keeps clear of them."
            )
        }))
    }

    /// Binds `combo` to `id`; a combo that's the base's is stored as nothing.
    pub fn set(&mut self, id: &str, combo: &Combo) {
        let Some(bind) = bind(id) else { return };
        if *combo == Combo::default_of(bind) {
            self.binds.remove(id);
        } else {
            self.binds.insert(id.to_owned(), combo.wayfire());
        }
    }

    /// Every bind back to the base's.
    pub fn restore(&mut self) {
        self.binds.clear();
    }

    /// What Wayfire reads for `bind`'s key: the combo of every bind sharing
    /// it, in [`BINDS`]' order, as alternatives (`<alt> KEY_F4 | <ctrl> KEY_Q`).
    pub fn activator(&self, bind: &Bind) -> String {
        BINDS
            .iter()
            .filter(|other| other.section == bind.section && other.key == bind.key)
            .map(|other| self.combo(other).wayfire())
            .collect::<Vec<_>>()
            .join(" | ")
    }

    /// The binds chosen, each as the single key Wayfire reads it from (with
    /// the binds sharing it as alternatives, and Alt+Tab's backward key
    /// following it, with Shift), and the placement.
    pub fn contribute(&self, overlay: &mut Overlay) {
        for bind in &BINDS {
            let Some(combo) = self.binds.get(bind.id).and_then(|text| Combo::parse(text)) else { continue };
            overlay.set(bind.section, bind.key, self.activator(bind));
            if bind.id == "switch" && !combo.mods.shift {
                let mut backward = combo.clone();
                backward.mods.shift = true;
                overlay.set(bind.section, "activate_backward", backward.wayfire());
            }
        }
        if let Some(placement) = self.placement {
            overlay.set("place", "mode", placement.name());
        }
    }
}

/// The modifiers of a combo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub super_: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// A key and the modifiers held with it. `key` is an input event code's
/// name: `KEY_E`, `KEY_SPACE`, `KEY_F4`; or empty, for a modifier tapped
/// alone (`<super>`), which Wayfire fires on its release ([216]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    pub mods: Mods,
    pub key: String,
}

impl Combo {
    /// Wayfire's text: modifiers in angle brackets, then the key, or
    /// modifiers alone. Only the first of several alternatives (`a | b`) is
    /// read; a bind with neither, or a modifier Wayfire doesn't name, is
    /// `None`.
    pub fn parse(text: &str) -> Option<Combo> {
        let first = text.split('|').next()?;
        let mut mods = Mods::default();
        let mut key = None;
        for token in first.split_whitespace() {
            match token {
                "<super>" => mods.super_ = true,
                "<ctrl>" => mods.ctrl = true,
                "<alt>" => mods.alt = true,
                "<shift>" => mods.shift = true,
                key_name if key_name.starts_with("KEY_") && key.is_none() => key = Some(key_name.to_owned()),
                _ => return None,
            }
        }
        let modifier_alone = mods != Mods::default();
        match key {
            Some(key) => Some(Combo { mods, key }),
            None if modifier_alone => Some(Combo { mods, key: String::new() }),
            None => None,
        }
    }

    fn default_of(bind: &Bind) -> Combo {
        Combo::parse(bind.default).unwrap_or(Combo { mods: Mods::default(), key: String::from("KEY_RESERVED") })
    }

    /// Wayfire's text, modifiers in one order: `<super> <ctrl> <alt> <shift> KEY_E`.
    pub fn wayfire(&self) -> String {
        let mut parts: Vec<String> = self
            .held()
            .into_iter()
            .filter(|(held, _)| *held)
            .map(|(_, name)| format!("<{}>", name.to_lowercase()))
            .collect();
        if !self.key.is_empty() {
            parts.push(self.key.clone());
        }
        parts.join(" ")
    }

    /// For people: `Super+Shift+E`, `Ctrl+Space`, `Super` (tapped alone).
    pub fn label(&self) -> String {
        let mut parts: Vec<String> =
            self.held().into_iter().filter(|(held, _)| *held).map(|(_, name)| name.to_owned()).collect();
        if !self.key.is_empty() {
            parts.push(key_label(&self.key));
        }
        parts.join("+")
    }

    fn held(&self) -> [(bool, &'static str); 4] {
        [(self.mods.super_, "Super"), (self.mods.ctrl, "Ctrl"), (self.mods.alt, "Alt"), (self.mods.shift, "Shift")]
    }

    fn is_function_key(&self) -> bool {
        self.key.strip_prefix("KEY_F").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    }

    /// A laptop's or keyboard's own brightness, volume or mute key, which
    /// types nothing, so it may be bound alone.
    fn is_media_key(&self) -> bool {
        MEDIA_KEYS.iter().any(|(code, _)| *code == self.key)
    }

    /// Ctrl (Cmd on a Mac keyboard) with no Super or Alt: the keys apps take
    /// for their own commands (Ctrl+C, Ctrl+Shift+Z). The base's own Ctrl
    /// keys, Ctrl+Space and Ctrl+Q, are exceptions [`Keys::check`] makes.
    pub fn apps_use_it(&self) -> bool {
        self.mods.ctrl && !self.mods.super_ && !self.mods.alt
    }
}

/// A key's name for people: `KEY_E` → `E`, `KEY_SPACE` → `Space`.
fn key_label(key: &str) -> String {
    let name = key.strip_prefix("KEY_").unwrap_or(key);
    let known = KEYS
        .iter()
        .find(|(_, code, _)| *code == key)
        .map(|(_, _, label)| *label)
        .or_else(|| MEDIA_KEYS.iter().find(|(code, _)| *code == key).map(|(_, label)| *label));
    match known {
        Some(label) => label.to_owned(),
        None => {
            let mut chars = name.chars();
            chars.next().map_or_else(String::new, |first| first.to_string() + &chars.as_str().to_lowercase())
        }
    }
}

/// The keys a combo can be made of: the text Slint gives for the key, its
/// input event code and its name for people. Letters are matched in either
/// case and digits through their US-shifted symbols too ([`key_code`]).
const KEYS: &[(&str, &str, &str)] = &[
    (" ", "KEY_SPACE", "Space"),
    ("\t", "KEY_TAB", "Tab"),
    // Shift+Tab, as Qt reports it.
    ("\u{19}", "KEY_TAB", "Tab"),
    ("\n", "KEY_ENTER", "Enter"),
    ("\u{1b}", "KEY_ESC", "Esc"),
    ("\u{8}", "KEY_BACKSPACE", "Backspace"),
    ("\u{7f}", "KEY_DELETE", "Delete"),
    ("\u{F700}", "KEY_UP", "Up"),
    ("\u{F701}", "KEY_DOWN", "Down"),
    ("\u{F702}", "KEY_LEFT", "Left"),
    ("\u{F703}", "KEY_RIGHT", "Right"),
    ("\u{F704}", "KEY_F1", "F1"),
    ("\u{F705}", "KEY_F2", "F2"),
    ("\u{F706}", "KEY_F3", "F3"),
    ("\u{F707}", "KEY_F4", "F4"),
    ("\u{F708}", "KEY_F5", "F5"),
    ("\u{F709}", "KEY_F6", "F6"),
    ("\u{F70A}", "KEY_F7", "F7"),
    ("\u{F70B}", "KEY_F8", "F8"),
    ("\u{F70C}", "KEY_F9", "F9"),
    ("\u{F70D}", "KEY_F10", "F10"),
    ("\u{F70E}", "KEY_F11", "F11"),
    ("\u{F70F}", "KEY_F12", "F12"),
    ("\u{F727}", "KEY_INSERT", "Insert"),
    ("\u{F729}", "KEY_HOME", "Home"),
    ("\u{F72B}", "KEY_END", "End"),
    ("\u{F72C}", "KEY_PAGEUP", "Page Up"),
    ("\u{F72D}", "KEY_PAGEDOWN", "Page Down"),
    ("-", "KEY_MINUS", "-"),
    ("_", "KEY_MINUS", "-"),
    ("=", "KEY_EQUAL", "="),
    ("+", "KEY_EQUAL", "="),
    ("[", "KEY_LEFTBRACE", "["),
    ("{", "KEY_LEFTBRACE", "["),
    ("]", "KEY_RIGHTBRACE", "]"),
    ("}", "KEY_RIGHTBRACE", "]"),
    (";", "KEY_SEMICOLON", ";"),
    (":", "KEY_SEMICOLON", ";"),
    ("'", "KEY_APOSTROPHE", "'"),
    ("\"", "KEY_APOSTROPHE", "'"),
    (",", "KEY_COMMA", ","),
    ("<", "KEY_COMMA", ","),
    (".", "KEY_DOT", "."),
    (">", "KEY_DOT", "."),
    ("/", "KEY_SLASH", "/"),
    ("?", "KEY_SLASH", "/"),
    ("\\", "KEY_BACKSLASH", "\\"),
    ("|", "KEY_BACKSLASH", "\\"),
    ("`", "KEY_GRAVE", "`"),
    ("~", "KEY_GRAVE", "`"),
];

/// The keys a laptop or keyboard has for brightness and sound ([200]), with
/// their names for people. Slint reports no text for them, so a combo can't
/// be captured with one; they're the base's defaults, and Restore defaults
/// brings them back.
const MEDIA_KEYS: &[(&str, &str)] = &[
    ("KEY_BRIGHTNESSUP", "Brightness Up"),
    ("KEY_BRIGHTNESSDOWN", "Brightness Down"),
    ("KEY_VOLUMEUP", "Volume Up"),
    ("KEY_VOLUMEDOWN", "Volume Down"),
    ("KEY_MUTE", "Mute"),
];

/// The digits as the US layout shifts them: `!` is Shift+1.
const SHIFTED_DIGITS: [char; 10] = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];

/// The input event code for the key Slint reports as `text`.
pub fn key_code(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let (Some(only), None) = (chars.next(), chars.next()) else { return None };
    if only.is_ascii_alphabetic() {
        return Some(format!("KEY_{}", only.to_ascii_uppercase()));
    }
    if only.is_ascii_digit() {
        return Some(format!("KEY_{only}"));
    }
    if let Some(digit) = SHIFTED_DIGITS.iter().position(|&c| c == only) {
        return Some(format!("KEY_{digit}"));
    }
    KEYS.iter().find(|(slint, _, _)| *slint == text).map(|(_, code, _)| (*code).to_owned())
}

/// What a key pressed while the page waits for a combo means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pressed {
    /// A key with its modifiers: the new combo.
    Combo(Combo),
    /// Esc alone: stop waiting, nothing changed.
    Cancel,
    /// A key Settings has no event code for.
    Unbindable,
    /// A modifier on its own: wait for the key.
    Modifier,
}

/// Slint's key-pressed event (its text, and Ctrl, Alt, Shift and Meta,
/// which is Super) read as a combo.
pub fn pressed(text: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> Pressed {
    // Shift, Control, Alt, AltGr, Caps Lock, the right-hand ones and Meta.
    if text.chars().count() == 1 && text.chars().all(|c| ('\u{10}'..='\u{18}').contains(&c)) {
        return Pressed::Modifier;
    }
    let none_held = !ctrl && !alt && !shift && !meta;
    if text == "\u{1b}" && none_held {
        return Pressed::Cancel;
    }
    match key_code(text) {
        Some(key) => Pressed::Combo(Combo { mods: Mods { super_: meta, ctrl, alt, shift }, key }),
        None => Pressed::Unbindable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayfire::{PASSTHROUGH, apply};

    const BASE: &str = include_str!("../../zyme-session/wayfire.ini");

    fn combo(text: &str) -> Combo {
        Combo::parse(text).expect("a combo")
    }

    /// The text of `[name]` up to the next header.
    fn section<'a>(ini: &'a str, name: &str) -> &'a str {
        let header = format!("[{name}]\n");
        let start = ini.find(&header).unwrap_or_else(|| panic!("no [{name}]"));
        let rest = &ini[start + header.len()..];
        let end = rest.find("\n[").map_or(rest.len(), |at| at + 1);
        &ini[start..start + header.len() + end]
    }

    #[test]
    fn the_defaults_are_the_bases() {
        let keys = Keys::default();
        for bind in &BINDS {
            assert!(keys.activator(bind).contains(bind.default), "{} is among its key's alternatives", bind.id);
            let line = format!("\n{} = {}\n", bind.key, keys.activator(bind));
            assert!(section(BASE, bind.section).contains(&line), "the base's [{}] has `{}`", bind.section, line.trim());
        }
        assert!(section(BASE, "place").contains("mode = center\n"));
    }

    #[test]
    fn the_base_snaps_to_halves_only() {
        let core = section(BASE, "core");
        let plugins = core.lines().find(|line| line.starts_with("plugins = ")).expect("[core] plugins");
        assert!(plugins.split_whitespace().any(|plugin| plugin == "grid"), "grid loaded: {plugins}");
        assert!(plugins.split_whitespace().any(|plugin| plugin == "move"));
        let snap = section(BASE, "move");
        for line in ["enable_snap = true", "enable_snap_off = true", "quarter_snap_threshold = 0"] {
            assert!(snap.contains(&format!("\n{line}\n")), "[move] has `{line}`");
        }
        // Wayfire's grid binds Super+Up (maximise), the keypad and Super+Down
        // (restore) by default; the base binds only the two halves.
        let grid = section(BASE, "grid");
        for slot in ["slot_c", "slot_t", "slot_b", "slot_tl", "slot_tr", "slot_bl", "slot_br", "restore"] {
            assert!(grid.contains(&format!("\n{slot} =\n")), "[grid] {slot} bound to nothing");
        }
        assert!(grid.contains("\nslot_l = <super> KEY_LEFT\nslot_r = <super> KEY_RIGHT\n"));
    }

    #[test]
    fn the_base_has_five_workspaces_on_number_keys() {
        let core = section(BASE, "core");
        assert!(core.contains("\nvwidth = 5\nvheight = 1\n"), "{core}");
        let plugins = core.lines().find(|line| line.starts_with("plugins = ")).expect("[core] plugins");
        for plugin in ["vswitch", "ipc", "ipc-rules"] {
            assert!(plugins.split_whitespace().any(|loaded| loaded == plugin), "{plugin} loaded: {plugins}");
        }
        let vswitch = section(BASE, "vswitch");
        // vswitch's own Super+Alt+arrows are bound to nothing; no slide.
        for unbound in
            ["binding_left", "binding_right", "binding_up", "binding_down", "with_win_left", "with_win_right"]
        {
            assert!(vswitch.contains(&format!("\n{unbound} =\n")), "[vswitch] {unbound} bound to nothing");
        }
        assert!(vswitch.contains("\nduration = 0\n"));
        for n in 1..=5 {
            let go = bind(&format!("workspace_{n}")).expect("a bind");
            let take = bind(&format!("send_{n}")).expect("a bind");
            assert_eq!(Combo::default_of(go).label(), format!("Super+{n}"));
            assert_eq!(Combo::default_of(take).label(), format!("Super+Shift+{n}"));
        }
    }

    #[test]
    fn a_laptops_keys_are_bound_alone_and_run_from_the_base() {
        let command = section(BASE, "command");
        for (id, label) in [
            ("brightness_up", "Brightness Up"),
            ("brightness_down", "Brightness Down"),
            ("volume_up", "Volume Up"),
            ("volume_down", "Volume Down"),
            ("mute", "Mute"),
        ] {
            let bind = bind(id).expect("a bind");
            assert_eq!(Combo::default_of(bind).label(), label);
            // Each binding has its command beside it, named alike.
            let name = bind.key.rsplit_once("binding_").map(|(_, name)| name).expect("a binding key");
            assert!(command.contains(&format!("\ncommand_{name} = ")), "[command] runs something for {id}");
        }
        assert!(command.contains("\ncommand_brightness_up = zyme-shell --brightness up\n"));
        assert!(command.contains("\ncommand_volume_up = wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+\n"));
        assert!(command.contains("\ncommand_mute = wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle\n"));
        let keys = Keys::default();
        assert_eq!(keys.check("volume_up", &combo("KEY_VOLUMEUP")), Ok(None), "a media key types nothing");
        assert_eq!(keys.check("files", &combo("KEY_MUTE")), Err("Mute is already Mute.".to_owned()));
        let mut moved = Keys::default();
        moved.set("brightness_up", &combo("<super> KEY_F6"));
        let mut settings = Settings::default();
        settings.set_area(AREA, &moved).expect("an object");
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));
        assert!(section(&ini, "command").contains(
            "\nrepeatable_binding_brightness_up = <super> KEY_F6\ncommand_brightness_up = zyme-shell --brightness up\n"
        ));
    }

    #[test]
    fn no_two_binds_share_a_default() {
        let keys = Keys::default();
        for bind in &BINDS {
            assert_eq!(keys.check(bind.id, &keys.combo(bind)), Ok(None), "{} clashes", bind.name);
        }
        assert_eq!(keys.check("files", &combo("<super> KEY_3")), Err("Super+3 is already Workspace 3.".to_owned()));
        assert_eq!(
            keys.check("workspace_1", &combo("<super> <shift> KEY_2")),
            Err("Super+Shift+2 is already Window to 2.".to_owned())
        );
    }

    #[test]
    fn combos_read_and_write_as_wayfire_does() {
        let start = combo("<ctrl> KEY_SPACE");
        assert_eq!(start.label(), "Ctrl+Space");
        assert_eq!(combo("<shift> <super> KEY_E").wayfire(), "<super> <shift> KEY_E", "one order");
        assert_eq!(combo("<shift> <super> KEY_E"), combo("<super> <shift> KEY_E"));
        assert_eq!(combo("<super> KEY_Q | <alt> KEY_F4").label(), "Super+Q", "the first alternative");
        assert_eq!(combo("<alt> KEY_PAGEDOWN").label(), "Alt+Page Down");
        assert_eq!(combo("<super> KEY_KPENTER").label(), "Super+Kpenter", "an unknown key keeps its code");
        let alone = combo("<super>");
        assert_eq!((alone.label(), alone.wayfire()), ("Super".to_owned(), "<super>".to_owned()), "a modifier alone");
        assert_eq!(combo("<super> | <ctrl> KEY_SPACE"), alone);
        assert_eq!(Combo::parse(""), None, "nothing at all");
        assert_eq!(Combo::parse("<hyper> KEY_A"), None);
    }

    #[test]
    fn slints_key_text_maps_to_event_codes() {
        let e = Pressed::Combo(combo("<super> KEY_E"));
        assert_eq!(pressed("e", false, false, false, true), e);
        assert_eq!(pressed("E", false, false, false, true), e, "Ctrl or Shift give the letter in capitals");
        assert_eq!(pressed("!", true, false, true, false), Pressed::Combo(combo("<ctrl> <shift> KEY_1")));
        assert_eq!(pressed(" ", true, false, false, false), Pressed::Combo(combo("<ctrl> KEY_SPACE")));
        assert_eq!(pressed("\t", false, true, false, false), Pressed::Combo(combo("<alt> KEY_TAB")));
        assert_eq!(pressed("\u{19}", false, true, true, false), Pressed::Combo(combo("<alt> <shift> KEY_TAB")));
        assert_eq!(pressed("\u{F707}", false, true, false, false), Pressed::Combo(combo("<alt> KEY_F4")));
        assert_eq!(pressed("\u{F702}", false, false, false, true), Pressed::Combo(combo("<super> KEY_LEFT")));
        assert_eq!(pressed("\n", false, false, false, true), Pressed::Combo(combo("<super> KEY_ENTER")));
        assert_eq!(pressed("\u{1b}", false, true, false, false), Pressed::Combo(combo("<alt> KEY_ESC")));
        assert_eq!(pressed("\u{1b}", false, false, false, false), Pressed::Cancel, "Esc alone stops waiting");
        assert_eq!(pressed("\u{17}", false, false, false, true), Pressed::Modifier, "Super on its own");
        assert_eq!(pressed("\u{10}", false, false, true, false), Pressed::Modifier);
        assert_eq!(pressed("é", false, false, false, true), Pressed::Unbindable);
    }

    #[test]
    fn a_clash_is_refused_and_named() {
        let keys = Keys::default();
        assert_eq!(keys.check("files", &combo("<super> KEY_T")), Err("Super+T is already Open Terminal.".to_owned()));
        assert_eq!(keys.check("start", &combo("<alt> KEY_TAB")), Err("Alt+Tab is already Switch windows.".to_owned()));
        assert_eq!(keys.check("files", &combo("<super> KEY_LEFT")), Err("Super+Left is already Snap left.".to_owned()));
        assert_eq!(keys.check("snap_right", &combo("<super> KEY_E")), Err("Super+E is already Open Files.".to_owned()));
        assert_eq!(keys.check("files", &combo("<super> KEY_E")), Ok(None), "its own combo isn't a clash");
        let mut moved = Keys::default();
        moved.set("terminal", &combo("<super> KEY_ENTER"));
        assert_eq!(moved.check("files", &combo("<super> KEY_T")), Ok(None), "free once Terminal moved");
        assert!(keys.check("z", &combo("KEY_Z")).is_err_and(|why| why.contains("typing")), "a bare letter");
        assert!(keys.check("z", &combo("<shift> KEY_Z")).is_err(), "Shift alone types");
        assert_eq!(keys.check("z", &combo("KEY_F9")), Ok(None), "a function key alone is fine");
    }

    #[test]
    fn bare_ctrl_keys_warn() {
        let keys = Keys::default();
        let warned = keys.check("files", &combo("<ctrl> KEY_E")).expect("allowed");
        assert_eq!(
            warned.as_deref(),
            Some("Ctrl+E is a key apps commonly use: the session will take it from them. Super keeps clear of them.")
        );
        assert!(keys.check("files", &combo("<ctrl> <shift> KEY_S")).expect("allowed").is_some());
        assert_eq!(keys.check("files", &combo("<super> <ctrl> KEY_E")), Ok(None), "with Super it's the session's");
        assert_eq!(keys.check("files", &combo("<ctrl> <alt> KEY_E")), Ok(None));
        let mut moved = Keys::default();
        moved.set("start", &combo("<super> KEY_SPACE"));
        assert_eq!(moved.check("files", &combo("<ctrl> KEY_SPACE")), Ok(None), "Ctrl+Space is the session's own");
    }

    #[test]
    fn the_binds_are_written_where_wayfire_reads_them_and_the_rest_left() {
        let mut keys = Keys::default();
        keys.set("start", &combo("<super> KEY_SPACE"));
        keys.set("close", &combo("<super> KEY_Q"));
        keys.set("switch", &combo("<super> KEY_TAB"));
        keys.set("files", &combo("<super> <shift> KEY_F"));
        keys.set("snap_left", &combo("<super> <alt> KEY_LEFT"));
        keys.set("send_3", &combo("<super> <ctrl> KEY_3"));
        keys.placement = Some(Placement::Cascade);
        let mut settings = Settings::default();
        settings.set_area(AREA, &keys).expect("an object");
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));

        let command = section(&ini, "command");
        assert!(
            command
                .contains("\nbinding_start = <super> KEY_SPACE | <super>\ncommand_start = pkill -USR1 -x zyme-shell\n")
        );
        assert!(command.contains("\nbinding_files = <super> <shift> KEY_F\ncommand_files = zyme-files\n"));
        assert!(command.contains("\nbinding_terminal = <super> KEY_T\n"), "an unchanged bind is the base's");
        assert!(section(&ini, "core").contains("\nclose_top_view = <super> KEY_Q | <ctrl> KEY_Q\n"));
        assert!(
            section(&ini, "fast-switcher")
                .contains("activate = <super> KEY_TAB\nactivate_backward = <super> <shift> KEY_TAB\n")
        );
        assert!(section(&ini, "place").contains("mode = cascade\n"));
        let grid = section(&ini, "grid");
        assert!(grid.contains("\nslot_l = <super> <alt> KEY_LEFT\nslot_r = <super> KEY_RIGHT\nslot_c =\n"), "{grid}");
        let vswitch = section(&ini, "vswitch");
        assert!(
            vswitch.contains("\nwith_win_2 = <super> <shift> KEY_2\nwith_win_3 = <super> <ctrl> KEY_3\n"),
            "{vswitch}"
        );
        assert!(vswitch.contains("\nbinding_3 = <super> KEY_3\n"), "going there is unchanged");
        for untouched in ["workarounds", "decoration", "autostart", "move"] {
            assert_eq!(section(&ini, untouched), section(BASE, untouched), "[{untouched}] is the base's");
        }
        let core_rest =
            section(&ini, "core").replace("close_top_view = <super> KEY_Q |", "close_top_view = <alt> KEY_F4 |");
        assert_eq!(core_rest, section(BASE, "core"), "[core]'s other keys untouched");
    }

    #[test]
    fn ctrl_q_closes_a_window_beside_alt_f4() {
        assert!(section(BASE, "core").contains("\nclose_top_view = <alt> KEY_F4 | <ctrl> KEY_Q\n"));
        let keys = Keys::default();
        let second = bind("close_second").expect("a bind");
        assert_eq!(keys.combo(second).label(), "Ctrl+Q");
        assert_eq!(keys.check("close_second", &combo("<ctrl> KEY_Q")), Ok(None), "the base's own Ctrl key");
        assert_eq!(
            keys.check("files", &combo("<ctrl> KEY_Q")),
            Err("Ctrl+Q is already Close window (second key).".to_owned())
        );
        assert_eq!(
            keys.check("close_second", &combo("<alt> KEY_F4")),
            Err("Alt+F4 is already Close window.".to_owned())
        );

        // Moving one key keeps the other.
        let mut moved = Keys::default();
        moved.set("close_second", &combo("<super> KEY_W"));
        let mut settings = Settings::default();
        settings.set_area(AREA, &moved).expect("an object");
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));
        assert!(section(&ini, "core").contains("\nclose_top_view = <alt> KEY_F4 | <super> KEY_W\n"));
        assert_eq!(Keys::read(&settings).combo(bind("close").expect("a bind")).label(), "Alt+F4");
    }

    #[test]
    fn super_alone_opens_the_start_menu_beside_ctrl_space() {
        let command = section(BASE, "command");
        assert!(
            command
                .contains("\nbinding_start = <ctrl> KEY_SPACE | <super>\ncommand_start = pkill -USR1 -x zyme-shell\n")
        );
        let keys = Keys::default();
        let second = bind("start_second").expect("a bind");
        assert_eq!(keys.combo(second).label(), "Super");
        assert_eq!(keys.check("start_second", &combo("<super>")), Ok(None), "its own");

        // Super alone is no Super combo: each is still its own bind's, and
        // none is Super alone.
        for bind in BINDS.iter().filter(|bind| bind.id != "start_second") {
            assert_ne!(keys.combo(bind), combo("<super>"), "{} isn't Super alone", bind.id);
        }
        for (key, owner) in [("KEY_E", "Open Files"), ("KEY_1", "Workspace 1"), ("KEY_LEFT", "Snap left")] {
            let held = combo(&format!("<super> {key}"));
            assert_eq!(keys.check("start_second", &held), Err(format!("{} is already {owner}.", held.label())));
        }
        assert_eq!(
            keys.check("send_1", &combo("<super> <shift> KEY_1")),
            Ok(None),
            "Shift+Super+1 is still Window to 1"
        );
        assert_eq!(keys.check("files", &combo("<super>")), Err("Super is already Start menu (second key).".to_owned()));
        assert_eq!(
            keys.check("start_second", &combo("<ctrl> KEY_SPACE")),
            Err("Ctrl+Space is already Start menu.".to_owned())
        );

        // Moving one key keeps the other.
        let mut moved = Keys::default();
        moved.set("start_second", &combo("<super> KEY_SPACE"));
        let mut settings = Settings::default();
        settings.set_area(AREA, &moved).expect("an object");
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));
        assert!(section(&ini, "command").contains("\nbinding_start = <ctrl> KEY_SPACE | <super> KEY_SPACE\n"));
        moved.set("start_second", &combo("<super>"));
        assert!(moved.binds.is_empty(), "Super alone again is the base's");
    }

    #[test]
    fn restore_defaults_writes_the_bases_binds_back() {
        let mut keys = Keys::default();
        keys.set("start", &combo("<super> KEY_SPACE"));
        keys.set("z", &combo("<super> <alt> KEY_Z"));
        let mut settings = Settings::default();
        settings.set_area(AREA, &keys).expect("an object");
        keys.restore();
        settings.set_area(AREA, &keys).expect("an object");
        assert_eq!(Keys::read(&settings), Keys::default(), "binds emptied in the store");
        assert_eq!(apply(BASE, &crate::wayfire::Overlay::from_settings(&settings)), BASE);

        // Choosing the base's own combo again stores nothing.
        keys.set("start", &combo("<super> KEY_SPACE"));
        keys.set("start", &combo("<ctrl> KEY_SPACE"));
        assert!(keys.binds.is_empty());
    }

    #[test]
    fn a_hand_set_key_still_wins() {
        let mut settings = Settings::default();
        let mut keys = Keys::default();
        keys.set("close", &combo("<super> KEY_Q"));
        settings.set_area(AREA, &keys).expect("an object");
        settings.set(PASSTHROUGH, "core", serde_json::json!({"close_top_view": "<super> KEY_W"}));
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));
        assert!(section(&ini, "core").contains("close_top_view = <super> KEY_W\n"));
    }
}
