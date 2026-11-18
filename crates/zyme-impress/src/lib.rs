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
//!   theme from [`themes`].
//!
//! No Slint here, no internet, no server, no accounts: a player is a name,
//! typed once and kept ([`player_name`]).

pub mod deal;
pub mod find;
pub mod host;
pub mod join;
mod link;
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

/// Keeps the player's name for next time.
pub fn keep_player_name(config: &Config, name: &str) -> io::Result<()> {
    let file = settings::beside(config.file(), SLUG).ok_or_else(|| io::Error::other("no settings folder"))?;
    settings::store(&file, NAME, Some(Value::String(name.trim().to_owned())))
}

#[cfg(test)]
mod tests;
