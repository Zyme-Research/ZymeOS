//! The Network page's Pull server section ([169], Linux only, as the page
//! is): one URL field, where Files' Pull fetches from, with Reset and Test.
//!
//! The field is saved on Enter and when it loses focus, to `settings.json`'s
//! `"pull"` area (`zyme_settings::pull`), read afresh so a hand edit isn't
//! lost; the default saves as nothing. Files reads it as each pull starts.
//! **Test** reads the server's list from what's in the field, saved or not,
//! as Files' Pull does (`zyme_io::pull`), on a thread of its own, and says
//! how many pictures it found or why it couldn't, in plain words.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::ComponentHandle;
use zyme_settings::Store;
use zyme_settings::pull::{DEFAULT, check, server_in, set_server};

use crate::App;

/// How long a Test waits for the server.
pub const TEST_TIMEOUT: Duration = Duration::from_secs(10);

/// What the section shows.
#[derive(Debug)]
pub struct Page {
    store: Option<Store>,
    /// The server as saved: what the field shows.
    pub server: String,
    /// Under the field: a test's result, a save that failed, what's wrong
    /// with what was typed; "" for nothing.
    pub status: String,
    /// A test is on its way: another isn't started.
    pub testing: bool,
}

impl Page {
    /// The server as stored (the default with no store, or one that can't
    /// be read).
    pub fn new(store: Option<Store>) -> Page {
        let server = server_in(store.as_ref());
        Page { store, server, status: String::new(), testing: false }
    }

    /// Saves what's in the field; "" is the default. An address that isn't
    /// one is said and not saved. Returns whether the saved server changed.
    pub fn save(&mut self, text: &str) -> bool {
        let url = if text.trim().is_empty() {
            DEFAULT.to_owned()
        } else {
            match check(text) {
                Ok(url) => url,
                Err(why) => {
                    self.status = why;
                    return false;
                }
            }
        };
        if url == self.server {
            return false;
        }
        if let Some(store) = &self.store
            && let Err(err) = store.change(|settings| set_server(settings, &url))
        {
            self.status = format!("Couldn't save the server: {err}");
            return false;
        }
        self.server = url;
        self.status = "Saved: Files' next Pull fetches from here.".to_owned();
        true
    }

    /// Reset: the default server back.
    pub fn reset(&mut self) {
        if self.save("") {
            self.status = "Back to the default server.".to_owned();
        } else if self.server == DEFAULT {
            self.status.clear();
        }
    }

    /// Test: the address to read, unless what's typed isn't one (said) or
    /// a test is on its way.
    pub fn test(&mut self, text: &str) -> Option<String> {
        if self.testing {
            return None;
        }
        let url = if text.trim().is_empty() { Ok(DEFAULT.to_owned()) } else { check(text) };
        match url {
            Ok(url) => {
                self.testing = true;
                self.status = "Testing…".to_owned();
                Some(url)
            }
            Err(why) => {
                self.status = why;
                None
            }
        }
    }

    /// A test's result: how many pictures, or why not.
    pub fn tested(&mut self, result: Result<usize, String>) {
        self.testing = false;
        self.status = match result {
            Ok(0) => "Reached the server, but it lists no pictures.".to_owned(),
            Ok(1) => "Found 1 picture.".to_owned(),
            Ok(n) => format!("Found {n} pictures."),
            Err(why) => why,
        };
    }
}

/// Reads `url`'s list as Files' Pull does: how many pictures it has, or why
/// it couldn't be read, in plain words. Blocks: run it off the UI thread.
pub fn count(url: &str, timeout: Duration) -> Result<usize, String> {
    let agent = zyme_io::pull::agent(timeout);
    zyme_io::pull::list(&agent, &zyme_io::pull::base(url)).map(|entries| entries.len()).map_err(|err| plain(&err))
}

/// ureq's error, as a line for the page.
fn plain(err: &str) -> String {
    let lower = err.to_lowercase();
    let why = if lower.contains("connection refused") {
        "the server refused the connection"
    } else if lower.contains("timeout") || lower.contains("timed out") {
        "the server didn't answer in time"
    } else if lower.contains("dns") || lower.contains("resolve") || lower.contains("lookup") {
        "no server has that name"
    } else if lower.contains("status code 404") || lower.contains("404") {
        "nothing is at that address (404)"
    } else if lower.contains("status code") {
        "the server said no"
    } else if lower.contains("certificate") || lower.contains("tls") {
        "the server's certificate isn't trusted"
    } else {
        return format!("Couldn't read the server: {err}");
    };
    format!("Couldn't read the server: {why}.")
}

/// Puts the section's state into the window.
pub fn show(app: &App, page: &Page) {
    app.set_pull_server(page.server.as_str().into());
    app.set_pull_status(page.status.as_str().into());
    app.set_pull_testing(page.testing);
}

/// Wires the section's callbacks to `page`. A test runs `count` on a thread
/// of its own and hands back through `pull-tested`.
pub fn attach(app: &App, page: Rc<RefCell<Page>>) {
    show(app, &page.borrow());
    app.on_pull_server_accepted({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        move |text| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            page.save(&text);
            show(&app, &page);
        }
    });
    app.on_pull_server_reset({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        move || {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            page.reset();
            show(&app, &page);
        }
    });
    app.on_pull_server_test({
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        move |text| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            let url = page.test(&text);
            show(&app, &page);
            let Some(url) = url else { return };
            let weak = app.as_weak();
            std::thread::spawn(move || {
                let result = count(&url, TEST_TIMEOUT);
                let (found, why) = match result {
                    Ok(n) => (i32::try_from(n).unwrap_or(i32::MAX), String::new()),
                    Err(why) => (-1, why),
                };
                let _ = weak.upgrade_in_event_loop(move |app| app.invoke_pull_tested(found, why.into()));
            });
        }
    });
    app.on_pull_tested({
        let weak = app.as_weak();
        move |found, why| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            page.tested(usize::try_from(found).map_err(|_| why.to_string()));
            show(&app, &page);
        }
    });
}
