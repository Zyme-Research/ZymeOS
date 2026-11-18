//! What the window shows, with no Slint in it: which screen, the rounds
//! heard, the join under way, the table once seated ([278]), and the canvas
//! a round is built on ([279], `building`). The window (`window.rs`) only
//! draws a [`Game`] and hands it the clicks, so the screens' rules are
//! tested without a display.
//!
//! Joining never blocks the window: [`Player::join`] can wait seconds for a
//! host that doesn't answer, so it runs on a thread of its own and
//! [`Game::poll`] picks up how it went, with the table's events, on the
//! window's tick.

use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use zyme_canvas::Canvas;
use zyme_impress::deal::{self, PICTURES};
use zyme_impress::find::Round;
use zyme_impress::host::{Host, Options};
use zyme_impress::join::{Event, Player, View};
use zyme_impress::rules::{MAX_NAME, MIN_PLAYERS};
use zyme_impress::wire::{self, Stage};
use zyme_io::{AppIo, Config, Draw};

use crate::building::{self, Building, Tool};

/// The screens, in the order a player meets them. [280] adds the showing
/// and stars after [`Screen::Building`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// First run: what the others call you.
    Name,
    /// Host a round, or join one heard or by address.
    Opening,
    /// Seated at a table: who is in, and Start for the host.
    Lobby,
    /// The round's five minutes: the canvas, the five pictures, the theme
    /// and the host's clock; once handed in, who is still working.
    Building,
}

/// Seated at a table: the player, what it has heard, and the host when this
/// machine is it.
pub struct Seated {
    pub player: Player,
    pub view: View,
    pub host: Option<Host>,
}

/// A join on its way: the thread's answer, and the host this machine opened
/// for it (dropped if the join fails).
struct Joining {
    answer: Receiver<Result<Player, String>>,
    host: Option<Host>,
}

/// The window's state.
pub struct Game {
    config: Option<Config>,
    pub io: Option<AppIo>,
    pub name: Option<String>,
    /// The rounds heard on the network, by host name.
    pub rounds: Vec<Round>,
    /// Why no rounds can be heard here, if they can't.
    pub deaf: Option<String>,
    /// Why the opening screen was come back to: a lost connection, a full
    /// round, a refused join. Shown in the alarm hue until the next try.
    pub notice: Option<String>,
    /// The status line.
    pub status: String,
    joining: Option<Joining>,
    pub seated: Option<Seated>,
    /// The pictures the input folder holds, for the host's lobby.
    pub pictures: Option<usize>,
    /// One draw for the host's run, so a round's pictures aren't dealt
    /// again until the folder has been gone through (`deal`).
    draw: Draw,
    rng: fastrand::Rng,
    /// The canvas a round is built on, cleared at each deal (`canvas` by
    /// name: `canvas_glue!` reaches it there).
    pub canvas: Canvas<Tool>,
    /// This round's building, once dealt to you.
    pub building: Option<Building>,
    /// A deal has just cleared the canvas: the window draws it afresh.
    fresh: bool,
}

impl Game {
    /// The window's state at start: `config` is `None` with no home folder.
    pub fn new(config: Option<Config>) -> Game {
        let mut status = String::new();
        let io = config.as_ref().map(|config| {
            // Joining adds Impress's entry at the defaults the first time,
            // and makes its folders, as every app does.
            let (io, error) = config.join(zyme_impress::SLUG, true);
            if let Some(e) = error {
                status = format!("Settings: {e}");
            }
            io
        });
        let name = config.as_ref().and_then(zyme_impress::player_name);
        Game {
            config,
            io,
            name,
            rounds: Vec::new(),
            deaf: None,
            notice: None,
            status,
            joining: None,
            seated: None,
            pictures: None,
            draw: Draw::new(),
            rng: fastrand::Rng::new(),
            canvas: building::canvas(),
            building: None,
            fresh: false,
        }
    }

    pub fn screen(&self) -> Screen {
        match (&self.name, &self.seated) {
            (None, _) => Screen::Name,
            (_, Some(seated)) if self.building_for(&seated.view).is_some() => Screen::Building,
            (_, Some(_)) => Screen::Lobby,
            (_, None) => Screen::Opening,
        }
    }

    /// The building, while the round it was dealt for is composing or
    /// collecting. A waiting player was dealt nothing, so stays in the
    /// lobby; the showing ([280]) goes back there until it has a screen.
    fn building_for(&self, view: &View) -> Option<&Building> {
        self.building
            .as_ref()
            .filter(|b| b.round == view.round && matches!(view.stage, Stage::Compose | Stage::Collect))
    }

    /// The canvas takes presses, places and keys: dealt, the clock running
    /// on the host, and not yet handed in.
    pub fn can_build(&self) -> bool {
        let Some(seated) = &self.seated else { return false };
        seated.view.stage == Stage::Compose && self.building_for(&seated.view).is_some_and(|b| !b.handed_in)
    }

    /// Whether the picture is in (on Done, or at time's up).
    pub fn handed_in(&self) -> bool {
        self.building.as_ref().is_some_and(|b| b.handed_in)
    }

    /// The canvas was cleared by a deal since the window last asked.
    pub fn take_fresh(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }

    /// Places the dealt picture at `index` on the canvas, centred, as a new
    /// layer above the current one (one undo step), as often as wanted.
    /// Nothing else reaches the canvas.
    pub fn place(&mut self, index: usize) -> bool {
        if !self.can_build() {
            return false;
        }
        let Some(layer) = self.building.as_ref().and_then(|b| b.layer_of(index)) else { return false };
        let centre = (building::SIDE as i32 / 2, building::SIDE as i32 / 2);
        let placed = self.canvas.drop_layers(vec![layer], centre);
        if placed && self.canvas.tool() != Tool::Move {
            // A picture placed is one to move: Move comes back in hand.
            self.canvas.choose_tool(Tool::Move);
        }
        placed
    }

    /// Done: hands the canvas in as it stands, flattened to a PNG, and
    /// keeps it in the output folder. It can't be taken back.
    pub fn done(&mut self) {
        if self.can_build() {
            self.hand_in();
        }
    }

    /// Hands in what's on the canvas: on Done, or at time's up without
    /// asking. A drag under way lands first.
    fn hand_in(&mut self) {
        let Some(seated) = &self.seated else { return };
        let Some(building) = self.building.as_mut() else { return };
        if building.handed_in || building.round != seated.view.round {
            return;
        }
        if self.canvas.pressing() {
            self.canvas.pointer_up();
        }
        let flat = zyme_format::flatten(&self.canvas.piece.doc);
        let png = match zyme_canvas::export::encode(&flat) {
            Ok(png) => png,
            Err(e) => {
                self.status = format!("Couldn't make the picture: {e}");
                return;
            }
        };
        // Every app's export folder: the output, or Home when it's unlinked.
        let keep_in =
            self.io.as_ref().map(AppIo::export_folder).or_else(zyme_io::home).unwrap_or_else(std::env::temp_dir);
        match seated.player.done(building.round, png, &keep_in) {
            Ok(_) => {
                building.handed_in = true;
                self.status.clear();
            }
            Err(e) => self.status = format!("Couldn't hand the picture in: {e}"),
        }
    }

    /// Who at the table is still making their picture: the round's
    /// players who haven't handed in.
    pub fn still_working(&self) -> Vec<String> {
        let Some(seated) = &self.seated else { return Vec::new() };
        seated.view.players.iter().filter(|s| !s.waiting && !s.done).map(|s| s.name.clone()).collect()
    }

    /// A join is under way: the opening screen's buttons wait.
    pub fn joining(&self) -> bool {
        self.joining.is_some()
    }

    /// Takes the name typed, trimmed and cut to the table's limit, and keeps
    /// it in `impress.json`. A name changed while seated is used from the
    /// next round joined: the table already knows you by the old one.
    pub fn set_name(&mut self, typed: &str) -> Result<(), String> {
        let name: String = typed.trim().chars().take(MAX_NAME).collect();
        if name.is_empty() {
            return Err("A player needs a name.".to_owned());
        }
        if let Some(config) = &self.config
            && let Err(e) = zyme_impress::keep_player_name(config, &name)
        {
            self.status = format!("Couldn't keep the name: {e}");
        }
        self.name = Some(name);
        Ok(())
    }

    /// Host a round: open it, then seat this machine's own player at it over
    /// loopback, like anyone else.
    pub fn host(&mut self) {
        let Some(name) = self.name.clone() else { return };
        self.host_with(Options::new(&name));
    }

    /// Host with `options` (a test's host says nothing on the network).
    pub fn host_with(&mut self, options: Options) {
        if self.joining.is_some() || self.seated.is_some() {
            return;
        }
        match Host::open(options) {
            Ok(host) => {
                let at = host.local();
                self.start_join(at.to_string(), Some(host));
            }
            Err(e) => self.notice = Some(format!("Couldn't open a round: {e}")),
        }
        self.count_pictures();
    }

    /// Joins a round heard, by its place in [`Game::rounds`].
    pub fn join_round(&mut self, index: usize) {
        if let Some(round) = self.rounds.get(index) {
            let at = round.addr.to_string();
            self.start_join(at, None);
        }
    }

    /// Joins by the host's address as typed: `192.168.1.20:47277`, or the
    /// address alone for the usual port ([`wire::PORT`]).
    pub fn join_address(&mut self, typed: &str) {
        let typed = typed.trim();
        if typed.is_empty() {
            self.notice = Some("Type the host's address, as its lobby shows it.".to_owned());
            return;
        }
        self.start_join(typed.to_owned(), None);
    }

    fn start_join(&mut self, target: String, host: Option<Host>) {
        let Some(name) = self.name.clone() else { return };
        if self.joining.is_some() || self.seated.is_some() {
            return;
        }
        self.notice = None;
        self.status = format!("Joining {target}…");
        let (send, answer) = mpsc::channel();
        thread::spawn(move || {
            let joined = address(&target).and_then(|addr| Player::join(addr, &name).map_err(|e| e.to_string()));
            let _ = send.send(joined);
        });
        self.joining = Some(Joining { answer, host });
    }

    /// Leaves the table, back to the opening screen. The host leaving ends
    /// the round for everyone.
    pub fn leave(&mut self) {
        self.seated = None;
        self.building = None;
        self.status.clear();
    }

    /// Back to the opening screen, saying why.
    fn back(&mut self, why: String) {
        self.seated = None;
        self.building = None;
        self.joining = None;
        self.status.clear();
        self.notice = Some(why);
    }

    /// Picks up a join that finished and what the table said since. Returns
    /// whether anything changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(joining) = &self.joining {
            match joining.answer.try_recv() {
                Ok(answer) => {
                    changed = true;
                    let joining = self.joining.take().map(|j| j.host);
                    match answer {
                        Ok(player) => {
                            let view = View::new(player.you());
                            self.seated = Some(Seated { player, view, host: joining.flatten() });
                            self.status.clear();
                        }
                        Err(why) => self.back(why),
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    changed = true;
                    self.back("The join stopped before it was answered.".to_owned());
                }
            }
        }
        while let Some(event) = self.seated.as_ref().and_then(|s| s.player.try_next()) {
            changed = true;
            if let Some(seated) = &mut self.seated {
                seated.view.apply(&event);
            }
            match event {
                Event::HostGone(why) => {
                    self.back(why);
                    break;
                }
                Event::Ended(why) | Event::Refusal(why) => self.status = why,
                Event::Deal { round, pictures, .. } => self.dealt(round, &pictures),
                // The host's clock ran out: what's on the canvas goes in as
                // it stands. A machine never ends its round by its own time.
                Event::TimeUp { round } if self.building.as_ref().is_some_and(|b| b.round == round) => self.hand_in(),
                _ => {}
            }
        }
        changed
    }

    /// Five pictures dealt: a fresh canvas, Move in hand.
    fn dealt(&mut self, round: u32, pictures: &[deal::Picture]) {
        self.building = Some(Building::new(round, pictures));
        self.canvas.pointer_up();
        self.canvas.clear((building::SIDE, building::SIDE));
        self.canvas.choose_tool(Tool::Move);
        self.fresh = true;
    }

    /// Takes the rounds heard, newest list.
    pub fn heard(&mut self, rounds: Vec<Round>) -> bool {
        let changed = rounds != self.rounds;
        self.rounds = rounds;
        changed
    }

    /// Counts the pictures the input folder holds, for the host's lobby.
    /// Returns whether the count changed.
    pub fn count_pictures(&mut self) -> bool {
        let counted = self.input().and_then(|(folder, skip)| zyme_io::images(&folder, &skip).ok()).map(|p| p.len());
        let changed = counted != self.pictures;
        self.pictures = counted;
        changed
    }

    /// The folder a deal draws from, and what it leaves out (every app's
    /// output).
    fn input(&self) -> Option<(std::path::PathBuf, Vec<std::path::PathBuf>)> {
        let folder = self.io.as_ref()?.input()?.folder;
        let skip = self.config.as_ref().map(Config::skipped).unwrap_or_default();
        Some((folder, skip))
    }

    /// Whether this machine hosts the table it's at.
    pub fn hosting(&self) -> bool {
        self.seated.as_ref().is_some_and(|s| s.host.is_some())
    }

    /// Whether Start can be pressed: the host, between rounds, with enough
    /// players. (Too few pictures is said when it's pressed, as the deal
    /// finds it.)
    pub fn can_start(&self) -> bool {
        let Some(seated) = &self.seated else { return false };
        seated.host.is_some()
            && matches!(seated.view.stage, Stage::Lobby | Stage::Results)
            && seated.view.players.len() >= MIN_PLAYERS
    }

    /// Start: deals five pictures from the input folder and starts the
    /// round.
    pub fn start(&mut self) {
        if !self.can_start() {
            return;
        }
        let Some((folder, skip)) = self.input() else {
            self.status = "No input folder to deal from: choose one in Settings.".to_owned();
            return;
        };
        let dealt = deal::deal(&mut self.draw, &folder, &skip, &mut self.rng);
        let Some(host) = self.seated.as_ref().and_then(|s| s.host.as_ref()) else { return };
        match dealt.and_then(|deal| host.start(deal)) {
            Ok(()) => self.status.clear(),
            Err(why) => self.status = why,
        }
    }

    /// The host's name, as the lobby says it: the first seated, since the
    /// host's own player joins its table before anyone can.
    pub fn host_name(&self) -> Option<&str> {
        self.seated.as_ref()?.view.players.first().map(|seat| seat.name.as_str())
    }

    /// Too few pictures for a deal: the host's lobby warns in the alarm hue.
    pub fn short_of_pictures(&self) -> bool {
        self.pictures.is_none_or(|n| n < PICTURES)
    }
}

/// The address typed or heard, resolved: a port left off is the usual one.
fn address(target: &str) -> Result<SocketAddr, String> {
    let unreachable = |e: std::io::Error| format!("Couldn't find {target}: {e}");
    let mut found = if let Ok(addr) = target.parse::<SocketAddr>() {
        vec![addr]
    } else if let Ok(ip) = target.parse::<std::net::IpAddr>() {
        vec![SocketAddr::new(ip, wire::PORT)]
    } else if target.contains(':') {
        target.to_socket_addrs().map_err(unreachable)?.collect()
    } else {
        (target, wire::PORT).to_socket_addrs().map_err(unreachable)?.collect()
    };
    // IPv4 first: a round on a local network listens there.
    found.sort_by_key(|addr| !addr.is_ipv4());
    found.into_iter().next().ok_or_else(|| format!("Couldn't find {target}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_without_a_port_takes_the_usual_one() {
        assert_eq!(address("10.0.0.7").expect("an address"), "10.0.0.7:47277".parse().expect("addr"));
        assert_eq!(address("10.0.0.7:5000").expect("an address"), "10.0.0.7:5000".parse().expect("addr"));
        assert_eq!(address("localhost:5000").expect("an address").port(), 5000);
    }
}
