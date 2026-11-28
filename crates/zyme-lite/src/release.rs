//! Where the ONNX Runtime engine's files come from: the assets of one
//! GitHub release of this repository ([410]'s bundle, [`crate::models::RELEASE`]).
//!
//! *Public or private, the same code.* With no token in the environment an
//! asset is asked for at its public address,
//! `https://github.com/<owner>/<repo>/releases/download/<tag>/<asset>`. With
//! one in [`TOKEN_VAR`] (needed while the repository is private) the release
//! is looked up by its tag through the REST API, once a fetch, and each
//! asset asked for by its id with `Accept: application/octet-stream`; GitHub
//! answers with the bytes or a redirect to a signed storage address.
//!
//! *The token goes to GitHub alone.* It is read from the environment, kept
//! in memory only ([`Token`] doesn't print it), and sent only on the two
//! API requests built here. The API request doesn't follow redirects
//! (`max_redirects(0)`): its redirect is followed by a request made afresh,
//! with no `Authorization` header, so the storage host never sees it,
//! whatever the HTTP client's own redirect rules are. The test
//! `the_token_never_reaches_the_redirects_host` holds it to that.
//!
//! *A second source later:* [`Source`] is one place assets are asked for;
//! a fetch tries each it is given in order, so the author's mirror would be
//! another variant (`{base}/{asset}`), listed after GitHub. None is yet.

use std::collections::HashMap;
use std::fmt;
use std::io::Read;

use serde::Deserialize;

use crate::models::Release;

/// The environment variable a GitHub token is read from, for a private
/// release. Its own name, not `GH_TOKEN` or `GITHUB_TOKEN`, so a token set
/// for something else is never sent without being asked for.
pub const TOKEN_VAR: &str = "ZYME_LITE_GITHUB_TOKEN";

/// The REST API's version, as GitHub asks clients to name one.
const API_VERSION: &str = "2022-11-28";

const USER_AGENT: &str = "zyme-lite";

/// A token, never printed: `Debug` shows only that there is one.
pub(crate) struct Token(String);

impl Token {
    /// [`TOKEN_VAR`], when set and not blank.
    pub(crate) fn from_env() -> Option<Token> {
        let value = std::env::var(TOKEN_VAR).ok()?;
        let value = value.trim();
        (!value.is_empty()).then(|| Token(value.to_owned()))
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.0)
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(hidden)")
    }
}

/// An asset's bytes coming down: from where it was asked for (`partial`, a
/// 206 to a range) or from its start.
pub(crate) struct Opened {
    /// The address asked (never with the token), for a message.
    pub(crate) url: String,
    pub(crate) partial: bool,
    pub(crate) body: Box<dyn Read>,
}

/// Why an asset couldn't be had, and the address asked (never the token).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failed {
    pub(crate) url: String,
    pub(crate) reason: String,
    pub(crate) why: Why,
}

/// What kind of failure it was, for the app to say ([404]): a refusal is
/// met with the other engine's offer, an unreachable host with "no network".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    /// The host answered and said no (401, 403, 404, no such asset).
    Refused,
    /// No answer at all: no network, a name not found, a connection refused.
    Unreachable,
    /// Anything else (another status, an answer that wasn't a release).
    Other,
}

impl Failed {
    pub(crate) fn new(url: &str, reason: String, why: Why) -> Failed {
        Failed { url: url.to_owned(), reason, why }
    }
}

/// How a failed request is said, and what kind it was: a status GitHub
/// gave is a refusal or another answer; anything else never reached it.
pub(crate) fn classify(e: &ureq::Error) -> Why {
    match e {
        ureq::Error::StatusCode(401 | 403 | 404) => Why::Refused,
        ureq::Error::StatusCode(_) => Why::Other,
        _ => Why::Unreachable,
    }
}

/// One place a release's assets are asked for.
#[derive(Debug)]
pub(crate) enum Source {
    GitHub(GitHub),
}

impl Source {
    /// GitHub's, for `release`, with the token in the environment if any.
    pub(crate) fn github(release: Release) -> Source {
        Source::GitHub(GitHub::new("https://github.com", "https://api.github.com", release, Token::from_env()))
    }

    /// The asset `name`'s bytes from byte `from` on.
    pub(crate) fn open(&mut self, name: &str, from: u64) -> Result<Opened, Failed> {
        match self {
            Source::GitHub(github) => github.open(name, from),
        }
    }
}

/// A GitHub release: its site and API addresses (other ones in tests
/// alone), and the token, if one was given.
#[derive(Debug)]
pub(crate) struct GitHub {
    site: String,
    api: String,
    release: Release,
    token: Option<Token>,
    /// The release's assets by name, looked up once (with a token only).
    ids: Option<HashMap<String, u64>>,
    follow: ureq::Agent,
    stay: ureq::Agent,
}

#[derive(Deserialize)]
struct ReleaseJson {
    assets: Vec<AssetJson>,
}

#[derive(Deserialize)]
struct AssetJson {
    id: u64,
    name: String,
}

impl GitHub {
    pub(crate) fn new(site: &str, api: &str, release: Release, token: Option<Token>) -> GitHub {
        let config = || ureq::Agent::config_builder().http_status_as_error(false).user_agent(USER_AGENT);
        GitHub {
            site: site.trim_end_matches('/').to_owned(),
            api: api.trim_end_matches('/').to_owned(),
            release,
            token,
            ids: None,
            follow: config().build().into(),
            // The one that carries the token: it follows nothing itself.
            stay: config().max_redirects(0).build().into(),
        }
    }

    fn repo(&self) -> String {
        format!("{}/{}", self.release.owner, self.release.repo)
    }

    /// The asset's public address.
    fn public_url(&self, name: &str) -> String {
        format!("{}/{}/releases/download/{}/{name}", self.site, self.repo(), self.release.tag)
    }

    fn open(&mut self, name: &str, from: u64) -> Result<Opened, Failed> {
        if self.token.is_none() {
            let url = self.public_url(name);
            return get(&self.follow, &url, from, None).and_then(|response| self.answer(&url, response, false));
        }
        let id = self.asset_id(name)?;
        let url = format!("{}/repos/{}/releases/assets/{id}", self.api, self.repo());
        let response = get(&self.stay, &url, from, self.token.as_ref())?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get("location")
                .and_then(|location| location.to_str().ok())
                .ok_or_else(|| Failed::new(&url, "GitHub redirected to no address".into(), Why::Other))?
                .to_owned();
            // Asked for afresh, without the token: the storage host's
            // address is signed and needs no login.
            let response = get(&self.follow, &location, from, None)?;
            return self.answer(&url, response, true);
        }
        self.answer(&url, response, true)
    }

    /// The bytes if the answer is them, else why not, said plainly.
    fn answer(&self, url: &str, response: ureq::http::Response<ureq::Body>, token: bool) -> Result<Opened, Failed> {
        let status = response.status().as_u16();
        let (reason, why) = match status {
            200 | 206 => {
                let body = Box::new(response.into_body().into_reader());
                return Ok(Opened { url: url.to_owned(), partial: status == 206, body });
            }
            401 | 403 if token => (self.refused(status), Why::Refused),
            404 if !token => (
                format!(
                    "GitHub answered 404: the release {} isn't published, or {} is private and needs a login: set \
                     {TOKEN_VAR} to a GitHub token that can read it",
                    self.release.tag,
                    self.repo()
                ),
                Why::Refused,
            ),
            401 | 403 | 404 => (format!("GitHub answered {status}"), Why::Refused),
            _ => (format!("GitHub answered {status}"), Why::Other),
        };
        Err(Failed::new(url, reason, why))
    }

    fn refused(&self, status: u16) -> String {
        format!("GitHub refused the token in {TOKEN_VAR} ({status}): it must be able to read {}", self.repo())
    }

    /// The asset's id in the release, the release looked up by its tag the
    /// first time.
    fn asset_id(&mut self, name: &str) -> Result<u64, Failed> {
        if self.ids.is_none() {
            self.ids = Some(self.lookup()?);
        }
        self.ids.as_ref().and_then(|ids| ids.get(name).copied()).ok_or_else(|| {
            let reason = format!("the release {} has no asset {name}", self.release.tag);
            Failed::new(&self.public_url(name), reason, Why::Refused)
        })
    }

    /// The release's assets by name, through the API, with the token.
    fn lookup(&self) -> Result<HashMap<String, u64>, Failed> {
        let url = format!("{}/repos/{}/releases/tags/{}", self.api, self.repo(), self.release.tag);
        let failed = |reason: String, why: Why| Failed::new(&url, reason, why);
        let token = self.token.as_ref().ok_or_else(|| failed(format!("{TOKEN_VAR} isn't set"), Why::Refused))?;
        let response = self
            .stay
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", API_VERSION)
            .header("Authorization", token.bearer())
            .call()
            .map_err(|e| failed(e.to_string(), classify(&e)))?;
        let status = response.status().as_u16();
        match status {
            200 => {}
            401 | 403 => return Err(failed(self.refused(status), Why::Refused)),
            404 => {
                let reason = format!(
                    "GitHub has no release {} in {} that the token in {TOKEN_VAR} can read",
                    self.release.tag,
                    self.repo()
                );
                return Err(failed(reason, Why::Refused));
            }
            _ => return Err(failed(format!("GitHub answered {status}"), Why::Other)),
        }
        let text = response.into_body().read_to_string().map_err(|e| failed(e.to_string(), Why::Unreachable))?;
        let release: ReleaseJson =
            serde_json::from_str(&text).map_err(|e| failed(format!("its answer wasn't a release: {e}"), Why::Other))?;
        Ok(release.assets.into_iter().map(|asset| (asset.name, asset.id)).collect())
    }
}

/// A GET for `url` from byte `from` on, with the token when given (and the
/// API's headers with it).
fn get(
    agent: &ureq::Agent,
    url: &str,
    from: u64,
    token: Option<&Token>,
) -> Result<ureq::http::Response<ureq::Body>, Failed> {
    let mut request = agent.get(url);
    if from > 0 {
        request = request.header("Range", format!("bytes={from}-"));
    }
    if let Some(token) = token {
        request = request
            .header("Accept", "application/octet-stream")
            .header("X-GitHub-Api-Version", API_VERSION)
            .header("Authorization", token.bearer());
    }
    request.call().map_err(|e| Failed::new(url, e.to_string(), classify(&e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{Reply, Server};

    const RELEASE: Release = Release { owner: "o", repo: "r", tag: "t" };

    fn read(opened: Opened) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut body = opened.body;
        body.read_to_end(&mut bytes).expect("read");
        bytes
    }

    #[test]
    fn the_token_is_never_printed() {
        let token = Token("secret-value".into());
        assert!(!format!("{token:?}").contains("secret"));
        let github = GitHub::new("http://x", "http://y", RELEASE, Some(token));
        assert!(!format!("{github:?}").contains("secret"));
    }

    #[test]
    fn without_a_token_the_public_address_and_a_plain_refusal() {
        let site = Server::start(|request| {
            if request.path == "/o/r/releases/download/t/a.bin" {
                Reply::bytes(b"public".to_vec(), request)
            } else {
                Reply::status(404)
            }
        });
        let mut github = GitHub::new(&site.url(), "http://127.0.0.1:9", RELEASE, None);
        assert_eq!(read(github.open("a.bin", 0).expect("served")), b"public");
        let Err(failed) = github.open("b.bin", 0) else { panic!("not refused") };
        assert!(failed.reason.contains(TOKEN_VAR) && failed.reason.contains("private"), "{}", failed.reason);
        assert!(site.requests().iter().all(|request| request.authorization.is_none()));
    }

    #[test]
    fn the_token_never_reaches_the_redirects_host() {
        // The storage host: a range from where it's asked, and a record of
        // every header it saw.
        let storage = Server::start(|request| Reply::bytes(b"0123456789".to_vec(), request));
        let storage_url = storage.url();
        let api = Server::start(move |request| match request.path.as_str() {
            "/repos/o/r/releases/tags/t" => Reply::json(r#"{"assets":[{"id":7,"name":"a.bin"},{"id":8,"name":"b"}]}"#),
            "/repos/o/r/releases/assets/7" if request.authorization.as_deref() == Some("Bearer test-token") => {
                Reply::redirect(&format!("{storage_url}/signed/a.bin?sig=1"))
            }
            _ => Reply::status(401),
        });
        let mut github = GitHub::new("http://127.0.0.1:9", &api.url(), RELEASE, Some(Token("test-token".into())));
        let opened = github.open("a.bin", 4).expect("served");
        assert!(opened.partial);
        assert_eq!(read(opened), b"456789");
        // Looked up once, the second asset from the same list.
        assert!(github.open("c.bin", 0).is_err_and(|failed| failed.reason.contains("no asset c.bin")));
        let api_seen = api.requests();
        assert_eq!(api_seen.len(), 2, "the release once, the asset once");
        assert!(api_seen.iter().all(|request| request.authorization.as_deref() == Some("Bearer test-token")));
        let storage_seen = storage.requests();
        assert_eq!(storage_seen.len(), 1);
        assert_eq!(storage_seen[0].authorization, None, "the token went to the redirect's host");
        assert_eq!(storage_seen[0].range.as_deref(), Some("bytes=4-"), "the range survives the redirect");
    }

    #[test]
    fn a_refused_token_names_the_variable() {
        let api = Server::start(|_| Reply::status(401));
        let mut github = GitHub::new("http://127.0.0.1:9", &api.url(), RELEASE, Some(Token("bad".into())));
        let Err(failed) = github.open("a.bin", 0) else { panic!("not refused") };
        assert!(failed.reason.contains(TOKEN_VAR) && !failed.reason.contains("bad"), "{}", failed.reason);
        assert!(!failed.url.contains("bad"));
    }
}
