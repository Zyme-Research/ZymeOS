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
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::deal::Deal;
use crate::find::{self, Beacon};
use crate::link;
use crate::rules::{MAX_PLAYERS, Say, Table, Timing};
use crate::wire::{self, Frame, Limits, PlayerId, Stage, ToHost, ToPlayer, VERSION};

/// How often the host says the time left while the clock runs.
pub const CLOCK: Duration = Duration::from_secs(1);

/// The most connections a host holds open at once, seated or not: a full
/// table twice over, so a table of twelve, a late joiner and a few machines
/// looking in all fit, and a flood of connections doesn't start two
/// threads each without end ([530]). One past it is closed as it comes.
pub const MAX_CONNECTIONS: usize = MAX_PLAYERS * 2;

/// How long a connection may stay unseated before the host closes it: a
/// real hello is answered in milliseconds ([530]).
pub const UNSEATED: Duration = Duration::from_secs(5);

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
    let open = Arc::new(AtomicUsize::new(0));
    for (conn, stream) in (0u64..).zip(listener.incoming()) {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        // Past the cap the stream is dropped here, which closes it.
        if let Ok(stream) = stream
            && let Some(slot) = Slot::take(&open)
        {
            connect(conn, stream, heard.clone(), slot);
        }
    }
}

/// One of the [`MAX_CONNECTIONS`], held by a connection's reader and given
/// back when it ends.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(open: &Arc<AtomicUsize>) -> Option<Slot> {
        open.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < MAX_CONNECTIONS).then_some(n + 1))
            .ok()
            .map(|_| Slot(open.clone()))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A connection's reader and writer threads. Neither is joined: each ends
/// when its connection closes, and the table's thread closing every writer
/// closes every connection. The first frame is read within
/// [`Limits::HELLO`] and must be a hello; every one after within
/// [`Limits::FROM_PLAYER`] ([530]).
fn connect(conn: u64, stream: TcpStream, heard: Sender<Heard>, slot: Slot) {
    let Ok(writing) = link::ready(&stream).and_then(|()| stream.try_clone()) else { return };
    let (out, frames) = mpsc::channel();
    let local = stream.peer_addr().is_ok_and(|peer| peer.ip().is_loopback());
    if heard.send(Heard::Connected { conn, out, local }).is_err() {
        return;
    }
    thread::spawn(move || link::writer(writing, frames, ToPlayer::Ping));
    thread::spawn(move || {
        let _slot = slot;
        let mut reading = BufReader::new(stream);
        let mut limits = Limits::HELLO;
        while let Ok(frame) = wire::read::<ToHost>(&mut reading, limits) {
            if limits == Limits::HELLO && !matches!(frame.head, ToHost::Hello { .. }) {
                break;
            }
            limits = Limits::FROM_PLAYER;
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
        let wake = [table.deadline(), next_clock, host.unseated_until()].into_iter().flatten().min();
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
        host.close_unseated(now);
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
    /// When each connection not yet seated opened: closed at [`UNSEATED`].
    opened: HashMap<u64, Instant>,
}

impl Seats {
    fn hear(&mut self, event: Heard, table: &mut Table) {
        let now = Instant::now();
        match event {
            Heard::Connected { conn, out, local } => {
                self.out.insert(conn, out);
                self.opened.insert(conn, now);
                if local {
                    self.local.insert(conn);
                }
            }
            Heard::Gone { conn } => {
                self.out.remove(&conn);
                self.local.remove(&conn);
                self.opened.remove(&conn);
                self.held.retain(|(held, _)| *held != conn);
                if let Some(id) = self.seated.remove(&conn) {
                    self.conn_of.remove(&id);
                    let said = table.leave(id, now);
                    self.say(said, table);
                }
            }
            // A connection already closed (refused, or unseated too long)
            // is heard no more.
            Heard::Frame { conn, .. } if !self.out.contains_key(&conn) => {}
            Heard::Frame { conn, frame } => match self.seated.get(&conn).copied() {
                // Held, it has said hello: anything more before its answer
                // closes it.
                None if self.held.iter().any(|(held, _)| *held == conn) => self.close(conn),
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
                self.opened.remove(&conn);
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
                self.opened.remove(&conn);
            }
        }
    }

    /// Closes a connection that isn't seated: its writer finds its channel
    /// closed and hangs up, which wakes its reader.
    fn close(&mut self, conn: u64) {
        self.out.remove(&conn);
        self.opened.remove(&conn);
        self.held.retain(|(held, _)| *held != conn);
    }

    /// When the oldest connection not yet seated runs out of time.
    fn unseated_until(&self) -> Option<Instant> {
        self.opened.values().min().map(|at| *at + UNSEATED)
    }

    /// Closes every connection still unseated [`UNSEATED`] after it opened.
    fn close_unseated(&mut self, now: Instant) {
        let late: Vec<u64> =
            self.opened.iter().filter(|(_, at)| now >= **at + UNSEATED).map(|(conn, _)| *conn).collect();
        for conn in late {
            self.close(conn);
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

    /// A connection that never says hello, or is held and never answered,
    /// is closed [`UNSEATED`] after it opened; a seated one stays ([530]).
    #[test]
    fn an_unseated_connection_is_closed_after_a_few_seconds() {
        let (mut seats, mut table) = (Seats::default(), Table::new(Timing::default()));
        let ann = connect(&mut seats, &mut table, 0, true);
        hello(&mut seats, &mut table, 0, "ann");
        let idle = connect(&mut seats, &mut table, 1, false);
        let later = Instant::now() + UNSEATED;
        assert!(seats.unseated_until().is_some_and(|at| at <= later));
        seats.close_unseated(Instant::now());
        assert!(seats.out.contains_key(&1), "not yet");
        seats.close_unseated(later + Duration::from_millis(1));
        assert!(!seats.out.contains_key(&1));
        assert_eq!(idle.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        assert!(seats.out.contains_key(&0), "the seated one stays");
        assert!(ann.try_recv().is_ok());
        assert_eq!(seats.unseated_until(), None);
        // Closed, what it says next is heard no more.
        hello(&mut seats, &mut table, 1, "bo");
        assert_eq!(names(&table), ["ann"]);
    }

    fn quiet_host() -> Host {
        let mut options = Options::new("host");
        options.bind = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
        options.announce = None;
        Host::open(options).expect("open")
    }

    /// Whether the host closes `stream` within a second: it reads to the
    /// end, where an open connection would wait for the host's ping.
    fn closed(stream: &mut TcpStream) -> bool {
        use std::io::Read;
        stream.set_read_timeout(Some(Duration::from_secs(1))).expect("timeout");
        let mut byte = [0; 1];
        loop {
            match stream.read(&mut byte) {
                Ok(0) => return true,
                Ok(_) => {}
                Err(e) => return !matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut),
            }
        }
    }

    /// A connection whose first frame carries a picture, or is anything
    /// but a hello, is closed before it is seated ([530]).
    #[test]
    fn an_unseated_connections_picture_frame_is_refused() {
        let host = quiet_host();
        let png = wire::Blob::from(&b"\x89PNG\r\n\x1a\n"[..]);
        let hello = ToHost::Hello { name: "bo".to_owned(), version: VERSION };
        for frame in [Frame::with(hello, vec![png.clone()]), Frame::with(ToHost::Done { round: 1 }, vec![png])] {
            let mut stream = TcpStream::connect(host.local()).expect("connect");
            let _ = wire::write(&mut stream, &frame);
            assert!(closed(&mut stream), "{:?}", frame.head);
        }
    }

    /// The host holds [`MAX_CONNECTIONS`] open and closes one past them
    /// as it comes ([530]).
    #[test]
    fn a_connection_past_the_cap_is_closed() {
        let host = quiet_host();
        let held: Vec<TcpStream> =
            (0..MAX_CONNECTIONS).map(|_| TcpStream::connect(host.local()).expect("connect")).collect();
        let mut past = TcpStream::connect(host.local()).expect("connect");
        assert!(closed(&mut past), "one past the cap is closed");
        // Within the cap, a connection stays: the host pings it.
        let mut first = held.into_iter().next().expect("one");
        first.set_read_timeout(Some(link::PING * 2)).expect("timeout");
        let ping: Frame<ToPlayer> = wire::read(&mut first, Limits::FROM_HOST).expect("a ping");
        assert_eq!(ping.head, ToPlayer::Ping);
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
