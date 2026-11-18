//! `zyme-io`: every app's folders from the terminal. A third view onto
//! `io.json` beside an app's own settings, Files and Nodes, for power users
//! building sequences in a shell loop (point a tool at a new output folder
//! on each pass). It writes the way those views do, one field of one entry
//! at a time ([`Watch::set`]), so open windows and Nodes follow within a
//! second ([`zyme_io::AppIo::refresh`]).
//!
//! No window and no toolkit: this crate's only dependencies are serde and
//! `dirs`, and the apps that link the library don't build this binary.
//!
//! Exit 0 on success, 1 on a refusal or failure (one plain line on stderr),
//! 2 on a usage error (the usage text on stderr).

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use zyme_io::installed::{self, Declared};
use zyme_io::{Config, Folders, Role, Watch};

const USAGE: &str = "\
Usage: zyme-io [list] [--json]
       zyme-io get <app> in|out
       zyme-io set <app> in|out <folder>
       zyme-io unset <app> in|out
       zyme-io reset <app>

Reads and changes each app's input and output folders in io.json, as its
settings, Files and Nodes do; open windows follow within a second.

  list          every app's folders, one line each; - is unlinked
  --json        the entries as JSON, as io.json has them
  get           that folder's full path alone, or nothing (exit 1) if unlinked
  set           points it at <folder>, made if it isn't there; relative to here
  unset         leaves the app unlinked for that folder
  reset         back to its defaults: ~/Zyme in, ~/<App> out

in and out may also be written input and output.
Exit 0 on success, 1 on a refusal or failure, 2 on a usage error.
";

/// What was asked, read from the arguments alone.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    Help,
    List { json: bool },
    Get { app: String, role: Role },
    Set { app: String, role: Role, folder: PathBuf },
    Unset { app: String, role: Role },
    Reset { app: String },
}

/// The arguments after the program's name. `Err` is a usage error, said in
/// a line above the usage text. Only `set`'s folder may be any bytes; the
/// words before it must be text.
fn parse(args: &[OsString]) -> Result<Command, String> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Ok(Command::Help);
    }
    let app = |i: usize| word_at(args, i).ok_or_else(|| "which app?".to_owned());
    let ends = |n: usize, command: Command| match args.get(n) {
        Some(extra) => Err(format!("too many arguments: {}", extra.to_string_lossy())),
        None => Ok(command),
    };
    let Some(first) = args.first() else { return Ok(Command::List { json: false }) };
    match first.to_str() {
        Some("--json") => ends(1, Command::List { json: true }),
        Some("list") => match args.get(1).map(|arg| arg.to_str()) {
            None => Ok(Command::List { json: false }),
            Some(Some("--json")) => ends(2, Command::List { json: true }),
            Some(_) => Err(format!("list takes only --json, not {}", args[1].to_string_lossy())),
        },
        Some("get") => ends(3, Command::Get { app: app(1)?, role: role_at(args, 2)? }),
        Some("set") => {
            let (app, role) = (app(1)?, role_at(args, 2)?);
            let folder = args.get(3).ok_or("to which folder?")?;
            ends(4, Command::Set { app, role, folder: PathBuf::from(folder) })
        }
        Some("unset") => ends(3, Command::Unset { app: app(1)?, role: role_at(args, 2)? }),
        Some("reset") => ends(2, Command::Reset { app: app(1)? }),
        _ => Err(format!("{} isn't a command", first.to_string_lossy())),
    }
}

/// Argument `i` as text.
fn word_at(args: &[OsString], i: usize) -> Option<String> {
    args.get(i).and_then(|arg| arg.to_str()).map(str::to_owned)
}

/// Argument `i` as a folder's role: `in` or `out`, or `input` or `output`
/// as the library names them.
fn role_at(args: &[OsString], i: usize) -> Result<Role, String> {
    match args.get(i).map(|arg| arg.to_str()) {
        Some(Some("in" | "input")) => Ok(Role::Input),
        Some(Some("out" | "output")) => Ok(Role::Output),
        Some(_) => Err(format!("{}: say in or out", args[i].to_string_lossy())),
        None => Err("in or out?".to_owned()),
    }
}

/// Where a command runs: the config, the installed apps' declarations, the
/// directory a relative folder is read from, and Home for `list`'s `~`.
struct Env {
    config: Config,
    declared: Vec<Declared>,
    cwd: PathBuf,
    home: Option<PathBuf>,
}

/// How a command ended: a refusal or failure is one line, without the
/// program's name.
type Outcome = Result<(), String>;

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let command = match parse(&args) {
        Ok(command) => command,
        Err(problem) => {
            eprint!("zyme-io: {problem}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let env = match (Config::open(), std::env::current_dir()) {
        (Some(config), Ok(cwd)) => Env { config, declared: installed::declared(), cwd, home: std::env::home_dir() },
        (None, _) => return fail("no home folder, so no io.json"),
        (_, Err(e)) => return fail(&format!("can't read the current directory: {e}")),
    };
    match run(&command, &env, &mut io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => fail(&problem),
    }
}

fn fail(problem: &str) -> ExitCode {
    eprintln!("zyme-io: {problem}");
    ExitCode::from(1)
}

/// Runs `command`, printing to `out`.
fn run(command: &Command, env: &Env, out: &mut impl Write) -> Outcome {
    let said = |e: io::Error| e.to_string();
    let mut watch = Watch::declaring(env.config.clone(), env.declared.clone());
    match command {
        Command::Help => write!(out, "{USAGE}").map_err(said),
        Command::List { json: true } => {
            let json = serde_json::to_string_pretty(watch.entries()).map_err(|e| e.to_string())?;
            writeln!(out, "{json}").map_err(said)
        }
        Command::List { json: false } => list(watch.entries(), env.home.as_deref(), out).map_err(said),
        Command::Get { app, role } => {
            let folders = entry(&watch, env, app)?.ok_or_else(|| format!("{app} hasn't run yet: no folders"))?;
            refuse_input(&watch, env, app, *role)?;
            let folder = folder(folders, *role).ok_or_else(|| format!("{app}'s {} is unlinked", role.name()))?;
            writeln!(out, "{}", folder.display()).map_err(said)
        }
        Command::Set { app, role, folder } => {
            let known = entry(&watch, env, app)?.is_some();
            refuse_input(&watch, env, app, *role)?;
            let folder = env.cwd.join(folder);
            fs::create_dir_all(&folder).map_err(|e| format!("can't make {}: {e}", folder.display()))?;
            if !known {
                // Never run: committed at the defaults, as wiring it in
                // Nodes does; its other folder is made when it first runs.
                let defaults = env.config.defaults(app, takes_input(&watch, env, app));
                env.config
                    .change(|entries| {
                        entries.entry(app.clone()).or_insert(defaults);
                    })
                    .map_err(said)?;
                watch.refresh();
            }
            watch.set(app, *role, folder).map_err(said)
        }
        Command::Unset { app, role } => {
            entry(&watch, env, app)?.ok_or_else(|| format!("{app} hasn't run yet: nothing to unset"))?;
            refuse_input(&watch, env, app, *role)?;
            watch.unset(app, *role).map_err(said)
        }
        Command::Reset { app } => {
            entry(&watch, env, app)?;
            let defaults = env.config.defaults(app, takes_input(&watch, env, app));
            // Made, as joining makes them, so the app finds them there.
            for folder in defaults.input.iter().chain(&defaults.output) {
                fs::create_dir_all(folder).map_err(|e| format!("can't make {}: {e}", folder.display()))?;
            }
            // One write for both, so a window never sees half a reset.
            env.config
                .change(|entries| {
                    entries.insert(app.clone(), defaults);
                })
                .map(drop)
                .map_err(said)
        }
    }
}

/// App `app`'s entry, `None` for one installed that hasn't run. An app in
/// neither is an error naming the apps there are.
fn entry<'a>(watch: &'a Watch, env: &Env, app: &str) -> Result<Option<&'a Folders>, String> {
    if let Some(folders) = watch.entries().get(app) {
        return Ok(Some(folders));
    }
    if env.declared.iter().any(|declared| declared.slug == app) {
        return Ok(None);
    }
    let apps: BTreeSet<&str> = watch
        .entries()
        .keys()
        .map(String::as_str)
        .chain(env.declared.iter().map(|declared| declared.slug.as_str()))
        .collect();
    let apps: Vec<&str> = apps.into_iter().collect();
    Err(if apps.is_empty() {
        format!("no app called {app}; there are none yet")
    } else {
        format!("no app called {app}; there are {}", apps.join(", "))
    })
}

/// Whether `app` takes an input: as [`Watch::takes`] for one in the file,
/// its declaration for one that hasn't run.
fn takes_input(watch: &Watch, env: &Env, app: &str) -> bool {
    watch.takes(app, Role::Input) || env.declared.iter().any(|declared| declared.slug == app && declared.input)
}

/// An input asked of an app that takes none is refused; an output never is
/// (every app saves somewhere, [`Watch::takes`]).
fn refuse_input(watch: &Watch, env: &Env, app: &str, role: Role) -> Outcome {
    if role == Role::Input && !takes_input(watch, env, app) {
        return Err(format!("{app} takes no input"));
    }
    Ok(())
}

fn folder(folders: &Folders, role: Role) -> Option<&PathBuf> {
    match role {
        Role::Input => folders.input.as_ref(),
        Role::Output => folders.output.as_ref(),
    }
}

/// `promise  in ~/Zyme  out ~/Promise`, one app a line, the columns lined
/// up; an unlinked folder (or an input the app doesn't take) is `-`.
fn list(entries: &zyme_io::config::Entries, home: Option<&Path>, out: &mut impl Write) -> io::Result<()> {
    let short = |path: Option<&PathBuf>| path.map_or_else(|| "-".to_owned(), |path| tilde(path, home));
    let rows: Vec<(&str, String, String)> = entries
        .iter()
        .map(|(app, folders)| (app.as_str(), short(folders.input.as_ref()), short(folders.output.as_ref())))
        .collect();
    let app_width = rows.iter().map(|(app, ..)| app.chars().count()).max().unwrap_or(0);
    let in_width = rows.iter().map(|(_, input, _)| input.chars().count()).max().unwrap_or(0);
    for (app, input, output) in rows {
        writeln!(out, "{app:<app_width$}  in {input:<in_width$}  out {output}")?;
    }
    Ok(())
}

/// A path in Home said as `~/…`, as the desktop says it.
fn tilde(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    /// A scratch home with `io.json` in it, and Z (input and output) and
    /// Viz (output only) installed.
    fn scratch(name: &str) -> (Env, PathBuf) {
        let dir = std::env::temp_dir().join(format!("zyme-io-command-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("here")).expect("scratch dir");
        let declared = vec![
            Declared { slug: "viz".into(), input: false, output: true },
            Declared { slug: "z".into(), input: true, output: true },
        ];
        let config = Config::at(dir.join("config/zyme/io.json"), dir.join("Zyme"));
        (Env { config, declared, cwd: dir.join("here"), home: Some(dir.clone()) }, dir)
    }

    /// The command's exit code and what it printed, as `main` would end.
    fn call(env: &Env, words: &[&str]) -> (u8, String) {
        let command = match parse(&args(words)) {
            Ok(command) => command,
            Err(problem) => return (2, problem),
        };
        let mut out = Vec::new();
        let code = match run(&command, env, &mut out) {
            Ok(()) => 0,
            Err(problem) => {
                out = problem.into_bytes();
                1
            }
        };
        (code, String::from_utf8(out).expect("text"))
    }

    #[test]
    fn every_subcommand_parses() {
        let parsed = |words: &[&str]| parse(&args(words));
        assert_eq!(parsed(&[]), Ok(Command::List { json: false }));
        assert_eq!(parsed(&["list"]), Ok(Command::List { json: false }));
        assert_eq!(parsed(&["--json"]), Ok(Command::List { json: true }));
        assert_eq!(parsed(&["list", "--json"]), Ok(Command::List { json: true }));
        assert_eq!(parsed(&["get", "z", "in"]), Ok(Command::Get { app: "z".into(), role: Role::Input }));
        assert_eq!(parsed(&["get", "z", "output"]), Ok(Command::Get { app: "z".into(), role: Role::Output }));
        assert_eq!(
            parsed(&["set", "shotgun", "out", "~/blast-3"]),
            Ok(Command::Set { app: "shotgun".into(), role: Role::Output, folder: "~/blast-3".into() })
        );
        assert_eq!(parsed(&["unset", "z", "input"]), Ok(Command::Unset { app: "z".into(), role: Role::Input }));
        assert_eq!(parsed(&["reset", "z"]), Ok(Command::Reset { app: "z".into() }));
        assert_eq!(parsed(&["--help"]), Ok(Command::Help));
        assert_eq!(parsed(&["set", "z", "-h"]), Ok(Command::Help));
    }

    #[test]
    fn usage_errors_exit_2() {
        let (env, _) = scratch("usage");
        for words in [
            &["frob"][..],
            &["list", "all"],
            &["--json", "extra"],
            &["get"],
            &["get", "z"],
            &["get", "z", "sideways"],
            &["get", "z", "in", "extra"],
            &["set", "z", "out"],
            &["set", "z", "out", "a", "b"],
            &["unset", "z"],
            &["reset"],
            &["reset", "z", "out"],
        ] {
            assert_eq!(call(&env, words).0, 2, "{words:?}");
        }
        assert!(!env.config.file().exists(), "a usage error writes nothing");
        assert_eq!(call(&env, &["--help"]), (0, USAGE.to_owned()));
    }

    #[test]
    fn a_set_is_read_back_through_the_apps_own_view() {
        let (env, dir) = scratch("set");
        let (mut shotgun, error) = env.config.join("shotgun", true);
        assert!(error.is_none(), "{error:?}");
        let (_z, error) = env.config.join("z", true);
        assert!(error.is_none(), "{error:?}");

        let blast = dir.join("blast-3");
        assert_eq!(call(&env, &["set", "shotgun", "out", &blast.to_string_lossy()]), (0, String::new()));
        assert!(blast.is_dir(), "made, as Nodes makes it");
        assert!(shotgun.refresh(), "an open Shotgun sees it");
        assert_eq!(shotgun.folders().output, Some(blast.clone()));
        assert_eq!(shotgun.folders().input, Some(dir.join("Zyme")), "nothing else changes");
        assert_eq!(env.config.read().expect("read")["z"].output, Some(dir.join("Z")), "nor any other entry");

        assert_eq!(call(&env, &["get", "shotgun", "out"]), (0, format!("{}\n", blast.display())));
        // Relative to the current directory.
        assert_eq!(call(&env, &["set", "shotgun", "in", "refs"]).0, 0);
        assert_eq!(env.config.read().expect("read")["shotgun"].input, Some(dir.join("here/refs")));
    }

    #[test]
    fn unset_list_and_reset() {
        let (env, dir) = scratch("unset");
        let (_z, error) = env.config.join("z", true);
        assert!(error.is_none(), "{error:?}");
        let (_viz, error) = env.config.join("viz", false);
        assert!(error.is_none(), "{error:?}");
        assert_eq!(call(&env, &["list"]), (0, "viz  in -       out ~/Viz\nz    in ~/Zyme  out ~/Z\n".to_owned()));

        assert_eq!(call(&env, &["unset", "z", "in"]).0, 0);
        assert_eq!(call(&env, &["list"]), (0, "viz  in -  out ~/Viz\nz    in -  out ~/Z\n".to_owned()));
        // Unlinked: nothing on stdout, exit 1.
        let (code, said) = call(&env, &["get", "z", "in"]);
        assert_eq!(code, 1);
        assert!(said.contains("unlinked"), "{said}");

        // Set again through its declaration, then back to the defaults.
        assert_eq!(call(&env, &["set", "z", "out", "elsewhere"]).0, 0);
        assert_eq!(call(&env, &["reset", "z"]).0, 0);
        let z = &env.config.read().expect("read")["z"];
        assert_eq!(z, &Folders { input: Some(dir.join("Zyme")), output: Some(dir.join("Z")) });

        let (code, json) = call(&env, &["--json"]);
        assert_eq!(code, 0);
        let parsed: zyme_io::config::Entries = serde_json::from_str(&json).expect("json");
        assert_eq!(parsed, env.config.read().expect("read"));
    }

    #[test]
    fn an_installed_app_that_never_ran_is_committed() {
        let (env, dir) = scratch("commit");
        assert_eq!(call(&env, &["set", "z", "out", "made"]).0, 0);
        let z = &env.config.read().expect("read")["z"];
        assert_eq!(z, &Folders { input: Some(dir.join("Zyme")), output: Some(dir.join("here/made")) });
        // Its declaration says it takes no input: committed without one.
        assert_eq!(call(&env, &["set", "viz", "out", "v"]).0, 0);
        assert_eq!(env.config.read().expect("read")["viz"].input, None);
        // Reset commits at the defaults too.
        fs::remove_file(env.config.file()).expect("remove");
        assert_eq!(call(&env, &["reset", "z"]).0, 0);
        assert!(dir.join("Z").is_dir() && dir.join("Zyme").is_dir());
    }

    #[test]
    fn refusals_exit_1_and_write_nothing() {
        let (env, _) = scratch("refusals");
        let (_viz, error) = env.config.join("viz", false);
        assert!(error.is_none(), "{error:?}");
        let before = fs::read(env.config.file()).expect("file");

        let (code, said) = call(&env, &["set", "viz", "in", "x"]);
        assert_eq!((code, said.as_str()), (1, "viz takes no input"));
        assert_eq!(call(&env, &["get", "viz", "in"]).0, 1);
        assert_eq!(call(&env, &["unset", "viz", "in"]).0, 1);

        let (code, said) = call(&env, &["set", "nobody", "out", "x"]);
        assert_eq!(code, 1);
        assert_eq!(said, "no app called nobody; there are viz, z");
        assert_eq!(call(&env, &["get", "nobody", "out"]).0, 1);
        assert_eq!(call(&env, &["reset", "nobody"]).0, 1);

        // Installed but never run: nothing to read or unset yet.
        assert_eq!(call(&env, &["get", "z", "out"]).0, 1);
        assert_eq!(call(&env, &["unset", "z", "out"]).0, 1);

        // A folder that can't be made.
        fs::write(env.cwd.join("a-file"), b"").expect("file");
        assert_eq!(call(&env, &["set", "viz", "out", "a-file/x"]).0, 1);

        assert_eq!(fs::read(env.config.file()).expect("file"), before, "no refusal writes");
        assert!(!env.cwd.join("x").exists());

        // A file that can't be read is a failure, not written over.
        fs::write(env.config.file(), "{ not json").expect("write");
        assert_eq!(call(&env, &["set", "viz", "out", "y"]).0, 1);
        assert_eq!(fs::read_to_string(env.config.file()).expect("file"), "{ not json");
    }
}
