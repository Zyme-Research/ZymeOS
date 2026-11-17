//! Pulling pictures from the server into the open folder, by hand
//! (`decisions-log.md`, 22 October 2026; `apps/files.md`).
//!
//! The server is one big flat folder of images, served with a directory
//! listing and nothing else, at the address saved in Settings ▸ Network
//! (`settings.json`'s `pull.server`, read as each pull starts), [`SERVER`]
//! until one is. A pull reads its `index.json` if it has one and its listing
//! otherwise (`zyme_io::pull`, which Settings' Test reads it with too), picks that
//! many images at random whose file names aren't anywhere in the folder or
//! its subfolders (matched without regard to case: no hashes), and downloads
//! them into the folder's top level, each beside its place and renamed in, so
//! the folder never holds half a picture. Nothing is remembered: a picture
//! you delete can come back on a later pull.
//!
//! A pull runs on a thread of its own and reports [`Event`]s; the UI thread
//! records each landed picture's provenance (`tags::Fetched`). A cancel is
//! seen between downloads and inside one, and keeps what arrived.
//!
//! Adapted from the retired Pool's sync (`zyme-pool`, `sync.rs`). Moved here
//! from the library as it merges into Files (`decisions-log.md`,
//! 2026-10-23): Files pulls from its inspector.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub use zyme_io::pull::Entry;
use zyme_io::pull::{base, list, percent_encode};

/// The server until another is saved in Settings: for now the recursion
/// server's favourites folder, standing in for the VPS.
pub const SERVER: &str = zyme_settings::pull::DEFAULT;

/// How many a pull asks for at first, and the fewest it takes. There is no
/// most (#428): a count past what the server has pulls what it has.
pub const DEFAULT_COUNT: u32 = 50;
pub const MIN_COUNT: u32 = 1;

/// No single image larger than this is fetched.
const MAX_IMAGE: u64 = 64 << 20;

/// What a running pull reports, in order: `Started` once the server is read,
/// a `Landed` or `Failed` per image, then `Finished`, always last.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// `wanted` will be fetched, of `new` the server has that aren't here.
    Started {
        wanted: usize,
        new: usize,
    },
    Landed(Landed),
    /// The server couldn't be read, or one image couldn't be fetched.
    Failed(String),
    Finished {
        cancelled: bool,
    },
}

/// One picture now in the folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Landed {
    pub dir: PathBuf,
    /// Its name here and on the server: the same.
    pub file: String,
    pub url: String,
}

/// Pulls up to `count` new images from `server` into `dir`, reporting to
/// `say`. Stops early, keeping what arrived, once `cancel` is set.
pub fn run(server: &str, dir: &Path, count: usize, cancel: &AtomicBool, say: &mut impl FnMut(Event)) {
    let cancelled = pull(server, dir, count, cancel, say);
    say(Event::Finished { cancelled });
}

fn pull(server: &str, dir: &Path, count: usize, cancel: &AtomicBool, say: &mut impl FnMut(Event)) -> bool {
    let base = base(server);
    let agent = zyme_io::pull::agent(Duration::from_secs(60));
    let listing = match list(&agent, &base) {
        Ok(listing) => listing,
        Err(err) => {
            say(Event::Failed(err));
            return false;
        }
    };
    let present = present_names(dir);
    let (wanted, new) = pick(listing, &present, count, &mut fastrand::Rng::new());
    say(Event::Started { wanted: wanted.len(), new });
    for entry in wanted {
        if cancel.load(Ordering::Relaxed) {
            return true;
        }
        let to = dir.join(&entry.file);
        // Arrived some other way while the pull ran: left as it is.
        if to.exists() {
            continue;
        }
        let url = format!("{base}{}", percent_encode(&entry.file));
        match fetch(&agent, &url, &to, cancel) {
            Ok(()) => say(Event::Landed(Landed { dir: dir.to_owned(), file: entry.file, url })),
            Err(Fetch::Cancelled) => return true,
            Err(Fetch::Failed(err)) => say(Event::Failed(format!("{}: {err}", entry.file))),
        }
    }
    cancel.load(Ordering::Relaxed)
}

/// `count` of the server's images whose names aren't in `present`, at
/// random, and how many new ones there were to pick from. A name listed
/// twice, in any case, counts once.
pub fn pick(
    listing: Vec<Entry>,
    present: &HashSet<String>,
    count: usize,
    rng: &mut fastrand::Rng,
) -> (Vec<Entry>, usize) {
    let mut seen = HashSet::new();
    let mut new: Vec<Entry> = listing
        .into_iter()
        .filter(|entry| {
            let key = entry.file.to_lowercase();
            !present.contains(&key) && seen.insert(key)
        })
        .collect();
    let available = new.len();
    rng.shuffle(&mut new);
    new.truncate(count);
    (new, available)
}

/// Every file name in `dir` and its subfolders, lowercased, for the check
/// that a server image isn't here already. Links aren't followed, and a
/// `.zyme` bundle is one name, not a folder to go into.
pub fn present_names(dir: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(dir) = todo.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !zyme_thumbs::is_bundle(&path) {
                todo.push(path);
            } else {
                names.insert(entry.file_name().to_string_lossy().to_lowercase());
            }
        }
    }
    names
}

enum Fetch {
    Cancelled,
    Failed(String),
}

impl From<io::Error> for Fetch {
    fn from(err: io::Error) -> Self {
        Fetch::Failed(err.to_string())
    }
}

/// Downloads beside the target and renames it in, so the folder never holds
/// a half-written picture. A cancel mid-download leaves nothing behind.
fn fetch(agent: &ureq::Agent, url: &str, to: &Path, cancel: &AtomicBool) -> Result<(), Fetch> {
    let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let staging = to.with_file_name(format!(".{name}.part"));
    let result = download(agent, url, &staging, cancel).and_then(|()| {
        // Never over a picture that arrived meanwhile.
        if to.exists() {
            return Err(Fetch::Failed("already here".to_owned()));
        }
        Ok(fs::rename(&staging, to)?)
    });
    if result.is_err() {
        let _ = fs::remove_file(&staging);
    }
    result
}

fn download(agent: &ureq::Agent, url: &str, staging: &Path, cancel: &AtomicBool) -> Result<(), Fetch> {
    let mut response = agent.get(url).call().map_err(|e| Fetch::Failed(e.to_string()))?;
    let mut reader = response.body_mut().as_reader();
    let mut file = fs::File::create(staging)?;
    let mut buffer = vec![0; 64 << 10];
    let mut total: u64 = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Fetch::Cancelled);
        }
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > MAX_IMAGE {
            return Err(Fetch::Failed(format!("larger than {} MB", MAX_IMAGE >> 20)));
        }
        file.write_all(&buffer[..read])?;
    }
    file.sync_all()?;
    Ok(())
}

/// A stand-in server for tests, here and in Files' window tests: a local
/// HTTP folder. Not for anything else.
#[cfg(test)]
pub mod test_server {
    use std::collections::BTreeMap;
    use std::io::{self, BufRead, Write};
    use std::net::TcpListener;
    use zyme_io::pull::{percent_decode, percent_encode};

    /// A local HTTP folder: a Python-style directory listing of `files`, and
    /// each file's bytes. No `index.json`. Returns its address.
    pub fn serve(files: &[&str]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = format!("http://{}/pictures/", listener.local_addr().expect("address"));
        let files: BTreeMap<String, Vec<u8>> =
            files.iter().map(|name| ((*name).to_owned(), name.as_bytes().repeat(100))).collect();
        std::thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                let mut reader = io::BufReader::new(&stream);
                let mut request = String::new();
                if reader.read_line(&mut request).is_err() {
                    continue;
                }
                // The rest of the head, unread.
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let name = percent_decode(path.trim_start_matches("/pictures/"));
                let (status, body) = if path == "/pictures/" {
                    let links: String = files
                        .keys()
                        .map(|name| format!("<li><a href=\"{}\">{name}</a></li>\n", percent_encode(name)))
                        .collect();
                    (
                        "200 OK",
                        format!("<html><body><ul><li><a href=\"../\">..</a></li>\n{links}</ul></body></html>")
                            .into_bytes(),
                    )
                } else if let Some(bytes) = files.get(&name) {
                    ("200 OK", bytes.clone())
                } else {
                    ("404 Not Found", b"not found".to_vec())
                };
                let mut stream = &stream;
                let _ =
                    write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(&body);
            }
        });
        address
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_server::serve;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-pull-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    fn pictures(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("read")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn entries(names: &[&str]) -> Vec<Entry> {
        names.iter().map(|file| Entry { file: (*file).to_owned() }).collect()
    }

    #[test]
    fn a_name_anywhere_in_the_folder_in_any_case_is_present() {
        let dir = scratch("names");
        fs::create_dir_all(dir.join("sorted/deeper")).expect("subfolders");
        fs::write(dir.join("Top.JPG"), "x").expect("top");
        fs::write(dir.join("sorted/deeper/moved.png"), "x").expect("deep");
        let present = present_names(&dir);
        let (picked, new) =
            pick(entries(&["top.jpg", "MOVED.png", "fresh.webp"]), &present, 10, &mut fastrand::Rng::with_seed(1));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(new, 1);
        assert_eq!(picked, entries(&["fresh.webp"]));
    }

    #[test]
    fn the_pick_is_random_and_takes_what_there_is() {
        let names: Vec<String> = (0..100).map(|i| format!("{i:03}.jpg")).collect();
        let listing: Vec<Entry> = names.iter().map(|file| Entry { file: file.clone() }).collect();
        let present = HashSet::from(["000.jpg".to_owned()]);
        let (first, new) = pick(listing.clone(), &present, 10, &mut fastrand::Rng::with_seed(1));
        let (second, _) = pick(listing.clone(), &present, 10, &mut fastrand::Rng::with_seed(2));
        assert_eq!(new, 99);
        assert_eq!(first.len(), 10);
        assert_ne!(first, second, "a different ten each time");
        assert_ne!(first, listing[1..11], "not the first ten in name order");
        assert_eq!(first.iter().map(|entry| &entry.file).collect::<HashSet<_>>().len(), 10, "no repeats");
        assert!(!first.iter().any(|entry| entry.file == "000.jpg"));

        let (all, new) =
            pick(entries(&["a.jpg", "A.JPG", "b.jpg"]), &HashSet::new(), 50, &mut fastrand::Rng::with_seed(3));
        assert_eq!((all.len(), new), (2, 2), "fewer than asked, a name listed twice once");
    }

    #[test]
    fn pulls_new_pictures_and_skips_those_already_here() {
        let server = serve(&["one.jpg", "two.png", "three jpg.jpg", "four.webp", "five.jpg", "notes.txt"]);
        let dir = scratch("pull");
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();
        run(&server, &dir, 3, &cancel, &mut |event| events.push(event));
        assert!(matches!(events.first(), Some(Event::Started { wanted: 3, new: 5 })), "{events:?}");
        assert_eq!(events.last(), Some(&Event::Finished { cancelled: false }));
        let landed: Vec<&Landed> = events
            .iter()
            .filter_map(|event| if let Event::Landed(landed) = event { Some(landed) } else { None })
            .collect();
        assert_eq!(landed.len(), 3);
        assert_eq!(pictures(&dir).len(), 3);
        let spaced = landed.iter().find(|landed| landed.file == "three jpg.jpg");
        assert!(spaced.is_none_or(|landed| landed.url == format!("{server}three%20jpg.jpg")));
        assert_eq!(fs::read(dir.join(&landed[0].file)).expect("landed"), landed[0].file.as_bytes().repeat(100));

        // One moved into a subfolder still counts as here.
        fs::create_dir_all(dir.join("sorted")).expect("subfolder");
        fs::rename(dir.join(&landed[0].file), dir.join("sorted").join(&landed[0].file)).expect("moved");
        let mut again = Vec::new();
        run(&server, &dir, 50, &cancel, &mut |event| again.push(event));
        assert!(matches!(again.first(), Some(Event::Started { wanted: 2, new: 2 })), "only what's new: {again:?}");
        assert_eq!(pictures(&dir).len(), 4, "two more at the top, one in the subfolder");
        assert_eq!(present_names(&dir).len(), 5);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_cancel_keeps_what_arrived() {
        let server = serve(&["a.jpg", "b.jpg", "c.jpg", "d.jpg", "e.jpg", "f.jpg"]);
        let dir = scratch("cancel");
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();
        run(&server, &dir, 6, &cancel, &mut |event| {
            if matches!(event, Event::Landed(_))
                && events.iter().filter(|event| matches!(event, Event::Landed(_))).count() == 1
            {
                cancel.store(true, Ordering::Relaxed);
            }
            events.push(event);
        });
        assert_eq!(events.last(), Some(&Event::Finished { cancelled: true }));
        assert_eq!(events.iter().filter(|event| matches!(event, Event::Landed(_))).count(), 2);
        let mut left: Vec<String> = fs::read_dir(&dir)
            .expect("read")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left.len(), 2, "the two that arrived, and no half-written file: {left:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreachable_server_is_said() {
        let dir = scratch("unreachable");
        let mut events = Vec::new();
        run("http://127.0.0.1:9/", &dir, 5, &AtomicBool::new(false), &mut |event| events.push(event));
        let _ = fs::remove_dir_all(&dir);
        assert!(matches!(events.first(), Some(Event::Failed(_))), "{events:?}");
        assert_eq!(events.last(), Some(&Event::Finished { cancelled: false }));
    }

    /// The Done-when check against the real server, so it's run by hand:
    /// `cargo test -p zyme-files --lib -- --ignored real_server`.
    #[test]
    #[ignore = "uses the network and the real server"]
    fn pulls_from_the_real_server() {
        let dir = scratch("real");
        let cancel = AtomicBool::new(false);
        let landed = |events: &[Event]| events.iter().filter(|event| matches!(event, Event::Landed(_))).count();
        let mut events = Vec::new();
        run(SERVER, &dir, 20, &cancel, &mut |event| events.push(event));
        assert_eq!(landed(&events), 20, "{events:?}");
        assert_eq!(pictures(&dir).len(), 20);

        // Some moved into a subfolder, then a second pull: none of the 20 again.
        fs::create_dir_all(dir.join("kept")).expect("subfolder");
        for name in pictures(&dir).into_iter().take(5) {
            fs::rename(dir.join(&name), dir.join("kept").join(&name)).expect("moved");
        }
        let before = present_names(&dir);
        let mut again = Vec::new();
        run(SERVER, &dir, 20, &cancel, &mut |event| again.push(event));
        let names: Vec<&str> = again
            .iter()
            .filter_map(|event| if let Event::Landed(landed) = event { Some(landed.file.as_str()) } else { None })
            .collect();
        assert_eq!(names.len(), 20, "{again:?}");
        assert!(names.iter().all(|name| !before.contains(&name.to_lowercase())));

        // Cancel after 3: they stay, nothing half-written.
        let mut third = Vec::new();
        run(SERVER, &dir, 50, &cancel, &mut |event| {
            if matches!(event, Event::Landed(_)) && landed(&third) == 2 {
                cancel.store(true, Ordering::Relaxed);
            }
            third.push(event);
        });
        assert_eq!(third.last(), Some(&Event::Finished { cancelled: true }));
        assert_eq!(pictures(&dir).len(), 15 + 20 + 3);
        let _ = fs::remove_dir_all(&dir);
    }
}
