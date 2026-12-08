//! The deal: five pictures drawn at random from the host's input folder
//! (`io.json` entry `impress`, `~/Zyme` by default) with `zyme_io`'s
//! [`Draw`], and one theme ([`crate::themes`]), or none when the host has
//! switched the prompt off. The host keeps one `Draw`
//! for as long as it runs, so a round's pictures aren't seen again until the
//! folder has been gone through.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use zyme_io::Draw;

use crate::wire::{Blob, Keep, Shape, Toolset};

/// The pictures in a deal.
pub const PICTURES: usize = 5;

/// One picture dealt: its file's bytes as they are (a PNG, JPEG or WebP),
/// or a `.zyme` piece flattened to a PNG.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Its file name, for the lineage a layer made from it records.
    pub name: String,
    pub bytes: Blob,
}

/// What every player gets at the start of a round.
#[derive(Debug, Clone, PartialEq)]
pub struct Deal {
    /// The round's theme; empty when the host deals without one.
    pub theme: String,
    pub pictures: Vec<Picture>,
    /// The tools the round is built with ([290]): Full until the host
    /// says otherwise ([`Deal::with`]).
    pub toolset: Toolset,
    /// Which finished pictures every machine saves ([506]): your own and
    /// the winner until the host says otherwise ([`Deal::keeping`]).
    pub keep: Keep,
    /// The canvas's shape ([508]): landscape 4:3 until the host says
    /// otherwise ([`Deal::shaped`]).
    pub canvas: Shape,
}

impl Deal {
    /// The deal, to be built with `toolset`.
    pub fn with(mut self, toolset: Toolset) -> Deal {
        self.toolset = toolset;
        self
    }

    /// The deal, saving `keep` at the end of the round.
    pub fn keeping(mut self, keep: Keep) -> Deal {
        self.keep = keep;
        self
    }

    /// The deal, built on a canvas of `canvas`'s shape.
    pub fn shaped(mut self, canvas: Shape) -> Deal {
        self.canvas = canvas;
        self
    }
}

/// Deals from `folder`, leaving out `skip` (every app's output: [`zyme_io::Config::skipped`]),
/// with `theme` (the caller's pick from [`crate::themes`]; empty for a round
/// with none).
/// A folder with fewer than [`PICTURES`] pictures can't deal: five
/// different ones is the game.
pub fn deal(draw: &mut Draw, folder: &Path, skip: &[PathBuf], theme: String) -> Result<Deal, String> {
    let there = zyme_io::images(folder, skip).map_err(|e| format!("Couldn't read {}: {e}", folder.display()))?;
    if there.len() < PICTURES {
        return Err(format!("A deal needs {PICTURES} pictures; {} has {}.", folder.display(), there.len()));
    }
    // A draw that crosses from one pass of the folder to the next can come
    // round to a picture already in this deal; draw again. Five different
    // ones of at least five always come within a few tries.
    let mut paths: Vec<PathBuf> = Vec::with_capacity(PICTURES);
    for _ in 0..PICTURES * 20 {
        if paths.len() == PICTURES {
            break;
        }
        let drawn = draw.draw(folder, skip).map_err(|e| format!("Couldn't draw from {}: {e}", folder.display()))?;
        match drawn {
            Some(drawn) if !paths.contains(&drawn.path) => paths.push(drawn.path),
            Some(_) => {}
            None => break,
        }
    }
    if paths.len() < PICTURES {
        return Err(format!("Couldn't draw {PICTURES} different pictures from {}.", folder.display()));
    }
    let pictures = paths.iter().map(|path| picture(path)).collect::<Result<_, _>>()?;
    Ok(Deal { theme, pictures, toolset: Toolset::default(), keep: Keep::default(), canvas: Shape::default() })
}

fn picture(path: &Path) -> Result<Picture, String> {
    let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let bytes = if zyme_io::is_piece(path) {
        flattened(path)?
    } else {
        fs::read(path).map_err(|e| format!("Couldn't read {name}: {e}"))?
    };
    Ok(Picture { name, bytes: Blob::from(bytes) })
}

/// A `.zyme` piece as one PNG: a player's machine needn't open layers.
fn flattened(path: &Path) -> Result<Vec<u8>, String> {
    let doc = zyme_format::load(path).map_err(|e| format!("Couldn't open {}: {e}", path.display()))?;
    let mut png = Vec::new();
    zyme_format::flatten(&doc)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("Couldn't flatten {}: {e}", path.display()))?;
    Ok(png)
}
