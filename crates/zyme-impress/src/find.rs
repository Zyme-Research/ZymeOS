//! Finding a round: a host says itself on the local network once a second,
//! a small JSON datagram broadcast on UDP [`BEACON_PORT`], and a joining
//! machine lists the rounds it hears. Plain UDP broadcast needs nothing but
//! std (mDNS would need a crate and a responder); it reaches every machine
//! on one network, which is what a room of players is. A round can always
//! be joined by its address and port too ([`crate::host::Host::reachable`]).

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::wire::VERSION;

/// The UDP port beacons are broadcast to.
pub const BEACON_PORT: u16 = 47278;
/// What a beacon calls the game, so another program's datagram on the port
/// isn't listed.
pub const GAME: &str = "impress";
/// How often a host says itself.
pub const EVERY: Duration = Duration::from_secs(1);
/// A round not heard from for this long is taken off the list.
pub const FORGET: Duration = Duration::from_secs(5);

/// What a host says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beacon {
    pub game: String,
    pub version: u32,
    /// The host's player name.
    pub host: String,
    /// The TCP port to join on.
    pub port: u16,
    pub players: u32,
    /// In the lobby or at the results, so joining now plays the next round.
    pub open: bool,
}

/// A round heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Round {
    /// Where to join: the address the beacon came from, its port.
    pub addr: SocketAddr,
    pub host: String,
    pub players: u32,
    pub open: bool,
    heard: Instant,
}

/// Listens for beacons and keeps the rounds heard.
pub struct Finder {
    socket: UdpSocket,
    rounds: Vec<Round>,
}

impl Finder {
    /// Listens on [`BEACON_PORT`], every address. Only one program on a
    /// machine can (std can't share the port); a second window joins by
    /// address.
    pub fn listen() -> io::Result<Finder> {
        Finder::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), BEACON_PORT))
    }

    pub fn bind(addr: SocketAddr) -> io::Result<Finder> {
        Ok(Finder { socket: UdpSocket::bind(addr)?, rounds: Vec::new() })
    }

    /// Where it listens (a test's host announces straight to it).
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// Hears beacons for `wait`, then gives every round heard within
    /// [`FORGET`], by host name. A beacon of another version, or not
    /// Impress's, is let be.
    pub fn listen_for(&mut self, wait: Duration) -> &[Round] {
        let until = Instant::now() + wait;
        let mut buffer = [0; 1024];
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || self.socket.set_read_timeout(Some(left.max(Duration::from_millis(1)))).is_err() {
                break;
            }
            let Ok((len, from)) = self.socket.recv_from(&mut buffer) else { continue };
            let Ok(beacon) = serde_json::from_slice::<Beacon>(&buffer[..len]) else { continue };
            if beacon.game != GAME || beacon.version != VERSION {
                continue;
            }
            self.hear(SocketAddr::new(from.ip(), beacon.port), beacon);
        }
        let now = Instant::now();
        self.rounds.retain(|round| now.duration_since(round.heard) < FORGET);
        &self.rounds
    }

    fn hear(&mut self, addr: SocketAddr, beacon: Beacon) {
        let round =
            Round { addr, host: beacon.host, players: beacon.players, open: beacon.open, heard: Instant::now() };
        match self.rounds.iter_mut().find(|r| r.addr == addr) {
            Some(known) => *known = round,
            None => self.rounds.push(round),
        }
        self.rounds.sort_by(|a, b| a.host.cmp(&b.host).then(a.addr.cmp(&b.addr)));
    }
}
