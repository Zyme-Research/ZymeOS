//! Pulling pictures from the server into the open folder, by hand
//! (`decisions-log.md`, 22 October 2026; `apps/files.md`).
//!
//! The server is at the address saved in Settings ▸ Network
//! (`settings.json`'s `pull.server`, read as each pull starts), [`SERVER`]
//! until one is, read through `zyme_io::pull` (which Settings' Test reads it
//! with too). A **flat** server is one folder of images: a pull reads its
//! `index.json` if it has one and its listing otherwise, and picks that many
//! images at random ([`pick`]). A **sharded** one has a `pool.json` naming
//! folders of images by their first two characters ([505]): a pull draws
//! shards at random and takes a few pictures from each until it has enough
//! ([`pick_sharded`]), reading no more shard lists than that. Either way only
//! names that aren't anywhere in the folder or its subfolders are taken
//! (matched without regard to case: no hashes), and each is downloaded into
//! the folder's top level under its server name, beside its place and
//! renamed in, so the folder never holds half a picture. Nothing is
//! remembered: a picture you delete can come back on a later pull.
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
use zyme_io::pull::{Server, base, get, is_picture, percent_encode, read, shard};

/// The server until another is saved in Settings: the public image
/// server's favourites folder.
pub const SERVER: &str = zyme_settings::pull::DEFAULT;

/// How many a pull asks for at first, and the fewest it takes. There is no
/// most (#428): a count past what the server has pulls what it has.
pub const DEFAULT_COUNT: u32 = 50;
pub const MIN_COUNT: u32 = 1;

/// A sharded pull takes at most a count's eighth from any one shard, so even a
/// small pull comes from several corners of the pool, and a large one reads
/// only about eight shard lists (about 1,600 names each in the public pool).
const SPREAD: usize = 8;

/// No single image larger than this is fetched.
const MAX_IMAGE: u64 = 64 << 20;

/// A pull stops when the disk under the folder has less than this free, so it
/// never fills it.
const FREE_MARGIN: u64 = 1 << 30;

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
    run_keeping_free(server, dir, count, FREE_MARGIN, cancel, say);
}

/// [`run`], stopping once the disk has less than `margin` bytes free.
fn run_keeping_free(
    server: &str,
    dir: &Path,
    count: usize,
    margin: u64,
    cancel: &AtomicBool,
    say: &mut impl FnMut(Event),
) {
    let cancelled = pull(server, dir, count, margin, cancel, say);
    say(Event::Finished { cancelled });
}

fn pull(server: &str, dir: &Path, count: usize, margin: u64, cancel: &AtomicBool, say: &mut impl FnMut(Event)) -> bool {
    let base = base(server);
    let agent = zyme_io::pull::agent(Duration::from_secs(60));
    let server = match read(&agent, &base) {
        Ok(server) => server,
        Err(err) => {
            say(Event::Failed(err));
            return false;
        }
    };
    let present = present_names(dir);
    let mut rng = fastrand::Rng::new();
    // Each picture with the folder on the server it's in.
    let (wanted, new): (Vec<(String, Entry)>, usize) = match server {
        Server::Flat(listing) => {
            let (wanted, new) = pick(listing, &present, count, &mut rng);
            (wanted.into_iter().map(|entry| (base.clone(), entry)).collect(), new)
        }
        Server::Sharded(pool) => {
            let picked = pick_sharded(pool.shards, &present, count, &mut rng, &mut |name| {
                if cancel.load(Ordering::Relaxed) { None } else { Some(shard(&agent, &base, name)) }
            });
            if let Some(err) = picked.failed {
                say(Event::Failed(err));
                if picked.wanted.is_empty() {
                    return cancel.load(Ordering::Relaxed);
                }
            }
            let wanted = picked.wanted.into_iter().map(|(name, entry)| (format!("{base}{name}/"), entry)).collect();
            (wanted, picked.new)
        }
    };
    say(Event::Started { wanted: wanted.len(), new });
    for (folder, entry) in wanted {
        if cancel.load(Ordering::Relaxed) {
            return true;
        }
        if crate::browser::disk_free(dir).is_some_and(|free| free < margin) {
            say(Event::Failed(format!(
                "Stopped: less than {} free on this disk. Free some space and pull again.",
                size_words(margin)
            )));
            return false;
        }
        let to = dir.join(&entry.file);
        // Arrived some other way while the pull ran: left as it is.
        if to.exists() {
            continue;
        }
        let url = format!("{folder}{}", percent_encode(&entry.file));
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

/// What [`pick_sharded`] took: each picture with its shard, how many new
/// names the shards it read held, and why it stopped reading, if a shard
/// couldn't be read.
#[derive(Debug, Default, PartialEq)]
pub struct Sharded {
    pub wanted: Vec<(String, Entry)>,
    pub new: usize,
    pub failed: Option<String>,
}

/// `count` new pictures from a sharded server, at random across the pool:
/// shards are drawn in a random order and each gives at most a [`SPREAD`]th
/// of the count, picked at random from its names not in `present`, until
/// the count is met or the shards run out. `read` fetches one shard's list,
/// and only while more pictures are wanted; `None` from it (a cancel) stops
/// the reading, and so does the first shard it can't read, keeping what was
/// taken. `new` counts every new name in the shards read, so it is short of
/// `count` only when the whole pool was.
pub fn pick_sharded(
    mut shards: Vec<String>,
    present: &HashSet<String>,
    count: usize,
    rng: &mut fastrand::Rng,
    read: &mut impl FnMut(&str) -> Option<Result<Vec<Entry>, String>>,
) -> Sharded {
    let per = count.div_ceil(SPREAD).max(1);
    let mut picked = Sharded::default();
    let mut seen = HashSet::new();
    rng.shuffle(&mut shards);
    for name in shards {
        if picked.wanted.len() >= count {
            break;
        }
        let listing = match read(&name) {
            None => break,
            Some(Ok(listing)) => listing,
            Some(Err(err)) => {
                picked.failed = Some(err);
                break;
            }
        };
        let (taken, new) = pick(listing, present, per.min(count - picked.wanted.len()), rng);
        picked.new += new;
        let taken = taken.into_iter().filter(|entry| seen.insert(entry.file.to_lowercase()));
        picked.wanted.extend(taken.map(|entry| (name.clone(), entry)));
    }
    picked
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

/// A byte count as GB or MB, for the line that says why a pull stopped.
fn size_words(bytes: u64) -> String {
    if bytes >= 1 << 30 { format!("{} GB", bytes >> 30) } else { format!("{} MB", bytes >> 20) }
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
    let result = download(agent, url, &name, &staging, cancel).and_then(|()| {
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

fn download(agent: &ureq::Agent, url: &str, name: &str, staging: &Path, cancel: &AtomicBool) -> Result<(), Fetch> {
    let mut response = get(agent, url).map_err(|e| Fetch::Failed(zyme_io::pull::plain(&e)))?;
    let mut reader = response.body_mut().as_reader();
    let mut file = fs::File::create(staging)?;
    let mut buffer = vec![0; 64 << 10];
    let mut total: u64 = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Fetch::Cancelled);
        }
        let mut read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        if total == 0 {
            // A short first read still has to hold a signature (WebP's is 12 bytes).
            while read < 16 {
                match reader.read(&mut buffer[read..16])? {
                    0 => break,
                    more => read += more,
                }
            }
        }
        // The first bytes have to be the picture its name says.
        if total == 0 && !is_picture(name, &buffer[..read]) {
            return Err(Fetch::Failed("not a picture".to_owned()));
        }
        total += read as u64;
        if total > MAX_IMAGE {
            return Err(Fetch::Failed(format!("larger than {} MB", MAX_IMAGE >> 20)));
        }
        file.write_all(&buffer[..read])?;
    }
    if total == 0 {
        return Err(Fetch::Failed("not a picture".to_owned()));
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
    use std::sync::{Arc, Mutex};
    use zyme_io::pull::{percent_decode, percent_encode};

    /// What the server holds under `name`: its format's signature, then the
    /// name over and over, so each file is a picture to the pull and its own.
    pub fn picture_bytes(name: &str) -> Vec<u8> {
        let mut bytes: Vec<u8> = match name.rsplit('.').next().unwrap_or("") {
            "png" => vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
            "webp" => b"RIFF\x10\0\0\0WEBPVP8 ".to_vec(),
            _ => vec![0xFF, 0xD8, 0xFF, 0xE0],
        };
        bytes.extend(name.as_bytes().repeat(100));
        bytes
    }

    /// A local HTTP folder: a Python-style directory listing of `files`, and
    /// each file's bytes ([`picture_bytes`]). No `index.json`. Returns its
    /// address.
    pub fn serve(files: &[&str]) -> String {
        serve_bytes(files.iter().map(|name| ((*name).to_owned(), picture_bytes(name))).collect())
    }

    /// [`serve`] with the bytes of each file given.
    pub fn serve_bytes(files: BTreeMap<String, Vec<u8>>) -> String {
        let (address, _) = listen(move |name| {
            if name.is_empty() {
                let links: String = files
                    .keys()
                    .map(|name| format!("<li><a href=\"{}\">{name}</a></li>\n", percent_encode(name)))
                    .collect();
                Some(
                    format!("<html><body><ul><li><a href=\"../\">..</a></li>\n{links}</ul></body></html>").into_bytes(),
                )
            } else {
                files.get(name).cloned()
            }
        });
        address
    }

    /// A local sharded server: a `pool.json` naming `shards`, each shard's
    /// `index.json` and its files' bytes, and no listing. Returns its address
    /// and every path asked of it, in order, below the address.
    pub fn serve_sharded(shards: &[(&str, &[&str])]) -> (String, Arc<Mutex<Vec<String>>>) {
        let count: usize = shards.iter().map(|(_, files)| files.len()).sum();
        let names: Vec<&str> = shards.iter().map(|(name, _)| *name).collect();
        let mut paths: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        paths.insert(
            "pool.json".to_owned(),
            serde_json::json!({"v": 1, "count": count, "shards": names}).to_string().into_bytes(),
        );
        for (shard, files) in shards {
            paths.insert(format!("{shard}/index.json"), serde_json::json!({"images": files}).to_string().into_bytes());
            for file in *files {
                paths.insert(format!("{shard}/{file}"), picture_bytes(file));
            }
        }
        listen(move |path| paths.get(path).cloned())
    }

    /// Serves `/pictures/` on 127.0.0.1, answering each path below it (decoded,
    /// empty for the folder itself) with `route`'s bytes, or a 404.
    fn listen(route: impl Fn(&str) -> Option<Vec<u8>> + Send + 'static) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = format!("http://{}/pictures/", listener.local_addr().expect("address"));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&asked);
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
                let name = path.strip_prefix("/pictures/").map(percent_decode);
                if let (Some(name), Ok(mut log)) = (&name, log.lock()) {
                    log.push(name.clone());
                }
                let (status, body) = match name.as_deref().and_then(&route) {
                    Some(bytes) => ("200 OK", bytes),
                    None => ("404 Not Found", b"not found".to_vec()),
                };
                let mut stream = &stream;
                let _ =
                    write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(&body);
            }
        });
        (address, asked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use test_server::{serve, serve_bytes, serve_sharded};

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
        assert_eq!(fs::read(dir.join(&landed[0].file)).expect("landed"), test_server::picture_bytes(&landed[0].file));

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

    fn landed(events: &[Event]) -> Vec<&Landed> {
        events.iter().filter_map(|event| if let Event::Landed(landed) = event { Some(landed) } else { None }).collect()
    }

    /// 16 shards of 10, named as the pool's are: the shard, then a number.
    fn pool_files() -> Vec<(String, Vec<String>)> {
        (0..16)
            .map(|i| {
                let shard = format!("{i:x}0");
                let files = (0..10).map(|n| format!("{shard}{n:02}.jpg")).collect();
                (shard, files)
            })
            .collect()
    }

    /// `name`'s list in `pool`, as `pick_sharded`'s reader gives it.
    fn listed(pool: &[(String, Vec<String>)], name: &str) -> Option<Result<Vec<Entry>, String>> {
        let (_, files) = pool.iter().find(|(shard, _)| shard == name)?;
        Some(Ok(files.iter().map(|file| Entry { file: file.clone() }).collect()))
    }

    #[test]
    fn a_sharded_pick_is_spread_and_reads_only_what_it_needs() {
        let pool = pool_files();
        let shards: Vec<String> = pool.iter().map(|(shard, _)| shard.clone()).collect();
        let mut read = Vec::new();
        let picked = pick_sharded(shards.clone(), &HashSet::new(), 16, &mut fastrand::Rng::with_seed(1), &mut |name| {
            read.push(name.to_owned());
            listed(&pool, name)
        });
        assert_eq!(picked.wanted.len(), 16);
        assert_eq!(picked.failed, None);
        assert_eq!(read.len(), 8, "two from each of eight shards, no more lists read: {read:?}");
        assert_ne!(read, shards[..8], "the shards in a random order");
        assert!(picked.wanted.iter().all(|(shard, entry)| entry.file.starts_with(shard.as_str())));
        assert_eq!(picked.new, 80, "every new name in the shards read");

        // One picture reads one shard; a pool nearly all here gives what's left.
        let mut reads = 0;
        let one = pick_sharded(shards.clone(), &HashSet::new(), 1, &mut fastrand::Rng::with_seed(2), &mut |name| {
            reads += 1;
            listed(&pool, name)
        });
        assert_eq!((one.wanted.len(), reads), (1, 1));
        let present: HashSet<String> = pool.iter().flat_map(|(_, files)| files.iter().skip(1).cloned()).collect();
        let rest = pick_sharded(shards.clone(), &present, 50, &mut fastrand::Rng::with_seed(3), &mut |name| {
            listed(&pool, name)
        });
        assert_eq!((rest.wanted.len(), rest.new), (16, 16), "the shards ran out");

        // A shard that can't be read stops the reading, keeping what was taken.
        let mut calls = 0;
        let broken = pick_sharded(shards, &HashSet::new(), 16, &mut fastrand::Rng::with_seed(4), &mut |name| {
            calls += 1;
            if calls == 3 {
                return Some(Err("no".to_owned()));
            }
            listed(&pool, name)
        });
        assert_eq!((broken.wanted.len(), broken.failed.as_deref()), (4, Some("no")));
    }

    #[test]
    fn pulls_from_a_sharded_server_into_the_top_of_the_folder() {
        let pool = pool_files();
        let shards: Vec<(&str, Vec<&str>)> =
            pool.iter().map(|(shard, files)| (shard.as_str(), files.iter().map(String::as_str).collect())).collect();
        let shards: Vec<(&str, &[&str])> = shards.iter().map(|(shard, files)| (*shard, files.as_slice())).collect();
        let (server, asked) = serve_sharded(&shards);
        let dir = scratch("sharded");
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();
        run(&server, &dir, 8, &cancel, &mut |event| events.push(event));
        assert!(matches!(events.first(), Some(Event::Started { wanted: 8, new: 80 })), "{events:?}");
        assert_eq!(events.last(), Some(&Event::Finished { cancelled: false }));
        let arrived = landed(&events);
        assert_eq!(arrived.len(), 8);
        assert_eq!(pictures(&dir).len(), 8, "flat in the folder");
        for landed in &arrived {
            let shard = &landed.file[..2];
            assert_eq!(landed.url, format!("{server}{shard}/{}", landed.file), "the URL has the shard");
            assert_eq!(fs::read(dir.join(&landed.file)).expect("landed"), test_server::picture_bytes(&landed.file));
        }
        let lists: Vec<String> =
            asked.lock().expect("log").iter().filter(|path| path.ends_with("index.json")).cloned().collect();
        assert_eq!(lists.len(), 8, "one shard list per picture's shard, never the whole pool: {lists:?}");
        assert_eq!(asked.lock().expect("log").first().map(String::as_str), Some("pool.json"));

        // A second pull takes none of those again.
        let before = present_names(&dir);
        let mut again = Vec::new();
        run(&server, &dir, 200, &cancel, &mut |event| again.push(event));
        assert!(matches!(again.first(), Some(Event::Started { wanted: 152, new: 152 })), "{again:?}");
        assert!(landed(&again).iter().all(|landed| !before.contains(&landed.file.to_lowercase())));
        assert_eq!(pictures(&dir).len(), 160);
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
    fn bytes_that_are_not_the_picture_named_are_not_kept() {
        let server = serve_bytes(BTreeMap::from([
            ("good.jpg".to_owned(), test_server::picture_bytes("good.jpg")),
            ("page.jpg".to_owned(), b"<html>a login page</html>".repeat(50)),
            ("wrong.png".to_owned(), test_server::picture_bytes("wrong.jpg")),
            ("empty.webp".to_owned(), Vec::new()),
        ]));
        let dir = scratch("notpicture");
        let mut events = Vec::new();
        run(&server, &dir, 10, &AtomicBool::new(false), &mut |event| events.push(event));
        let failed: Vec<&Event> = events.iter().filter(|event| matches!(event, Event::Failed(_))).collect();
        assert_eq!(failed.len(), 3, "{events:?}");
        assert!(failed.iter().all(|event| matches!(event, Event::Failed(why) if why.ends_with("not a picture"))));
        let all: Vec<String> = fs::read_dir(&dir)
            .expect("read")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(all, ["good.jpg"], "nothing left behind, not even a .part");
    }

    #[test]
    fn a_pull_stops_when_the_disk_is_short_of_its_margin() {
        let server = serve(&["a.jpg", "b.jpg"]);
        let dir = scratch("disk");
        let mut events = Vec::new();
        run_keeping_free(&server, &dir, 2, u64::MAX, &AtomicBool::new(false), &mut |event| events.push(event));
        let said =
            events.iter().any(|event| matches!(event, Event::Failed(why) if why.starts_with("Stopped: less than")));
        let landed_any = !pictures(&dir).is_empty();
        let _ = fs::remove_dir_all(&dir);
        assert!(said, "{events:?}");
        assert!(!landed_any, "nothing taken once the disk is short");
        assert_eq!(events.last(), Some(&Event::Finished { cancelled: false }));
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
