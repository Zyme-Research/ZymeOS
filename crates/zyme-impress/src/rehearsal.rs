//! A whole round of twelve, played headless over loopback and timed
//! ([467]): what a room of people would find without needing the people.
//!
//! The host opens on 127.0.0.1 and says itself to a [`Finder`] on
//! loopback; the round is found, and its twelve players join it by what
//! was heard, the host's own first, the other eleven at once. Each player
//! is a thread of this process with its own [`Player`], so every byte goes
//! through the same sockets, frames and threads as across a room. The host
//! deals; every player hears the clock, hands in at time's up and rates
//! every picture but its own as it shows. One player drops while the
//! pictures show, without rating the one in front of it; one more joins
//! late into the seat it left, and watches the rest and the results.
//!
//! [`run`] checks what must hold (the same five pictures to all, the clock
//! said alike to every machine within [`CLOCK_TOLERANCE`], all twelve
//! pictures shown to everyone at the table and in every machine's results,
//! the drop and the late join not stalling the showing) and gives back the
//! timings ([`Report`]). The test (`tests.rs`) and `zyme-impress
//! --rehearse` share it.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::deal::{Deal, PICTURES, Picture};
use crate::find::Finder;
use crate::host::{Host, Options};
use crate::join::{Event, Player};
use crate::rules::{MAX_PLAYERS, Timing};
use crate::wire::{Blob, Keep, Shape, Toolset};

/// The most two machines' clocks may differ by: the arrival of one tick of
/// the host's clock at the first machine and at the last. The window shows
/// the time rounded up to the second, so under a quarter of a second two
/// screens differ by at most one second, and only at a second's turn.
pub const CLOCK_TOLERANCE: Duration = Duration::from_millis(250);

/// The longest a player waits to hear anything before the rehearsal fails.
const PATIENCE: Duration = Duration::from_secs(20);

/// The picture the dropping player goes on, and from which one player
/// holds their stars until the late joiner is seated.
const DROP_AT: u32 = 3;

/// How a round is rehearsed.
#[derive(Debug, Clone)]
pub struct Plan {
    /// Seated at the start: the host's own and the rest. At most
    /// [`MAX_PLAYERS`], and at least 6, so the drop at picture
    /// [`DROP_AT`] comes with pictures still to show.
    pub players: usize,
    /// The clock: a few of the host's ticks.
    pub compose: Duration,
    /// The bytes of each dealt picture: a phone's JPEG.
    pub dealt: usize,
    /// The bytes of each hand-in: a 2000 × 2000 collage, the largest shape, as a PNG.
    pub handed: usize,
    /// Seeds every byte sent, so each run sends the same.
    pub seed: u64,
    /// Where each player keeps its own hand-in, as [`Player::done`] does
    /// (a folder each, under here).
    pub keep_in: PathBuf,
}

impl Plan {
    /// A full table, a 3 s clock, 1 MB dealt and 4 MB handed in.
    pub fn new(keep_in: PathBuf) -> Plan {
        Plan {
            players: MAX_PLAYERS,
            compose: Duration::from_secs(3),
            dealt: 1 << 20,
            handed: 4 << 20,
            seed: 467,
            keep_in,
        }
    }
}

/// What a rehearsal took.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// Players at the table at the start, and pictures in the showing.
    pub players: usize,
    /// From the host opening to its beacon heard.
    pub found: Duration,
    /// Each join's time, from connecting to welcome: the host's own, then
    /// the rest joining at once.
    pub joins: Vec<Duration>,
    /// From the first join to everyone seated.
    pub seated: Duration,
    /// From Start to the deal (every picture) on the last machine.
    pub dealt: Duration,
    /// The clock's ticks heard, and the widest gap between one tick's
    /// arrival at the first machine and at the last.
    pub ticks: usize,
    pub clock_spread: Duration,
    /// From time's up on the first machine to the first picture showing on
    /// the last: every machine handing in (kept, then sent) and the host
    /// sending the first.
    pub collected: Duration,
    /// The widest gap between one picture's arrival at the first machine
    /// and at the last.
    pub show_spread: Duration,
    /// The slowest step of the showing, everyone rating at once: from a
    /// picture shown on the last machine to the next shown on the last.
    /// The picture held for the late joiner isn't counted.
    pub step: Duration,
    /// From the last picture showing on the last machine to the results,
    /// every picture with them, on the last.
    pub results: Duration,
    /// From the first picture showing to the results on the last machine,
    /// the late joiner's hold included.
    pub showing: Duration,
    /// The late joiner's join.
    pub late_join: Duration,
}

impl Report {
    fn join_median(&self) -> Duration {
        let mut joins = self.joins.clone();
        joins.sort_unstable();
        joins.get(joins.len() / 2).copied().unwrap_or_default()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let slowest = self.joins.iter().max().copied().unwrap_or_default();
        writeln!(f, "players        {} (one drops while showing, one joins late)", self.players)?;
        writeln!(f, "found          {:.1} ms", ms(self.found))?;
        writeln!(f, "join           {:.1} ms median, {:.1} ms slowest", ms(self.join_median()), ms(slowest))?;
        writeln!(f, "seated         {:.1} ms", ms(self.seated))?;
        writeln!(f, "dealt          {:.1} ms to the last machine", ms(self.dealt))?;
        writeln!(f, "clock          {} ticks, {:.1} ms widest spread", self.ticks, ms(self.clock_spread))?;
        writeln!(f, "collected      {:.1} ms, time's up to the first picture", ms(self.collected))?;
        writeln!(f, "show spread    {:.1} ms widest", ms(self.show_spread))?;
        writeln!(f, "step           {:.1} ms slowest picture to the next", ms(self.step))?;
        writeln!(f, "results        {:.1} ms, last picture to the results", ms(self.results))?;
        writeln!(f, "showing        {:.1} ms, first picture to the results", ms(self.showing))?;
        write!(f, "late join      {:.1} ms", ms(self.late_join))
    }
}

/// What each player is told to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Rates every picture but its own as soon as it shows.
    Plays,
    /// Drops at picture [`DROP_AT`] without rating it.
    Drops,
    /// From picture [`DROP_AT`], holds its stars on the first picture not
    /// its own until told to go on (the late joiner is seated).
    Holds,
    /// Joined while the pictures show: rates nothing, sees the rest.
    Late,
}

/// What a player tells the rehearsal, and when it heard it.
struct Note {
    seat: usize,
    at: Instant,
    heard: Heard,
}

enum Heard {
    Joined(Duration),
    Seats(usize),
    Deal,
    Clock(Duration),
    TimeUp,
    Show(u32),
    Held,
    Dropped,
    Results,
    Failed(String),
}

/// What every player checks against.
struct Expected {
    deal: Deal,
    /// Each seat's hand-in, by seat; the late joiner has none.
    handed: Vec<Blob>,
    /// Each seat's name, by seat.
    names: Vec<String>,
}

/// Plays the round, checks what must hold, and gives back the timings.
pub fn run(plan: &Plan) -> Result<Report, String> {
    if !(6..=MAX_PLAYERS).contains(&plan.players) {
        return Err(format!("A rehearsal seats 6 to {MAX_PLAYERS} players."));
    }
    let mut rng = fastrand::Rng::with_seed(plan.seed);
    let deal = Deal {
        theme: "rain".to_owned(),
        pictures: (0..PICTURES)
            .map(|n| Picture { name: format!("dealt-{n}.jpg"), bytes: bytes(&mut rng, b"\xff\xd8\xff", plan.dealt) })
            .collect(),
        toolset: Toolset::Full,
        keep: Keep::default(),
        canvas: Shape::default(),
    };
    let names: Vec<String> = (1..=plan.players + 1).map(|n| format!("player {n}")).collect();
    let handed = (0..plan.players).map(|_| bytes(&mut rng, b"\x89PNG\r\n\x1a\n", plan.handed)).collect();
    let expected = Arc::new(Expected { deal: deal.clone(), handed, names });
    let timing = Timing { compose: plan.compose, ..Timing::default() };

    // Found: the host says itself to a finder on loopback.
    let mut finder = Finder::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)).map_err(|e| e.to_string())?;
    let mut options = Options::new(&expected.names[0]);
    options.bind = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    options.announce = Some(finder.local_addr().map_err(|e| e.to_string())?);
    options.timing = timing;
    let opened = Instant::now();
    let host = Host::open(options).map_err(|e| e.to_string())?;
    let addr = loop {
        if let Some(round) = finder.listen_for(Duration::from_millis(20)).first() {
            break round.addr;
        }
        if opened.elapsed() > PATIENCE {
            return Err("No beacon was heard.".to_owned());
        }
    };
    let found = opened.elapsed();

    let (notes, heard) = mpsc::channel();
    let (go, hold) = mpsc::channel();
    let mut hold = Some(hold);
    let mut threads = Vec::new();
    let mut seat = |seat: usize, role: Role, threads: &mut Vec<JoinHandle<()>>| {
        let (expected, notes, keep_in) = (Arc::clone(&expected), notes.clone(), plan.keep_in.clone());
        let hold = if role == Role::Holds { hold.take() } else { None };
        threads.push(thread::spawn(move || sit(seat, role, addr, &expected, &keep_in, hold, &notes)));
    };
    // The host's own player first, then everyone else at once.
    let first = Instant::now();
    seat(0, Role::Plays, &mut threads);
    let mut log = Log::new(heard);
    log.until(|note| matches!(note.heard, Heard::Joined(_)) && note.seat == 0)?;
    for at in 1..plan.players {
        let role = match at {
            1 => Role::Holds,
            at if at == plan.players - 1 => Role::Drops,
            _ => Role::Plays,
        };
        seat(at, role, &mut threads);
    }
    let all_in = log.until(|note| matches!(note.heard, Heard::Seats(n) if n == plan.players))?;
    let seated = all_in.duration_since(first);

    let started = Instant::now();
    host.start(deal)?;
    // The drop, then the late joiner into the seat it left, while the
    // holder keeps the showing on its picture.
    log.until(|note| matches!(note.heard, Heard::Dropped))?;
    log.until(|note| matches!(note.heard, Heard::Seats(n) if n == plan.players - 1))?;
    seat(plan.players, Role::Late, &mut threads);
    log.until(|note| matches!(note.heard, Heard::Joined(_)) && note.seat == plan.players)?;
    // Sent only now the late joiner is in; the holder may not be holding
    // yet (its picture still to come), and takes it when it is.
    let _ = go.send(());
    let present = plan.players; // the dropped one gone, the late one come
    log.until_count(present, |note| matches!(note.heard, Heard::Results))?;
    drop(host);
    for thread in threads {
        let _ = thread.join();
    }
    let report = log.report(plan, found, seated, started)?;
    if report.clock_spread > CLOCK_TOLERANCE {
        return Err(format!(
            "The clock reached the machines {:?} apart, over {CLOCK_TOLERANCE:?}.",
            report.clock_spread
        ));
    }
    if report.showing >= timing.show {
        return Err(format!("The showing took {:?}: a picture waited out its {:?}.", report.showing, timing.show));
    }
    Ok(report)
}

/// `len` seeded bytes after `signature`.
fn bytes(rng: &mut fastrand::Rng, signature: &[u8], len: usize) -> Blob {
    let mut bytes = vec![0; len.max(signature.len())];
    rng.fill(&mut bytes);
    bytes[..signature.len()].copy_from_slice(signature);
    Blob::from(bytes)
}

/// One player: joins, then does as its role says until the results.
fn sit(
    seat: usize,
    role: Role,
    addr: SocketAddr,
    expected: &Expected,
    keep_in: &std::path::Path,
    hold: Option<Receiver<()>>,
    notes: &Sender<Note>,
) {
    let say = |heard: Heard| {
        let _ = notes.send(Note { seat, at: Instant::now(), heard });
    };
    let name = &expected.names[seat];
    let began = Instant::now();
    let player = match Player::join(addr, name) {
        Ok(player) => player,
        Err(e) => return say(Heard::Failed(format!("{name} couldn't join: {e}"))),
    };
    say(Heard::Joined(began.elapsed()));
    if let Err(reason) = play(seat, role, &player, expected, &keep_in.join(format!("seat-{seat}")), hold, &say) {
        say(Heard::Failed(format!("{name}: {reason}")));
    }
}

fn play(
    seat: usize,
    role: Role,
    player: &Player,
    expected: &Expected,
    keep_in: &std::path::Path,
    mut hold: Option<Receiver<()>>,
    say: &impl Fn(Heard),
) -> Result<(), String> {
    let own = expected.handed.get(seat);
    let mut seen: HashSet<usize> = HashSet::new();
    loop {
        let event = player.next(PATIENCE).ok_or("heard nothing")?;
        match event {
            Event::Players { players, .. } => say(Heard::Seats(players.len())),
            Event::Deal { pictures, theme, .. } => {
                if pictures != expected.deal.pictures || theme != expected.deal.theme {
                    return Err("was dealt other pictures".to_owned());
                }
                say(Heard::Deal);
            }
            Event::Clock { left, .. } => say(Heard::Clock(left)),
            Event::TimeUp { round } => {
                say(Heard::TimeUp);
                let own = own.ok_or("was asked for a picture while waiting")?;
                player.done(round, own.to_vec(), keep_in).map_err(|e| format!("couldn't hand in: {e}"))?;
            }
            Event::Show(shown) => {
                say(Heard::Show(shown.picture));
                let Some(at) = expected.handed.iter().position(|png| *png == shown.png) else {
                    return Err(format!("was shown a picture nobody handed in, at {}", shown.picture));
                };
                if !seen.insert(at) {
                    return Err(format!("was shown one picture twice, at {}", shown.picture));
                }
                if shown.yours != (Some(at) == own.map(|_| seat)) {
                    return Err(format!("was told wrongly whose picture {} is", shown.picture));
                }
                if shown.of as usize != expected.handed.len() {
                    return Err(format!("was told of {} pictures", shown.of));
                }
                match role {
                    Role::Drops if shown.picture == DROP_AT => {
                        say(Heard::Dropped);
                        return Ok(());
                    }
                    Role::Late => {}
                    _ if shown.yours => {}
                    _ => {
                        if shown.picture >= DROP_AT
                            && let Some(go) = hold.take()
                        {
                            say(Heard::Held);
                            go.recv_timeout(PATIENCE).map_err(|_| "was never told to go on")?;
                        }
                        let stars = 1 + ((seat * 7 + shown.picture as usize) % 5) as u8;
                        player.vote(shown.round, shown.picture, stars).map_err(|e| e.to_string())?;
                    }
                }
            }
            Event::Results { rows, pictures, .. } => {
                if rows.len() != expected.handed.len() || pictures.len() != rows.len() {
                    return Err(format!("had {} results and {} pictures", rows.len(), pictures.len()));
                }
                for (row, png) in rows.iter().zip(&pictures) {
                    let maker = expected.names.iter().position(|n| *n == row.name);
                    if maker.and_then(|at| expected.handed.get(at)) != Some(png) {
                        return Err(format!("had another picture in {}'s row", row.name));
                    }
                }
                if !rows.iter().any(|row| row.winner) {
                    return Err("had results with no winner".to_owned());
                }
                // Everyone at the table from the start saw every picture.
                if role != Role::Late && seen.len() != expected.handed.len() {
                    return Err(format!("saw {} of the pictures", seen.len()));
                }
                say(Heard::Results);
                return Ok(());
            }
            Event::Refusal(reason) | Event::Ended(reason) | Event::HostGone(reason) => return Err(reason),
        }
    }
}

/// The notes as they came.
struct Log {
    heard: Receiver<Note>,
    notes: Vec<Note>,
}

impl Log {
    fn new(heard: Receiver<Note>) -> Log {
        Log { heard, notes: Vec::new() }
    }

    /// Waits for the first note `want` picks, from the ones not yet looked
    /// at; a failure ends the rehearsal.
    fn until(&mut self, want: impl Fn(&Note) -> bool) -> Result<Instant, String> {
        let mut from = self.notes.len();
        loop {
            if let Some(note) = self.notes[from..].iter().find(|note| want(note)) {
                return Ok(note.at);
            }
            from = self.notes.len();
            self.hear()?;
        }
    }

    /// Waits until `want` has picked `count` notes in all.
    fn until_count(&mut self, count: usize, want: impl Fn(&Note) -> bool) -> Result<(), String> {
        while self.notes.iter().filter(|note| want(note)).count() < count {
            self.hear()?;
        }
        Ok(())
    }

    fn hear(&mut self) -> Result<(), String> {
        let note = self.heard.recv_timeout(PATIENCE).map_err(|_| "The players went quiet.".to_owned())?;
        if let Heard::Failed(reason) = &note.heard {
            return Err(reason.clone());
        }
        self.notes.push(note);
        Ok(())
    }

    fn times(&self, want: impl Fn(&Heard) -> bool) -> Vec<Instant> {
        self.notes.iter().filter(|note| want(&note.heard)).map(|note| note.at).collect()
    }

    fn report(&self, plan: &Plan, found: Duration, seated: Duration, started: Instant) -> Result<Report, String> {
        let spread = |times: &[Instant]| match (times.iter().min(), times.iter().max()) {
            (Some(first), Some(last)) => last.duration_since(*first),
            _ => Duration::ZERO,
        };
        let last = |times: &[Instant]| times.iter().max().copied().ok_or("Nothing was heard.".to_owned());
        let first = |times: &[Instant]| times.iter().min().copied().ok_or("Nothing was heard.".to_owned());

        let mut joins: Vec<(usize, Duration)> = self
            .notes
            .iter()
            .filter_map(|note| match note.heard {
                Heard::Joined(took) => Some((note.seat, took)),
                _ => None,
            })
            .collect();
        joins.sort_unstable_by_key(|(seat, _)| *seat);
        let late_join = joins.iter().find(|(seat, _)| *seat == plan.players).map(|(_, took)| *took).unwrap_or_default();
        let joins = joins.into_iter().filter(|(seat, _)| *seat < plan.players).map(|(_, took)| took).collect();

        let deals = self.times(|h| matches!(h, Heard::Deal));
        if deals.len() != plan.players {
            return Err(format!("{} of {} machines were dealt.", deals.len(), plan.players));
        }

        // The clock: every machine hears the same ticks, in order.
        let mut clocks: HashMap<usize, Vec<(Instant, Duration)>> = HashMap::new();
        for note in &self.notes {
            if let Heard::Clock(left) = note.heard {
                clocks.entry(note.seat).or_default().push((note.at, left));
            }
        }
        let ticks = clocks.get(&0).map_or(0, Vec::len);
        if clocks.len() != plan.players || clocks.values().any(|heard| heard.len() != ticks) || ticks == 0 {
            return Err("The machines didn't all hear the same ticks of the clock.".to_owned());
        }
        let mut clock_spread = Duration::ZERO;
        for tick in 0..ticks {
            let at: Vec<(Instant, Duration)> = clocks.values().map(|heard| heard[tick]).collect();
            if at.iter().any(|(_, left)| *left != at[0].1) {
                return Err("One tick of the clock said different times.".to_owned());
            }
            let times: Vec<Instant> = at.iter().map(|(when, _)| *when).collect();
            clock_spread = clock_spread.max(spread(&times));
        }

        let shows = |picture: u32| self.times(|h| matches!(h, Heard::Show(p) if *p == picture));
        let held_at =
            self.notes.iter().position(|note| matches!(note.heard, Heard::Held)).and_then(|at| self.shown_at(at));
        let pictures = plan.players as u32;
        let mut show_spread = Duration::ZERO;
        let mut step = Duration::ZERO;
        for picture in 0..pictures {
            let now = shows(picture);
            show_spread = show_spread.max(spread(&now));
            if picture + 1 < pictures && Some(picture) != held_at {
                step = step.max(last(&shows(picture + 1))?.duration_since(last(&now)?));
            }
        }
        let results = self.times(|h| matches!(h, Heard::Results));
        let first_shown = last(&shows(0))?;
        Ok(Report {
            players: plan.players,
            found,
            joins,
            seated,
            dealt: last(&deals)?.duration_since(started),
            ticks,
            clock_spread,
            collected: first_shown.duration_since(first(&self.times(|h| matches!(h, Heard::TimeUp)))?),
            show_spread,
            step,
            results: last(&results)?.duration_since(last(&shows(pictures - 1))?),
            showing: last(&results)?.duration_since(first(&shows(0))?),
            late_join,
        })
    }

    /// The picture showing on the machine of the note at `at` when it was
    /// noted: the last one that machine noted before.
    fn shown_at(&self, at: usize) -> Option<u32> {
        let seat = self.notes[at].seat;
        self.notes[..at].iter().rev().filter(|other| other.seat == seat).find_map(|other| match other.heard {
            Heard::Show(picture) => Some(picture),
            _ => None,
        })
    }
}

/// Removes `keep_in` when it's done with, as the test and `--rehearse` do.
pub fn clear(plan: &Plan) {
    let _ = fs::remove_dir_all(&plan.keep_in);
}
