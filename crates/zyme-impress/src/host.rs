//! The host: one machine owns the round. It listens on TCP, seats whoever
//! connects, keeps the [`Table`] and the clock on one thread, and says
//! itself on the local network ([`crate::find`]) so joining machines can
//! list it. The host's own player joins it like anyone else, over loopback
//! ([`crate::join::Player`]): one path for every player, and the host's
//! window is just another one at the table.
//!
//! Dropping the [`Host`] ends the round for everyone: every connection
//! closes, and each player hears that the host has gone.

use std::collections::{HashMap, HashSet};
use std::io::{self, BufReader};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::deal::Deal;
use crate::find::{self, Beacon};
use crate::link;
use crate::rules::{Say, Table, Timing};
use crate::wire::{self, Frame, PlayerId, Stage, ToHost, ToPlayer, VERSION};

/// How often the host says the time left while the clock runs.
pub const CLOCK: Duration = Duration::from_secs(1);

/// How a host is set up.
#[derive(Debug, Clone)]
pub struct Options {
    /// The host's name in the list of rounds heard (the player's name).
    pub name: String,
    /// Where to listen: every address, on [`wire::PORT`]. A port taken
    /// falls back to any free one.
    pub bind: SocketAddr,
    /// Where the beacon goes: the local network's broadcast address, on
    /// [`find::BEACON_PORT`]. `None` says nothing (a round joined only by
    /// its address).
    pub announce: Option<SocketAddr>,
    pub timing: Timing,
}

impl Options {
    pub fn new(name: &str) -> Options {
        Options {
            name: name.to_owned(),
            bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), wire::PORT),
            announce: Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), find::BEACON_PORT)),
            timing: Timing::default(),
        }
    }
}

/// What the table's thread hears.
enum Heard {
    /// `local`: from this machine (loopback), as the host's own player is.
    Connected {
        conn: u64,
        out: Sender<Frame<ToPlayer>>,
        local: bool,
    },
    Frame {
        conn: u64,
        frame: Frame<ToHost>,
    },
    Gone {
        conn: u64,
    },
    Start {
        deal: Deal,
        reply: Sender<Result<(), String>>,
    },
    End {
        reply: Sender<Result<(), String>>,
    },
    Stop,
}

/// What the beacon says, kept up by the table's thread.
#[derive(Default)]
struct Shown {
    players: AtomicU32,
    /// In the lobby or at the results: a machine joining now plays the next
    /// round straight away.
    open: AtomicBool,
}

/// A round being hosted. Dropped, it closes.
pub struct Host {
    addr: SocketAddr,
    heard: Sender<Heard>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Host {
    /// Opens a round: listening, its table empty, in the lobby.
    pub fn open(options: Options) -> io::Result<Host> {
        let listener = TcpListener::bind(options.bind).or_else(|e| {
            if e.kind() == io::ErrorKind::AddrInUse && options.bind.port() != 0 {
                TcpListener::bind(SocketAddr::new(options.bind.ip(), 0))
            } else {
                Err(e)
            }
        })?;
        let addr = listener.local_addr()?;
        let (heard, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let shown = Arc::new(Shown { players: AtomicU32::new(0), open: AtomicBool::new(true) });
        let mut threads = Vec::new();
        {
            let (heard, stop) = (heard.clone(), stop.clone());
            threads.push(thread::spawn(move || accept(&listener, &heard, &stop)));
        }
        {
            let (timing, shown) = (options.timing, shown.clone());
            threads.push(thread::spawn(move || table(rx, Table::new(timing), &shown)));
        }
        if let Some(to) = options.announce {
            let (stop, name, port) = (stop.clone(), options.name, addr.port());
            threads.push(thread::spawn(move || announce(&name, port, to, &shown, &stop)));
        }
        Ok(Host { addr, heard, stop, threads })
    }

    /// Where it listens, as bound (every address: `0.0.0.0`).
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// An address another machine can join by, to show: this machine's
    /// address on the local network and the port. Loopback when it has no
    /// network.
    pub fn reachable(&self) -> SocketAddr {
        let ip = if self.addr.ip().is_unspecified() {
            lan_ip().unwrap_or(Ipv4Addr::LOCALHOST.into())
        } else {
            self.addr.ip()
        };
        SocketAddr::new(ip, self.addr.port())
    }

    /// The loopback address of this host, for its own player.
    pub fn local(&self) -> SocketAddr {
        SocketAddr::new(loopback(self.addr.ip()), self.addr.port())
    }

    /// Starts a round with `deal` ([`crate::deal::deal`]): from the lobby
    /// or the last results, with at least two seated.
    pub fn start(&self, deal: Deal) -> Result<(), String> {
        let (reply, answer) = mpsc::channel();
        self.heard.send(Heard::Start { deal, reply }).map_err(|_| "The round has closed.".to_owned())?;
        answer.recv().map_err(|_| "The round has closed.".to_owned())?
    }

    /// Ends the game at the results: every machine back to the lobby, the
    /// seats and their wins kept, so the host can start again from there.
    pub fn end_game(&self) -> Result<(), String> {
        let (reply, answer) = mpsc::channel();
        self.heard.send(Heard::End { reply }).map_err(|_| "The round has closed.".to_owned())?;
        answer.recv().map_err(|_| "The round has closed.".to_owned())?
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.heard.send(Heard::Stop);
        // `accept` blocks until something connects: something does.
        let _ = TcpStream::connect_timeout(&self.local(), Duration::from_secs(1));
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

fn loopback(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(v4) if v4.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(v6) if v6.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    }
}

/// This machine's address on the network its default route leaves by.
/// Connecting a UDP socket sends nothing; it only picks the way out (to a
/// documentation address, which no network answers).
fn lan_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    socket.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified())
}

fn accept(listener: &TcpListener, heard: &Sender<Heard>, stop: &AtomicBool) {
    for (conn, stream) in (0u64..).zip(listener.incoming()) {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        if let Ok(stream) = stream {
            connect(conn, stream, heard.clone());
        }
    }
}

/// A connection's reader and writer threads. Neither is joined: each ends
/// when its connection closes, and the table's thread closing every writer
/// closes every connection.
fn connect(conn: u64, stream: TcpStream, heard: Sender<Heard>) {
    let Ok(writing) = link::ready(&stream).and_then(|()| stream.try_clone()) else { return };
    let (out, frames) = mpsc::channel();
    let local = stream.peer_addr().is_ok_and(|peer| peer.ip().is_loopback());
    if heard.send(Heard::Connected { conn, out, local }).is_err() {
        return;
    }
    thread::spawn(move || link::writer(writing, frames, ToPlayer::Ping));
    thread::spawn(move || {
        let mut reading = BufReader::new(stream);
        while let Ok(frame) = wire::read::<ToHost>(&mut reading) {
            if heard.send(Heard::Frame { conn, frame }).is_err() {
                return;
            }
        }
        let _ = heard.send(Heard::Gone { conn });
    });
}

/// The table's thread: everything that changes the round happens here, in
/// the order it was heard, and the clock wakes it.
fn table(heard: Receiver<Heard>, mut table: Table, shown: &Shown) {
    let mut host = Seats::default();
    let mut next_clock: Option<Instant> = None;
    loop {
        let wake = [table.deadline(), next_clock].into_iter().flatten().min();
        let event = match wake {
            Some(at) => heard.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match event {
            Ok(Heard::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(event) => host.hear(event, &mut table),
        }
        let now = Instant::now();
        let said = table.tick(now);
        host.say(said, &table);
        if table.stage() == Stage::Compose {
            if next_clock.is_none_or(|at| now >= at) {
                host.say(table.clock(now), &table);
                next_clock = Some(now + CLOCK);
            }
        } else {
            next_clock = None;
        }
        shown.players.store(table.seats().len() as u32, Ordering::Relaxed);
        shown.open.store(matches!(table.stage(), Stage::Lobby | Stage::Results), Ordering::Relaxed);
    }
}

/// The connections, and which player each one seated.
///
/// The host's own player is seat 0, by construction: the lobby names the
/// host by the first seat (the window's `Game::host_name`), and the wire
/// marks no seat as the host. The listener and the beacon start before the
/// host's own player has joined over loopback, so another machine could
/// otherwise say hello first; a hello from off this machine while the table
/// is empty is held until a player from this machine is seated, then
/// answered in the order heard. One person per machine, so the only
/// loopback player of a real round is the host's own.
#[derive(Default)]
struct Seats {
    out: HashMap<u64, Sender<Frame<ToPlayer>>>,
    seated: HashMap<u64, PlayerId>,
    conn_of: HashMap<PlayerId, u64>,
    /// The connections from this machine.
    local: HashSet<u64>,
    /// Hellos from other machines heard before anyone was seated.
    held: Vec<(u64, ToHost)>,
}

impl Seats {
    fn hear(&mut self, event: Heard, table: &mut Table) {
        let now = Instant::now();
        match event {
            Heard::Connected { conn, out, local } => {
                self.out.insert(conn, out);
                if local {
                    self.local.insert(conn);
                }
            }
            Heard::Gone { conn } => {
                self.out.remove(&conn);
                self.local.remove(&conn);
                self.held.retain(|(held, _)| *held != conn);
                if let Some(id) = self.seated.remove(&conn) {
                    self.conn_of.remove(&id);
                    let said = table.leave(id, now);
                    self.say(said, table);
                }
            }
            Heard::Frame { conn, frame } => match self.seated.get(&conn).copied() {
                None => self.hello(conn, frame.head, table),
                Some(id) => {
                    let answer = match frame.head {
                        ToHost::Done { round } => table.done(id, round, frame.blobs.into_iter().next(), now),
                        ToHost::Vote { round, picture, stars } => table.vote(id, round, picture, stars, now),
                        ToHost::Hello { .. } | ToHost::Ping => Ok(Vec::new()),
                    };
                    let said =
                        answer.unwrap_or_else(|reason| vec![Say::One(id, Frame::bare(ToPlayer::Refusal { reason }))]);
                    self.say(said, table);
                }
            },
            Heard::Start { deal, reply } => {
                let answer = table.start(&deal, now).map(|said| self.say(said, table));
                let _ = reply.send(answer);
            }
            Heard::End { reply } => {
                let answer = table.end_game().map(|said| self.say(said, table));
                let _ = reply.send(answer);
            }
            Heard::Stop => {}
        }
    }

    /// A connection's first frame must say who it is; anything else, or a
    /// refusal, closes it.
    fn hello(&mut self, conn: u64, head: ToHost, table: &mut Table) {
        if table.seats().is_empty() && !self.local.contains(&conn) {
            self.held.push((conn, head));
            return;
        }
        let seated = match head {
            ToHost::Hello { version, .. } if version != VERSION => {
                Err("This round is on another version of Impress.".to_owned())
            }
            ToHost::Hello { name, .. } => table.seat(&name),
            _ => Err("A player says hello first.".to_owned()),
        };
        match seated {
            Ok((id, said)) => {
                self.seated.insert(conn, id);
                self.conn_of.insert(id, conn);
                self.say(said, table);
                for (conn, head) in std::mem::take(&mut self.held) {
                    self.hello(conn, head, table);
                }
            }
            Err(reason) => {
                // Sent, then the writer finds its channel closed and hangs up.
                if let Some(out) = self.out.remove(&conn) {
                    let _ = out.send(Frame::bare(ToPlayer::Refused { reason }));
                }
            }
        }
    }

    fn say(&self, said: impl IntoIterator<Item = Say>, table: &Table) {
        for say in said {
            match say {
                Say::All(frame) => {
                    for conn in self.seated.keys() {
                        self.send(*conn, &frame);
                    }
                }
                Say::Round(frame) => {
                    for id in table.playing_ids() {
                        if let Some(conn) = self.conn_of.get(&id) {
                            self.send(*conn, &frame);
                        }
                    }
                }
                Say::One(id, frame) => {
                    if let Some(conn) = self.conn_of.get(&id) {
                        self.send(*conn, &frame);
                    }
                }
            }
        }
    }

    fn send(&self, conn: u64, frame: &Frame<ToPlayer>) {
        if let Some(out) = self.out.get(&conn) {
            let _ = out.send(frame.clone());
        }
    }
}

/// Says the round on the local network every [`find::EVERY`], until the
/// host closes.
fn announce(name: &str, port: u16, to: SocketAddr, shown: &Shown, stop: &AtomicBool) {
    let bind = if to.is_ipv4() { IpAddr::V4(Ipv4Addr::UNSPECIFIED) } else { IpAddr::V6(Ipv6Addr::UNSPECIFIED) };
    let Ok(socket) = UdpSocket::bind((bind, 0)) else { return };
    let _ = socket.set_broadcast(true);
    let step = Duration::from_millis(100);
    let mut next = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        if Instant::now() >= next {
            let beacon = Beacon {
                game: find::GAME.to_owned(),
                version: VERSION,
                host: name.to_owned(),
                port,
                players: shown.players.load(Ordering::Relaxed),
                open: shown.open.load(Ordering::Relaxed),
            };
            if let Ok(bytes) = serde_json::to_vec(&beacon) {
                // No network, or no route for a broadcast: nothing to say
                // it on, and the round can still be joined by its address.
                let _ = socket.send_to(&bytes, to);
            }
            next += find::EVERY;
        }
        thread::sleep(step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connect(seats: &mut Seats, table: &mut Table, conn: u64, local: bool) -> Receiver<Frame<ToPlayer>> {
        let (out, frames) = mpsc::channel();
        seats.hear(Heard::Connected { conn, out, local }, table);
        frames
    }

    fn hello(seats: &mut Seats, table: &mut Table, conn: u64, name: &str) {
        let frame = Frame::bare(ToHost::Hello { name: name.to_owned(), version: VERSION });
        seats.hear(Heard::Frame { conn, frame }, table);
    }

    fn names(table: &Table) -> Vec<String> {
        table.seats().into_iter().map(|seat| seat.name).collect()
    }

    #[test]
    fn the_hosts_own_player_is_seat_0_even_when_another_machine_says_hello_first() {
        let (mut seats, mut table) = (Seats::default(), Table::new(Timing::default()));
        // Another machine heard the beacon and got in before the host's own
        // player's loopback join: held, not seated.
        let _bo = connect(&mut seats, &mut table, 0, false);
        hello(&mut seats, &mut table, 0, "bo");
        assert!(names(&table).is_empty());
        // A third, gone before anyone sat, is forgotten.
        let _gone = connect(&mut seats, &mut table, 1, false);
        hello(&mut seats, &mut table, 1, "cy");
        seats.hear(Heard::Gone { conn: 1 }, &mut table);
        // The host's own player sits first, then the held one.
        let _ann = connect(&mut seats, &mut table, 2, true);
        hello(&mut seats, &mut table, 2, "ann");
        assert_eq!(names(&table), ["ann", "bo"]);
        // Once seated, anyone sits in the order heard.
        let _di = connect(&mut seats, &mut table, 3, false);
        hello(&mut seats, &mut table, 3, "di");
        assert_eq!(names(&table), ["ann", "bo", "di"]);
    }
}
