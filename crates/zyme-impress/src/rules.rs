//! A round's rules, as the host keeps them: who is at the table, where the
//! round is, what was handed in and the stars. No sockets and no clock of
//! its own: every call is given the time, and answers with what to say to
//! whom ([`Say`]), so the rules are tested without a network and the host
//! ([`crate::host`]) only carries the words.
//!
//! Lobby → deal (the host's [`crate::deal`]) → compose, on the host's clock
//! → time up, and a moment to collect every canvas → showing, one picture
//! at a time in a shuffled order, each voted on while it shows → results →
//! the next round from there, or the end of the game, back to the lobby.
//! Each round's winners are tallied on their seats ([`Seat::wins`]).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::deal::Deal;
use crate::wire::{Blob, Frame, PlayerId, Row, Seat, Stage, ToPlayer, is_png};

/// The fewest players a round starts with and goes on with.
pub const MIN_PLAYERS: usize = 2;
/// The most a table seats: a showing is then about three minutes.
pub const MAX_PLAYERS: usize = 12;
/// The stars a picture can be given.
pub const STARS: std::ops::RangeInclusive<u8> = 1..=5;
/// The longest name kept, in characters.
pub const MAX_NAME: usize = 24;

/// How long each part of a round takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// The clock: 5 minutes.
    pub compose: Duration,
    /// After time's up, how long the host waits for every canvas to come in
    /// before it shows what it has.
    pub collect: Duration,
    /// Each picture's time on show, and to be voted on.
    pub show: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing { compose: Duration::from_secs(300), collect: Duration::from_secs(10), show: Duration::from_secs(15) }
    }
}

/// Who a message goes to.
#[derive(Debug, Clone, PartialEq)]
pub enum Say {
    /// Everyone at the table, waiting or playing.
    All(Frame<ToPlayer>),
    /// The players of the round running, not those waiting.
    Round(Frame<ToPlayer>),
    One(PlayerId, Frame<ToPlayer>),
}

#[derive(Debug, Clone)]
struct Sitting {
    id: PlayerId,
    name: String,
    /// In the round running (false for one who joined after it started).
    playing: bool,
    done: bool,
    /// Rounds won at this table: kept while the player is seated, and gone
    /// with them.
    wins: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Lobby,
    Compose { ends: Instant },
    Collect { ends: Instant },
    Showing { at: usize, ends: Instant },
    Results,
}

/// A picture handed in.
#[derive(Debug, Clone)]
struct HandedIn {
    by: PlayerId,
    /// Kept, so the picture of a player who went away still shows with
    /// their name in the results.
    name: String,
    png: Blob,
    /// Stars by voter, for this picture.
    votes: BTreeMap<PlayerId, u8>,
}

/// The host's table: its seats and its round.
#[derive(Debug)]
pub struct Table {
    timing: Timing,
    seats: Vec<Sitting>,
    next_id: PlayerId,
    phase: Phase,
    round: u32,
    /// In the order shown, once the showing starts (shuffled then).
    handed: Vec<HandedIn>,
    rng: fastrand::Rng,
}

impl Table {
    pub fn new(timing: Timing) -> Table {
        Table::seeded(timing, fastrand::u64(..))
    }

    /// With the showing's shuffle seeded, for tests.
    pub fn seeded(timing: Timing, seed: u64) -> Table {
        Table {
            timing,
            seats: Vec::new(),
            next_id: 1,
            phase: Phase::Lobby,
            round: 0,
            handed: Vec::new(),
            rng: fastrand::Rng::with_seed(seed),
        }
    }

    pub fn stage(&self) -> Stage {
        match self.phase {
            Phase::Lobby => Stage::Lobby,
            Phase::Compose { .. } => Stage::Compose,
            Phase::Collect { .. } => Stage::Collect,
            Phase::Showing { .. } => Stage::Showing,
            Phase::Results => Stage::Results,
        }
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn seats(&self) -> Vec<Seat> {
        let running = self.running();
        self.seats
            .iter()
            .map(|s| Seat {
                id: s.id,
                name: s.name.clone(),
                waiting: running && !s.playing,
                done: s.done,
                wins: s.wins,
            })
            .collect()
    }

    /// Whether a round is between its deal and its results.
    fn running(&self) -> bool {
        matches!(self.phase, Phase::Compose { .. } | Phase::Collect { .. } | Phase::Showing { .. })
    }

    /// The next moment [`Table::tick`] has something to do.
    pub fn deadline(&self) -> Option<Instant> {
        match self.phase {
            Phase::Compose { ends } | Phase::Collect { ends } | Phase::Showing { ends, .. } => Some(ends),
            Phase::Lobby | Phase::Results => None,
        }
    }

    /// What the host's clock says is left to compose, for every machine to
    /// show.
    pub fn clock(&self, now: Instant) -> Option<Say> {
        let Phase::Compose { ends } = self.phase else { return None };
        let left_ms = ends.saturating_duration_since(now).as_millis() as u64;
        Some(Say::All(Frame::bare(ToPlayer::Clock { round: self.round, left_ms })))
    }

    /// Seats a player. One who comes while a round runs waits for the next.
    /// A name already taken gets a number after it.
    pub fn seat(&mut self, name: &str) -> Result<(PlayerId, Vec<Say>), String> {
        let name: String = name.trim().chars().take(MAX_NAME).collect();
        if name.is_empty() {
            return Err("A player needs a name.".to_owned());
        }
        if self.seats.len() >= MAX_PLAYERS {
            return Err(format!("This round is full: {MAX_PLAYERS} players."));
        }
        let name = self.unique(name);
        let id = self.next_id;
        self.next_id += 1;
        self.seats.push(Sitting { id, name, playing: false, done: false, wins: 0 });
        let welcome = Frame::bare(ToPlayer::Welcome { you: id, version: crate::wire::VERSION });
        Ok((id, vec![Say::One(id, welcome), self.players()]))
    }

    fn unique(&self, name: String) -> String {
        let taken = |candidate: &str| self.seats.iter().any(|s| s.name == candidate);
        if !taken(&name) {
            return name;
        }
        (2u32..).map(|n| format!("{name} {n}")).find(|candidate| !taken(candidate)).unwrap_or(name)
    }

    /// A player gone: their machine dropped, or they left. A picture they
    /// handed in still shows. The round goes on while [`MIN_PLAYERS`] of its
    /// players remain.
    pub fn leave(&mut self, id: PlayerId, now: Instant) -> Vec<Say> {
        let Some(at) = self.seats.iter().position(|s| s.id == id) else { return Vec::new() };
        self.seats.remove(at);
        let mut say = vec![self.players()];
        if self.running() && self.playing().count() < MIN_PLAYERS {
            say.extend(self.end("Too few players are left: the round is over."));
            return say;
        }
        say.extend(self.moved_on(now));
        say
    }

    /// Starts a round with `deal`, from the lobby or the last results.
    /// Everyone seated plays.
    pub fn start(&mut self, deal: &Deal, now: Instant) -> Result<Vec<Say>, String> {
        if self.running() {
            return Err("A round is already running.".to_owned());
        }
        if self.seats.len() < MIN_PLAYERS {
            return Err(format!("A round needs at least {MIN_PLAYERS} players."));
        }
        self.round += 1;
        self.handed.clear();
        for seat in &mut self.seats {
            seat.playing = true;
            seat.done = false;
        }
        self.phase = Phase::Compose { ends: now + self.timing.compose };
        let names = deal.pictures.iter().map(|p| p.name.clone()).collect();
        let blobs = deal.pictures.iter().map(|p| p.bytes.clone()).collect();
        let seconds = self.timing.compose.as_secs() as u32;
        let head = ToPlayer::Deal {
            round: self.round,
            theme: deal.theme.clone(),
            names,
            seconds,
            toolset: deal.toolset,
            keep: deal.keep,
            canvas: deal.canvas,
        };
        // The clock follows from the host, which says it every second.
        Ok(vec![Say::Round(Frame::with(head, blobs)), self.players()])
    }

    /// Ends the game at the results: the table goes back to the lobby, its
    /// seats and their wins kept, and the host can start again from there.
    pub fn end_game(&mut self) -> Result<Vec<Say>, String> {
        match self.phase {
            Phase::Results => {
                self.phase = Phase::Lobby;
                self.handed.clear();
                Ok(vec![self.players()])
            }
            Phase::Lobby => Ok(Vec::new()),
            _ => Err("A round is running: the game ends at its results.".to_owned()),
        }
    }

    /// A player's picture, a PNG: on Done, or after time's up.
    pub fn done(&mut self, id: PlayerId, round: u32, png: Option<Blob>, now: Instant) -> Result<Vec<Say>, String> {
        if !matches!(self.phase, Phase::Compose { .. } | Phase::Collect { .. }) || round != self.round {
            return Err("It's too late to hand in a picture for this round.".to_owned());
        }
        let Some(seat) = self.seats.iter_mut().find(|s| s.id == id && s.playing) else {
            return Err("You're waiting for the next round.".to_owned());
        };
        if seat.done {
            return Err("You've already handed in your picture.".to_owned());
        }
        let png = png.filter(|png| is_png(png)).ok_or("A picture is handed in as a PNG.")?;
        seat.done = true;
        let name = seat.name.clone();
        self.handed.push(HandedIn { by: id, name, png, votes: BTreeMap::new() });
        let mut say = vec![self.players()];
        say.extend(self.moved_on(now));
        Ok(say)
    }

    /// Stars for the picture showing. Never for your own. Given again, they
    /// replace the last, until the picture moves on.
    pub fn vote(
        &mut self,
        id: PlayerId,
        round: u32,
        picture: u32,
        stars: u8,
        now: Instant,
    ) -> Result<Vec<Say>, String> {
        let Phase::Showing { at, .. } = self.phase else {
            return Err("No picture is showing.".to_owned());
        };
        if round != self.round || picture as usize != at {
            return Err("That picture isn't showing any more.".to_owned());
        }
        if !self.seats.iter().any(|s| s.id == id && s.playing) {
            return Err("You're waiting for the next round.".to_owned());
        }
        if !STARS.contains(&stars) {
            return Err(format!("A picture gets {} to {} stars.", STARS.start(), STARS.end()));
        }
        let shown = &mut self.handed[at];
        if shown.by == id {
            return Err("That's your own picture: you can't vote for it.".to_owned());
        }
        shown.votes.insert(id, stars);
        Ok(self.moved_on(now))
    }

    /// What the clock says to do now: time's up, the collecting's over, the
    /// next picture.
    pub fn tick(&mut self, now: Instant) -> Vec<Say> {
        match self.phase {
            Phase::Compose { ends } if now >= ends => {
                self.phase = Phase::Collect { ends: now + self.timing.collect };
                let mut say = vec![Say::Round(Frame::bare(ToPlayer::TimeUp { round: self.round })), self.players()];
                say.extend(self.moved_on(now));
                say
            }
            Phase::Collect { ends } if now >= ends => self.show_from(0, now),
            Phase::Showing { at, ends } if now >= ends => self.show_from(at + 1, now),
            _ => Vec::new(),
        }
    }

    /// Moves on early when nobody is left to wait for: every player has
    /// handed in, or everyone who can vote on the picture showing has.
    fn moved_on(&mut self, now: Instant) -> Vec<Say> {
        match self.phase {
            Phase::Compose { .. } | Phase::Collect { .. } if self.playing().all(|s| s.done) => self.show_from(0, now),
            Phase::Showing { at, .. } => {
                let shown = &self.handed[at];
                let all_voted = self.playing().filter(|s| s.id != shown.by).all(|s| shown.votes.contains_key(&s.id));
                if all_voted { self.show_from(at + 1, now) } else { Vec::new() }
            }
            _ => Vec::new(),
        }
    }

    /// Who [`Say::Round`] goes to.
    pub fn playing_ids(&self) -> Vec<PlayerId> {
        self.playing().map(|s| s.id).collect()
    }

    fn playing(&self) -> impl Iterator<Item = &Sitting> {
        self.seats.iter().filter(|s| s.playing)
    }

    /// Shows picture `at`, shuffling them first when it's the first; past
    /// the last, the results.
    fn show_from(&mut self, at: usize, now: Instant) -> Vec<Say> {
        if at == 0 {
            if self.handed.is_empty() {
                return self.end("No pictures were handed in: the round is over.");
            }
            self.rng.shuffle(&mut self.handed);
        }
        if at >= self.handed.len() {
            return self.results();
        }
        self.phase = Phase::Showing { at, ends: now + self.timing.show };
        let shown = &self.handed[at];
        let (round, of, seconds) = (self.round, self.handed.len() as u32, self.timing.show.as_secs() as u32);
        let mut say: Vec<Say> = self
            .seats
            .iter()
            .map(|seat| {
                let head = ToPlayer::Show { round, picture: at as u32, of, seconds, yours: seat.id == shown.by };
                Say::One(seat.id, Frame::with(head, vec![shown.png.clone()]))
            })
            .collect();
        say.push(self.players());
        say
    }

    /// Each picture's mean, the highest winning, a tie sharing it, and a
    /// win on each winner's seat. A player who gave no stars gave no vote:
    /// the mean is of the stars given, never counting a missing one as 0.
    fn results(&mut self) -> Vec<Say> {
        let means: Vec<Option<f32>> = self
            .handed
            .iter()
            .map(|h| {
                let total: u32 = h.votes.values().map(|&s| u32::from(s)).sum();
                (!h.votes.is_empty()).then(|| total as f32 / h.votes.len() as f32)
            })
            .collect();
        let best =
            means.iter().flatten().copied().fold(None, |best: Option<f32>, m| Some(best.map_or(m, |b| b.max(m))));
        let rows = self
            .handed
            .iter()
            .zip(&means)
            .enumerate()
            .map(|(at, (h, &mean))| Row {
                picture: at as u32,
                by: h.by,
                name: h.name.clone(),
                mean,
                votes: h.votes.len() as u32,
                winner: mean.is_some() && mean == best,
            })
            .collect::<Vec<Row>>();
        for row in rows.iter().filter(|row| row.winner) {
            // A winner who has left takes no seat to tally on.
            if let Some(seat) = self.seats.iter_mut().find(|s| s.id == row.by) {
                seat.wins += 1;
            }
        }
        self.phase = Phase::Results;
        let pictures = self.handed.iter().map(|h| h.png.clone()).collect();
        vec![Say::All(Frame::with(ToPlayer::Results { round: self.round, rows }, pictures)), self.players()]
    }

    fn end(&mut self, reason: &str) -> Vec<Say> {
        self.phase = Phase::Lobby;
        self.handed.clear();
        for seat in &mut self.seats {
            seat.done = false;
        }
        vec![Say::All(Frame::bare(ToPlayer::Ended { reason: reason.to_owned() })), self.players()]
    }

    fn players(&self) -> Say {
        Say::All(Frame::bare(ToPlayer::Players { players: self.seats(), round: self.round, stage: self.stage() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deal::Picture;

    fn deal() -> Deal {
        let pictures = (0..crate::deal::PICTURES)
            .map(|n| Picture { name: format!("{n}.png"), bytes: Blob::from(vec![n as u8]) })
            .collect();
        Deal {
            theme: "rain".to_owned(),
            pictures,
            toolset: crate::wire::Toolset::default(),
            keep: crate::wire::Keep::default(),
            canvas: crate::wire::Shape::default(),
        }
    }

    fn png(tag: u8) -> Option<Blob> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.push(tag);
        Some(Blob::from(bytes))
    }

    fn table(names: &[&str]) -> (Table, Vec<PlayerId>) {
        let mut table = Table::seeded(Timing::default(), 7);
        let ids = names.iter().map(|name| table.seat(name).expect("seat").0).collect();
        (table, ids)
    }

    #[test]
    fn a_round_needs_two() {
        let now = Instant::now();
        let (mut table, _) = table(&["ann"]);
        assert!(table.start(&deal(), now).is_err());
        table.seat("bo").expect("seat");
        assert!(table.start(&deal(), now).is_ok());
        assert_eq!(table.stage(), Stage::Compose);
    }

    #[test]
    fn names_are_kept_short_and_apart() {
        let (mut table, _) = table(&["ann"]);
        table.seat("  ann ").expect("seat");
        table.seat(&"x".repeat(40)).expect("seat");
        let names: Vec<String> = table.seats().into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["ann", "ann 2", &"x".repeat(MAX_NAME)]);
        assert!(table.seat("   ").is_err());
    }

    #[test]
    fn a_full_table_refuses() {
        let names: Vec<String> = (0..MAX_PLAYERS).map(|n| format!("p{n}")).collect();
        let (mut table, _) = table(&names.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(table.seat("one more").is_err());
    }

    #[test]
    fn the_clock_runs_out_and_waits_to_collect() {
        let now = Instant::now();
        let (mut table, ids) = table(&["ann", "bo"]);
        table.start(&deal(), now).expect("start");
        assert!(table.tick(now + Duration::from_secs(299)).is_empty());
        let say = table.tick(now + Duration::from_secs(300));
        assert!(say.contains(&Say::Round(Frame::bare(ToPlayer::TimeUp { round: 1 }))));
        assert_eq!(table.stage(), Stage::Collect);
        // One canvas comes in; the other never does, and the host shows
        // what it has.
        table.done(ids[0], 1, png(0), now + Duration::from_secs(301)).expect("done");
        table.tick(now + Duration::from_secs(310));
        assert_eq!(table.stage(), Stage::Showing);
    }

    #[test]
    fn a_hand_in_must_be_a_png_and_only_once() {
        let now = Instant::now();
        let (mut table, ids) = table(&["ann", "bo", "cy"]);
        table.start(&deal(), now).expect("start");
        assert!(table.done(ids[0], 1, Some(Blob::from(&b"GIF89a"[..])), now).is_err());
        table.done(ids[0], 1, png(0), now).expect("done");
        assert!(table.done(ids[0], 1, png(0), now).is_err());
    }

    #[test]
    fn nothing_handed_in_ends_the_round() {
        let now = Instant::now();
        let (mut table, _) = table(&["ann", "bo"]);
        table.start(&deal(), now).expect("start");
        table.tick(now + Duration::from_secs(300));
        let say = table.tick(now + Duration::from_secs(310));
        assert!(say.iter().any(|s| matches!(s, Say::All(f) if matches!(f.head, ToPlayer::Ended { .. }))));
        assert_eq!(table.stage(), Stage::Lobby);
        assert!(table.start(&deal(), now).is_ok());
    }

    #[test]
    fn a_picture_nobody_rated_has_no_mean_and_cannot_win() {
        let now = Instant::now();
        let (mut table, ids) = table(&["ann", "bo"]);
        table.start(&deal(), now).expect("start");
        table.done(ids[0], 1, png(0), now).expect("done");
        table.done(ids[1], 1, png(1), now).expect("done");
        // Each shown in turn; only the first is rated, then the clock moves on.
        let first_by = table.handed[0].by;
        let voter = if first_by == ids[0] { ids[1] } else { ids[0] };
        table.vote(voter, 1, 0, 3, now).expect("vote");
        let say = table.tick(now + Duration::from_secs(60));
        let Some(Say::All(Frame { head: ToPlayer::Results { rows, .. }, .. })) = say.first() else {
            panic!("results: {say:?}");
        };
        assert_eq!((rows[0].mean, rows[0].winner), (Some(3.0), true));
        assert_eq!((rows[1].mean, rows[1].winner), (None, false));
    }

    /// The results said by `say`.
    fn rows_of(say: &[Say]) -> Vec<Row> {
        say.iter()
            .find_map(|s| match s {
                Say::All(Frame { head: ToPlayer::Results { rows, .. }, .. }) => Some(rows.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no results in {say:?}"))
    }

    /// Plays a round where everyone hands in, and each picture showing is
    /// rated by everyone else with `stars(maker, voter)` (`None`: no vote),
    /// the clock moving each on. Returns its results.
    fn play(table: &mut Table, now: &mut Instant, stars: impl Fn(PlayerId, PlayerId) -> Option<u8>) -> Vec<Row> {
        table.start(&deal(), *now).expect("start");
        let round = table.round();
        let ids = table.playing_ids();
        for (n, id) in ids.iter().enumerate() {
            table.done(*id, round, png(n as u8), *now).expect("done");
        }
        let mut said = Vec::new();
        for at in 0..ids.len() {
            let maker = table.handed[at].by;
            assert!(table.vote(maker, round, at as u32, 5, *now).is_err(), "never your own");
            for voter in ids.iter().copied().filter(|&v| v != maker) {
                if let Some(given) = stars(maker, voter) {
                    said.extend(table.vote(voter, round, at as u32, given, *now).expect("vote"));
                }
            }
            // Not everyone voted: the clock moves it on.
            if matches!(table.phase, Phase::Showing { at: showing, .. } if showing == at) {
                *now += table.timing.show;
                said.extend(table.tick(*now));
            }
        }
        assert_eq!(table.stage(), Stage::Results);
        rows_of(&said)
    }

    fn row(rows: &[Row], by: PlayerId) -> &Row {
        rows.iter().find(|r| r.by == by).expect("a row")
    }

    #[test]
    fn a_missing_vote_is_no_vote_not_a_zero() {
        let mut now = Instant::now();
        let (mut table, ids) = table(&["ann", "bo", "cy"]);
        let (ann, bo, cy) = (ids[0], ids[1], ids[2]);
        // cy gives ann's picture nothing; everything else gets 4 or 2.
        let rows = play(&mut table, &mut now, |maker, voter| match (maker, voter) {
            (m, v) if m == ann && v == cy => None,
            (m, _) if m == ann => Some(5),
            _ => Some(2),
        });
        assert_eq!((row(&rows, ann).mean, row(&rows, ann).votes), (Some(5.0), 1), "the mean of the stars given");
        assert_eq!((row(&rows, bo).mean, row(&rows, bo).votes), (Some(2.0), 2));
        assert_eq!(row(&rows, cy).mean, Some(2.0));
        assert!(row(&rows, ann).winner && !row(&rows, bo).winner);
    }

    #[test]
    fn a_vote_changes_until_the_picture_moves_on() {
        let now = Instant::now();
        let (mut table, ids) = table(&["ann", "bo", "cy"]);
        table.start(&deal(), now).expect("start");
        for (n, id) in ids.iter().enumerate() {
            table.done(*id, 1, png(n as u8), now).expect("done");
        }
        let maker = table.handed[0].by;
        let voters: Vec<PlayerId> = ids.iter().copied().filter(|&v| v != maker).collect();
        table.vote(voters[0], 1, 0, 1, now).expect("vote");
        table.vote(voters[0], 1, 0, 4, now).expect("a change");
        assert_eq!(table.handed[0].votes[&voters[0]], 4);
        // The last voter moves it on: a vote for it now is too late.
        table.vote(voters[1], 1, 0, 4, now).expect("vote");
        assert!(table.vote(voters[0], 1, 0, 2, now).is_err());
    }

    #[test]
    fn the_wins_are_tallied_across_rounds() {
        let mut now = Instant::now();
        let (mut table, ids) = table(&["ann", "bo", "cy"]);
        let (ann, bo) = (ids[0], ids[1]);
        let wins = |table: &Table| table.seats().iter().map(|s| (s.name.clone(), s.wins)).collect::<Vec<_>>();
        // Round 1: ann's alone is the best.
        let rows = play(&mut table, &mut now, |maker, _| Some(if maker == ann { 5 } else { 3 }));
        assert_eq!(rows.iter().filter(|r| r.winner).count(), 1);
        assert_eq!(wins(&table), [("ann".to_owned(), 1), ("bo".to_owned(), 0), ("cy".to_owned(), 0)]);
        // A late joiner comes in at the results, with none; the next round
        // deals them in. Round 2: ann and bo tie, a win each.
        table.seat("di").expect("seat");
        let rows = play(&mut table, &mut now, |maker, _| Some(if maker == ann || maker == bo { 4 } else { 1 }));
        assert_eq!(rows.len(), 4, "di played");
        assert_eq!(
            wins(&table),
            [("ann".to_owned(), 2), ("bo".to_owned(), 1), ("cy".to_owned(), 0), ("di".to_owned(), 0)]
        );
        // The end of the game: back to the lobby, the tally kept.
        assert_eq!(table.end_game().expect("end").len(), 1);
        assert_eq!(table.stage(), Stage::Lobby);
        assert_eq!(wins(&table)[0], ("ann".to_owned(), 2));
        table.start(&deal(), now).expect("again");
        assert!(table.end_game().is_err(), "not while a round runs");
    }

    #[test]
    fn the_results_carry_every_picture_in_their_order() {
        let mut now = Instant::now();
        let (mut table, _) = table(&["ann", "bo"]);
        table.start(&deal(), now).expect("start");
        let ids = table.playing_ids();
        for (n, id) in ids.iter().enumerate() {
            table.done(*id, 1, png(n as u8), now).expect("done");
        }
        now += Duration::from_secs(60);
        table.tick(now);
        let said = table.tick(now + Duration::from_secs(60));
        let Some(Say::All(Frame { head: ToPlayer::Results { rows, .. }, blobs })) = said.first() else {
            panic!("results: {said:?}");
        };
        assert_eq!(blobs.len(), rows.len());
        for (row, blob) in rows.iter().zip(blobs) {
            assert_eq!(*blob, table.handed[row.picture as usize].png);
        }
    }
}
