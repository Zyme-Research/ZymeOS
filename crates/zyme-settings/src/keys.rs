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
//! Each lives where Wayfire reads it ([`BINDS`]): the start menu's (Super+Space
//! and only that, [360]), the Keys sheet's (Super+/, [393]) and the launch
//! keys, one for every app in the start menu but Hello ([361]), and the
//! screenshot keys (Print and Super+Shift+S, [503]; Shift+Print and
//! Super+Shift+A for an area, [504]), each its own binding running
//! `zyme-screenshot`, as
//! `[command] binding_<name>` (the base keeps the
//! `command_<name>` they run), closing a window as `[core] close_top_view`
//! (two binds, Alt+F4 and Ctrl+Q ([215]), written as that one activator's
//! alternatives, `<alt> KEY_F4 | <ctrl> KEY_Q`),
//! Alt+Tab as `[fast-switcher] activate`, snapping a window to the left or
//! right half as `[grid] slot_l` and `slot_r` ([152]), and the five
//! workspaces' as `[vswitch] binding_<n>` (go there) and `with_win_<n>` (take
//! the focused window there) ([191]), and a laptop's brightness, volume and
//! mute keys as `[command] repeatable_binding_<name>` and `binding_mute`
//! ([200]). A bind not in `binds`
//! is the base's, so Restore defaults is an empty `binds`. The start menu and
//! the Keys sheet are the compositor's to bind (a layer-shell surface can't
//! grab keys), so their binds live in the base's `[command]` and signal the
//! shell (SIGUSR1 and SIGUSR2); the page changes the key, never what it runs.
//! The shell's Keys sheet lists every bind here, each in its [`Group`].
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
pub const BINDS: [Bind; 46] = [
    Bind { id: "start", name: "Start menu", section: "command", key: "binding_start", default: "<super> KEY_SPACE" },
    Bind { id: "keys", name: "Keys sheet", section: "command", key: "binding_keys", default: "<super> KEY_SLASH" },
    Bind { id: "screenshot", name: "Screenshot", section: "command", key: "binding_screenshot", default: "KEY_SYSRQ" },
    Bind {
        id: "screenshot_second",
        name: "Screenshot (second key)",
        section: "command",
        key: "binding_screenshot_second",
        default: "<super> <shift> KEY_S",
    },
    Bind {
        id: "screenshot_area",
        name: "Area screenshot",
        section: "command",
        key: "binding_screenshot_area",
        default: "<shift> KEY_SYSRQ",
    },
    Bind {
        id: "screenshot_area_second",
        name: "Area screenshot (second key)",
        section: "command",
        key: "binding_screenshot_area_second",
        default: "<super> <shift> KEY_A",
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
    Bind { id: "brushes", name: "Open Brushes", section: "command", key: "binding_brushes", default: "<super> KEY_B" },
    Bind { id: "deck", name: "Open Deck", section: "command", key: "binding_deck", default: "<super> KEY_D" },
    Bind { id: "docs", name: "Open Docs", section: "command", key: "binding_docs", default: "<super> KEY_H" },
    Bind { id: "gallery", name: "Open Gallery", section: "command", key: "binding_gallery", default: "<super> KEY_G" },
    Bind { id: "impress", name: "Open Impress", section: "command", key: "binding_impress", default: "<super> KEY_I" },
    Bind { id: "look", name: "Open Look", section: "command", key: "binding_look", default: "<super> KEY_L" },
    Bind {
        id: "lite",
        name: "Open Zyme Lite",
        section: "command",
        key: "binding_lite",
        default: "<super> <shift> KEY_L",
    },
    Bind { id: "matte", name: "Open Matte", section: "command", key: "binding_matte", default: "<super> KEY_M" },
    Bind { id: "nodes", name: "Open Nodes", section: "command", key: "binding_nodes", default: "<super> KEY_N" },
    Bind { id: "orb", name: "Open Orb", section: "command", key: "binding_orb", default: "<super> KEY_O" },
    Bind { id: "print", name: "Open Print", section: "command", key: "binding_print", default: "<super> KEY_R" },
    Bind { id: "promise", name: "Open Promise", section: "command", key: "binding_promise", default: "<super> KEY_P" },
    Bind {
        id: "settings",
        name: "Open Settings",
        section: "command",
        key: "binding_settings",
        default: "<super> KEY_S",
    },
    Bind { id: "shotgun", name: "Open Shotgun", section: "command", key: "binding_shotgun", default: "<super> KEY_X" },
    Bind {
        id: "upscaler",
        name: "Open Upscaler",
        section: "command",
        key: "binding_upscaler",
        default: "<super> KEY_U",
    },
    Bind { id: "viz", name: "Open Viz", section: "command", key: "binding_viz", default: "<super> KEY_V" },
    Bind { id: "write", name: "Open Write", section: "command", key: "binding_write", default: "<super> KEY_W" },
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

/// Where a bind stands on the shell's Keys sheet ([393]): the session's own
/// (the start menu, the sheet and the four screenshot keys), the launch keys, the workspaces',
/// the windows' and a laptop's. Worked out from where Wayfire reads the
/// bind, so a bind added to [`BINDS`] finds its group without a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Session,
    Launch,
    Workspaces,
    Windows,
    Laptop,
}

impl Group {
    /// In the sheet's order.
    pub const ALL: [Group; 5] = [Group::Session, Group::Launch, Group::Workspaces, Group::Windows, Group::Laptop];

    /// The bind's group.
    pub fn of(bind: &Bind) -> Group {
        match (bind.id, bind.section) {
            (
                "start" | "keys" | "screenshot" | "screenshot_second" | "screenshot_area" | "screenshot_area_second",
                _,
            ) => Group::Session,
            (_, "vswitch") => Group::Workspaces,
            (_, "core" | "fast-switcher" | "grid") => Group::Windows,
            ("mute", _) => Group::Laptop,
            _ if bind.key.starts_with("repeatable_binding_") => Group::Laptop,
            _ => Group::Launch,
        }
    }

    /// Its heading on the sheet.
    pub fn title(self) -> &'static str {
        match self {
            Group::Session => "SESSION",
            Group::Launch => "LAUNCH",
            Group::Workspaces => "WORKSPACES",
            Group::Windows => "WINDOWS",
            Group::Laptop => "LAPTOP",
        }
    }

    /// Its binds, in [`BINDS`]' order.
    pub fn binds(self) -> impl Iterator<Item = &'static Bind> {
        BINDS.iter().filter(move |bind| Group::of(bind) == self)
    }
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
        // A combo the base binds is the session's own (Ctrl+Q).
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
/// name: `KEY_E`, `KEY_SPACE`, `KEY_F4`. A modifier alone is no combo: Super
/// does nothing on its own ([360]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    pub mods: Mods,
    pub key: String,
}

impl Combo {
    /// Wayfire's text: modifiers in angle brackets, then the key. Only the
    /// first of several alternatives (`a | b`) is read; a bind with no key
    /// (a modifier alone), or a modifier Wayfire doesn't name, is `None`.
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
        key.map(|key| Combo { mods, key })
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
        parts.push(self.key.clone());
        parts.join(" ")
    }

    /// For people: `Super+Shift+E`, `Super+Space`.
    pub fn label(&self) -> String {
        let mut parts: Vec<String> =
            self.held().into_iter().filter(|(held, _)| *held).map(|(_, name)| name.to_owned()).collect();
        parts.push(key_label(&self.key));
        parts.join("+")
    }

    fn held(&self) -> [(bool, &'static str); 4] {
        [(self.mods.super_, "Super"), (self.mods.ctrl, "Ctrl"), (self.mods.alt, "Alt"), (self.mods.shift, "Shift")]
    }

    fn is_function_key(&self) -> bool {
        self.key.strip_prefix("KEY_F").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    }

    /// A laptop's or keyboard's own brightness, volume or mute key, or
    /// Print, which types nothing, so it may be bound alone.
    fn is_media_key(&self) -> bool {
        MEDIA_KEYS.iter().any(|(code, _)| *code == self.key)
    }

    /// Ctrl (Cmd on a Mac keyboard) with no Super or Alt: the keys apps take
    /// for their own commands (Ctrl+C, Ctrl+Shift+Z). The base's own Ctrl
    /// key, Ctrl+Q, is an exception [`Keys::check`] makes.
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

/// The keys a laptop or keyboard has for brightness and sound ([200]), and
/// Print ([503]), with their names for people. Slint reports no text for them, so a combo can't
/// be captured with one; they're the base's defaults, and Restore defaults
/// brings them back.
const MEDIA_KEYS: &[(&str, &str)] = &[
    ("KEY_BRIGHTNESSUP", "Brightness Up"),
    ("KEY_BRIGHTNESSDOWN", "Brightness Down"),
    ("KEY_VOLUMEUP", "Volume Up"),
    ("KEY_VOLUMEDOWN", "Volume Down"),
    ("KEY_MUTE", "Mute"),
    ("KEY_SYSRQ", "Print"),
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
        assert_eq!(combo("<super> KEY_SPACE").label(), "Super+Space");
        assert_eq!(combo("<ctrl> KEY_SPACE").label(), "Ctrl+Space");
        assert_eq!(combo("<shift> <super> KEY_E").wayfire(), "<super> <shift> KEY_E", "one order");
        assert_eq!(combo("<shift> <super> KEY_E"), combo("<super> <shift> KEY_E"));
        assert_eq!(combo("<super> KEY_Q | <alt> KEY_F4").label(), "Super+Q", "the first alternative");
        assert_eq!(combo("<alt> KEY_PAGEDOWN").label(), "Alt+Page Down");
        assert_eq!(combo("<super> KEY_KPENTER").label(), "Super+Kpenter", "an unknown key keeps its code");
        assert_eq!(Combo::parse("<super>"), None, "a modifier alone is no combo");
        assert_eq!(Combo::parse("<super> | <ctrl> KEY_SPACE"), None, "only the first alternative is read");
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
        assert!(
            keys.check("files", &combo("<ctrl> KEY_SPACE")).expect("allowed").is_some(),
            "Ctrl+Space is no longer the session's own"
        );
    }

    #[test]
    fn the_binds_are_written_where_wayfire_reads_them_and_the_rest_left() {
        let mut keys = Keys::default();
        keys.set("start", &combo("<super> <alt> KEY_SPACE"));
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
            command.contains("\nbinding_start = <super> <alt> KEY_SPACE\ncommand_start = pkill -USR1 -x zyme-shell\n")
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
        moved.set("close_second", &combo("<super> KEY_C"));
        let mut settings = Settings::default();
        settings.set_area(AREA, &moved).expect("an object");
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));
        assert!(section(&ini, "core").contains("\nclose_top_view = <alt> KEY_F4 | <super> KEY_C\n"));
        assert_eq!(Keys::read(&settings).combo(bind("close").expect("a bind")).label(), "Alt+F4");
    }

    #[test]
    fn super_slash_shows_the_keys_sheet() {
        let command = section(BASE, "command");
        assert!(command.contains("\nbinding_keys = <super> KEY_SLASH\ncommand_keys = pkill -USR2 -x zyme-shell\n"));
        let keys = Keys::default();
        let sheet = bind("keys").expect("a bind");
        assert_eq!(keys.combo(sheet).label(), "Super+/");
        assert_eq!(keys.check("keys", &keys.combo(sheet)), Ok(None), "no other default has it");
        assert_eq!(keys.check("files", &combo("<super> KEY_SLASH")), Err("Super+/ is already Keys sheet.".to_owned()));
        assert_eq!(pressed("/", false, false, false, true), Pressed::Combo(combo("<super> KEY_SLASH")));
        assert_eq!(pressed("?", false, false, true, true), Pressed::Combo(combo("<super> <shift> KEY_SLASH")));

        // Moved, it's written where Wayfire reads it, still signalling the shell.
        let mut moved = Keys::default();
        moved.set("keys", &combo("<super> <shift> KEY_SLASH"));
        let mut settings = Settings::default();
        settings.set_area(AREA, &moved).expect("an object");
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));
        assert!(
            section(&ini, "command")
                .contains("\nbinding_keys = <super> <shift> KEY_SLASH\ncommand_keys = pkill -USR2 ")
        );
        assert_eq!(Keys::read(&settings).combo(sheet).label(), "Super+Shift+/");
    }

    #[test]
    fn print_and_super_shift_s_take_a_screenshot() {
        let command = section(BASE, "command");
        assert!(command.contains("\nbinding_screenshot = KEY_SYSRQ\ncommand_screenshot = zyme-screenshot\n"));
        assert!(command.contains(
            "\nbinding_screenshot_second = <super> <shift> KEY_S\ncommand_screenshot_second = zyme-screenshot\n"
        ));
        let keys = Keys::default();
        let print = bind("screenshot").expect("a bind");
        assert_eq!(keys.combo(print).label(), "Print");
        assert_eq!(keys.combo(bind("screenshot_second").expect("a bind")).label(), "Super+Shift+S");
        assert_eq!(keys.check("screenshot", &combo("KEY_SYSRQ")), Ok(None), "Print types nothing");
        assert_eq!(
            keys.check("files", &combo("<super> <shift> KEY_S")),
            Err("Super+Shift+S is already Screenshot (second key).".to_owned())
        );

        // Moved, it's written where Wayfire reads it, still running the script.
        let mut moved = Keys::default();
        moved.set("screenshot", &combo("<super> KEY_F12"));
        let mut settings = Settings::default();
        settings.set_area(AREA, &moved).expect("an object");
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));
        assert!(
            section(&ini, "command")
                .contains("\nbinding_screenshot = <super> KEY_F12\ncommand_screenshot = zyme-screenshot\n")
        );
    }

    #[test]
    fn shift_print_and_super_shift_a_take_an_area() {
        let command = section(BASE, "command");
        assert!(command.contains(
            "\nbinding_screenshot_area = <shift> KEY_SYSRQ\ncommand_screenshot_area = zyme-screenshot --area\n"
        ));
        assert!(command.contains(
            "\nbinding_screenshot_area_second = <super> <shift> KEY_A\ncommand_screenshot_area_second = zyme-screenshot --area\n"
        ));
        let keys = Keys::default();
        assert_eq!(keys.combo(bind("screenshot_area").expect("a bind")).label(), "Shift+Print");
        assert_eq!(keys.combo(bind("screenshot_area_second").expect("a bind")).label(), "Super+Shift+A");
        assert_eq!(keys.check("screenshot_area", &combo("<shift> KEY_SYSRQ")), Ok(None), "Shift+Print types nothing");
        assert_eq!(
            keys.check("files", &combo("<super> <shift> KEY_A")),
            Err("Super+Shift+A is already Area screenshot (second key).".to_owned())
        );
    }

    #[test]
    fn every_bind_has_one_group_on_the_keys_sheet() {
        let grouped: Vec<&str> = Group::ALL.iter().flat_map(|group| group.binds()).map(|bind| bind.id).collect();
        assert_eq!(grouped.len(), BINDS.len(), "each bind once");
        for bind in &BINDS {
            assert_eq!(grouped.iter().filter(|id| **id == bind.id).count(), 1, "{} once", bind.id);
        }
        let ids = |group: Group| group.binds().map(|bind| bind.id).collect::<Vec<_>>();
        assert_eq!(
            ids(Group::Session),
            ["start", "keys", "screenshot", "screenshot_second", "screenshot_area", "screenshot_area_second"]
        );
        assert_eq!(ids(Group::Windows), ["close", "close_second", "switch", "snap_left", "snap_right"]);
        assert_eq!(ids(Group::Laptop), ["brightness_up", "brightness_down", "volume_up", "volume_down", "mute"]);
        assert_eq!(Group::Workspaces.binds().count(), 10);
        // The launch keys are the binds that start an app: `command_<id>`
        // runs one of Zyme's programs.
        let command = section(BASE, "command");
        for bind in Group::Launch.binds() {
            assert!(bind.name.starts_with("Open "), "{}", bind.id);
            assert!(command.contains(&format!("\ncommand_{} = zyme-", bind.id)), "{} starts an app", bind.id);
        }
        assert_eq!(Group::Launch.binds().count(), 20);
    }

    #[test]
    fn super_space_is_the_start_menus_only_key() {
        let command = section(BASE, "command");
        assert!(command.contains("\nbinding_start = <super> KEY_SPACE\ncommand_start = pkill -USR1 -x zyme-shell\n"));
        assert!(!BASE.contains("<ctrl> KEY_SPACE"), "Ctrl+Space is apps'");
        assert!(!BASE.contains("modifier_binding_timeout"), "no lone-modifier bind to time");
        let keys = Keys::default();
        let start = bind("start").expect("a bind");
        assert_eq!(keys.combo(start).label(), "Super+Space");
        assert_eq!(keys.activator(start), "<super> KEY_SPACE", "one activator, no alternative");
        assert_eq!(BINDS.iter().filter(|other| other.key == start.key).count(), 1, "no second key");
        assert_eq!(
            keys.check("files", &combo("<super> KEY_SPACE")),
            Err("Super+Space is already Start menu.".to_owned())
        );

        // An older settings.json: Ctrl+Space saved as a choice stays the
        // person's; a saved second key is no bind now and is written nowhere.
        let old = br#"{"keys": {"binds": {"start": "<ctrl> KEY_SPACE", "start_second": "<super> KEY_S"}}}"#;
        let settings = Settings::from_json(old).expect("json");
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));
        assert!(section(&ini, "command").contains("\nbinding_start = <ctrl> KEY_SPACE\ncommand_start = "));
        assert_eq!(ini.matches("= <super> KEY_S\n").count(), 1, "the second key is gone; Super+S is Settings'");
        assert!(section(&ini, "command").contains("\nbinding_settings = <super> KEY_S\n"));
    }

    /// Every activator the config binds, each alternative on its own, in
    /// one form: a key or button combo is anything naming `KEY_` or `BTN_`.
    fn activators(ini: &str) -> Vec<(String, String)> {
        let mut found = Vec::new();
        let mut current = "";
        for line in ini.lines() {
            if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
                current = name;
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once(" = ") else { continue };
            for alternative in value.split('|').map(str::trim) {
                if alternative.contains("KEY_") || alternative.contains("BTN_") {
                    let one_form = Combo::parse(alternative).map_or_else(|| alternative.to_owned(), |c| c.wayfire());
                    found.push((format!("[{current}] {key}"), one_form));
                }
            }
        }
        found
    }

    /// The one gesture two plugins share by design ([355]): Super+drag moves
    /// a floating window through `move` and a tiled one through
    /// `simple-tile`. Each refuses the other's windows (`move` needs a
    /// window that may move, which tiling takes away; `simple-tile` acts
    /// only on a tiled one), so they never both act.
    const SHARED: [&str; 2] = ["[move] activate", "[simple-tile] button_move"];

    #[test]
    fn no_activator_is_bound_twice_in_the_generated_config() {
        use crate::mode::{AREA as MODE, Mode, Preset};
        // Both modes with Tiled offered, and the session as 1.0 ships it
        // ([466]): no `[simple-tile]` at all.
        for (preset, offer_tiled) in [(Preset::Floating, true), (Preset::Tiled, true), (Preset::Tiled, false)] {
            let mut settings = Settings::default();
            settings.set_area(MODE, &Mode { preset: Some(preset), offer_tiled }).expect("an object");
            let ini = crate::wayfire::generate(BASE, &settings);
            let found = activators(&ini);
            assert!(found.len() >= BINDS.len(), "every bind found: {found:?}");
            for (at, combo) in &found {
                let holders: Vec<&str> =
                    found.iter().filter(|(_, other)| other == combo).map(|(where_, _)| where_.as_str()).collect();
                if holders == SHARED {
                    continue;
                }
                assert_eq!(holders.len(), 1, "{combo} ({at}) is bound by {holders:?} in {preset:?}");
            }
        }
        // And so with a key moved: the page refuses a clash before it's written.
        let mut moved = Keys::default();
        assert!(moved.check("deck", &combo("<super> KEY_E")).is_err());
        moved.set("deck", &combo("<super> KEY_A"));
        let mut settings = Settings::default();
        settings.set_area(AREA, &moved).expect("an object");
        let ini = apply(BASE, &crate::wayfire::Overlay::from_settings(&settings));
        let found = activators(&ini);
        assert!(found.iter().any(|(at, combo)| at == "[command] binding_deck" && combo == "<super> KEY_A"));
        assert!(!found.iter().any(|(_, combo)| combo == "<super> KEY_D"), "Super+D is free again");
    }

    #[test]
    fn every_app_in_the_start_menu_but_hello_has_a_launch_key() {
        let command = section(BASE, "command");
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut apps = 0;
        for entry in std::fs::read_dir(&crates).expect("the crates") {
            let dir = entry.expect("an entry").path();
            let Some(slug) = dir.file_name().and_then(|name| name.to_str()).map(str::to_owned) else { continue };
            let Ok(desktop) = std::fs::read_to_string(dir.join(format!("{slug}.desktop"))) else { continue };
            // The start menu offers only entries with a glyph and no
            // `NoDisplay=true` (zyme-shell's apps.rs).
            if !desktop.lines().any(|line| line.starts_with("X-Zyme-Glyph="))
                || desktop.lines().any(|line| line.trim() == "NoDisplay=true")
                || slug == "zyme-hello"
            {
                continue;
            }
            let exec = desktop.lines().find_map(|line| line.strip_prefix("Exec=")).expect("an Exec line");
            let program = exec.split_whitespace().next().expect("a program");
            let id = slug.trim_start_matches("zyme-").replace('-', "_");
            let bind = bind(&id).unwrap_or_else(|| panic!("{slug} has a launch bind"));
            assert_eq!(bind.key, format!("binding_{id}"));
            assert!(Combo::default_of(bind).mods.super_, "{slug}'s key holds Super");
            assert!(command.contains(&format!("\ncommand_{id} = {program}\n")), "[command] runs {program}");
            apps += 1;
        }
        assert_eq!(
            apps, 20,
            "Files, Terminal, Z, the fourteen of [361], Print ([392]), Zyme Lite ([404]) and Upscaler ([408])"
        );
        assert!(bind("hello").is_none(), "Hello gets no key");
        for (id, label) in [
            ("promise", "Super+P"),
            ("gallery", "Super+G"),
            ("orb", "Super+O"),
            ("deck", "Super+D"),
            ("settings", "Super+S"),
            ("look", "Super+L"),
            ("viz", "Super+V"),
            ("matte", "Super+M"),
            ("nodes", "Super+N"),
            ("write", "Super+W"),
            ("impress", "Super+I"),
            ("brushes", "Super+B"),
            ("docs", "Super+H"),
            ("shotgun", "Super+X"),
            ("print", "Super+R"),
            ("lite", "Super+Shift+L"),
            ("upscaler", "Super+U"),
        ] {
            assert_eq!(Combo::default_of(bind(id).expect("a bind")).label(), label, "{id}");
        }
    }

    #[test]
    fn restore_defaults_writes_the_bases_binds_back() {
        let mut keys = Keys::default();
        keys.set("start", &combo("<ctrl> KEY_SPACE"));
        keys.set("z", &combo("<super> <alt> KEY_Z"));
        let mut settings = Settings::default();
        settings.set_area(AREA, &keys).expect("an object");
        keys.restore();
        settings.set_area(AREA, &keys).expect("an object");
        assert_eq!(Keys::read(&settings), Keys::default(), "binds emptied in the store");
        assert_eq!(apply(BASE, &crate::wayfire::Overlay::from_settings(&settings)), BASE);

        // Choosing the base's own combo again stores nothing.
        keys.set("start", &combo("<ctrl> KEY_SPACE"));
        keys.set("start", &combo("<super> KEY_SPACE"));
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
