//! zymeGallery development binary: a winit window for developing and
//! measuring the room, plus a few one-shot commands that need no window.
//!
//! In Zyme ([283], `apps/gallery.md` §2.2) it is Gallery, `zyme-gallery`:
//! with no FOLDER the window shows the io.json input `gallery` and keeps the
//! room in `<config>/zyme` (`zyme`); with one it is the port as it was.

mod args;
mod assets;
mod atlas;
mod bench;
mod capture;
mod exhibition;
#[cfg(test)]
mod exhibition_tests;
mod folder;
mod frame;
mod gpu;
#[cfg(test)]
mod likeness;
mod logger;
mod menu;
mod overlay;
mod paint;
mod palette;
mod perf;
mod quality;
mod session;
mod sheet;
mod shot;
mod store;
mod upscale;
mod window;
mod zyme;

use std::path::PathBuf;
use std::sync::Arc;

use args::{Args, Command};
use gallery_core::PictureSource;

fn main() {
    logger::install();
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(Some(args)) => args,
        Ok(None) => {
            println!("{}", args::USAGE);
            return;
        }
        Err(err) => {
            eprintln!("gallery: {err}\n\n{}", args::USAGE);
            std::process::exit(2);
        }
    };
    let result = match &args.command {
        Command::Window => {
            // A named folder is the port's own (and its room the one the
            // JavaScript build uses); none is Zyme's, the io.json input.
            // The source is made for a Quality level's full-size copies, and
            // again when the level changes ([309]).
            let cache = args.cache.clone();
            let (source, default_state): (window::MakeSource, PathBuf) = match &args.folder {
                Some(folder) => {
                    eprintln!("[gallery] pictures from {}", folder.display());
                    let folder = session::resolve_folder(Some(folder));
                    (
                        Box::new(move |full_edge| -> Arc<dyn PictureSource> {
                            Arc::new(folder::FolderSource::new(
                                folder.clone(),
                                cache.clone(),
                                full_edge,
                            ))
                        }),
                        PathBuf::from(args::DEFAULT_STATE),
                    )
                }
                None => (
                    Box::new(move |full_edge| -> Arc<dyn PictureSource> {
                        Arc::new(zyme::ZymeSource::user(cache.clone(), full_edge))
                    }),
                    zyme::state().unwrap_or_else(|| PathBuf::from(args::DEFAULT_STATE)),
                ),
            };
            // View-only has no saved state; arranging uses the named file or
            // the default above.
            let state = (!args.view_only).then(|| args.state.clone().unwrap_or(default_state));
            window::run(
                args.size,
                window::Room {
                    source,
                    state,
                    space: args.space,
                    exhibition: args.exhibition.clone(),
                    visits: exhibition::visits(&args.cache),
                    zyme: args.folder.is_none().then(zyme_io::Config::open).flatten(),
                },
                quality::Chooser::user(args.quality),
                args.msaa,
            )
        }
        Command::Screenshot { out, pose } => shot::screenshot(out, *pose, &args),
        Command::Compare { a, b } => shot::compare(a, b),
        Command::Bench { present, frames } => bench::run(&args, *present, *frames),
    };
    if let Err(err) = result {
        eprintln!("gallery: {err}");
        std::process::exit(1);
    }
}
