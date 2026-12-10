//! A player: one machine at a host's table, the host's own included. It
//! connects, says its name, and from then on turns what the host says into
//! [`Event`]s for a window to show, and sends back its picture and its
//! stars. [`View`] folds the events into what a window draws.

use std::fmt;
use std::fs;
use std::io::{self, BufReader};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use crate::deal::Picture;
use crate::link;
use crate::wire::{
    self, Blob, Frame, Keep, Limits, PlayerId, Row, Seat, Shape, Stage, ToHost, ToPlayer, Toolset, VERSION, is_png,
};

/// How long joining waits for the host to answer.
pub const CONNECT: Duration = Duration::from_secs(5);

/// What a player hears.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Who is at the table, and where the round is.
    Players {
        players: Vec<Seat>,
        round: u32,
        stage: Stage,
    },
    /// The round's five pictures, theme, toolset, which finished pictures
    /// are saved and the canvas's shape: compose starts.
    Deal {
        round: u32,
        theme: String,
        pictures: Vec<Picture>,
        seconds: u32,
        toolset: Toolset,
        keep: Keep,
        canvas: Shape,
    },
    /// The time the host says is left.
    Clock {
        round: u32,
        left: Duration,
    },
    /// Hand in what's on the canvas now ([`Player::done`]).
    TimeUp {
        round: u32,
    },
    Show(Shown),
    /// A hand-in or vote the host refused.
    Refusal(String),
    /// Every picture's stars, names revealed, and the pictures themselves,
    /// in the order of `rows`.
    Results {
        round: u32,
        rows: Vec<Row>,
        pictures: Vec<Blob>,
    },
    /// The round stopped early; the table is in the lobby.
    Ended(String),
    /// The host went away: the round is over for everyone.
    HostGone(String),
}

/// One picture on show, without its maker's name.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub round: u32,
    /// Its place in the showing, from 0, of `of`.
    pub picture: u32,
    pub of: u32,
    pub seconds: u32,
    /// Yours: no stars for it.
    pub yours: bool,
    pub png: Blob,
}

/// Why joining failed.
#[derive(Debug)]
pub enum JoinError {
    /// No host there, or it went quiet.
    Io(io::Error),
    /// The host said no: full, another version, no name.
    Refused(String),
}

impl fmt::Display for JoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JoinError::Io(e) => write!(f, "Couldn't reach the round: {e}"),
            JoinError::Refused(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for JoinError {}

impl From<io::Error> for JoinError {
    fn from(e: io::Error) -> Self {
        JoinError::Io(e)
    }
}

/// The plain message every player gets when the host goes.
pub const HOST_GONE: &str = "The host has gone, so the round is over.";

/// A seat at a host's table. Dropped, it leaves.
pub struct Player {
    you: PlayerId,
    out: Sender<Frame<ToHost>>,
    events: Receiver<Event>,
    stream: TcpStream,
}

impl Player {
    /// Joins the round at `addr` as `name`.
    pub fn join(addr: SocketAddr, name: &str) -> Result<Player, JoinError> {
        let stream = TcpStream::connect_timeout(&addr, CONNECT)?;
        link::ready(&stream)?;
        let mut writing = stream.try_clone()?;
        wire::write(&mut writing, &Frame::bare(ToHost::Hello { name: name.to_owned(), version: VERSION }))?;
        let mut reading = BufReader::new(stream.try_clone()?);
        let you = match wire::read::<ToPlayer>(&mut reading, Limits::FROM_HOST)?.head {
            ToPlayer::Welcome { you, .. } => you,
            ToPlayer::Refused { reason } => return Err(JoinError::Refused(reason)),
            _ => return Err(JoinError::Io(io::Error::new(io::ErrorKind::InvalidData, "the host didn't say welcome"))),
        };
        let (out, frames) = mpsc::channel();
        thread::spawn(move || link::writer(writing, frames, ToHost::Ping));
        let (heard, events) = mpsc::channel();
        thread::spawn(move || listen(reading, &heard));
        Ok(Player { you, out, events, stream })
    }

    pub fn you(&self) -> PlayerId {
        self.you
    }

    /// The next event, waiting up to `wait` for it.
    pub fn next(&self, wait: Duration) -> Option<Event> {
        self.events.recv_timeout(wait).ok()
    }

    /// The next event if one has come.
    pub fn try_next(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Hands in the picture, a PNG of the canvas flattened, on Done or at
    /// time's up, and keeps it in `keep_in` (the output folder, `~/Impress`
    /// by default) as `impress-<stamp>.png`. Kept even when the host has
    /// gone. Returns where it was kept.
    pub fn done(&self, round: u32, png: Vec<u8>, keep_in: &Path) -> io::Result<PathBuf> {
        if !is_png(&png) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "a picture is handed in as a PNG"));
        }
        let kept = keep(&png, keep_in, "impress", "")?;
        self.send(Frame::with(ToHost::Done { round }, vec![Blob::from(png)]))?;
        Ok(kept)
    }

    /// Stars, 1 to 5, for the picture showing.
    pub fn vote(&self, round: u32, picture: u32, stars: u8) -> io::Result<()> {
        self.send(Frame::bare(ToHost::Vote { round, picture, stars }))
    }

    fn send(&self, frame: Frame<ToHost>) -> io::Result<()> {
        self.out.send(frame).map_err(|_| io::Error::new(io::ErrorKind::NotConnected, HOST_GONE))
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // Wakes the reader; the writer ends when `out` goes.
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

/// Keeps `png` in `keep_in` as `<prefix>-<stamp><suffix>.png`, never over
/// a file already there.
fn keep(png: &[u8], keep_in: &Path, prefix: &str, suffix: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(keep_in)?;
    let named = |stamp: &str| keep_in.join(format!("{prefix}-{stamp}{suffix}.png"));
    let stamp = zyme_io::unclaimed(&zyme_io::stamp_now(), |s| named(s).exists());
    let kept = named(&stamp);
    zyme_io::write_whole(&kept, png)?;
    Ok(kept)
}

/// Keeps what the round's [`Keep`] says of its results in `keep_in`, every
/// player's output folder ([506]). Your own is always left out: it was kept
/// as it was handed in ([`Player::done`]). Under [`Keep::Winner`] the winner
/// (each, in a tie) as `impress-win-<stamp>.png`; under [`Keep::All`] the
/// winner so and every other picture as `impress-<stamp>-<maker>.png`, the
/// maker's name made safe for a file name; under [`Keep::Own`] nothing.
/// `pictures` are the results' own, in the order of `rows`. Returns where
/// each was kept.
pub fn keep_results(
    rows: &[Row],
    pictures: &[Blob],
    you: PlayerId,
    choice: Keep,
    keep_in: &Path,
) -> io::Result<Vec<PathBuf>> {
    rows.iter()
        .zip(pictures)
        .filter(|(row, png)| row.by != you && is_png(png))
        .filter_map(|(row, png)| match (choice, row.winner) {
            (Keep::Own, _) | (Keep::Winner, false) => None,
            (Keep::Winner | Keep::All, true) => Some(keep(png, keep_in, "impress-win", "")),
            (Keep::All, false) => Some(keep(png, keep_in, "impress", &format!("-{}", file_safe(&row.name)))),
        })
        .collect()
}

/// A player's name as part of a file name: letters and digits kept, every
/// run of anything else one `-`, and "player" when nothing is left.
pub fn file_safe(name: &str) -> String {
    let mut safe = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_alphanumeric() {
            safe.push(c);
        } else if !safe.is_empty() && !safe.ends_with('-') {
            safe.push('-');
        }
    }
    let safe = safe.trim_end_matches('-');
    if safe.is_empty() { "player".to_owned() } else { safe.to_owned() }
}

fn listen(mut reading: BufReader<TcpStream>, heard: &Sender<Event>) {
    while let Ok(frame) = wire::read::<ToPlayer>(&mut reading, Limits::FROM_HOST) {
        let Some(event) = event(frame) else { continue };
        if heard.send(event).is_err() {
            return;
        }
    }
    let _ = heard.send(Event::HostGone(HOST_GONE.to_owned()));
}

fn event(frame: Frame<ToPlayer>) -> Option<Event> {
    let mut blobs = frame.blobs.into_iter();
    Some(match frame.head {
        ToPlayer::Players { players, round, stage } => Event::Players { players, round, stage },
        ToPlayer::Deal { round, theme, names, seconds, toolset, keep, canvas } => {
            let pictures = names.into_iter().zip(blobs).map(|(name, bytes)| Picture { name, bytes }).collect();
            Event::Deal { round, theme, pictures, seconds, toolset, keep, canvas }
        }
        ToPlayer::Clock { round, left_ms } => Event::Clock { round, left: Duration::from_millis(left_ms) },
        ToPlayer::TimeUp { round } => Event::TimeUp { round },
        ToPlayer::Show { round, picture, of, seconds, yours } => {
            Event::Show(Shown { round, picture, of, seconds, yours, png: blobs.next()? })
        }
        ToPlayer::Refusal { reason } => Event::Refusal(reason),
        ToPlayer::Results { round, rows } => Event::Results { round, rows, pictures: blobs.collect() },
        ToPlayer::Ended { reason } => Event::Ended(reason),
        ToPlayer::Welcome { .. } | ToPlayer::Refused { .. } | ToPlayer::Ping => return None,
    })
}

/// What a window shows, kept from the events.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub you: PlayerId,
    pub players: Vec<Seat>,
    pub stage: Stage,
    pub round: u32,
    /// This round's theme and pictures, once dealt to you: no theme when
    /// the host has switched the prompt off.
    pub theme: Option<String>,
    pub pictures: Vec<Picture>,
    /// The tools this round is built with, once dealt to you ([290]).
    pub toolset: Option<Toolset>,
    /// Which finished pictures this round saves, once dealt to you ([506]).
    pub keep: Option<Keep>,
    /// The canvas's shape this round, once dealt to you ([508]).
    pub canvas: Option<Shape>,
    /// The time left, as the host last said it.
    pub left: Option<Duration>,
    pub showing: Option<Shown>,
    pub results: Vec<Row>,
    /// The results' pictures, in the order of `results`.
    pub result_pictures: Vec<Blob>,
    /// The last thing to tell the player: a refusal, a round ended.
    pub notice: Option<String>,
    /// The host has gone.
    pub over: bool,
    /// The round whose results were saved here: a host that sends them
    /// again saves nothing more ([530]).
    pub saved: Option<u32>,
}

impl View {
    pub fn new(you: PlayerId) -> View {
        View {
            you,
            players: Vec::new(),
            stage: Stage::Lobby,
            round: 0,
            theme: None,
            pictures: Vec::new(),
            toolset: None,
            keep: None,
            canvas: None,
            left: None,
            showing: None,
            results: Vec::new(),
            result_pictures: Vec::new(),
            notice: None,
            over: false,
            saved: None,
        }
    }

    /// Saves what this round's [`Keep`] says of `round`'s results in
    /// `keep_in` ([`keep_results`]), once a round: `None` when that round's
    /// were saved already, so a host repeating its results can't fill the
    /// disk ([530]).
    pub fn save_results(
        &mut self,
        round: u32,
        rows: &[Row],
        pictures: &[Blob],
        keep_in: &Path,
    ) -> Option<io::Result<Vec<PathBuf>>> {
        if self.saved == Some(round) {
            return None;
        }
        self.saved = Some(round);
        Some(keep_results(rows, pictures, self.you, self.keep.unwrap_or_default(), keep_in))
    }

    /// Whether you joined while this round runs, and play from the next.
    pub fn waiting(&self) -> bool {
        self.players.iter().any(|seat| seat.id == self.you && seat.waiting)
    }

    pub fn apply(&mut self, event: &Event) {
        match event {
            Event::Players { players, round, stage } => {
                self.players.clone_from(players);
                self.stage = *stage;
                self.round = *round;
            }
            Event::Deal { round, theme, pictures, seconds, toolset, keep, canvas } => {
                self.round = *round;
                self.toolset = Some(*toolset);
                self.keep = Some(*keep);
                self.canvas = Some(*canvas);
                // An empty theme is a round dealt without one.
                self.theme = (!theme.is_empty()).then(|| theme.clone());
                self.pictures.clone_from(pictures);
                self.left = Some(Duration::from_secs(u64::from(*seconds)));
                self.showing = None;
                self.results.clear();
                self.result_pictures.clear();
                self.notice = None;
            }
            Event::Clock { left, .. } => self.left = Some(*left),
            Event::TimeUp { .. } => self.left = Some(Duration::ZERO),
            Event::Show(shown) => self.showing = Some(shown.clone()),
            Event::Refusal(reason) => self.notice = Some(reason.clone()),
            Event::Results { rows, pictures, .. } => {
                self.results.clone_from(rows);
                self.result_pictures.clone_from(pictures);
                self.showing = None;
            }
            Event::Ended(reason) => {
                self.notice = Some(reason.clone());
                self.showing = None;
                self.left = None;
            }
            Event::HostGone(reason) => {
                self.notice = Some(reason.clone());
                self.over = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host that sends the same round's results again, or over and over,
    /// gets them saved once: the player's disk isn't its to fill ([530]).
    #[test]
    fn a_second_results_for_the_same_round_saves_nothing() {
        let dir = std::env::temp_dir().join(format!("zyme-impress-{}-results-once", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut view = View::new(1);
        view.keep = Some(Keep::All);
        let row = |picture: u32, by: PlayerId, name: &str| Row {
            picture,
            by,
            name: name.to_owned(),
            mean: Some(3.0),
            votes: 1,
            winner: picture == 0,
        };
        let rows = [row(0, 2, "bo"), row(1, 3, "cy")];
        let png = Blob::from(&b"\x89PNG\r\n\x1a\nrest"[..]);
        let pictures = [png.clone(), png];
        let saved = view.save_results(4, &rows, &pictures, &dir).expect("first").expect("saved");
        assert_eq!(saved.len(), 2);
        assert!(view.save_results(4, &rows, &pictures, &dir).is_none());
        assert!(view.save_results(4, &rows, &pictures, &dir).is_none());
        assert_eq!(fs::read_dir(&dir).expect("dir").count(), 2);
        // The next round's are saved again.
        assert_eq!(view.save_results(5, &rows, &pictures, &dir).expect("next").expect("saved").len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }
}
