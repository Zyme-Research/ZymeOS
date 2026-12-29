//! What the window shows, with no Slint in it: which screen, the rounds
//! heard, the join under way, the table once seated ([278]), the canvas
//! a round is built on ([279], `building`), and the showing, the stars and
//! the results ([280], `showing`). The window (`window.rs`) only
//! draws a [`Game`] and hands it the clicks, so the screens' rules are
//! tested without a display.
//!
//! Joining never blocks the window: [`Player::join`] can wait seconds for a
//! host that doesn't answer, so it runs on a thread of its own and
//! [`Game::poll`] picks up how it went, with the table's events, on the
//! window's tick.

use std::net::{SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use zyme_canvas::{Canvas, Kind, SelectKey};
use zyme_impress::deal::{self, PICTURES};
use zyme_impress::find::Round;
use zyme_impress::host::{Host, Options};
use zyme_impress::join::{Event, Player, View};
use zyme_impress::rules::{MAX_NAME, MIN_PLAYERS, STARS};
use zyme_impress::themes;
use zyme_impress::wire::{self, Blob, Keep, Row, Shape, Stage, Toolset};
use zyme_io::{AppIo, Config, Draw};

use crate::bench::{self, Bench};
use crate::building::Building;
use crate::showing::{self, OnShow, Placed};

/// The screens, in the order a player meets them.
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
    /// Each picture full-window in the host's order, without a name, and
    /// the stars under it; a waiting player watches it too.
    Showing,
    /// Every picture with its maker and its mean, highest first; Next round
    /// and End for the host.
    Results,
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
    /// Whether a round hosted here is dealt a theme: the host's choice,
    /// kept in `impress.json`, on until it's switched off.
    pub prompts: bool,
    /// The toolset a round hosted here is built with ([290]): the host's
    /// choice, kept in `impress.json`, Full until another is chosen.
    pub toolset: Toolset,
    /// Which finished pictures a round hosted here saves on every machine
    /// ([506]): the host's choice, kept in `impress.json`, your own and the
    /// winner until another is chosen.
    pub keep: Keep,
    /// The canvas's shape in a round hosted here ([508]): the host's
    /// choice, kept in `impress.json`, landscape 4:3 until another is chosen.
    pub shape: Shape,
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
    /// The canvas a round is built on, made afresh at each deal with the
    /// round's toolset's tools (`canvas` by name: `canvas_glue!` reaches it
    /// there), and what those tools keep beside it (`bench`).
    pub canvas: Canvas<Kind>,
    pub bench: Bench,
    /// This round's building, once dealt to you.
    pub building: Option<Building>,
    /// A deal has just cleared the canvas, or the round's end shut it: the
    /// window draws it afresh.
    fresh: bool,
    /// The picture on show, read once as it came, and your stars for it.
    pub shown: Option<OnShow>,
    /// A new picture came to show: the window puts it up.
    shown_fresh: bool,
    /// The round's results, ranked, each with its thumbnail.
    pub results: Vec<Placed>,
    /// Where this round's results kept others' pictures, if they kept any
    /// (the winner, or every one, as the round's [`Keep`] says; not when the
    /// winner is yours alone: it was kept as you handed it in).
    pub winner_kept: Option<PathBuf>,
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
        let prompts = config.as_ref().is_none_or(zyme_impress::prompts_on);
        let toolset = config.as_ref().map(zyme_impress::toolset).unwrap_or_default();
        let keep = config.as_ref().map(zyme_impress::saving).unwrap_or_default();
        let shape = config.as_ref().map(zyme_impress::shape).unwrap_or_default();
        Game {
            config,
            io,
            name,
            prompts,
            toolset,
            keep,
            shape,
            rounds: Vec::new(),
            deaf: None,
            notice: None,
            status,
            joining: None,
            seated: None,
            pictures: None,
            draw: Draw::new(),
            rng: fastrand::Rng::new(),
            canvas: bench::canvas(Toolset::default(), Shape::default()),
            bench: Bench::new(Toolset::default()),
            building: None,
            fresh: false,
            shown: None,
            shown_fresh: false,
            results: Vec::new(),
            winner_kept: None,
        }
    }

    pub fn screen(&self) -> Screen {
        match (&self.name, &self.seated) {
            (None, _) => Screen::Name,
            (_, Some(seated)) if self.building_for(&seated.view).is_some() => Screen::Building,
            (_, Some(seated)) if seated.view.stage == Stage::Showing && self.showing_for(&seated.view).is_some() => {
                Screen::Showing
            }
            // A player who came in at the results heard none: the lobby.
            (_, Some(seated)) if seated.view.stage == Stage::Results && !self.results.is_empty() => Screen::Results,
            (_, Some(_)) => Screen::Lobby,
            (_, None) => Screen::Opening,
        }
    }

    /// The building, while the round it was dealt for is composing or
    /// collecting. A waiting player was dealt nothing, so stays in the
    /// lobby until the showing, which everyone at the table sees.
    fn building_for(&self, view: &View) -> Option<&Building> {
        self.building
            .as_ref()
            .filter(|b| b.round == view.round && matches!(view.stage, Stage::Compose | Stage::Collect))
    }

    /// The picture on show, for the round running.
    fn showing_for(&self, view: &View) -> Option<&OnShow> {
        self.shown.as_ref().filter(|shown| shown.round == view.round)
    }

    /// Whether you can give the picture on show stars: it isn't yours, and
    /// you're playing this round, not waiting for the next.
    pub fn can_rate(&self) -> bool {
        let Some(seated) = &self.seated else { return false };
        seated.view.stage == Stage::Showing
            && !seated.view.waiting()
            && self.showing_for(&seated.view).is_some_and(|shown| !shown.yours)
    }

    /// Gives the picture on show `stars`, 1 to 5, by a click or a key; given
    /// again, they replace the last, until the picture moves on. Your own
    /// takes none (and the host would refuse it).
    pub fn rate(&mut self, stars: u8) -> bool {
        if !self.can_rate() || !STARS.contains(&stars) {
            return false;
        }
        let (Some(seated), Some(shown)) = (&self.seated, self.shown.as_mut()) else { return false };
        match seated.player.vote(shown.round, shown.picture, stars) {
            Ok(()) => {
                shown.stars = Some(stars);
                true
            }
            Err(e) => {
                self.status = e.to_string();
                false
            }
        }
    }

    /// The time the picture on show has left, as this machine counts it.
    pub fn show_left(&self) -> Option<Duration> {
        self.shown.as_ref().map(|shown| shown.left(Instant::now()))
    }

    /// A new picture came to show since the window last asked.
    pub fn take_shown_fresh(&mut self) -> bool {
        std::mem::take(&mut self.shown_fresh)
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

    /// The canvas was cleared by a deal, or shut, since the window last asked.
    pub fn take_fresh(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }

    /// Places the dealt picture at `index` on the canvas, centred, as often
    /// as wanted, while the canvas can be built on (`Game::land`: a layer
    /// above the current one, or Promise's picture in hand). Nothing else
    /// reaches the canvas.
    pub fn place(&mut self, index: usize) -> bool {
        self.can_build() && self.land(index)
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
        let keep_in = self.keep_in();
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
        match seated.player.done(building.round, png, &keep_in) {
            Ok(_) => {
                building.handed_in = true;
                self.status.clear();
                self.shut();
            }
            Err(e) => self.status = format!("Couldn't hand the picture in: {e}"),
        }
    }

    /// The canvas shut, as the round leaves composing ([555]): a drag under
    /// way lands, and everything drawn over the picture goes (what's
    /// selected, an outline or a shape not yet placed, the handles, Gwarp's
    /// lattice, Mirror's guide). *Put away on the canvas itself, not only on
    /// screen: a frame the last move asked for, or the view resized, would
    /// draw them again.* The next deal's canvas is a new one.
    fn shut(&mut self) {
        self.canvas.pointer_up();
        // A shape or an open outline goes with its tool.
        self.canvas.choose_tool(Kind::Move);
        self.canvas.selecting(SelectKey::Deselect);
        self.canvas.piece.mirror.on = false;
        self.canvas.handles = false;
        self.fresh = true;
    }

    /// Where a picture is kept: every app's export folder, the output, or
    /// Home when it's unlinked.
    fn keep_in(&self) -> PathBuf {
        self.io.as_ref().map(AppIo::export_folder).or_else(zyme_io::home).unwrap_or_else(std::env::temp_dir)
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

    /// Chooses the toolset the rounds hosted here are built with, from the
    /// next deal, and keeps the choice. A round under way keeps its own.
    pub fn set_toolset(&mut self, toolset: Toolset) {
        self.toolset = toolset;
        if let Some(config) = &self.config
            && let Err(e) = zyme_impress::keep_toolset(config, toolset)
        {
            self.status = format!("Couldn't keep the setting: {e}");
        }
    }

    /// Chooses which finished pictures the rounds hosted here save on every
    /// machine ([506]), from the next deal, and keeps the choice. A round
    /// under way keeps its own.
    pub fn set_keep(&mut self, keep: Keep) {
        self.keep = keep;
        if let Some(config) = &self.config
            && let Err(e) = zyme_impress::keep_saving(config, keep)
        {
            self.status = format!("Couldn't keep the setting: {e}");
        }
    }

    /// Chooses the canvas's shape in the rounds hosted here ([508]), from
    /// the next deal, and keeps the choice. A round under way keeps its own.
    pub fn set_shape(&mut self, shape: Shape) {
        self.shape = shape;
        if let Some(config) = &self.config
            && let Err(e) = zyme_impress::keep_shape(config, shape)
        {
            self.status = format!("Couldn't keep the setting: {e}");
        }
    }

    /// Switches the theme prompt on or off for the rounds hosted here, from
    /// the next deal, and keeps the choice.
    pub fn set_prompts(&mut self, on: bool) {
        self.prompts = on;
        if let Some(config) = &self.config
            && let Err(e) = zyme_impress::keep_prompts_on(config, on)
        {
            self.status = format!("Couldn't keep the setting: {e}");
        }
    }

    /// The prompts file, for Settings to open in the default text editor:
    /// made holding the built-in themes the first time.
    pub fn prompts_file(&mut self) -> Option<PathBuf> {
        let Some(file) = self.config.as_ref().and_then(themes::file) else {
            self.status = "No home folder: no prompts file to open.".to_owned();
            return None;
        };
        match themes::ensure(&file) {
            Ok(()) => Some(file),
            Err(e) => {
                self.status = format!("Couldn't make {}: {e}", file.display());
                None
            }
        }
    }

    /// The theme the next deal carries: one from the host's prompts file
    /// (the built-ins when it has nothing to give), never the round
    /// before's when there's another; none (empty) with the prompt off.
    fn next_theme(&mut self) -> String {
        if !self.prompts {
            return String::new();
        }
        let last = self.seated.as_ref().and_then(|s| s.view.theme.as_deref());
        let list =
            self.config.as_ref().and_then(themes::file).map_or_else(themes::built_in, |file| themes::list(&file));
        themes::pick(&mut self.rng, &list, last).unwrap_or_default()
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
        self.forget_round();
        self.status.clear();
    }

    /// The round's building, showing and results, gone with the table.
    fn forget_round(&mut self) {
        self.building = None;
        self.shown = None;
        self.results.clear();
        self.winner_kept = None;
        self.shut();
    }

    /// Back to the opening screen, saying why.
    fn back(&mut self, why: String) {
        self.seated = None;
        self.forget_round();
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
                Event::Deal { round, pictures, toolset, canvas, .. } => self.dealt(round, &pictures, toolset, canvas),
                Event::Show(shown) => {
                    self.shown = Some(OnShow::read(&shown, Instant::now()));
                    self.shown_fresh = true;
                }
                Event::Results { round, rows, pictures } => self.counted(round, &rows, &pictures),
                // The host's clock ran out: what's on the canvas goes in as
                // it stands. A machine never ends its round by its own time.
                // Shut even if it couldn't be handed in.
                Event::TimeUp { round } if self.building.as_ref().is_some_and(|b| b.round == round) => {
                    self.hand_in();
                    self.shut();
                }
                _ => {}
            }
        }
        changed
    }

    /// The stars counted: the results ranked, and what the round's [`Keep`]
    /// says of others' pictures kept in the output folder (yours was kept as
    /// you handed it in). A round's results are saved once: the same
    /// round's again saves nothing and leaves what was said of it ([530]).
    fn counted(&mut self, round: u32, rows: &[Row], pictures: &[Blob]) {
        self.shown = None;
        self.results = showing::rank(rows, pictures);
        let keep_in = self.keep_in();
        let Some(seated) = &mut self.seated else { return };
        let Some(saved) = seated.view.save_results(round, rows, pictures, &keep_in) else { return };
        self.winner_kept = None;
        match saved {
            Ok(kept) if !kept.is_empty() => self.winner_kept = Some(keep_in),
            Ok(_) => {}
            Err(e) => self.status = format!("Couldn't keep the pictures: {e}"),
        }
    }

    /// Which finished pictures this round saves: as dealt, or the default
    /// before a deal reached you.
    pub fn round_keep(&self) -> Keep {
        self.seated.as_ref().and_then(|s| s.view.keep).unwrap_or_default()
    }

    /// Five pictures dealt, to be built with `toolset` on a canvas of
    /// `canvas`'s shape: a fresh canvas with that toolset's tools, Move in
    /// hand.
    fn dealt(&mut self, round: u32, pictures: &[deal::Picture], toolset: Toolset, canvas: Shape) {
        self.results.clear();
        self.winner_kept = None;
        self.building = Some(Building::new(round, pictures, canvas));
        self.set_up(toolset, canvas);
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
    /// output). Reads `io.json` again first, so a rewire made in Files or
    /// Nodes is seen at once, as the other apps do.
    fn input(&mut self) -> Option<(std::path::PathBuf, Vec<std::path::PathBuf>)> {
        let io = self.io.as_mut()?;
        io.refresh();
        let folder = io.input()?.folder;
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

    /// Whether End can be pressed: the host, at the results.
    pub fn can_end(&self) -> bool {
        self.seated.as_ref().is_some_and(|s| s.host.is_some() && s.view.stage == Stage::Results)
    }

    /// End: the game is over, and every machine goes back to the lobby with
    /// the wins so far; the host can start again from there.
    pub fn end_game(&mut self) {
        if !self.can_end() {
            return;
        }
        let Some(host) = self.seated.as_ref().and_then(|s| s.host.as_ref()) else { return };
        match host.end_game() {
            Ok(()) => self.status.clear(),
            Err(why) => self.status = why,
        }
    }

    /// Whether you won this round's results (alone or in a tie).
    pub fn you_won(&self) -> bool {
        let Some(seated) = &self.seated else { return false };
        self.results.iter().any(|placed| placed.row.winner && placed.row.by == seated.view.you)
    }

    /// Start, or Next round from the results: deals five pictures from the
    /// input folder and starts the round, for everyone seated.
    pub fn start(&mut self) {
        if !self.can_start() {
            return;
        }
        let Some((folder, skip)) = self.input() else {
            self.status = "No input folder to deal from: choose one in Settings.".to_owned();
            return;
        };
        // A missing input deals nothing (10 December 2026).
        if !folder.is_dir() {
            self.status = zyme_io::missing_notice(&crate::window::pretty(&folder));
            return;
        }
        let theme = self.next_theme();
        let dealt = deal::deal(&mut self.draw, &folder, &skip, theme)
            .map(|deal| deal.with(self.toolset).keeping(self.keep).shaped(self.shape));
        let Some(host) = self.seated.as_ref().and_then(|s| s.host.as_ref()) else { return };
        match dealt.and_then(|deal| host.start(deal)) {
            Ok(()) => self.status.clear(),
            Err(why) => self.status = why,
        }
    }

    /// The host's name, as the lobby says it: the first seated. The host's
    /// own player is seat 0 by construction, not by timing: its table holds
    /// any other machine's hello until a player from the host's own machine
    /// is seated (`host::Seats`, tested there), and the wire marks no seat as
    /// the host's.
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
