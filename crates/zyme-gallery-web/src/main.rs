//! `zyme-gallery-web`: starts the server (the library), then opens one bare
//! web view on it (`window`), titled "Gallery (web)". Closing the window
//! ends the process, and the server with it.
//!
//! `zyme-gallery-web --serve` starts only the server and prints its address,
//! for a browser (to compare the web view against one) or a machine with no
//! WebKitGTK.

mod window;

use std::process::ExitCode;

use zyme_gallery_web::{Options, Places, Server};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-gallery-web: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let serve_only = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("--serve") => true,
        Some(other) => return Err(format!("unknown argument {other}; the only one is --serve")),
    };
    let places = Places::user().ok_or("no home, config or cache folder to work from")?;
    if let Some(folder) = &places.folder {
        eprintln!("zyme-gallery-web: showing {}", folder.display());
    }
    let server =
        Server::start(places, Options::default()).map_err(|err| format!("couldn't start the server: {err}"))?;
    if serve_only {
        println!("{}", server.url());
        loop {
            std::thread::park();
        }
    }
    window::run(&server.url())
}
