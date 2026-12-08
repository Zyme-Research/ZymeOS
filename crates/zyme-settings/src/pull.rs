//! The `"pull"` area ([169]): where Files' Pull fetches from, as Settings ▸
//! Network's Pull server field writes it.
//!
//! ```json
//! "pull": { "server": "https://example.org/pictures/" }
//! ```
//!
//! Nothing saved, an empty value or one that isn't an `http://` or
//! `https://` address is [`DEFAULT`]. Portable: on macOS and Windows, where
//! the Network page isn't shown, Files still reads it here. Files reads it
//! when a pull starts, so a change needs no restart.

use serde::{Deserialize, Serialize};

use crate::{Settings, Store};

/// The area's name in `settings.json`.
pub const AREA: &str = "pull";

/// The server until another is saved: the public image server's favourites
/// folder, a flat folder with an `index.json`.
pub const DEFAULT: &str = "https://pull.zymeresearch.com/favorites/";

/// The area as stored.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pull {
    /// "" for the default.
    pub server: String,
}

/// `text` as a server address, trimmed: `http://` or `https://` and a
/// host. Else why not, in plain words.
pub fn check(text: &str) -> Result<String, String> {
    let url = text.trim();
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(|| "A server address starts with http:// or https://.".to_owned())?;
    if rest.split(['/', '?', '#']).next().is_none_or(str::is_empty) || url.contains(char::is_whitespace) {
        return Err("That isn't a server address.".to_owned());
    }
    Ok(url.to_owned())
}

/// The server `settings` name: the saved one if it's an address, else
/// [`DEFAULT`].
pub fn server(settings: &Settings) -> String {
    let pull: Pull = settings.area(AREA);
    check(&pull.server).unwrap_or_else(|_| DEFAULT.to_owned())
}

/// The server as `store` has it now: [`DEFAULT`] with no store, or one that
/// can't be read.
pub fn server_in(store: Option<&Store>) -> String {
    store.and_then(|store| store.read().ok()).map_or_else(|| DEFAULT.to_owned(), |settings| server(&settings))
}

/// Saves `url` as the server; the default (or "") takes the field out, so
/// nothing saved is the default and a later change of it reaches you.
pub fn set_server(settings: &mut Settings, url: &str) {
    if url.is_empty() || url == DEFAULT {
        settings.remove(AREA, "server");
    } else {
        settings.set(AREA, "server", url.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_saved_is_the_default() {
        assert_eq!(server(&Settings::default()), DEFAULT);
        let settings = Settings::from_json(br#"{"pull": {"server": ""}}"#).expect("json");
        assert_eq!(server(&settings), DEFAULT);
        let settings = Settings::from_json(br#"{"pull": {"server": "ftp://x/"}}"#).expect("json");
        assert_eq!(server(&settings), DEFAULT, "not an address: the default");
        let settings = Settings::from_json(br#"{"pull": "nonsense"}"#).expect("json");
        assert_eq!(server(&settings), DEFAULT);
    }

    #[test]
    fn a_saved_server_is_read_and_the_default_takes_it_out() {
        let mut settings = Settings::from_json(br#"{"pull": {"later": 1}, "network": {}}"#).expect("json");
        set_server(&mut settings, "http://127.0.0.1:8000/pics/");
        assert_eq!(server(&settings), "http://127.0.0.1:8000/pics/");
        assert_eq!(settings.get(AREA, "later"), Some(&1.into()), "unknown fields kept");
        set_server(&mut settings, DEFAULT);
        assert_eq!(settings.get(AREA, "server"), None);
        assert_eq!(server(&settings), DEFAULT);
        assert!(settings.section("network").is_some());
    }

    #[test]
    fn only_http_and_https_addresses() {
        assert_eq!(check("  https://a.example/x/ ").as_deref(), Ok("https://a.example/x/"));
        assert!(check("http://127.0.0.1:9/").is_ok());
        assert!(check("ftp://a/").is_err());
        assert!(check("a.example/x").is_err());
        assert!(check("https://").is_err());
        assert!(check("https:///x").is_err());
        assert!(check("https://a b/").is_err());
    }

    #[test]
    fn the_default_is_an_address_anyone_can_reach() {
        assert_eq!(check(DEFAULT).as_deref(), Ok(DEFAULT));
        assert!(DEFAULT.starts_with("https://") && DEFAULT.ends_with('/'));
        assert!(!DEFAULT.contains(".ts.net"), "not a tailnet host");
    }
}
