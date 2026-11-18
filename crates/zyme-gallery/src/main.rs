//! zymeGallery development binary: a winit window for developing and
//! measuring the room, plus a few one-shot commands that need no window.
//!
//! In Zyme ([283], `apps/gallery.md` §2.2) it is Gallery, `zyme-gallery`:
//! with no FOLDER the window shows the io.json input `gallery` and keeps the
//! room in `<config>/zyme` (`zyme`); with one it is the port as it was.

mod args;
mod assets;
mod bench;
mod capture;
mod folder;
mod font;
mod gpu;
mod logger;
mod overlay;
mod perf;
mod session;
mod shot;
mod store;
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
            let (source, default_state): (Arc<dyn PictureSource>, PathBuf) = match &args.folder {
                Some(folder) => {
                    eprintln!("[gallery] pictures from {}", folder.display());
                    let folder = session::resolve_folder(Some(folder));
                    (
                        Arc::new(folder::FolderSource::new(folder, args.cache.clone())),
                        PathBuf::from(args::DEFAULT_STATE),
                    )
                }
                None => (
                    Arc::new(zyme::ZymeSource::user(args.cache.clone())),
                    zyme::state().unwrap_or_else(|| PathBuf::from(args::DEFAULT_STATE)),
                ),
            };
            // View-only has no saved state; arranging uses the named file or
            // the default above.
            let state = (!args.view_only).then(|| args.state.clone().unwrap_or(default_state));
            window::run(args.size, source, state, args.msaa)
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
