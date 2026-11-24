//! CLIP's byte-level BPE tokenizer, from SD 1.5's `vocab.json` and
//! `merges.txt`, as transformers' `CLIPTokenizer` runs it without ftfy:
//! lowercased, whitespace collapsed, split by CLIP's pattern, each piece's
//! bytes mapped to printable characters and merged pair by pair, the last
//! character of a word marked `</w>`. Padded with `<|endoftext|>` to 77.
//!
//! *Why not the `tokenizers` crate* (candle-transformers links it anyway):
//! it reads a `tokenizer.json`, which SD 1.5's repository doesn't have, so
//! it would mean a file from another repository (candle's example takes
//! OpenAI's CLIP's) beside stack B's own `vocab.json` and `merges.txt`. One
//! prompt is encoded once per load; this page of code does it from the
//! files stack B reads.

use std::collections::HashMap;

use fancy_regex::Regex;

/// The text encoder's context: every prompt is this many tokens.
pub(crate) const LENGTH: usize = 77;
const START: &str = "<|startoftext|>";
const END: &str = "<|endoftext|>";
/// transformers reads the first 48 894 merges of the file
/// (`49152 - 256 - 2`), after its version line.
const MERGES: usize = 49_152 - 256 - 2;
const PATTERN: &str =
    r"(?i)<\|startoftext\|>|<\|endoftext\|>|'s|'t|'re|'ve|'m|'ll|'d|[\p{L}]+|[\p{N}]|[^\s\p{L}\p{N}]+";

pub(crate) struct Tokenizer {
    vocab: HashMap<String, u32>,
    ranks: HashMap<(String, String), usize>,
    bytes: [char; 256],
    pattern: Regex,
    start: u32,
    end: u32,
}

impl Tokenizer {
    /// From the text of `vocab.json` and `merges.txt`.
    pub(crate) fn new(vocab: &str, merges: &str) -> Result<Tokenizer, String> {
        let vocab: HashMap<String, u32> = serde_json::from_str(vocab).map_err(|e| format!("vocab.json: {e}"))?;
        let ranks = merges
            .lines()
            .skip(1)
            .take(MERGES)
            .filter_map(|line| line.split_once(' '))
            .enumerate()
            .map(|(rank, (a, b))| ((a.to_owned(), b.to_owned()), rank))
            .collect();
        let token = |name: &str| vocab.get(name).copied().ok_or(format!("vocab.json has no {name}"));
        let (start, end) = (token(START)?, token(END)?);
        let pattern = Regex::new(PATTERN).map_err(|e| e.to_string())?;
        Ok(Tokenizer { vocab, ranks, bytes: byte_chars(), pattern, start, end })
    }

    /// `text` as the text encoder takes it: the start token, at most 75 of
    /// the text's, the end token, then end tokens to 77.
    pub(crate) fn encode(&self, text: &str) -> Result<Vec<u32>, String> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let mut ids = vec![self.start];
        for piece in self.pattern.find_iter(&text) {
            let piece = piece.map_err(|e| e.to_string())?.as_str();
            let mapped: String = piece.bytes().map(|byte| self.bytes[usize::from(byte)]).collect();
            for word in self.bpe(&mapped) {
                // An unknown piece is the unknown token, which for CLIP is the end.
                ids.push(self.vocab.get(&word).copied().unwrap_or(self.end));
            }
        }
        ids.truncate(LENGTH - 1);
        ids.push(self.end);
        ids.resize(LENGTH, self.end);
        Ok(ids)
    }

    /// One piece merged by rank until no pair in it is in the merges.
    fn bpe(&self, piece: &str) -> Vec<String> {
        let mut word: Vec<String> = piece.chars().map(String::from).collect();
        if let Some(last) = word.last_mut() {
            last.push_str("</w>");
        }
        loop {
            let best = word
                .windows(2)
                .enumerate()
                .filter_map(|(at, pair)| self.ranks.get(&(pair[0].clone(), pair[1].clone())).map(|&rank| (rank, at)))
                .min();
            let Some((_, at)) = best else { break };
            let (first, second) = (word[at].clone(), word[at + 1].clone());
            // Merge every occurrence of the pair, left to right.
            let mut merged = Vec::with_capacity(word.len());
            let mut i = 0;
            while i < word.len() {
                if i + 1 < word.len() && word[i] == first && word[i + 1] == second {
                    merged.push(format!("{first}{second}"));
                    i += 2;
                } else {
                    merged.push(std::mem::take(&mut word[i]));
                    i += 1;
                }
            }
            word = merged;
        }
        word
    }
}

/// GPT-2's `bytes_to_unicode`: the printable bytes stand for themselves,
/// the rest for the characters from U+0100 on, in order.
fn byte_chars() -> [char; 256] {
    let printable = |byte: u8| matches!(byte, b'!'..=b'~' | 0xa1..=0xac | 0xae..=0xff);
    let mut chars = ['\0'; 256];
    let mut next = 256u32;
    for byte in 0..=255u8 {
        chars[usize::from(byte)] = if printable(byte) {
            char::from(byte)
        } else {
            let c = char::from_u32(next).unwrap_or('\0');
            next += 1;
            c
        };
    }
    chars
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A vocabulary of a few words, its merges in rank order.
    fn tiny() -> Tokenizer {
        let vocab = r#"{"<|startoftext|>": 0, "<|endoftext|>": 1, "a</w>": 2, "c": 3, "a": 4, "t</w>": 5,
            "ca": 6, "cat</w>": 7, ",</w>": 8, "d": 9, "o": 10, "g</w>": 11}"#;
        let merges = "#version: 0.2\nc a\nca t</w>\n";
        Tokenizer::new(vocab, merges).expect("tiny tokenizer")
    }

    #[test]
    fn merges_by_rank_and_pads_to_77() {
        let ids = tiny().encode("A   Cat,").expect("encoded");
        assert_eq!(ids.len(), LENGTH);
        assert_eq!(&ids[..5], &[0, 2, 7, 8, 1]);
        assert!(ids[5..].iter().all(|&id| id == 1));
    }

    #[test]
    fn unmerged_letters_stay_apart_and_unknowns_are_the_end_token() {
        let ids = tiny().encode("dog z").expect("encoded");
        assert_eq!(&ids[..6], &[0, 9, 10, 11, 1, 1]);
    }

    #[test]
    fn long_text_is_cut_to_75_tokens_and_ends() {
        let ids = tiny().encode(&"cat ".repeat(100)).expect("encoded");
        assert_eq!(ids.len(), LENGTH);
        assert_eq!(ids[0], 0);
        assert!(ids[1..76].iter().all(|&id| id == 7));
        assert_eq!(ids[76], 1);
    }

    #[test]
    fn bytes_map_as_gpt2() {
        let chars = byte_chars();
        assert_eq!(chars[usize::from(b'a')], 'a');
        assert_eq!(chars[0], '\u{100}');
        assert_eq!(chars[usize::from(b' ')], '\u{120}');
        assert_eq!(chars[0xad], '\u{143}');
    }

    /// Against SD 1.5's own vocabulary, where it's been fetched:
    /// `ZYME_LITE_MODELS=<dir> cargo test -p zyme-lite -- --ignored`.
    /// transformers 5.5's CLIPTokenizer gave these ids.
    #[test]
    #[ignore = "needs the fetched weights"]
    fn matches_transformers_on_the_real_vocabulary() {
        let dir = std::path::PathBuf::from(std::env::var("ZYME_LITE_MODELS").expect("ZYME_LITE_MODELS"));
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).expect(name);
        let tokenizer = Tokenizer::new(&read("vocab.json"), &read("merges.txt")).expect("tokenizer");
        let cases: [(&str, &[u32]); 3] = [
            ("a detailed, coherent photograph", &[49406, 320, 12609, 267, 48450, 8853, 49407]),
            (
                "mixed media collage artwork, cut paper, layered textures",
                &[49406, 6780, 1895, 11258, 4188, 267, 3032, 2802, 267, 28520, 28063, 49407],
            ),
            (
                "Hello, World! it's 2026 naïve café",
                &[49406, 3306, 267, 1002, 256, 585, 568, 273, 271, 273, 277, 1097, 35689, 563, 15304, 49407],
            ),
        ];
        for (text, expected) in cases {
            let ids = tokenizer.encode(text).expect("encoded");
            assert_eq!(&ids[..expected.len()], expected, "{text}");
        }
    }
}
