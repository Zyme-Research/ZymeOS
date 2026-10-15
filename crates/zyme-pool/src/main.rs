//! `zyme-pool`: the Pool's manager, from the command line (`core/pool.md`).
//!
//! ```text
//! zyme-pool sync [--wait]      fetch a batch from each source, keep under the cap
//!                              (--wait: keep trying an unreachable source for 90 s)
//! zyme-pool status             where the Pool is, sources, cap, and what's in it
//! zyme-pool use DIR            move the Pool's label to DIR; the next sync fills it
//! zyme-pool add URL [NAME]     add a source (an HTTP folder of images)
//! zyme-pool remove NAME        stop fetching from a source; its cache stays
//! zyme-pool cap MB             set the cache's size on disk
//! ```

use std::process::ExitCode;
use std::time::Duration;

use zyme_pool::config::Config;
use zyme_pool::status::{self, LastSync};
use zyme_pool::sync;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zyme-pool: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[&str]) -> Result<(), String> {
    let mut config = Config::load().map_err(|e| e.to_string())?;
    match args {
        ["sync"] | ["sync", "--wait"] => {
            let root = zyme_pool::ensure().map_err(|e| e.to_string())?;
            if !config.sources.iter().any(|source| source.enabled) {
                println!("no sources: add one with `zyme-pool add URL`");
                return Ok(());
            }
            // At login the network may still be coming up: keep trying for a while.
            let wait = Duration::from_secs(if args.contains(&"--wait") { 90 } else { 0 });
            let summary = sync::sync(&root, &config, wait, |line| println!("{line}")).map_err(|e| e.to_string())?;
            let mut failed = false;
            for (name, result) in &summary.sources {
                match result {
                    Ok(report) => println!(
                        "{name}: fetched {}{}",
                        report.fetched,
                        if report.failed.is_empty() { String::new() } else { format!(", {} failed", report.failed.len()) }
                    ),
                    Err(e) => {
                        failed = true;
                        println!("{name}: {e}");
                    }
                }
            }
            println!(
                "cache: {} of {} MB{}",
                summary.cache_bytes >> 20,
                config.cap_mb,
                if summary.evicted > 0 { format!(", {} oldest let go", summary.evicted) } else { String::new() }
            );
            if failed { Err("a source couldn't be reached".to_owned()) } else { Ok(()) }
        }
        ["status"] => {
            let located = zyme_pool::locate().ok_or("no home folder")?;
            let root = located.root;
            println!("the Pool is on {}", root.display());
            if let Some(missing) = &located.missing {
                println!("  {} isn't there, so it's on {} until it's back", missing.display(), root.display());
            }
            let images = zyme_pool::images(&root).unwrap_or_default();
            let cached = images.iter().filter(|path| path.starts_with(root.join(zyme_pool::SOURCES))).count();
            println!("{}: {} images, {} yours, {} from sources", root.display(), images.len(), images.len() - cached, cached);
            println!(
                "cache: {} of {} MB, {} per source per sync",
                status::cache_bytes(&root) >> 20,
                config.cap_mb,
                config.batch
            );
            match (status::running(&root), LastSync::load(&root)) {
                (true, _) => println!("syncing now"),
                (false, Some(last)) => {
                    let ago = status::now().saturating_sub(last.finished) / 60;
                    println!("last sync: {ago} min ago, fetched {}", last.fetched);
                    for problem in &last.problems {
                        println!("  {problem}");
                    }
                }
                (false, None) => println!("never synced"),
            }
            for source in &config.sources {
                println!("  {} {}{}", source.name, source.url, if source.enabled { "" } else { " (off)" });
            }
            if let Some(path) = Config::path() {
                println!("sources are kept in {}", path.display());
            }
            Ok(())
        }
        ["add", url] | ["add", url, _] => {
            let name = config.add(url, args.get(2).copied())?;
            config.save().map_err(|e| e.to_string())?;
            println!("added {name}: run `zyme-pool sync` to fetch from it");
            Ok(())
        }
        ["remove", name] => {
            let before = config.sources.len();
            config.sources.retain(|source| source.name != *name);
            if config.sources.len() == before {
                return Err(format!("no source called {name}"));
            }
            config.save().map_err(|e| e.to_string())?;
            println!("removed {name}; its images stay in the Pool until they're let go");
            Ok(())
        }
        ["use", dir] => {
            let root = zyme_pool::assign(std::path::Path::new(dir))?;
            println!("the Pool is on {}: the next sync fills {}", root.display(), root.join(zyme_pool::SOURCES).display());
            Ok(())
        }
        ["cap", mb] => {
            config.cap_mb = mb.parse().map_err(|_| format!("{mb} isn't a number of megabytes"))?;
            config.save().map_err(|e| e.to_string())?;
            println!("cap: {} MB, applied at the next sync", config.cap_mb);
            Ok(())
        }
        _ => Err("usage: zyme-pool sync [--wait] | status | use DIR | add URL [NAME] | remove NAME | cap MB".to_owned()),
    }
}
