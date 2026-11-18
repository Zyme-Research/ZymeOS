//! The folder watched for pictures coming and going, as chokidar watched it
//! for the plugin: the pictures there at start aren't announced (the page
//! loads them from the snapshot), a new one is announced once its size and
//! time have held still for a look (a large file copied in comes once,
//! whole), and one gone is announced as removed. A picture replaced in
//! place isn't announced, as before.
//!
//! By looking twice or so a second rather than with inotify: one folder,
//! no subfolders, and no crate or platform code (zyme-io follows `io.json`
//! the same way, by its stamp).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::folder;

/// Everyone listening on `/api/events`: each gets every frame.
#[derive(Debug, Clone, Default)]
pub struct Hub {
    listeners: Arc<Mutex<Vec<Sender<String>>>>,
}

impl Hub {
    /// A new listener's frames.
    pub fn listen(&self) -> Receiver<String> {
        let (send, receive) = mpsc::channel();
        self.lock().push(send);
        receive
    }

    /// Sends `event` as one `data:` frame; a listener gone is dropped.
    pub fn broadcast(&self, event: &Value) {
        let frame = format!("data: {event}\n\n");
        self.lock().retain(|listener| listener.send(frame.clone()).is_ok());
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Sender<String>>> {
        self.listeners.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// A file's size and time, to tell when it has stopped changing.
type Seen = BTreeMap<String, (u64, u64)>;

fn look(folder: &Path) -> Seen {
    folder::names(folder)
        .into_iter()
        .filter_map(|name| {
            let meta = fs::metadata(folder.join(&name)).ok()?;
            Some((name, (meta.len(), folder::millis(&meta))))
        })
        .collect()
}

/// Watches `folder` every `every` on a thread of its own, for as long as the
/// process runs.
pub fn start(folder: PathBuf, every: Duration, hub: Hub) {
    let mut known: Seen = look(&folder);
    // Seen once, not yet still: announced when the next look agrees.
    let mut settling: Seen = Seen::new();
    thread::spawn(move || {
        loop {
            thread::sleep(every);
            let now = look(&folder);
            for name in known.keys().filter(|name| !now.contains_key(*name)) {
                hub.broadcast(&json!({ "type": "remove", "filename": name }));
            }
            known.retain(|name, _| now.contains_key(name));
            settling.retain(|name, _| now.contains_key(name));
            for (name, stamp) in &now {
                if known.contains_key(name) {
                    continue;
                }
                if settling.get(name) == Some(stamp) {
                    settling.remove(name);
                    known.insert(name.clone(), *stamp);
                    let mut event = folder::record(&folder, name);
                    if let Some(fields) = event.as_object_mut() {
                        fields.insert("type".to_owned(), json!("add"));
                    }
                    hub.broadcast(&event);
                } else {
                    settling.insert(name.clone(), *stamp);
                }
            }
        }
    });
}
