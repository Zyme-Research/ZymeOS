//! The end of a round ([280]): the showing, the stars and the results, with
//! no Slint here so their rules are tested without a display.
//!
//! The library decides the beats (`apps/impress.md` §3): the host shows each
//! picture to every machine at once, in its one shuffled order and without a
//! name, for 15 s or until everyone who can rate it has; the stars are given
//! while it shows. This module only keeps what a machine shows of it: the
//! picture read once, the stars you gave it, the time it has left, and the
//! results ranked.

use std::cmp::Ordering;
use std::time::{Duration, Instant};

use image::RgbaImage;
use zyme_impress::join::Shown;
use zyme_impress::wire::{Blob, Row, Seat};

use crate::building;

/// A result's thumbnail, its longer side in pixels: twice its size on
/// screen, as the strip's.
pub const THUMB: u32 = 192;

/// A result's picture for the plinth and the opened picture ([502]), its
/// longer side in pixels: the opened picture's 600 at 1280 × 800, and room
/// for a larger window, at half the 2000 px handed in.
pub const LARGE: u32 = 1000;

/// The picture on show here, read once as it came.
pub struct OnShow {
    pub round: u32,
    /// Its place in the showing, from 0, of `of`.
    pub picture: u32,
    pub of: u32,
    /// Yours: it shows "Yours" and takes no stars.
    pub yours: bool,
    /// `None` for a picture that couldn't be read.
    pub pixels: Option<RgbaImage>,
    /// The stars you gave it, changeable until it moves on.
    pub stars: Option<u8>,
    /// When it came, and for how long the host shows it at most.
    came: Instant,
    seconds: u32,
}

impl OnShow {
    pub fn read(shown: &Shown, came: Instant) -> OnShow {
        OnShow {
            round: shown.round,
            picture: shown.picture,
            of: shown.of,
            yours: shown.yours,
            pixels: image::load_from_memory(&shown.png).ok().map(|image| image.into_rgba8()),
            stars: None,
            came,
            seconds: shown.seconds,
        }
    }

    /// The time it has left on show, as this machine counts it from when it
    /// came. The host moves it on, sooner when everyone has rated it.
    pub fn left(&self, now: Instant) -> Duration {
        Duration::from_secs(u64::from(self.seconds)).saturating_sub(now.saturating_duration_since(self.came))
    }
}

/// One line of the results: the row as the host counted it, and its
/// picture shrunk, for the list and larger for the plinth.
pub struct Placed {
    pub row: Row,
    pub thumb: Option<RgbaImage>,
    pub picture: Option<RgbaImage>,
}

/// The results, highest mean first; a picture nobody rated last; equals in
/// the order they were shown. The host's rows, so every screen ranks them
/// the same.
pub fn rank(rows: &[Row], pictures: &[Blob]) -> Vec<Placed> {
    let mut placed: Vec<Placed> = rows
        .iter()
        .enumerate()
        .map(|(at, row)| {
            let picture = pictures
                .get(at)
                .and_then(|png| image::load_from_memory(png).ok())
                .map(|image| building::thumbnail(&image.into_rgba8(), LARGE));
            let thumb = picture.as_ref().map(|picture| building::thumbnail(picture, THUMB));
            Placed { row: row.clone(), thumb, picture }
        })
        .collect();
    placed.sort_by(|a, b| higher(a.row.mean, b.row.mean).then(a.row.picture.cmp(&b.row.picture)));
    placed
}

/// The higher mean first, no mean after every mean.
fn higher(a: Option<f32>, b: Option<f32>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => b.total_cmp(&a),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// A mean as the results show it, to one place: `4.5`, or `no stars`.
pub fn mean(mean: Option<f32>) -> String {
    mean.map_or_else(|| "no stars".to_owned(), |mean| format!("{mean:.1}"))
}

/// The winners' names set together, as the plinth's side says them: "ann",
/// "ann and bo", "ann, bo and cy", and past three "ann, bo, cy and 2 more".
pub fn names_together(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first, second] => format!("{first} and {second}"),
        [first, second, third] => format!("{first}, {second} and {third}"),
        [first, second, third, rest @ ..] => format!("{first}, {second}, {third} and {} more", rest.len()),
    }
}

/// The winners' votes beside their mean: "from 2 votes" for one, "each
/// from 2 votes" for a tie that had as many, "from 2 to 3 votes" for one
/// that didn't. Empty with no winner.
pub fn winner_votes(votes: &[u32]) -> String {
    let (Some(&least), Some(&most)) = (votes.iter().min(), votes.iter().max()) else { return String::new() };
    let unit = |n: u32| if n == 1 { "vote" } else { "votes" };
    match votes.len() {
        1 => format!("from {least} {}", unit(least)),
        _ if least == most => format!("each from {least} {}", unit(least)),
        _ => format!("from {least} to {most} votes"),
    }
}

/// The results' foot: who is at the table and the wins so far, most first,
/// those with none left out: "3 AT THE TABLE · WINS: bo 2, ann 1".
pub fn tally_line(players: &[Seat]) -> String {
    let wins: Vec<String> = tally(players)
        .into_iter()
        .filter(|seat| seat.wins > 0)
        .map(|seat| format!("{} {}", seat.name, seat.wins))
        .collect();
    let table = format!("{} AT THE TABLE", players.len());
    if wins.is_empty() { table } else { format!("{table} · WINS: {}", wins.join(", ")) }
}

/// The mean to the nearest star, 0 to 5, for the winner's stars.
pub fn stars(mean: Option<f32>) -> u8 {
    mean.map_or(0, |mean| mean.round().clamp(0.0, 5.0) as u8)
}

/// The table's wins so far, most first, equals in their seats' order.
pub fn tally(players: &[Seat]) -> Vec<&Seat> {
    let mut tally: Vec<&Seat> = players.iter().collect();
    tally.sort_by_key(|seat| std::cmp::Reverse(seat.wins));
    tally
}

/// Stars from a key: `1` to `5`.
pub fn stars_of(key: &str) -> Option<u8> {
    let stars = key.parse::<u8>().ok()?;
    zyme_impress::rules::STARS.contains(&stars).then_some(stars)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(picture: u32, name: &str, mean: Option<f32>) -> Row {
        Row { picture, by: picture + 1, name: name.to_owned(), mean, votes: 2, winner: false }
    }

    #[test]
    fn the_results_rank_highest_first_and_unrated_last() {
        let rows = [row(0, "ann", Some(3.0)), row(1, "bo", None), row(2, "cy", Some(4.5)), row(3, "di", Some(3.0))];
        let names: Vec<String> = rank(&rows, &[]).into_iter().map(|p| p.row.name).collect();
        assert_eq!(names, ["cy", "ann", "di", "bo"]);
    }

    #[test]
    fn the_winners_names_are_set_together() {
        assert_eq!(names_together(&["ann"]), "ann");
        assert_eq!(names_together(&["ann", "bo"]), "ann and bo");
        assert_eq!(names_together(&["ann", "bo", "cy"]), "ann, bo and cy");
        assert_eq!(names_together(&["ann", "bo", "cy", "di", "eli"]), "ann, bo, cy and 2 more");
        assert_eq!(names_together(&[]), "");
    }

    #[test]
    fn the_winners_votes_read_for_one_and_for_a_tie() {
        assert_eq!(winner_votes(&[15]), "from 15 votes");
        assert_eq!(winner_votes(&[1]), "from 1 vote");
        assert_eq!(winner_votes(&[2, 2]), "each from 2 votes");
        assert_eq!(winner_votes(&[2, 3, 2]), "from 2 to 3 votes");
        assert_eq!(winner_votes(&[]), "");
        assert_eq!((stars(Some(4.8)), stars(Some(2.4)), stars(None)), (5, 2, 0));
    }

    #[test]
    fn the_foot_says_the_table_and_its_wins() {
        let seat =
            |id: u32, name: &str, wins: u32| Seat { id, name: name.to_owned(), waiting: false, done: false, wins };
        let players = [seat(1, "ann", 1), seat(2, "bo", 2), seat(3, "cy", 0)];
        assert_eq!(tally_line(&players), "3 AT THE TABLE · WINS: bo 2, ann 1");
        assert_eq!(tally_line(&players[2..]), "1 AT THE TABLE");
    }

    #[test]
    fn a_mean_reads_to_one_place() {
        assert_eq!(mean(Some(4.0)), "4.0");
        assert_eq!(mean(Some(11.0 / 3.0)), "3.7");
        assert_eq!(mean(None), "no stars");
    }

    #[test]
    fn the_keys_give_one_to_five_stars() {
        assert_eq!(stars_of("1"), Some(1));
        assert_eq!(stars_of("5"), Some(5));
        assert_eq!(stars_of("0"), None);
        assert_eq!(stars_of("6"), None);
        assert_eq!(stars_of("a"), None);
    }

    #[test]
    fn a_showing_counts_down_from_when_it_came() {
        let came = Instant::now();
        let shown = Shown { round: 1, picture: 0, of: 3, seconds: 15, yours: false, png: Blob::from(&b"x"[..]) };
        let on = OnShow::read(&shown, came);
        assert!(on.pixels.is_none(), "unreadable shows as such");
        assert_eq!(on.left(came + Duration::from_secs(5)), Duration::from_secs(10));
        assert_eq!(on.left(came + Duration::from_secs(20)), Duration::ZERO);
    }
}
