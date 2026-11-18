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

/// One theme at random.
pub fn pick(rng: &mut fastrand::Rng) -> &'static str {
    THEMES[rng.usize(..THEMES.len())]
}
