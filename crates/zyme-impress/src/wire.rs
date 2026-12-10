//! How machines talk: plain TCP, one frame per message, each frame
//! length-prefixed so a reader always knows how much to read.
//!
//! ```text
//! u32 head length | head (JSON) | u32 picture count | (u32 length | bytes)…
//! ```
//!
//! Every number is big-endian. The head is a small JSON object, tagged by
//! `kind` ([`ToHost`], [`ToPlayer`]); pictures ride beside it as raw bytes
//! rather than inside the JSON, so a 10 MB scan isn't 40 MB of numbers. A
//! frame says how many pictures it carries: the five of a deal, the one of a
//! hand-in or a showing, none for the rest.

use std::io::{self, Read, Write};
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The wire's version: a host refuses a player who speaks another. 2 since
/// [280]: a seat carries its wins, and the results every picture. 3 since
/// [290]: the deal carries the round's toolset, which a machine on 2 would
/// ignore and build with the wrong tools. 4 since [506]: the deal carries
/// which finished pictures every machine saves ([`Keep`]), which a machine on
/// 3 would ignore and save the wrong ones. 5 since [508]: the deal carries
/// the canvas's shape ([`Shape`]), which a machine on 4 would ignore and
/// build a square beside everyone else's landscape.
pub const VERSION: u32 = 5;

/// The TCP port a host listens on, if it's free (else any the system
/// gives: the host shows which).
pub const PORT: u16 = 47277;

/// A picture's bytes, shared between every frame that sends it.
pub type Blob = Arc<[u8]>;

/// Who a player is to the host, for the round it's in. Numbers aren't
/// reused while the host runs.
pub type PlayerId = u32;

/// The most a frame may carry: its head, how many pictures, and each
/// picture. A frame claiming more is refused at the length that claims it,
/// and a buffer grows as its bytes arrive rather than at the size claimed,
/// so a stray connection can't eat memory ([530]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub head: u32,
    pub blobs: u32,
    pub blob: u32,
}

impl Limits {
    /// A connection's first frame, before it is seated: a [`ToHost::Hello`]
    /// with a small head and no pictures. A name is 24 characters at most
    /// once seated (`rules::MAX_NAME`); 4 KiB leaves room for any spelling.
    pub const HELLO: Limits = Limits { head: 4 << 10, blobs: 0, blob: 0 };

    /// From a seated player: one picture at most, a hand-in. The largest is
    /// a 2000 × 2000 canvas flattened to an RGBA PNG, 16 MB of pixels before
    /// compression; 32 MiB keeps room to spare.
    pub const FROM_PLAYER: Limits = Limits { head: 64 << 10, blobs: 1, blob: 32 << 20 };

    /// From the host: a deal's five pictures, read as they are from the
    /// input folder (a scan can be large), or the results' one per seat
    /// (`rules::MAX_PLAYERS`, 12).
    pub const FROM_HOST: Limits = Limits { head: 1 << 20, blobs: 16, blob: 256 << 20 };
}

/// One message: its head and the pictures it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame<T> {
    pub head: T,
    pub blobs: Vec<Blob>,
}

impl<T> Frame<T> {
    /// A message with no pictures.
    pub fn bare(head: T) -> Frame<T> {
        Frame { head, blobs: Vec::new() }
    }

    pub fn with(head: T, blobs: Vec<Blob>) -> Frame<T> {
        Frame { head, blobs }
    }
}

/// What a player sends the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToHost {
    /// The first frame on a connection: who this is.
    Hello { name: String, version: u32 },
    /// The player's picture, flattened to a PNG, its one blob: on Done, or
    /// when the host says time's up.
    Done { round: u32 },
    /// Stars for the picture showing now.
    Vote { round: u32, picture: u32, stars: u8 },
    /// Said every few seconds of quiet, so the host can tell a machine that
    /// went away from one that has nothing to say.
    Ping,
}

/// What the host sends a player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToPlayer {
    /// Seated: this is your number.
    Welcome {
        you: PlayerId,
        version: u32,
    },
    /// Not seated (full, a wrong version, no name); the host then closes.
    Refused {
        reason: String,
    },
    /// Who is at the table now, and where the round is.
    Players {
        players: Vec<Seat>,
        round: u32,
        stage: Stage,
    },
    /// The round's five pictures (the blobs, in the order of `names`) and
    /// its theme, empty when the host deals without one ([289]: an empty
    /// string was always a theme the frame could carry, so the version
    /// stays), the tools everyone builds with ([290]), which finished
    /// pictures every machine saves ([506]) and the canvas's shape ([508]).
    /// Sent to the round's players only.
    Deal {
        round: u32,
        theme: String,
        names: Vec<String>,
        seconds: u32,
        toolset: Toolset,
        keep: Keep,
        canvas: Shape,
    },
    /// The time the host's clock says is left to compose.
    Clock {
        round: u32,
        left_ms: u64,
    },
    /// Compose is over: hand in whatever is on the canvas.
    TimeUp {
        round: u32,
    },
    /// One picture shown, its blob, without a name: `picture` of `of`, for
    /// `seconds`. `yours` only to the one who made it, so the window can
    /// leave its stars off.
    Show {
        round: u32,
        picture: u32,
        of: u32,
        seconds: u32,
        yours: bool,
    },
    /// A hand-in or a vote refused; the round goes on.
    Refusal {
        reason: String,
    },
    /// Every picture's stars, names revealed, and every picture (the
    /// blobs, in the order of `rows`): a player who joined during the
    /// showing missed some, and each keeps the winner.
    Results {
        round: u32,
        rows: Vec<Row>,
    },
    /// The round stopped early (too few players left, nothing handed in);
    /// the table is back in the lobby.
    Ended {
        reason: String,
    },
    Ping,
}

/// The tools a round is built with, the host's choice and the same for
/// every player ([290]): how much of Z's canvas the building has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Toolset {
    /// All of Z's canvas tools and commands: selections, masks,
    /// transforms, adjust, adjustment layers, the brushes, layers, undo.
    #[default]
    Full,
    /// Promise's rules: no undo, no masks, no layer stack; a picture in
    /// hand over a ground, every gesture baked into the pixels.
    Promise,
    /// Move, Erase, Blur, Smieer, a simple Select and Adjust, with the
    /// layer order, delete, undo and redo.
    Minimal,
}

impl Toolset {
    /// In the order the host's chooser offers them, the default first.
    pub const ALL: [Toolset; 3] = [Toolset::Full, Toolset::Promise, Toolset::Minimal];

    /// Its name on every screen.
    pub fn name(self) -> &'static str {
        match self {
            Toolset::Full => "Full",
            Toolset::Promise => "Promise",
            Toolset::Minimal => "Minimal",
        }
    }

    /// What it means, in a line, under the host's chooser.
    pub fn line(self) -> &'static str {
        match self {
            Toolset::Full => "All of Z's tools: selections, masks, adjustment layers, every brush, layers and undo.",
            Toolset::Promise => {
                "Promise's rules: no undo, no layers. A picture in hand over a ground, every mark for good."
            }
            Toolset::Minimal => "Move, Erase, Blur, Smieer, a simple Select and Adjust, with layers and undo.",
        }
    }

    /// Its name in `impress.json` and on the wire: never changed.
    pub fn id(self) -> &'static str {
        match self {
            Toolset::Full => "full",
            Toolset::Promise => "promise",
            Toolset::Minimal => "minimal",
        }
    }

    pub fn from_id(id: &str) -> Option<Toolset> {
        Toolset::ALL.into_iter().find(|toolset| toolset.id() == id)
    }
}

/// Which finished pictures every machine saves in its output folder at the
/// end of a round ([506]): the host's choice and the same for every player,
/// as the toolset is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// Only the picture this machine handed in.
    Own,
    /// Your own, as handed in, and the winner (each, in a tie) at the
    /// results: the default, by the author's ruling of 7 December 2026.
    #[default]
    Winner,
    /// Every picture handed in that round, your own included once.
    All,
}

impl Keep {
    /// In the order the host's chooser offers them.
    pub const ALL: [Keep; 3] = [Keep::Own, Keep::Winner, Keep::All];

    /// Its name on the host's chooser.
    pub fn name(self) -> &'static str {
        match self {
            Keep::Own => "Only your own",
            Keep::Winner => "Your own and the winner",
            Keep::All => "Every composition",
        }
    }

    /// What it means, in a line, under the host's chooser.
    pub fn line(self) -> &'static str {
        match self {
            Keep::Own => "Each machine saves only the picture it handed in, not even the winner's.",
            Keep::Winner => "Each machine saves its own picture, and the winner at the results.",
            Keep::All => "Every picture handed in is saved on every machine, each with its maker's name.",
        }
    }

    /// How a round's screens say it, beside the toolset: "SAVES YOUR OWN".
    pub fn said(self) -> &'static str {
        match self {
            Keep::Own => "SAVES YOUR OWN",
            Keep::Winner => "SAVES YOURS + THE WINNER",
            Keep::All => "SAVES EVERY ONE",
        }
    }

    /// Its name in `impress.json` and on the wire: never changed.
    pub fn id(self) -> &'static str {
        match self {
            Keep::Own => "own",
            Keep::Winner => "winner",
            Keep::All => "all",
        }
    }

    pub fn from_id(id: &str) -> Option<Keep> {
        Keep::ALL.into_iter().find(|keep| keep.id() == id)
    }
}

/// The canvas's long side, in pixels, in every shape: Z's default canvas's
/// long side (1600 × 2000), so a dealt picture lands at the size it would in
/// Z, and a flattened hand-in stays a few megabytes.
pub const LONG: u32 = 2000;

/// The canvas's short side in the 4:3 shapes.
pub const SHORT: u32 = LONG / 4 * 3;

/// The canvas's shape for a round ([508]): the host's choice and the same
/// for every player, as the toolset is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// 4:3, wider than tall, 2000 × 1500: the default, by the author's
    /// ruling of 7 December 2026.
    #[default]
    Landscape,
    /// 4:3, taller than wide, 1500 × 2000.
    Portrait,
    /// 2000 × 2000, every round's canvas before [508].
    Square,
}

impl Shape {
    /// In the order the host's chooser offers them.
    pub const ALL: [Shape; 3] = [Shape::Landscape, Shape::Portrait, Shape::Square];

    /// The canvas's width and height, in pixels.
    pub fn size(self) -> (u32, u32) {
        match self {
            Shape::Landscape => (LONG, SHORT),
            Shape::Portrait => (SHORT, LONG),
            Shape::Square => (LONG, LONG),
        }
    }

    /// Its name on the host's chooser, and (lower-cased) in the lobby line.
    pub fn name(self) -> &'static str {
        match self {
            Shape::Landscape => "Landscape 4:3",
            Shape::Portrait => "Portrait 3:4",
            Shape::Square => "Square 1:1",
        }
    }

    /// What it means, in a line, under the host's chooser.
    pub fn line(self) -> &'static str {
        match self {
            Shape::Landscape => "Every canvas is 2000 × 1500, wider than tall.",
            Shape::Portrait => "Every canvas is 1500 × 2000, taller than wide.",
            Shape::Square => "Every canvas is 2000 × 2000.",
        }
    }

    /// Its ratio, width to height: how the building's top bar says it
    /// beside the toolset, where there's no room for the word.
    pub fn ratio(self) -> &'static str {
        match self {
            Shape::Landscape => "4:3",
            Shape::Portrait => "3:4",
            Shape::Square => "1:1",
        }
    }

    /// Its name in `impress.json` and on the wire: never changed.
    pub fn id(self) -> &'static str {
        match self {
            Shape::Landscape => "landscape",
            Shape::Portrait => "portrait",
            Shape::Square => "square",
        }
    }

    pub fn from_id(id: &str) -> Option<Shape> {
        Shape::ALL.into_iter().find(|shape| shape.id() == id)
    }
}

/// A seat at the table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub id: PlayerId,
    pub name: String,
    /// Joined while a round ran: plays from the next one.
    pub waiting: bool,
    /// Has handed in this round's picture.
    pub done: bool,
    /// Rounds won at this table so far, a shared win counting for each.
    pub wins: u32,
}

/// Where a round is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Before the first round, or after one stopped early.
    Lobby,
    /// The clock is running.
    Compose,
    /// Time's up; the host waits a moment for every canvas.
    Collect,
    /// The pictures shown one at a time, each voted on as it shows.
    Showing,
    /// The stars counted; the host starts the next round from here, or
    /// ends the game back to the lobby.
    Results,
}

/// One picture's stars, in the order they were shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// Its place in the showing, from 0.
    pub picture: u32,
    pub by: PlayerId,
    pub name: String,
    /// The mean of the stars it got; `None` if nobody rated it.
    pub mean: Option<f32>,
    pub votes: u32,
    /// The highest mean; a tie shares it.
    pub winner: bool,
}

/// Writes `frame` whole.
pub fn write<T: Serialize>(to: &mut impl Write, frame: &Frame<T>) -> io::Result<()> {
    let head = serde_json::to_vec(&frame.head).map_err(io::Error::other)?;
    let mut prefix = Vec::with_capacity(head.len() + 8);
    prefix.extend_from_slice(&length(head.len())?.to_be_bytes());
    prefix.extend_from_slice(&head);
    prefix.extend_from_slice(&length(frame.blobs.len())?.to_be_bytes());
    to.write_all(&prefix)?;
    for blob in &frame.blobs {
        to.write_all(&length(blob.len())?.to_be_bytes())?;
        to.write_all(blob)?;
    }
    to.flush()
}

/// Reads one frame within `limits`. A frame larger than the limits, or a
/// head that isn't the message expected, is an `InvalidData` error: the
/// connection is then dropped, as a machine that went away is.
pub fn read<T: DeserializeOwned>(from: &mut impl Read, limits: Limits) -> io::Result<Frame<T>> {
    let head_len = read_len(from, limits.head)?;
    let head = read_bytes(from, head_len)?;
    let head = serde_json::from_slice(&head).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let count = read_len(from, limits.blobs)?;
    let mut blobs = Vec::with_capacity(count);
    for _ in 0..count {
        let len = read_len(from, limits.blob)?;
        blobs.push(Blob::from(read_bytes(from, len)?));
    }
    Ok(Frame { head, blobs })
}

/// Reads exactly `len` bytes into a buffer that grows as they arrive, so a
/// length claimed and never sent allocates nothing.
fn read_bytes(from: &mut impl Read, len: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    from.take(len as u64).read_to_end(&mut bytes)?;
    if bytes.len() < len {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "a frame ended early"));
    }
    Ok(bytes)
}

fn length(len: usize) -> io::Result<u32> {
    u32::try_from(len).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "too large to send"))
}

fn read_len(from: &mut impl Read, max: u32) -> io::Result<usize> {
    let mut bytes = [0; 4];
    from.read_exact(&mut bytes)?;
    let len = u32::from_be_bytes(bytes);
    if len > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("a frame claims {len} bytes, over {max}")));
    }
    Ok(len as usize)
}

/// Whether `bytes` start as a PNG does: a hand-in must be one.
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_reads_back_as_written() {
        let frame = Frame::with(ToHost::Done { round: 3 }, vec![Blob::from(&b"\x89PNG\r\n\x1a\nrest"[..])]);
        let mut bytes = Vec::new();
        write(&mut bytes, &frame).expect("write");
        assert_eq!(&bytes[..4], &(br#"{"kind":"done","round":3}"#.len() as u32).to_be_bytes());
        let back: Frame<ToHost> = read(&mut bytes.as_slice(), Limits::FROM_PLAYER).expect("read");
        assert_eq!(back, frame);
        assert!(is_png(&back.blobs[0]));
    }

    /// The deal says the round's toolset by a name that never changes.
    #[test]
    fn a_deal_carries_its_toolset() {
        for toolset in Toolset::ALL {
            let head = ToPlayer::Deal {
                round: 1,
                theme: String::new(),
                names: Vec::new(),
                seconds: 300,
                toolset,
                keep: Keep::default(),
                canvas: Shape::default(),
            };
            let mut bytes = Vec::new();
            write(&mut bytes, &Frame::bare(head.clone())).expect("write");
            assert!(String::from_utf8_lossy(&bytes).contains(&format!(r#""toolset":"{}""#, toolset.id())));
            assert_eq!(read::<ToPlayer>(&mut bytes.as_slice(), Limits::FROM_HOST).expect("read").head, head);
            assert_eq!(Toolset::from_id(toolset.id()), Some(toolset));
        }
        assert_eq!(Toolset::default(), Toolset::Full);
        assert_eq!(Toolset::from_id("z"), None);
    }

    /// And which pictures are saved, the same way ([506]).
    #[test]
    fn a_deal_carries_what_is_saved() {
        for keep in Keep::ALL {
            let head = ToPlayer::Deal {
                round: 1,
                theme: String::new(),
                names: Vec::new(),
                seconds: 300,
                toolset: Toolset::Full,
                keep,
                canvas: Shape::default(),
            };
            let mut bytes = Vec::new();
            write(&mut bytes, &Frame::bare(head.clone())).expect("write");
            assert!(String::from_utf8_lossy(&bytes).contains(&format!(r#""keep":"{}""#, keep.id())));
            assert_eq!(read::<ToPlayer>(&mut bytes.as_slice(), Limits::FROM_HOST).expect("read").head, head);
            assert_eq!(Keep::from_id(keep.id()), Some(keep));
        }
        assert_eq!(Keep::default(), Keep::Winner);
        assert_eq!(Keep::from_id("some"), None);
    }

    /// And the canvas's shape, the same way ([508]).
    #[test]
    fn a_deal_carries_its_canvas_shape() {
        for canvas in Shape::ALL {
            let head = ToPlayer::Deal {
                round: 1,
                theme: String::new(),
                names: Vec::new(),
                seconds: 300,
                toolset: Toolset::Full,
                keep: Keep::default(),
                canvas,
            };
            let mut bytes = Vec::new();
            write(&mut bytes, &Frame::bare(head.clone())).expect("write");
            assert!(String::from_utf8_lossy(&bytes).contains(&format!(r#""canvas":"{}""#, canvas.id())));
            assert_eq!(read::<ToPlayer>(&mut bytes.as_slice(), Limits::FROM_HOST).expect("read").head, head);
            assert_eq!(Shape::from_id(canvas.id()), Some(canvas));
        }
        assert_eq!(Shape::default(), Shape::Landscape);
        assert_eq!(Shape::Landscape.size(), (2000, 1500));
        assert_eq!(Shape::Portrait.size(), (1500, 2000));
        assert_eq!(Shape::Square.size(), (2000, 2000));
        assert_eq!(Shape::from_id("round"), None);
    }

    #[test]
    fn an_oversized_frame_is_refused_before_it_is_read() {
        let bytes = (Limits::FROM_HOST.head + 1).to_be_bytes();
        let err = read::<ToHost>(&mut bytes.as_slice(), Limits::FROM_HOST).expect_err("too big");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    fn hello() -> ToHost {
        ToHost::Hello { name: "ann".to_owned(), version: VERSION }
    }

    /// Before it is seated a connection may say hello and nothing more: a
    /// hello carrying a picture, or a large head, is refused ([530]).
    #[test]
    fn an_unseated_connection_may_send_only_a_small_hello() {
        let mut bytes = Vec::new();
        write(&mut bytes, &Frame::bare(hello())).expect("write");
        assert_eq!(read::<ToHost>(&mut bytes.as_slice(), Limits::HELLO).expect("read").head, hello());

        let mut bytes = Vec::new();
        write(&mut bytes, &Frame::with(hello(), vec![Blob::from(&b"\x89PNG\r\n\x1a\n"[..])])).expect("write");
        let err = read::<ToHost>(&mut bytes.as_slice(), Limits::HELLO).expect_err("a picture");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);

        let long = ToHost::Hello { name: "x".repeat(8 << 10), version: VERSION };
        let mut bytes = Vec::new();
        write(&mut bytes, &Frame::bare(long)).expect("write");
        let err = read::<ToHost>(&mut bytes.as_slice(), Limits::HELLO).expect_err("a large head");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    /// A seated player sends one picture at most, of 32 MiB at most.
    #[test]
    fn a_player_sends_one_picture_within_the_cap() {
        let png = Blob::from(&b"\x89PNG\r\n\x1a\n"[..]);
        let mut bytes = Vec::new();
        write(&mut bytes, &Frame::with(ToHost::Done { round: 1 }, vec![png.clone(), png])).expect("write");
        let err = read::<ToHost>(&mut bytes.as_slice(), Limits::FROM_PLAYER).expect_err("two pictures");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);

        let mut bytes = Vec::new();
        bytes.extend_from_slice(&2u32.to_be_bytes());
        bytes.extend_from_slice(b"{}");
        bytes.extend_from_slice(&1u32.to_be_bytes());
        bytes.extend_from_slice(&(Limits::FROM_PLAYER.blob + 1).to_be_bytes());
        let err = read::<serde_json::Value>(&mut bytes.as_slice(), Limits::FROM_PLAYER).expect_err("too large");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    /// A picture claiming the most a host may send, then sending a few
    /// bytes, allocates only what came: the read ends early, not out of
    /// memory.
    #[test]
    fn a_picture_claimed_and_not_sent_allocates_nothing() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&2u32.to_be_bytes());
        bytes.extend_from_slice(b"{}");
        bytes.extend_from_slice(&16u32.to_be_bytes());
        bytes.extend_from_slice(&Limits::FROM_HOST.blob.to_be_bytes());
        bytes.extend_from_slice(b"only this");
        let err = read::<serde_json::Value>(&mut bytes.as_slice(), Limits::FROM_HOST).expect_err("short");
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    }
}
