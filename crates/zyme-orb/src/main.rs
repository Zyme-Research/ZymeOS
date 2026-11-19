//! Orb ([306], `apps/orb.md`): a folder's pictures as embossed voronoi cells
//! under a lens, panned without end. A Rust port of the three.js viewer in
//! `stewratt/cynthia_voronoi_site` (`three/src/`): its tile and hash
//! (`tile.rs`), its lens and picker (`lens.rs`), its two shaders
//! (`cells.wgsl`), where each pixel measures its own distance to its cell's
//! outline (`outline.rs`) in place of the source's mesh.
//!
//! An experiment and, as Gallery is, an accepted exception to the portability
//! rule (`CONTEXT.md` §4.5): its own winit window drawn with wgpu, not Slint
//! through `zyme_app::init`. What needs no window is kept apart and tested:
//! the tile, the lens, the picker, the layer cache, the panel and what the
//! pointer and keys do (`orb.rs`). `window.rs` and `render.rs` need a display
//! and a GPU and aren't.

mod bench;
mod font;
mod gpu;
mod lens;
mod look;
mod mesh;
mod orb;
mod outline;
mod panel;
mod pictures;
mod render;
mod shot;
mod tile;
mod window;

use std::path::PathBuf;

use look::Control;

/// Its `io.json` entry, and its settings file's name (`orb.json`).
pub const SLUG: &str = "orb";

const USAGE: &str = "\
zyme-orb [FOLDER]           show FOLDER's pictures (without one: the io.json input `orb`, ~/Zyme at first)
zyme-orb --bench [FOLDER]   a scripted 1200-frame drag with vertical sync off; prints frame times
zyme-orb --screenshot OUT.png [FOLDER]   one frame, drawn with no window, as a PNG (--panel: with the controls open)
zyme-orb --set NAME=VALUE   start with a control set so (lens, emboss, width, cells, round, gap, seed); more than one may be given
zyme-orb --help             this

Drag to move, click a picture to open it in Look, right-click for Copy (or Ctrl+C), Tab for the controls.";

struct Args {
    folder: Option<PathBuf>,
    bench: bool,
    /// Where `--screenshot` writes.
    shot: Option<PathBuf>,
    /// The controls are open from the start.
    panel: bool,
    /// Controls set from the command line, over the look it would start with.
    set: Vec<(Control, f32)>,
}

/// `NAME=VALUE` for `--set`.
fn setting(text: &str) -> Result<(Control, f32), String> {
    let wrong = || format!("--set takes NAME=VALUE, not {text}");
    let (name, value) = text.split_once('=').ok_or_else(wrong)?;
    let control = Control::named(name).ok_or_else(|| format!("no control is called {name}"))?;
    Ok((control, value.parse().map_err(|_| wrong())?))
}

/// The arguments; `Ok(None)` for `--help`.
fn parse(args: impl Iterator<Item = String>) -> Result<Option<Args>, String> {
    let mut parsed = Args { folder: None, bench: false, shot: None, panel: false, set: Vec::new() };
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(None),
            "--bench" => parsed.bench = true,
            "--panel" => parsed.panel = true,
            "--screenshot" => {
                parsed.shot = Some(PathBuf::from(args.next().ok_or("--screenshot needs a file to write")?));
            }
            "--set" => parsed.set.push(setting(&args.next().ok_or("--set needs NAME=VALUE")?)?),
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}")),
            _ if parsed.folder.is_some() => return Err("one folder at a time".to_owned()),
            folder => parsed.folder = Some(PathBuf::from(folder)),
        }
    }
    Ok(Some(parsed))
}

fn main() {
    let args = match parse(std::env::args().skip(1)) {
        Ok(Some(args)) => args,
        Ok(None) => {
            println!("{USAGE}");
            return;
        }
        Err(err) => {
            eprintln!("zyme-orb: {err}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    let folder = pictures::folder(args.folder.as_deref());
    let pictures = folder.as_deref().map(pictures::list).unwrap_or_default();
    let note = match &folder {
        Some(folder) => {
            eprintln!("[orb] {} pictures from {}", pictures.len(), folder.display());
            let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            pictures.is_empty().then(|| format!("no pictures in {name}"))
        }
        None => {
            eprintln!("[orb] the input is unlinked: no pictures");
            Some("no folder to show".to_owned())
        }
    };
    let result = match &args.shot {
        Some(out) => shot::screenshot(out, &pictures, args.panel, &args.set),
        None => window::run(window::Options {
            pictures: pictures.into(),
            note,
            bench: args.bench,
            panel: args.panel,
            set: args.set,
        }),
    };
    if let Err(err) = result {
        eprintln!("zyme-orb: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Result<Option<Args>, String> {
        parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_folder_and_the_bench_are_the_only_arguments() {
        let plain = args("").expect("parses").expect("not help");
        assert!(plain.folder.is_none() && !plain.bench && plain.shot.is_none() && !plain.panel);
        let both = args("--bench /pictures").expect("parses").expect("not help");
        assert_eq!((both.folder, both.bench), (Some(PathBuf::from("/pictures")), true));
        assert!(args("--help").expect("parses").is_none());
        let shot = args("--screenshot out.png --panel /pictures").expect("parses").expect("not help");
        assert_eq!(
            (shot.shot, shot.panel, shot.folder),
            (Some(PathBuf::from("out.png")), true, Some(PathBuf::from("/pictures")))
        );
        let set = args("--set lens=-2 --set round=1 /pictures").expect("parses").expect("not help");
        assert_eq!(set.set, [(Control::Lens, -2.0), (Control::Round, 1.0)]);
        assert!(args("--set").is_err() && args("--set lens").is_err() && args("--set zoom=2").is_err());
        assert!(args("--set lens=far").is_err());
        assert!(args("--screenshot").is_err());
        assert!(args("--nope").is_err());
        assert!(args("a b").is_err());
    }
}
