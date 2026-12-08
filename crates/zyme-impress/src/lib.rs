//! Impress: the LAN collage game (`apps/impress.md`). Everyone at the table
//! gets the same five pictures, the same theme and the same five minutes,
//! makes one picture from them, then every picture is shown, one at a time
//! and without its name, and rated one to five stars, never your own. The
//! highest mean wins; the next round deals five new pictures.
//!
//! This library is the game with no window, so the window ([278]), the
//! building on `zyme-canvas` ([279]) and the showing ([280]) drive it
//! rather than hold it:
//!
//! - [`rules`]: a round's rules as the host keeps them, with no sockets and
//!   no clock of its own.
//! - [`wire`]: the messages, length-prefixed over plain TCP.
//! - [`host`]: one machine hosts and also plays: it owns the table and the
//!   clock, and says itself on the local network.
//! - [`join`]: a player at a host's table, the host's own included, and the
//!   [`join::View`] a window draws.
//! - [`find`]: the rounds heard on the local network.
//! - [`deal`]: five pictures drawn from the host's input folder, and a
//!   theme from [`themes`], the host's prompts file, or none when the host
//!   has switched the prompt off ([`prompts_on`]), and the toolset the
//!   round is built with ([`toolset`], [`wire::Toolset`]: Full, Promise or
//!   Minimal, the host's choice, sent with the deal), and which finished
//!   pictures every machine saves ([`saving`], [`wire::Keep`]: only your own,
//!   your own and the winner, or every one, sent with the deal too), and
//!   the canvas's shape ([`shape`], [`wire::Shape`]: landscape 4:3,
//!   portrait 4:3 or square, sent with the deal too).
//! - [`rehearsal`]: a whole round of twelve played headless over loopback
//!   and timed, one dropping and one joining late ([467]): the test's and
//!   `zyme-impress --rehearse`'s.
//!
//! No Slint here, no internet, no server, no accounts: a player is a name,
//! typed once and kept ([`player_name`]).

pub mod deal;
pub mod find;
pub mod host;
pub mod join;
mod link;
pub mod rehearsal;
pub mod rules;
pub mod themes;
pub mod wire;

use std::io;

use zyme_io::Config;
use zyme_io::settings::{self, Value};

/// Its `io.json` entry, settings file (`impress.json`) and name.
pub const SLUG: &str = "impress";

/// The key in `impress.json` the player's name is kept under.
const NAME: &str = "name";

/// The player's name as last typed, if it was.
pub fn player_name(config: &Config) -> Option<String> {
    let file = settings::beside(config.file(), SLUG)?;
    let name = settings::read(&file)?.get(NAME)?.as_str()?.trim().to_owned();
    (!name.is_empty()).then_some(name)
}

/// The key in `impress.json` for whether a round hosted here is dealt a
/// theme.
const PROMPTS: &str = "prompts";

/// Whether a round hosted here is dealt a theme: the host's choice, on
/// until it's switched off.
pub fn prompts_on(config: &Config) -> bool {
    settings::beside(config.file(), SLUG)
        .and_then(|file| settings::read(&file))
        .and_then(|kept| kept.get(PROMPTS).and_then(Value::as_bool))
        .unwrap_or(true)
}

/// Keeps whether a round hosted here is dealt a theme.
pub fn keep_prompts_on(config: &Config, on: bool) -> io::Result<()> {
    let file = settings::beside(config.file(), SLUG).ok_or_else(|| io::Error::other("no settings folder"))?;
    settings::store(&file, PROMPTS, Some(Value::Bool(on)))
}

/// The key in `impress.json` for the toolset a round hosted here is built
/// with ([290]), by [`wire::Toolset::id`].
const TOOLSET: &str = "toolset";

/// The toolset a round hosted here is built with: the host's choice, Full
/// until another is chosen (or when the file names one this version
/// doesn't have).
pub fn toolset(config: &Config) -> wire::Toolset {
    settings::beside(config.file(), SLUG)
        .and_then(|file| settings::read(&file))
        .and_then(|kept| kept.get(TOOLSET).and_then(Value::as_str).and_then(wire::Toolset::from_id))
        .unwrap_or_default()
}

/// Keeps the toolset a round hosted here is built with.
pub fn keep_toolset(config: &Config, toolset: wire::Toolset) -> io::Result<()> {
    let file = settings::beside(config.file(), SLUG).ok_or_else(|| io::Error::other("no settings folder"))?;
    settings::store(&file, TOOLSET, Some(Value::String(toolset.id().to_owned())))
}

/// The key in `impress.json` for which finished pictures a round hosted
/// here saves on every machine ([506]), by [`wire::Keep::id`].
const KEEP: &str = "keep";

/// Which finished pictures a round hosted here saves: the host's choice,
/// your own and the winner until another is chosen (or when the file names
/// one this version doesn't have).
pub fn saving(config: &Config) -> wire::Keep {
    settings::beside(config.file(), SLUG)
        .and_then(|file| settings::read(&file))
        .and_then(|kept| kept.get(KEEP).and_then(Value::as_str).and_then(wire::Keep::from_id))
        .unwrap_or_default()
}

/// Keeps which finished pictures a round hosted here saves.
pub fn keep_saving(config: &Config, keep: wire::Keep) -> io::Result<()> {
    let file = settings::beside(config.file(), SLUG).ok_or_else(|| io::Error::other("no settings folder"))?;
    settings::store(&file, KEEP, Some(Value::String(keep.id().to_owned())))
}

/// The key in `impress.json` for the canvas's shape in a round hosted
/// here ([508]), by [`wire::Shape::id`].
const CANVAS: &str = "canvas";

/// The canvas's shape in a round hosted here: the host's choice, landscape
/// 4:3 until another is chosen (or when the file has none, as one written
/// before [508], or names one this version doesn't have).
pub fn shape(config: &Config) -> wire::Shape {
    settings::beside(config.file(), SLUG)
        .and_then(|file| settings::read(&file))
        .and_then(|kept| kept.get(CANVAS).and_then(Value::as_str).and_then(wire::Shape::from_id))
        .unwrap_or_default()
}

/// Keeps the canvas's shape in a round hosted here.
pub fn keep_shape(config: &Config, shape: wire::Shape) -> io::Result<()> {
    let file = settings::beside(config.file(), SLUG).ok_or_else(|| io::Error::other("no settings folder"))?;
    settings::store(&file, CANVAS, Some(Value::String(shape.id().to_owned())))
}

/// Keeps the player's name for next time.
pub fn keep_player_name(config: &Config, name: &str) -> io::Result<()> {
    let file = settings::beside(config.file(), SLUG).ok_or_else(|| io::Error::other("no settings folder"))?;
    settings::store(&file, NAME, Some(Value::String(name.trim().to_owned())))
}

#[cfg(test)]
mod tests;
