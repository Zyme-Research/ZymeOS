//! The themes a round is dealt, one at random: plain words and short
//! phrases, open enough that five unrelated pictures can answer them.

/// Every theme, in no order.
pub const THEMES: [&str; 40] = [
    "rain",
    "the night shift",
    "a quiet room",
    "lost and found",
    "heat",
    "the last day of summer",
    "machines",
    "a secret",
    "home",
    "falling",
    "the crowd",
    "something borrowed",
    "flood",
    "a long way down",
    "sleep",
    "the garden",
    "noise",
    "an empty stage",
    "teeth",
    "the weekend",
    "glass",
    "a map of nowhere",
    "fever",
    "after the party",
    "the sea",
    "a stranger",
    "rust",
    "the future",
    "small hours",
    "a portrait",
    "weather",
    "the city at dawn",
    "gold",
    "a broken promise",
    "animals",
    "inside out",
    "a holiday",
    "the end of the world",
    "smoke",
    "first love",
];

/// One theme at random, never `last` (the round before's): the next round
/// is a new theme.
pub fn pick(rng: &mut fastrand::Rng, last: Option<&str>) -> &'static str {
    let others: Vec<&'static str> = THEMES.into_iter().filter(|theme| Some(*theme) != last).collect();
    others[rng.usize(..others.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_theme_is_a_new_one() {
        let mut rng = fastrand::Rng::with_seed(3);
        for _ in 0..200 {
            assert_ne!(pick(&mut rng, Some("rain")), "rain");
        }
    }
}
