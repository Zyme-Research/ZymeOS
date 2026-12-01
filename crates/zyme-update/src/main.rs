//! `zyme-update`: updates Zyme OS, Zyme's packages and Debian's together, in
//! one step and only when asked (`core/distro.md`, "Updates").
//!
//! - `zyme-update check` refreshes the package lists and says what would
//!   change: each package, its installed and new version, its download.
//! - `zyme-update apply` runs `apt-get full-upgrade`, non-interactively,
//!   keeping any settings file the person changed.
//! - `--json` says either as JSON: `check` one object, `apply` one a line.
//!
//! It takes nothing else from its caller ([`args`]), so the sudoers drop-in
//! that lets the person run it as root without a password lets them update
//! and nothing more. apt-get is started with an environment of zyme-update's
//! own ([`Apt`]): nothing the caller set reaches it.
//!
//! Exit codes: 0 done (or nothing to update), 10 updates waiting (`check`),
//! 1 apt-get failed, 2 a usage error.

mod args;
mod plan;
mod status;

use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Command, ExitCode, Output, Stdio};

use args::Verb;
use plan::Plan;
use status::Event;

const DONE: u8 = 0;
const WAITING: u8 = 10;
const FAILED: u8 = 1;
const USAGE: u8 = 2;

/// Where root's apt-get is looked for: the system's own folders alone.
const ROOT_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";

/// `check`'s three runs of apt-get: the lists refreshed, the upgrade
/// simulated (its packages and versions), and its downloads listed (their sizes).
/// `--error-on=any`: without it a source that can't be reached is only a
/// warning and apt-get exits 0, so an offline check would say "up to date".
const REFRESH: &[&str] = &["-q", "--error-on=any", "-o", "DPkg::Lock::Timeout=60", "update"];
const SIMULATE: &[&str] = &["-s", "-q", "full-upgrade"];
const DOWNLOADS: &[&str] = &["-qq", "--print-uris", "full-upgrade"];

/// `apply`: everything apt would upgrade, installing and removing what that
/// needs, asking nothing; a settings file the person changed is kept
/// (confold), one they didn't takes the package's new one (confdef).
const APPLY: &[&str] = &[
    "-y",
    "-q",
    "-o",
    "Dpkg::Options::=--force-confdef",
    "-o",
    "Dpkg::Options::=--force-confold",
    "-o",
    "Dpkg::Use-Pty=0",
    "-o",
    "DPkg::Lock::Timeout=60",
    "full-upgrade",
];
/// With `--json`: apt's machine-readable progress, among its other lines.
const STATUS_ON_STDOUT: &[&str] = &["-o", "APT::Status-Fd=1"];

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let command = match args::parse(&args) {
        Ok(command) => command,
        Err(problem) => {
            eprint!("zyme-update: {problem}\n\n{}", args::USAGE);
            return ExitCode::from(USAGE);
        }
    };
    let apt = Apt::system();
    ExitCode::from(match command.verb {
        Verb::Check => check(&apt, command.json),
        Verb::Apply => apply(&apt, command.json),
    })
}

fn check(apt: &Apt, json: bool) -> u8 {
    if !json {
        println!("Refreshing the package lists…");
    }
    let result = apt.plan();
    let mut out = io::stdout().lock();
    let written = match (&result, json) {
        (Ok(plan), true) => {
            let status = if plan.is_empty() { "none" } else { "updates" };
            let mut value = serde_json::to_value(plan).unwrap_or_default();
            value["status"] = status.into();
            writeln!(out, "{value}")
        }
        (Ok(plan), false) => write!(out, "{}", plan.text()),
        (Err(problem), true) => writeln!(out, "{}", serde_json::json!({"status": "error", "message": problem})),
        (Err(problem), false) => {
            eprintln!("zyme-update: {problem}");
            Ok(())
        }
    };
    if written.is_err() {
        return FAILED;
    }
    check_code(&result)
}

fn check_code(result: &Result<Plan, String>) -> u8 {
    match result {
        Ok(plan) if plan.is_empty() => DONE,
        Ok(_) => WAITING,
        Err(_) => FAILED,
    }
}

fn apply(apt: &Apt, json: bool) -> u8 {
    let result = if json { apt.apply_json() } else { apt.apply_plain() };
    match result {
        Ok(code) => apply_code(code),
        Err(problem) => {
            if json {
                println!("{}", serde_json::json!({"event": "error", "message": problem.to_string()}));
                println!("{}", serde_json::json!({"event": "done", "ok": false, "code": -1}));
            } else {
                eprintln!("zyme-update: couldn't run apt-get: {problem}");
            }
            FAILED
        }
    }
}

/// apt-get's exit code (`None`: killed by a signal) as zyme-update's.
fn apply_code(code: Option<i32>) -> u8 {
    if code == Some(0) { DONE } else { FAILED }
}

/// How apt-get is run: by name, on a PATH and in an environment of
/// zyme-update's own, never the caller's. As root (through sudo) the PATH is
/// the system's folders alone. Run by a person without root it is their own,
/// which changes nothing apt-get can do and lets a stand-in `apt-get` on a
/// scratch PATH answer for tests by hand.
struct Apt {
    path: OsString,
    root: bool,
}

impl Apt {
    fn system() -> Self {
        let root = effective_uid() == Some(0);
        let path = if root { ROOT_PATH.into() } else { std::env::var_os("PATH").unwrap_or_else(|| ROOT_PATH.into()) };
        Apt { path, root }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("apt-get");
        command
            .env_clear()
            .env("PATH", &self.path)
            .env("LC_ALL", "C")
            .env("DEBIAN_FRONTEND", "noninteractive")
            .env("APT_LISTCHANGES_FRONTEND", "none")
            .args(args)
            .stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str], step: &str) -> Result<String, String> {
        let output = self.command(args).output().map_err(|e| format!("couldn't run apt-get to {step}: {e}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(self.failure(step, &output))
        }
    }

    /// `check`: the lists refreshed, then what the upgrade would do.
    fn plan(&self) -> Result<Plan, String> {
        self.run(REFRESH, "refresh the package lists")?;
        let simulation = self.run(SIMULATE, "work out the upgrade")?;
        let downloads = self.run(DOWNLOADS, "list the downloads")?;
        Ok(Plan::read(&simulation, &downloads))
    }

    /// apt-get's own words for a failure: its `E:` and `W:` lines, or else
    /// its last few, and the hint that it needs root when it wasn't.
    fn failure(&self, step: &str, output: &Output) -> String {
        let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
        let said: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with("E: ") || l.starts_with("W: ")).collect();
        let said = if said.is_empty() { lines[lines.len().saturating_sub(5)..].to_vec() } else { said };
        let mut problem = format!("apt-get couldn't {step}");
        if !said.is_empty() {
            problem.push_str(":\n");
            problem.push_str(&said.join("\n"));
        }
        if !self.root {
            problem.push_str("\nzyme-update needs root: run it with sudo.");
        }
        problem
    }

    /// `apply` for a terminal: apt-get's own lines as it writes them.
    fn apply_plain(&self) -> io::Result<Option<i32>> {
        Ok(self.command(APPLY).status()?.code())
    }

    /// `apply --json`: apt-get's output and errors through one pipe, each
    /// line turned into an event as it comes, then `done`.
    fn apply_json(&self) -> io::Result<Option<i32>> {
        let (reader, writer) = io::pipe()?;
        let mut child = {
            let mut command = self.command(STATUS_ON_STDOUT);
            command.args(APPLY).stdout(writer.try_clone()?).stderr(writer);
            command.spawn()?
            // The command, holding this side's copies of the pipe, goes here,
            // so the reader sees the end when apt-get exits.
        };
        let mut out = io::stdout().lock();
        let mut reader = BufReader::new(reader);
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line)? > 0 {
            if let Some(event) = status::event(&String::from_utf8_lossy(&line)) {
                writeln!(out, "{}", serde_json::to_string(&event)?)?;
                out.flush()?;
            }
            line.clear();
        }
        let code = child.wait()?.code();
        writeln!(out, "{}", serde_json::to_string(&Event::Done { ok: code == Some(0), code: code.unwrap_or(-1) })?)?;
        Ok(code)
    }
}

/// The effective user id, from the kernel's own record of this process (no
/// libc binding for one number): the second field of `Uid:`.
fn effective_uid() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    effective_uid_in(&status)
}

fn effective_uid_in(status: &str) -> Option<u32> {
    status.lines().find_map(|line| line.strip_prefix("Uid:"))?.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_says_by_its_exit_whether_updates_wait() {
        let waiting = Plan::read("Inst zhello [1.0] (1.1 localhost [all])\n", "");
        assert_eq!(check_code(&Ok(Plan::default())), 0);
        assert_eq!(check_code(&Ok(waiting)), 10);
        assert_eq!(check_code(&Err("apt-get couldn't refresh the package lists".into())), 1);
    }

    #[test]
    fn apply_fails_unless_apt_get_succeeded() {
        assert_eq!(apply_code(Some(0)), 0);
        assert_eq!(apply_code(Some(100)), 1);
        assert_eq!(apply_code(None), 1);
    }

    #[test]
    fn apply_asks_nothing_and_keeps_changed_settings_files() {
        assert_eq!(APPLY.last(), Some(&"full-upgrade"));
        assert!(APPLY.contains(&"-y"));
        assert!(APPLY.contains(&"Dpkg::Options::=--force-confold"));
        assert!(APPLY.contains(&"Dpkg::Options::=--force-confdef"));
        // check changes nothing on the machine but the lists, and a list it
        // couldn't read is a failure, not "up to date".
        assert!(REFRESH.contains(&"--error-on=any"));
        assert!(SIMULATE.contains(&"-s"));
        assert!(DOWNLOADS.contains(&"--print-uris"));
    }

    #[test]
    fn apt_get_gets_no_environment_from_the_caller() {
        let apt = Apt { path: ROOT_PATH.into(), root: true };
        let command = apt.command(APPLY);
        let envs: Vec<(String, Option<String>)> = command
            .get_envs()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_string_lossy().into_owned())))
            .collect();
        assert_eq!(envs.len(), 4, "{envs:?}");
        assert!(envs.contains(&("PATH".into(), Some(ROOT_PATH.into()))));
        assert!(envs.contains(&("LC_ALL".into(), Some("C".into()))));
        assert!(envs.contains(&("DEBIAN_FRONTEND".into(), Some("noninteractive".into()))));
    }

    #[test]
    fn a_failure_says_apts_own_errors() {
        use std::os::unix::process::ExitStatusExt;
        let output = Output {
            status: std::process::ExitStatus::from_raw(100 << 8),
            stdout: b"Reading package lists...\nErr:1 http://deb.debian.org/debian trixie InRelease\n".to_vec(),
            stderr: b"W: Failed to fetch http://deb.debian.org/debian/dists/trixie/InRelease\nE: Some index files failed to download.\n".to_vec(),
        };
        let as_root = Apt { path: ROOT_PATH.into(), root: true }.failure("refresh the package lists", &output);
        assert_eq!(
            as_root,
            "apt-get couldn't refresh the package lists:\n\
             W: Failed to fetch http://deb.debian.org/debian/dists/trixie/InRelease\n\
             E: Some index files failed to download."
        );
        let as_user = Apt { path: ROOT_PATH.into(), root: false }.failure("refresh the package lists", &output);
        assert!(as_user.ends_with("\nzyme-update needs root: run it with sudo."));
    }

    #[test]
    fn the_effective_uid_is_the_second_of_four() {
        assert_eq!(
            effective_uid_in("Name:\tzyme-update\nUid:\t1000\t0\t0\t0\nGid:\t1000\t1000\t1000\t1000\n"),
            Some(0)
        );
        assert_eq!(effective_uid_in("Uid:\t1000\t1000\t1000\t1000\n"), Some(1000));
        assert_eq!(effective_uid_in("Name:\tx\n"), None);
    }
}
