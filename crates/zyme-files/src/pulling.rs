//! Pull, in the inspector: pictures from the server into the open folder,
//! by hand, as the library's header did (`decisions-log.md`, 22 and 23
//! October 2026). The fetching is `crate::pull`, on a thread of its
//! own; this is what the window keeps of it.
//!
//! With nothing selected in any folder (never the trash or a tag view), the
//! inspector offers a number (50 at first, any whole number from 1 up, #428) and **pull** (#106,
//! 3 November 2026: it was only your own folders, under home and outside
//! hidden ones). A folder you can't write to says so in the bottom bar. A
//! hidden folder (any part of its path starting with `.`, as `~/.config`)
//! asks first, in the bottom bar as the trash's deletes do, since pictures
//! would land among settings there; asked every time, as those are. One
//! pull runs at a time,
//! into the folder it started on whatever the panes show since: the
//! inspector then says "into <folder>". Each picture that lands has its
//! server URL recorded in its folder's `.zyme-library.json` (through the
//! window's [`Tagged`], so the tags read there stay current) and shows at
//! once in any pane on that folder. Cancel keeps what arrived. Never while
//! picking or saving: those windows have no way to start one ([`Pull::send`]
//! stays `None`).

use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::pull;
use futures_channel::mpsc::UnboundedSender;
use zyme_filing::tags::Fetched;

use crate::tagged::Tagged;
use crate::{App, Ask, Browser};

/// A pull under way: one at a time, into the folder it started on.
struct Running {
    dir: PathBuf,
    /// How many were asked for.
    asked: usize,
    /// How many it will fetch, once the server's been read.
    wanted: Option<usize>,
    /// How many new pictures the server had to pick from.
    new: usize,
    landed: usize,
    failed: usize,
    /// Set by Cancel; the thread stops at the next chance.
    cancel: Arc<AtomicBool>,
}

/// How a finished pull went, kept with the folder it went into.
struct Note {
    dir: PathBuf,
    text: String,
    /// Something failed: said in the alarm hue.
    alarm: bool,
}

pub struct Pull {
    /// Where the server's address is read from as each pull starts:
    /// `settings.json`'s `pull.server` (`zyme_settings::pull`), its default
    /// `pull::SERVER` with no store. Another file in tests.
    pub settings: Option<zyme_settings::Store>,
    /// How many it asks for, as last pressed.
    pub count: u32,
    running: Option<Running>,
    note: Option<Note>,
    /// Where the pull's thread reports, to the UI thread. `None` while
    /// picking or saving, which never pull.
    pub send: Option<UnboundedSender<pull::Event>>,
}

impl Pull {
    pub fn new() -> Self {
        Pull {
            settings: zyme_settings::Store::open(),
            count: pull::DEFAULT_COUNT,
            running: None,
            note: None,
            send: None,
        }
    }

    /// Whether `pane` is somewhere a pull can go: a folder, any folder.
    /// Whether it can be written to is found out at the button.
    pub fn can_pull(&self, pane: &Browser) -> bool {
        self.send.is_some() && pane.picking.is_none() && pane.in_folder()
    }

    /// The pull button: `typed` random pictures from the server that aren't
    /// anywhere in `pane`'s folder yet, into its top level. One at a time.
    /// In a hidden folder it asks first (`Ask::Pull`); `anyway` is the
    /// answer.
    pub fn start(&mut self, pane: &mut Browser, typed: &str, anyway: bool) {
        let Some(send) = self.send.clone() else { return };
        if !self.can_pull(pane) {
            pane.error = "pull goes into a folder".to_owned();
            return;
        }
        if self.running.is_some() {
            return;
        }
        let Some(count) = parse_count(typed) else {
            pane.error = format!("pull takes a whole number from {} up", pull::MIN_COUNT);
            return;
        };
        self.count = count;
        if !writable(&pane.dir) {
            pane.error = format!("can't pull into {}: permission denied", label(&pane.dir));
            return;
        }
        if hidden(&pane.dir) && !anyway {
            pane.asking = Some(Ask::Pull(self.count));
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let dir = pane.dir.clone();
        self.running = Some(Running {
            dir: dir.clone(),
            asked: self.count as usize,
            wanted: None,
            new: 0,
            landed: 0,
            failed: 0,
            cancel: Arc::clone(&cancel),
        });
        self.note = None;
        // Read now, so a server changed in Settings is the next pull's.
        let server = self
            .settings
            .as_ref()
            .map_or_else(|| pull::SERVER.to_owned(), |store| zyme_settings::pull::server_in(Some(store)));
        let count = self.count as usize;
        std::thread::spawn(move || {
            pull::run(&server, &dir, count, &cancel, &mut |event| {
                let _ = send.unbounded_send(event);
            });
        });
    }

    /// Cancel: the pull stops at the next chance and keeps what arrived.
    pub fn cancel(&self) {
        if let Some(running) = &self.running {
            running.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Whether a pull is under way.
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// What the pull's thread reported, counted. A picture that landed has
    /// where it came from recorded in its folder, read fresh so nothing
    /// written since is lost; it says the folder, for the panes on it to
    /// read again. A failure is said on stderr and returned, for the bottom
    /// bar.
    pub fn event(&mut self, event: pull::Event, tagged: &RefCell<Tagged>) -> Result<Option<PathBuf>, String> {
        let Some(running) = self.running.as_mut() else { return Ok(None) };
        match event {
            pull::Event::Started { wanted, new } => {
                running.wanted = Some(wanted);
                running.new = new;
                Ok(None)
            }
            pull::Event::Landed(landed) => {
                running.landed += 1;
                let dir = landed.dir;
                let mut tagged = tagged.borrow_mut();
                let recorded = tagged.fresh(&dir).and_then(|folder| {
                    folder.fetched.insert(landed.file.clone(), Fetched { url: landed.url, name: landed.file });
                    folder.save(&dir).map_err(|err| {
                        format!("can't record where the pulled pictures came from in {}: {err}", dir.display())
                    })
                });
                tagged.saved(&dir);
                recorded.map(|()| Some(dir))
            }
            pull::Event::Failed(err) => {
                running.failed += 1;
                eprintln!("zyme-files: pull: {err}");
                Err(format!("pull: {err}"))
            }
            pull::Event::Finished { cancelled } => {
                let alarm = running.failed > 0 || running.wanted.is_none();
                self.note = Some(Note { dir: running.dir.clone(), text: summary(running, cancelled), alarm });
                self.running = None;
                Ok(None)
            }
        }
    }

    /// The inspector's pull line, for `pane`: the progress while a pull
    /// runs (naming its folder when the pane is elsewhere), else how the
    /// last one into the pane's folder went. And whether it's in the alarm
    /// hue.
    pub fn status(&self, pane: &Browser) -> (String, bool) {
        let here = |dir: &Path| pane.in_folder() && pane.dir == dir;
        if let Some(running) = &self.running {
            let into = if here(&running.dir) { String::new() } else { format!(" into {}", label(&running.dir)) };
            let text = match running.wanted {
                _ if running.cancel.load(Ordering::Relaxed) => "Cancelling…".to_owned(),
                None => format!("Reading the server{into}…"),
                Some(wanted) => {
                    format!("Pulling {} of {wanted}{into}", (running.landed + running.failed + 1).min(wanted))
                }
            };
            return (text, running.failed > 0);
        }
        match &self.note {
            Some(note) if here(&note.dir) => (note.text.clone(), note.alarm),
            _ => (String::new(), false),
        }
    }

    /// Pushes the inspector's pull section, for the active pane `pane`:
    /// offered with nothing selected in a folder, and shown wherever the
    /// panes are while a pull runs.
    pub fn present(&self, app: &App, pane: &Browser) {
        let offered = pane.selection.is_empty() && self.can_pull(pane);
        let (status, alarm) = self.status(pane);
        app.set_info_pull(offered || self.running());
        app.set_info_pulling(self.running());
        app.set_info_pull_status(status.into());
        app.set_info_pull_alarm(alarm);
    }
}

/// The count typed into the inspector: a whole number, brought up to
/// [`pull::MIN_COUNT`]; one too long for any count saturates, since the
/// pull takes what the server has anyway. `None` when it isn't a number.
fn parse_count(typed: &str) -> Option<u32> {
    use std::num::IntErrorKind;
    let count = match typed.trim().parse::<i64>() {
        Ok(count) => count,
        Err(err) if *err.kind() == IntErrorKind::PosOverflow => i64::MAX,
        Err(err) if *err.kind() == IntErrorKind::NegOverflow => i64::MIN,
        Err(_) => return None,
    };
    Some(count.clamp(pull::MIN_COUNT.into(), u32::MAX.into()) as u32)
}

/// Whether pictures can be written into `dir`: found out by making a
/// hidden file there and removing it, which asks the system itself (owner,
/// group, ACLs, a read-only disk) the same way on every platform.
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".zyme-pull-{}", std::process::id()));
    match fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(err) => err.kind() == io::ErrorKind::AlreadyExists,
    }
}

/// Whether `dir` is a hidden folder or inside one: any part of its path
/// starting with `.`, as `~/.config` and `~/.local` do.
pub fn hidden(dir: &Path) -> bool {
    dir.components().any(|part| matches!(part, Component::Normal(name) if name.to_string_lossy().starts_with('.')))
}

/// A folder as the pull line names it: its own name.
pub fn label(dir: &Path) -> String {
    dir.file_name().map_or_else(|| dir.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// How a finished pull went, in a line: "Pulled 20", or what it fell short
/// by and why. The library's words.
fn summary(running: &Running, cancelled: bool) -> String {
    let landed = running.landed;
    let mut note = match running.wanted {
        None => "Couldn't read the server".to_owned(),
        Some(_) if cancelled => format!("Cancelled: pulled {landed} of {}", running.asked),
        Some(0) => "Nothing new on the server".to_owned(),
        Some(_) if running.new < running.asked => {
            let only =
                if running.new == 1 { "only 1 was new".to_owned() } else { format!("only {} were new", running.new) };
            format!("Pulled {landed} of {}: {only}", running.asked)
        }
        Some(_) if landed < running.asked => format!("Pulled {landed} of {}", running.asked),
        Some(_) => format!("Pulled {landed}"),
    };
    if running.failed > 0 {
        note += &format!(" · {} failed", running.failed);
    }
    note
}
