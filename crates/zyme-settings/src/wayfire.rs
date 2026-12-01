//! The user's Wayfire config, made from the packaged one (the **base**,
//! `/usr/share/zyme-session/wayfire.ini`) and `settings.json`.
//!
//! Wayfire reads one file, so the session starts it on
//! `$XDG_CONFIG_HOME/zyme/wayfire.ini`, made here: the base as it is, with
//! what the settings contribute laid over it. A section nothing touches is
//! the base's, line for line, so a base updated by a package reaches users
//! who already have a config. Wayfire watches its file (inotify on the
//! folder, `IN_MOVED_TO` with its name) and reloads it on change, so a file
//! renamed in applies live.
//!
//! Each area contributes to an [`Overlay`]: **single keys** merged into a
//! section (`[core] close_top_view`), or **whole sections** that replace the
//! base's or are added (`[output:HDMI-A-1]`). Six areas do: `"displays"`,
//! one whole `[output:NAME]` section per output (`crate::displays`);
//! `"input"`, single `[input]` keys (`crate::input`); `"keys"`, the binds as
//! single keys where Wayfire reads each (`[command] binding_start`,
//! `[core] close_top_view`…) and `[place] mode` (`crate::keys`); `"theme"`,
//! the title bars' colours and `[core] background_color` (`crate::theme`);
//! `"title_bars"`, Wayfire's bar off for Zyme's apps while they draw their
//! own (`[decoration] ignore_views`, `crate::title_bars`, [317]; on by
//! default under the Tight bevel look, [354]); and
//! `"wayfire"`, the raw passthrough, `{"<section>": {"<key>": value}}`, key
//! by key. A new area adds its own in [`Overlay::from_settings`].
//!
//! Two things aren't an overlay of the settings alone: the Blur switch
//! (`"transparency"`'s `windows_blur`, [305]) adds Wayfire's `blur` plugin
//! to the end of `[core] plugins`, and Tiled mode (`"mode"`'s `preset`,
//! [355]) adds `simple-tile`, to a list whose other names are the base's,
//! so [`generate`] reads the base's line to extend it. Each plugin's options
//! are the base's `[blur]` or `[simple-tile]` section, read only while it's
//! loaded. Wayfire loads and unloads plugins as that line changes, so both
//! apply live as everything else here does. A change of mode also tiles or
//! floats the windows already open, which the plugin alone wouldn't
//! ([`crate::tiling`]): the follower ([`Regenerate`]) floats them before
//! writing the file that unloads the plugin, and tiles them after writing
//! the one that loads it.
//!
//! The ini is handled by hand: Wayfire's format is `[section]` headers,
//! `key = value` lines, `#` comments, and a trailing `\` continuing a value
//! onto the next line. Only lines the overlay changes are rewritten.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::displays::Displays;
use crate::input::Input;
use crate::keys::Keys;
use crate::mode::{Mode, Preset};
use crate::store::{Follow, Settings, Stamp, Store};
use crate::theme::Theme;
use crate::tiling::Windows;
use crate::title_bars::TitleBars;
use crate::transparency::Transparency;

/// The area whose section is laid over the ini as it stands.
pub const PASSTHROUGH: &str = "wayfire";

/// Wayfire's plugin that blurs what shows through a window ([305]); in
/// trixie's `wayfire` package (0.9.0-5: `libblur.so`, `blur.xml`).
pub const BLUR: &str = "blur";

/// Wayfire's tiling plugin, loaded in Tiled mode ([355]); in trixie's
/// `wayfire` package (0.9.0: `libsimple-tile.so`, `simple-tile.xml`).
pub const SIMPLE_TILE: &str = "simple-tile";

/// The first lines of the generated file.
const HEADER: &str = "\
# Made by zyme-session from the packaged config (the base) and
# ~/.config/zyme/settings.json, and made again whenever either changes:
# edits here are lost. Change settings.json, or Zyme's Settings, instead.

";

/// What one section gets.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Contribution {
    /// Keys set in the base's section (or a new one), in this order.
    Keys(Vec<(String, String)>),
    /// The whole section, replacing the base's.
    Whole(Vec<(String, String)>),
}

impl Contribution {
    fn keys_mut(&mut self) -> &mut Vec<(String, String)> {
        match self {
            Contribution::Keys(keys) | Contribution::Whole(keys) => keys,
        }
    }
}

/// What the settings lay over the base, section by section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overlay {
    sections: BTreeMap<String, Contribution>,
}

impl Overlay {
    /// Every area's contribution.
    /// The passthrough goes last, so a key set by hand joins (or wins in)
    /// an area's section.
    pub fn from_settings(settings: &Settings) -> Overlay {
        let mut overlay = Overlay::default();
        Displays::read(settings).contribute(&mut overlay);
        Input::read(settings).contribute(&mut overlay);
        Keys::read(settings).contribute(&mut overlay);
        Theme::read(settings).contribute(&mut overlay);
        TitleBars::read(settings).contribute(Theme::read(settings).look(), &mut overlay);
        overlay.passthrough(settings);
        overlay
    }

    /// The `"wayfire"` area: each key of each section, as given. A value is
    /// written as its text (a string as it is, a number or a bool as JSON
    /// writes it); `null`, arrays and objects are skipped.
    fn passthrough(&mut self, settings: &Settings) {
        let Some(sections) = settings.section(PASSTHROUGH) else { return };
        for (section, keys) in sections {
            let Some(keys) = keys.as_object() else { continue };
            for (key, value) in keys {
                let text = match value {
                    Value::String(text) => text.clone(),
                    Value::Number(number) => number.to_string(),
                    Value::Bool(flag) => flag.to_string(),
                    Value::Null | Value::Array(_) | Value::Object(_) => continue,
                };
                self.set(section, key, text);
            }
        }
    }

    /// One key in `section`, the base's other keys kept. A later set of the
    /// same key wins.
    pub fn set(&mut self, section: &str, key: &str, value: impl Into<String>) {
        let keys = self.sections.entry(section.to_owned()).or_insert_with(|| Contribution::Keys(Vec::new())).keys_mut();
        let value = value.into();
        match keys.iter_mut().find(|(name, _)| name == key) {
            Some((_, old)) => *old = value,
            None => keys.push((key.to_owned(), value)),
        }
    }

    /// The whole of `section`, in place of the base's (or added). Keys set
    /// in it afterwards ([`Overlay::set`]) join it.
    pub fn section(&mut self, section: &str, keys: Vec<(String, String)>) {
        self.sections.insert(section.to_owned(), Contribution::Whole(keys));
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    /// What the overlay sets `key` of `section` to, if it does.
    fn get(&self, section: &str, key: &str) -> Option<&str> {
        let (Contribution::Keys(keys) | Contribution::Whole(keys)) = self.sections.get(section)?;
        keys.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str())
    }

    /// Adds `plugin` to the end of `[core] plugins`: the list as the overlay
    /// already has it (the passthrough's, set by hand), or else `base`'s.
    /// Nothing changes if it's there already, or if neither has the line:
    /// a list of one would unload everything else.
    pub fn load_plugin(&mut self, base: &str, plugin: &str) {
        let Some(list) = self.get("core", "plugins").map(str::to_owned).or_else(|| base_value(base, "core", "plugins"))
        else {
            return;
        };
        if !list.split_whitespace().any(|name| name == plugin) {
            self.set("core", "plugins", format!("{list} {plugin}"));
        }
    }
}

/// The value of `key` in the base's `[section]`, on one line (a continued
/// value joined).
fn base_value(base: &str, section: &str, key: &str) -> Option<String> {
    let block = blocks(base).into_iter().find(|block| block.name == Some(section))?;
    let entry = block.body.iter().find_map(|part| match part {
        Part::Entry(entry) if entry.key == key => Some(entry),
        _ => None,
    })?;
    let (_, first) = entry.lines.first()?.split_once('=')?;
    let joined = std::iter::once(first)
        .chain(entry.lines.iter().skip(1).copied())
        .map(|line| line.trim().trim_end_matches('\\').trim())
        .collect::<Vec<_>>()
        .join(" ");
    Some(joined.trim().to_owned())
}

/// A name Wayfire can read back: no line breaks, and for a section no `]`,
/// for a key no `=` or leading `#` or `[`. Anything else is left out.
fn valid_section(name: &str) -> bool {
    !name.is_empty() && !name.contains(['\n', '\r', ']'])
}

fn valid_key(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && !name.contains(['\n', '\r', '=']) && !name.starts_with(['#', '['])
}

/// A value on one line: line breaks become spaces, and a trailing `\`
/// (which would continue it) is dropped.
fn one_line(value: &str) -> String {
    let flat = value.replace(['\n', '\r'], " ");
    flat.trim_end_matches('\\').trim().to_owned()
}

fn key_line(key: &str, value: &str) -> String {
    format!("{} = {}\n", key.trim(), one_line(value))
}

/// What a line of the ini is.
#[derive(Debug, PartialEq, Eq)]
enum Line<'a> {
    Header(&'a str),
    Key(&'a str),
    Other,
}

fn classify(line: &str) -> Line<'_> {
    let trimmed = line.trim();
    if let Some(name) = trimmed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
        return Line::Header(name.trim());
    }
    if trimmed.starts_with('#') {
        return Line::Other;
    }
    match trimmed.split_once('=') {
        Some((key, _)) if !key.trim().is_empty() => Line::Key(key.trim()),
        _ => Line::Other,
    }
}

/// One key and the lines it spans (itself and any continuations).
struct Entry<'a> {
    key: &'a str,
    lines: Vec<&'a str>,
}

/// A run of lines: a header (absent before the first one) and what follows.
struct Block<'a> {
    name: Option<&'a str>,
    header: Option<&'a str>,
    /// Keys and the comments and blanks among them, in order.
    body: Vec<Part<'a>>,
}

enum Part<'a> {
    Entry(Entry<'a>),
    Other(&'a str),
}

fn blocks(base: &str) -> Vec<Block<'_>> {
    let mut blocks = vec![Block { name: None, header: None, body: Vec::new() }];
    let mut continuing = false;
    for line in base.split_inclusive('\n') {
        let current = blocks.len() - 1;
        if continuing {
            if let Some(Part::Entry(entry)) = blocks[current].body.last_mut() {
                entry.lines.push(line);
            }
            continuing = line.trim_end().ends_with('\\');
            continue;
        }
        match classify(line) {
            Line::Header(name) => blocks.push(Block { name: Some(name), header: Some(line), body: Vec::new() }),
            Line::Key(key) => {
                continuing = line.trim_end().ends_with('\\');
                blocks[current].body.push(Part::Entry(Entry { key, lines: vec![line] }));
            }
            Line::Other => blocks[current].body.push(Part::Other(line)),
        }
    }
    blocks
}

/// `base` with `overlay` laid over it. Untouched sections, comments and
/// blank lines come through as they were; a key the overlay sets is
/// rewritten where it stands, a key the base lacks goes after the section's
/// last key, a whole section keeps only the comments after its last key
/// (they introduce the next section), and new sections go at the end.
pub fn apply(base: &str, overlay: &Overlay) -> String {
    let mut out = String::with_capacity(base.len() + 256);
    let mut placed: Vec<&str> = Vec::new();
    for block in blocks(base) {
        if let Some(header) = block.header {
            out.push_str(header);
            if !header.ends_with('\n') {
                out.push('\n');
            }
        }
        let contribution = block.name.filter(|name| !placed.contains(name)).and_then(|name| {
            placed.push(name);
            overlay.sections.get(name)
        });
        let last_key = block.body.iter().rposition(|part| matches!(part, Part::Entry(_)));
        match contribution {
            None => {
                for part in &block.body {
                    match part {
                        Part::Entry(entry) => entry.lines.iter().for_each(|line| out.push_str(line)),
                        Part::Other(line) => out.push_str(line),
                    }
                }
            }
            Some(Contribution::Whole(keys)) => {
                push_keys(&mut out, keys.iter());
                let trailing = last_key.map_or(0, |last| last + 1);
                for part in &block.body[trailing..] {
                    if let Part::Other(line) = part {
                        out.push_str(line);
                    }
                }
            }
            Some(Contribution::Keys(keys)) => {
                let mut used = vec![false; keys.len()];
                let missing = |out: &mut String, used: &[bool]| {
                    push_keys(out, keys.iter().zip(used).filter(|(_, used)| !**used).map(|(kv, _)| kv));
                };
                if last_key.is_none() {
                    missing(&mut out, &used);
                }
                for (index, part) in block.body.iter().enumerate() {
                    match part {
                        Part::Other(line) => out.push_str(line),
                        Part::Entry(entry) => {
                            match keys.iter().position(|(key, _)| key.trim() == entry.key) {
                                Some(at) => {
                                    used[at] = true;
                                    out.push_str(&key_line(&keys[at].0, &keys[at].1));
                                }
                                None => entry.lines.iter().for_each(|line| out.push_str(line)),
                            }
                            if Some(index) == last_key {
                                missing(&mut out, &used);
                            }
                        }
                    }
                }
            }
        }
    }
    for (name, contribution) in &overlay.sections {
        if placed.contains(&name.as_str()) || !valid_section(name) {
            continue;
        }
        let keys = match contribution {
            Contribution::Keys(keys) | Contribution::Whole(keys) => keys,
        };
        if !out.is_empty() && !out.ends_with("\n\n") {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push('\n');
        }
        out.push_str(&format!("[{name}]\n"));
        push_keys(&mut out, keys.iter());
    }
    out
}

fn push_keys<'a>(out: &mut String, keys: impl Iterator<Item = &'a (String, String)>) {
    for (key, value) in keys {
        if valid_key(key) {
            out.push_str(&key_line(key, value));
        }
    }
}

/// The whole generated file: the header, then the base with the settings
/// laid over it, the `blur` plugin loaded if the Blur switch is on and
/// `simple-tile` if the mode is Tiled. While Tiled isn't offered ([466],
/// [`Mode::offer_tiled`]) the base's `[simple-tile]` section, its binds
/// with it, is left out of the file altogether.
pub fn generate(base: &str, settings: &Settings) -> String {
    let mode = Mode::read(settings);
    let trimmed;
    let base = if mode.offer_tiled {
        base
    } else {
        trimmed = without_section(base, SIMPLE_TILE);
        trimmed.as_str()
    };
    let mut overlay = Overlay::from_settings(settings);
    if Transparency::read(settings).blur() {
        overlay.load_plugin(base, BLUR);
    }
    if mode.preset() == Preset::Tiled {
        overlay.load_plugin(base, SIMPLE_TILE);
    }
    let mut out = String::from(HEADER);
    out.push_str(&apply(base, &overlay));
    out
}

/// `base` without `[name]`: its header, its keys, the comment lines right
/// above the header that introduce it, and the blank lines it ends on. The
/// comment introducing the section after it stays.
fn without_section(base: &str, name: &str) -> String {
    let lines: Vec<&str> = base.split_inclusive('\n').collect();
    let is_header = |line: &str| matches!(classify(line), Line::Header(_));
    let Some(header) = lines.iter().position(|line| classify(line) == Line::Header(name)) else {
        return base.to_owned();
    };
    let is_comment = |line: &str| line.trim_start().starts_with('#');
    let mut start = header;
    while start > 0 && is_comment(lines[start - 1]) {
        start -= 1;
    }
    let mut end = lines[header + 1..].iter().position(|line| is_header(line)).map_or(lines.len(), |at| header + 1 + at);
    if end < lines.len() {
        while end > header + 1 && is_comment(lines[end - 1]) {
            end -= 1;
        }
    }
    let mut out: String = lines[..start].concat();
    if end == lines.len() {
        while out.ends_with("\n\n") {
            out.pop();
        }
    }
    out.push_str(&lines[end..].concat());
    out
}

/// The user's generated config: `$XDG_CONFIG_HOME/zyme/wayfire.ini`.
pub fn user_config() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("zyme").join("wayfire.ini"))
}

/// The settings in `store`, or the defaults if they can't be read, so a
/// broken file never stops the session: the base still comes through.
fn read_or_defaults(store: &Store) -> Settings {
    store.read().unwrap_or_else(|err| {
        eprintln!("zyme-settings: {err}; using the defaults");
        Settings::default()
    })
}

/// Writes `text` to `out` (whole, renamed in) only if it differs from
/// what's there, so Wayfire reloads only on a real change. Returns whether
/// it wrote.
fn write_if_changed(out: &Path, text: &str) -> io::Result<bool> {
    if fs::read_to_string(out).is_ok_and(|old| old == text) {
        return Ok(false);
    }
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    zyme_io::write_whole(out, text.as_bytes())?;
    Ok(true)
}

/// Makes `out` from `base` and the store, writing it only if it changed.
/// A settings file that can't be read counts as the defaults. Returns
/// whether it wrote.
pub fn regenerate(base: &Path, store: &Store, out: &Path) -> io::Result<bool> {
    let base = fs::read_to_string(base)?;
    write_if_changed(out, &generate(&base, &read_or_defaults(store)))
}

/// Keeps `out` made from the base and the settings: what the session's
/// follower runs (`zyme-session --follow`). Each [`Regenerate::tick`] costs
/// two `stat`s when nothing changed.
///
/// Given the open [`Windows`] ([`Regenerate::with_windows`]), a change of
/// mode also tiles or floats them, in the order that leaves none stuck: out
/// of Tiled, floated while `simple-tile` is still loaded, then the file
/// without it written; into Tiled, the file with it written, then tiled
/// once Wayfire has loaded it. The first make (the session starting) moves
/// nothing: Wayfire starts on that file, so windows opened after it tile or
/// float as they open.
#[derive(Debug)]
pub struct Regenerate {
    base: PathBuf,
    base_stamp: Option<Stamp>,
    follow: Follow,
    out: PathBuf,
    /// The mode of the file last made, `None` before the first.
    made: Option<Preset>,
    windows: Option<Box<dyn Windows>>,
}

impl Regenerate {
    /// Follows `store` and `base`, writing `out`. Makes nothing yet.
    pub fn new(base: PathBuf, store: Store, out: PathBuf) -> Regenerate {
        Regenerate { base_stamp: Stamp::of(&base), base, follow: Follow::new(store), out, made: None, windows: None }
    }

    /// Tiles or floats `windows` as the mode changes.
    pub fn with_windows(mut self, windows: Box<dyn Windows>) -> Regenerate {
        self.windows = Some(windows);
        self
    }

    /// Makes the file now, whatever changed. Returns whether it wrote.
    /// Windows that won't tile or float (Wayfire refused, or the plugin
    /// didn't load in time) are said in the log; the file is still made.
    pub fn now(&mut self) -> io::Result<bool> {
        self.base_stamp = Stamp::of(&self.base);
        self.follow.refresh();
        let base = fs::read_to_string(&self.base)?;
        let settings = read_or_defaults(self.follow.store());
        let preset = Mode::read(&settings).preset();
        let changed = self.made.replace(preset).is_some_and(|made| made != preset);
        let windows = self.windows.as_mut().filter(|_| changed);
        let report = |what: &str, result: io::Result<()>| {
            if let Err(err) = result {
                eprintln!("zyme-settings: the open windows didn't {what}: {err}");
            }
        };
        match (preset, windows) {
            (Preset::Floating, Some(windows)) => {
                report("float", windows.float_all());
                write_if_changed(&self.out, &generate(&base, &settings))
            }
            (Preset::Tiled, Some(windows)) => {
                let wrote = write_if_changed(&self.out, &generate(&base, &settings))?;
                report("tile", windows.tile_all());
                Ok(wrote)
            }
            (_, None) => write_if_changed(&self.out, &generate(&base, &settings)),
        }
    }

    /// Makes the file again if the settings or the base changed since the
    /// last look (a package upgrade replaces the base mid-session). Returns
    /// whether it wrote.
    pub fn tick(&mut self) -> io::Result<bool> {
        let base_changed = Stamp::of(&self.base) != self.base_stamp;
        if !self.follow.refresh() && !base_changed {
            return Ok(false);
        }
        self.now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The packaged base the session ships.
    const BASE: &str = include_str!("../../zyme-session/wayfire.ini");

    /// The base as 1.0 writes it: without `[simple-tile]`, since Tiled
    /// isn't offered ([466]).
    fn held() -> String {
        without_section(BASE, SIMPLE_TILE)
    }

    fn passthrough(sections: Value) -> Settings {
        let mut settings = Settings::default();
        settings.set_area(PASSTHROUGH, &sections).expect("an object");
        settings
    }

    /// The text of `[name]` up to the next header, in `ini`.
    fn section<'a>(ini: &'a str, name: &str) -> &'a str {
        let header = format!("[{name}]\n");
        let start = ini.find(&header).unwrap_or_else(|| panic!("no [{name}]"));
        let rest = &ini[start + header.len()..];
        let end = rest.find("\n[").map_or(rest.len(), |at| at + 1);
        &ini[start..start + header.len() + end]
    }

    #[test]
    fn no_settings_is_the_base_unchanged() {
        assert_eq!(apply(BASE, &Overlay::default()), BASE);
        assert_eq!(generate(BASE, &Settings::default()), format!("{HEADER}{}", held()));
    }

    #[test]
    fn a_key_the_base_has_is_rewritten_where_it_stands() {
        let settings = passthrough(json!({"core": {"close_top_view": "<super> KEY_Q"}}));
        let ini = generate(BASE, &settings);
        let expected = format!(
            "{HEADER}{}",
            held().replace("close_top_view = <alt> KEY_F4 | <ctrl> KEY_Q\n", "close_top_view = <super> KEY_Q\n")
        );
        assert_eq!(ini, expected);
        for untouched in ["workarounds", "decoration", "autostart", "command", "fast-switcher", "place"] {
            assert_eq!(section(&ini, untouched), section(BASE, untouched), "[{untouched}] is the base's");
        }
    }

    #[test]
    fn the_theme_colours_the_title_bars_and_grey_is_the_base() {
        use crate::theme::{AREA, GREY, RESEARCH_BLUE};
        let themed = |scheme| {
            let mut theme = Theme::default();
            theme.choose(scheme);
            let mut settings = Settings::default();
            settings.set_area(AREA, &theme).expect("serialise");
            generate(BASE, &settings)
        };
        assert_eq!(themed(&GREY), format!("{HEADER}{}", held()), "Grey's colours are the base's own");
        let blue = themed(&RESEARCH_BLUE);
        let decoration = section(&blue, "decoration");
        assert!(decoration.contains("\nactive_color = #0047abff\ninactive_color = #1354afff\n"), "{decoration}");
        assert!(section(&blue, "core").contains("\nbackground_color = 0.000 0.278 0.671 1.0\n"));
        assert_eq!(section(&blue, "autostart"), section(BASE, "autostart"));
    }

    /// `[core] plugins`, as a list of names.
    fn plugins(ini: &str) -> Vec<&str> {
        let line = section(ini, "core").lines().find(|line| line.starts_with("plugins = ")).expect("a plugins line");
        line["plugins = ".len()..].split_whitespace().collect()
    }

    fn blurred(on: bool) -> Settings {
        let mut settings = Settings::default();
        let transparency =
            Transparency { windows_blur: Some(on), windows_opacity: Some(80), ..Transparency::default() };
        settings.set_area(crate::transparency::AREA, &transparency).expect("serialise");
        settings
    }

    #[test]
    fn the_blur_switch_loads_the_plugin_and_off_leaves_the_base() {
        assert!(!plugins(BASE).contains(&BLUR), "the base never loads it");
        assert_eq!(generate(BASE, &blurred(false)), format!("{HEADER}{}", held()), "off: the base, line for line");

        let on = generate(BASE, &blurred(true));
        let mut expected = plugins(BASE);
        expected.push(BLUR);
        assert_eq!(plugins(&on), expected, "on: the base's plugins, then blur");
        let line = format!("plugins = {}\n", plugins(BASE).join(" "));
        assert_eq!(on, format!("{HEADER}{}", held().replace(&line, &format!("plugins = {}\n", expected.join(" ")))));

        // What it's loaded with is the base's: Zyme's apps, the cheap method.
        let blur = section(BASE, "blur");
        assert!(blur.contains("\nblur_by_default = app_id contains \"zyme-\"\n"), "{blur}");
        assert!(blur.contains("\nmethod = kawase\n"), "{blur}");
    }

    /// [386] (#673): the first opacity change and the first blur toggle, on
    /// settings with no `"transparency"` area yet, in either look, leave
    /// Wayfire's `[decoration]` and the title-bar switch as they were: the
    /// opacity writes nothing Wayfire reads, the blur only `[core] plugins`.
    #[test]
    fn the_first_transparency_change_leaves_every_title_bar_as_it_was() {
        use crate::theme::Look;
        for look in [Look::Original, Look::TightBevel] {
            let mut settings = Settings::default();
            let mut theme = Theme::default();
            theme.set_look(look);
            settings.set_area(crate::theme::AREA, &theme).expect("serialise");
            let before = generate(BASE, &settings);
            let own = |settings: &Settings| TitleBars::read(settings).own(Theme::read(settings).look());
            let own_before = own(&settings);

            let mut transparency = Transparency::default();
            transparency.set_windows(80.0);
            settings.set_area(crate::transparency::AREA, &transparency).expect("serialise");
            assert_eq!(generate(BASE, &settings), before, "{look:?}: the opacity alone writes nothing Wayfire reads");
            assert_eq!(own(&settings), own_before, "{look:?}: the switch resolves as before");

            transparency.set_blur(true);
            settings.set_area(crate::transparency::AREA, &transparency).expect("serialise");
            let blurred = generate(BASE, &settings);
            assert_eq!(section(&blurred, "decoration"), section(&before, "decoration"), "{look:?}");
            assert_eq!(section(&blurred, "workarounds"), section(&before, "workarounds"), "{look:?}");
            assert!(plugins(&blurred).contains(&"decoration"), "{look:?}: decoration stays loaded");
            assert_eq!(own(&settings), own_before, "{look:?}");
        }
    }

    #[test]
    fn the_own_title_bars_switch_turns_wayfires_bar_off_for_the_apps_only() {
        let switched = |on: bool| {
            let mut settings = Settings::default();
            let mut bars = TitleBars::default();
            bars.set_own(on);
            settings.set_area(crate::title_bars::AREA, &bars).expect("serialise");
            generate(BASE, &settings)
        };
        assert!(section(BASE, "decoration").contains("\nignore_views = none\n"), "the base: every window");
        assert_eq!(generate(BASE, &Settings::default()), format!("{HEADER}{}", held()), "nothing saved: the base");
        assert_eq!(switched(false), format!("{HEADER}{}", held()), "off: the base, line for line");
        let on = switched(true);
        let line = format!("ignore_views = {}\n", crate::title_bars::ignore_views());
        assert_eq!(on, format!("{HEADER}{}", held().replace("ignore_views = none\n", &line)), "on: that line alone");
        assert!(
            section(&on, "workarounds").contains("\nforce_preferred_decoration_mode = true\n"),
            "every window is still told \"server\""
        );
    }

    /// Under Tight bevel ([354]) the switch's default is on: Zyme's apps
    /// draw their frame, so Wayfire draws no bar on them until it's
    /// switched off.
    #[test]
    fn under_tight_bevel_the_apps_draw_their_own_bars_until_switched_off() {
        let bevel = |bars: Option<bool>| {
            let mut settings = Settings::default();
            let mut theme = Theme::default();
            theme.set_look(crate::theme::Look::TightBevel);
            settings.set_area(crate::theme::AREA, &theme).expect("serialise");
            if let Some(on) = bars {
                let mut title_bars = TitleBars::default();
                title_bars.set_own(on);
                settings.set_area(crate::title_bars::AREA, &title_bars).expect("serialise");
            }
            generate(BASE, &settings)
        };
        let line = format!("ignore_views = {}\n", crate::title_bars::ignore_views());
        let on = format!("{HEADER}{}", held().replace("ignore_views = none\n", &line));
        assert_eq!(bevel(None), on, "the look's default: Wayfire's bar off for the apps");
        assert_eq!(bevel(Some(true)), on);
        assert_eq!(bevel(Some(false)), format!("{HEADER}{}", held()), "switched off: the base");
    }

    #[test]
    fn the_blur_joins_a_plugin_list_set_by_hand_and_is_never_listed_twice() {
        let by_hand = |list: &str| {
            let mut settings = blurred(true);
            settings.set_area(PASSTHROUGH, &json!({"core": {"plugins": list}})).expect("an object");
            generate(BASE, &settings)
        };
        assert_eq!(plugins(&by_hand("ipc move")), ["ipc", "move", "blur"]);
        assert_eq!(plugins(&by_hand("ipc blur move")), ["ipc", "blur", "move"], "there already");

        // A base with no list keeps Wayfire's own: a list of one would
        // unload everything else. A continued one is read whole.
        assert_eq!(generate("[core]\nvwidth = 5\n", &blurred(true)), format!("{HEADER}[core]\nvwidth = 5\n"));
        let continued = generate("[core]\nplugins = ipc \\\n  move\nvwidth = 5\n", &blurred(true));
        assert_eq!(continued, format!("{HEADER}[core]\nplugins = ipc move blur\nvwidth = 5\n"));
    }

    #[test]
    fn the_blur_switch_reaches_the_file_while_the_session_follows() {
        let scratch = crate::store::tests::Scratch::new("blur-regenerate");
        let base = scratch.0.join("base.ini");
        fs::write(&base, BASE).expect("base");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        let out = scratch.0.join("zyme").join("wayfire.ini");
        let mut follower = Regenerate::new(base, store.clone(), out.clone());
        assert!(follower.now().expect("first"));
        let loaded = || plugins(&fs::read_to_string(&out).expect("read")).contains(&BLUR);
        assert!(!loaded(), "off until switched on");

        let switch = |on: bool| {
            store
                .change(|settings| {
                    let mut transparency = Transparency::read(settings);
                    transparency.set_blur(on);
                    settings.set_area(crate::transparency::AREA, &transparency).expect("serialise");
                })
                .expect("write settings");
        };
        switch(true);
        assert!(follower.tick().expect("tick"), "on: the file is made again");
        assert!(loaded());
        switch(false);
        assert!(follower.tick().expect("tick"), "off: and again");
        assert!(!loaded());
    }

    fn moded(preset: Option<Preset>) -> Settings {
        let mut settings = Settings::default();
        settings.set_area(crate::mode::AREA, &Mode { preset, offer_tiled: true }).expect("serialise");
        settings
    }

    #[test]
    fn floating_is_the_base_and_tiled_loads_simple_tile() {
        assert!(!plugins(BASE).contains(&SIMPLE_TILE), "the base never loads it");
        let floating = format!("{HEADER}{BASE}");
        assert_eq!(generate(BASE, &moded(None)), floating, "nothing saved, Tiled offered: Floating");
        assert_eq!(generate(BASE, &moded(Some(Preset::Floating))), floating, "Floating: the base, line for line");

        let tiled = generate(BASE, &moded(Some(Preset::Tiled)));
        let mut expected = plugins(BASE);
        expected.push(SIMPLE_TILE);
        assert_eq!(plugins(&tiled), expected, "Tiled: the base's plugins, then simple-tile");
        let line = format!("plugins = {}\n", plugins(BASE).join(" "));
        assert_eq!(tiled, format!("{HEADER}{}", BASE.replace(&line, &format!("plugins = {}\n", expected.join(" ")))));

        // With the Blur switch on as well, both are loaded, once each.
        let mut both = moded(Some(Preset::Tiled));
        let transparency = Transparency { windows_blur: Some(true), ..Transparency::default() };
        both.set_area(crate::transparency::AREA, &transparency).expect("serialise");
        let mut expected = plugins(BASE);
        expected.extend([BLUR, SIMPLE_TILE]);
        assert_eq!(plugins(&generate(BASE, &both)), expected);
    }

    /// Tiled held back from 1.0 ([466]): nothing saved, Floating or a saved
    /// Tiled all make the base without `[simple-tile]` (its binds gone with
    /// it, the section before and the comment of the one after kept), and a
    /// saved Tiled starts Floating, the word left in the file.
    #[test]
    fn without_tiled_offered_no_simple_tile_is_written() {
        let saving = |preset: Option<Preset>| {
            let mut settings = Settings::default();
            settings.set_area(crate::mode::AREA, &Mode { preset, offer_tiled: false }).expect("serialise");
            settings
        };
        let floating = generate(BASE, &Settings::default());
        assert_eq!(floating, format!("{HEADER}{}", held()));
        assert!(!floating.contains("\n[simple-tile]\n"), "no section");
        assert!(!floating.contains("\nbutton_move = "), "no tiling bind");
        assert!(!floating.contains("Tiled mode ([355])"), "nor the comment that introduces it");
        assert!(
            floating.ends_with(
                "kawase_iterations = 2
"
            ),
            "the section before kept, one line ending it"
        );
        assert!(!plugins(&floating).contains(&SIMPLE_TILE));
        assert_eq!(generate(BASE, &saving(Some(Preset::Floating))), floating);
        let saved = saving(Some(Preset::Tiled));
        assert_eq!(generate(BASE, &saved), floating, "a saved Tiled starts Floating");
        assert_eq!(Mode::read(&saved).saved(), Preset::Tiled, "and is left alone");

        // In the middle of a file, the next section's own comment stays.
        let base = "[a]\nx = 1\n\n# Tiling.\n[simple-tile]\nbutton_move = <super> BTN_LEFT\n\n# B.\n[b]\ny = 2\n";
        assert_eq!(without_section(base, SIMPLE_TILE), "[a]\nx = 1\n\n# B.\n[b]\ny = 2\n");
        assert_eq!(without_section(base, "nothing"), base);
    }

    /// What the plugin is loaded with: simple-tile.xml's option names as
    /// Wayfire 0.9.0 has them, its own keys bound to nothing (they'd take
    /// launch keys), the room all the windows', no animation.
    #[test]
    fn simple_tile_takes_no_key_and_leaves_no_gap() {
        let tile = section(BASE, "simple-tile");
        for line in [
            "tile_by_default = all",
            "button_move = <super> BTN_LEFT",
            "button_resize = <super> BTN_RIGHT",
            "key_toggle = none",
            "key_focus_left = none",
            "key_focus_right = none",
            "key_focus_above = none",
            "key_focus_below = none",
            "inner_gap_size = 0",
            "outer_horiz_gap_size = 0",
            "outer_vert_gap_size = 0",
            "animation_duration = 0",
        ] {
            assert!(tile.contains(&format!("\n{line}\n")), "[simple-tile] has `{line}`");
        }
        // Super+drag moves a floating window in both modes.
        assert!(section(BASE, "move").contains("\nactivate = <super> BTN_LEFT\n"));
    }

    /// What the follower did to the open windows, and whether the file
    /// loaded simple-tile at that moment.
    #[derive(Debug, Clone)]
    struct Seen {
        out: PathBuf,
        log: std::rc::Rc<std::cell::RefCell<Vec<(&'static str, bool)>>>,
    }

    impl Seen {
        fn note(&self, what: &'static str) {
            let loaded = fs::read_to_string(&self.out).is_ok_and(|ini| plugins(&ini).contains(&SIMPLE_TILE));
            self.log.borrow_mut().push((what, loaded));
        }

        fn take(&self) -> Vec<(&'static str, bool)> {
            std::mem::take(&mut self.log.borrow_mut())
        }
    }

    impl Windows for Seen {
        fn float_all(&mut self) -> io::Result<()> {
            self.note("float");
            Ok(())
        }

        fn tile_all(&mut self) -> io::Result<()> {
            self.note("tile");
            Ok(())
        }
    }

    #[test]
    fn a_change_of_mode_floats_before_unloading_and_tiles_after_loading() {
        let scratch = crate::store::tests::Scratch::new("mode-regenerate");
        let base = scratch.0.join("base.ini");
        fs::write(&base, BASE).expect("base");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        let out = scratch.0.join("zyme").join("wayfire.ini");
        let seen = Seen { out: out.clone(), log: Default::default() };
        let mut follower = Regenerate::new(base, store.clone(), out.clone()).with_windows(Box::new(seen.clone()));
        let choose = |preset: Preset| {
            store
                .change(|settings| {
                    settings
                        .set_area(crate::mode::AREA, &Mode { preset: Some(preset), offer_tiled: true })
                        .expect("set")
                })
                .expect("write settings");
        };

        // The session starting in Tiled moves nothing: Wayfire starts on
        // the file, and windows tile as they open.
        choose(Preset::Tiled);
        assert!(follower.now().expect("first"));
        assert_eq!(seen.take(), []);

        choose(Preset::Floating);
        assert!(follower.tick().expect("tick"));
        assert_eq!(seen.take(), [("float", true)], "floated while the plugin was still loaded");
        assert!(!plugins(&fs::read_to_string(&out).expect("read")).contains(&SIMPLE_TILE));

        choose(Preset::Tiled);
        assert!(follower.tick().expect("tick"));
        assert_eq!(seen.take(), [("tile", true)], "tiled once the file loads it");

        // Anything else changing moves no window.
        store.change(|s| s.set(PASSTHROUGH, "core", json!({"zyme_test": "on"}))).expect("write settings");
        assert!(follower.tick().expect("tick"));
        assert_eq!(seen.take(), []);
        choose(Preset::Tiled);
        assert!(!follower.tick().expect("tick"), "the same mode again: nothing");
        assert_eq!(seen.take(), []);
    }

    #[test]
    fn a_key_the_base_lacks_goes_after_the_sections_last_key() {
        let settings = passthrough(json!({"place": {"zoom": 2}, "decoration": {"title_height": 20}}));
        let ini = apply(BASE, &Overlay::from_settings(&settings));
        assert!(section(&ini, "place").starts_with("[place]\nmode = center\nzoom = 2\n"), "{ini}");
        assert!(section(&ini, "decoration").contains("\ntitle_height = 20\nborder_size = 4\n"));
        assert_eq!(section(&ini, "core"), section(BASE, "core"));
    }

    #[test]
    fn a_new_section_is_added_at_the_end() {
        let settings = passthrough(json!({"output:HDMI-A-1": {"mode": "1920x1080@60", "scale": 1.5}}));
        let ini = apply(BASE, &Overlay::from_settings(&settings));
        assert!(ini.starts_with(BASE));
        assert_eq!(&ini[BASE.len()..], "\n[output:HDMI-A-1]\nmode = 1920x1080@60\nscale = 1.5\n");
    }

    #[test]
    fn a_whole_section_replaces_the_bases_keys_and_keeps_what_introduces_the_next() {
        let base = "[a]\nx = 1\n# about x\ny = 2\n\n# b is next\n[b]\nz = 3\n";
        let mut overlay = Overlay::default();
        overlay.section("a", vec![("w".into(), "9".into())]);
        overlay.set("a", "v", "8");
        assert_eq!(apply(base, &overlay), "[a]\nw = 9\nv = 8\n\n# b is next\n[b]\nz = 3\n");
    }

    #[test]
    fn continued_values_and_odd_names_are_handled() {
        let base = "[a]\nlong = one \\\n  two\nshort = s\n";
        let mut overlay = Overlay::default();
        overlay.set("a", "long", "one\ntwo\\");
        overlay.set("a", "bad=key", "x");
        overlay.set("bad]section", "k", "v");
        assert_eq!(apply(base, &overlay), "[a]\nlong = one two\nshort = s\n");
    }

    #[test]
    fn passthrough_skips_values_that_are_not_text() {
        let settings = passthrough(json!({"core": {"vwidth": 2, "flag": true, "gone": null, "list": [1]}}));
        let ini = apply(BASE, &Overlay::from_settings(&settings));
        assert!(section(&ini, "core").contains("vwidth = 2\n"));
        assert!(section(&ini, "core").contains("flag = true\n"));
        assert!(!ini.contains("gone") && !ini.contains("list ="));
    }

    #[test]
    fn a_settings_change_makes_the_file_again_and_only_then() {
        let scratch = crate::store::tests::Scratch::new("regenerate");
        let base = scratch.0.join("base.ini");
        fs::write(&base, BASE).expect("base");
        let store = Store::at(scratch.0.join("zyme").join(crate::store::FILE));
        let out = scratch.0.join("zyme").join("wayfire.ini");
        let mut follower = Regenerate::new(base.clone(), store.clone(), out.clone());

        assert!(follower.now().expect("first"), "the file is made at the start");
        assert_eq!(fs::read_to_string(&out).expect("read"), format!("{HEADER}{}", held()));
        assert!(!follower.tick().expect("tick"), "nothing changed");

        store.change(|s| s.set(PASSTHROUGH, "core", json!({"zyme_test": "on"}))).expect("write settings");
        assert!(follower.tick().expect("tick"), "settings.json changed");
        assert!(section(&fs::read_to_string(&out).expect("read"), "core").contains("zyme_test = on\n"));
        assert!(!follower.tick().expect("tick"));

        // A change that makes the same ini doesn't touch the file (no reload).
        store.change(|s| s.set("sound", "volume", json!(40))).expect("write settings");
        assert!(!follower.tick().expect("tick"));

        // A base replaced by a package upgrade reaches the generated file.
        fs::write(&base, format!("{BASE}\n[new]\nkey = 1\n")).expect("new base");
        assert!(follower.tick().expect("tick"));
        assert!(fs::read_to_string(&out).expect("read").contains("[new]\nkey = 1\n"));
    }

    #[test]
    fn a_broken_settings_file_still_gives_the_base() {
        let scratch = crate::store::tests::Scratch::new("broken-regenerate");
        let base = scratch.0.join("base.ini");
        fs::write(&base, BASE).expect("base");
        let store = Store::at(scratch.0.join("settings.json"));
        fs::write(store.file(), "{ nope").expect("broken");
        let out = scratch.0.join("out.ini");
        assert!(regenerate(&base, &store, &out).expect("regenerate"));
        assert_eq!(fs::read_to_string(&out).expect("read"), format!("{HEADER}{}", held()));
    }
}
