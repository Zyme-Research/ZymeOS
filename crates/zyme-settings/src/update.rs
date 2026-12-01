//! Updates through `zyme-update` ([464], Linux only): the one command that
//! updates Zyme OS (`core/distro.md`, "Updates"), run as root through its
//! sudoers rule, which lets the person run exactly `zyme-update check
//! --json` and `apply --json` (and their plain forms) without a password.
//!
//! `check --json` writes one object: `{"status": "none" | "updates" |
//! "error", "changes": [{"package", "action", "installed", "new", "size"}],
//! "download"}`, or `"message"` on an error; it exits 0 with nothing to do,
//! 10 with updates waiting, 1 when apt-get failed, 2 on a usage error.
//! `apply --json` writes one object a line as apt-get goes (`progress`,
//! `log`, `error`) and last `done`. Two things it does that the page must
//! honour: `apply` installs what the last `check` found without refreshing
//! the lists, so the page always checks just before it applies; and `check`
//! fails outright when a source can't be reached (apt's `E:` line in the
//! message), which the page says plainly ([`plain`]).

use std::io::{self, BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

/// Where the package installs it: the sudoers rule names this path.
pub const ZYME_UPDATE: &str = "/usr/sbin/zyme-update";

/// The package whose version is Zyme OS's, as About reads it.
pub const DESKTOP: &str = "zyme-desktop";

/// One package an update changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub package: String,
    /// `upgrade`, `install` or `remove`, as zyme-update says it.
    pub action: String,
    /// The version installed now; `None` for an install.
    pub installed: Option<String>,
    /// The version it becomes; `None` for a removal.
    pub new: Option<String>,
    /// Bytes to download for it.
    pub size: u64,
}

impl Change {
    /// The versions as the list shows them: from → to, new or removed.
    pub fn versions(&self) -> String {
        match (&self.installed, &self.new) {
            (Some(old), Some(new)) => format!("{old} → {new}"),
            (None, Some(new)) => format!("new, {new}"),
            (Some(old), None) => format!("{old}, removed"),
            (None, None) => String::new(),
        }
    }
}

/// What a check found: no changes is up to date.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub changes: Vec<Change>,
    /// Bytes to download in all.
    pub download: u64,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// What of the running system the update replaces that only a restart
    /// brings in: the kernel, the session (Wayfire and `zyme-session`) and
    /// the shell, in words, in that order; empty when none.
    pub fn needs_restart(&self) -> Vec<&'static str> {
        let has = |test: &dyn Fn(&str) -> bool| {
            self.changes.iter().any(|change| change.action != "remove" && test(base_name(&change.package)))
        };
        let mut what = Vec::new();
        if has(&|name| name.starts_with("linux-image-")) {
            what.push("the kernel");
        }
        if has(&|name| matches!(name, "zyme-session" | "wayfire")) {
            what.push("the session");
        }
        if has(&|name| name == "zyme-shell") {
            what.push("the shell");
        }
        what
    }
}

/// A package's name without its `:architecture`.
fn base_name(package: &str) -> &str {
    package.split(':').next().unwrap_or(package)
}

/// One line of `apply --json`.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// How far along: `download` or `install`, apt's percent for that stage.
    Progress { stage: String, percent: f64, message: String },
    /// dpkg failed on a package.
    Error { message: String },
    /// Any other line apt-get or dpkg wrote.
    Log(String),
    /// The end: whether apt-get succeeded.
    Done { ok: bool },
}

/// One line of `apply --json` as an event; a line that isn't one of its
/// objects is passed on as a log line, and a blank one is passed over.
pub fn parse_event(line: &str) -> Option<Event> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let Ok(value) = serde_json::from_str::<Value>(line) else { return Some(Event::Log(line.to_owned())) };
    let text = |key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
    Some(match value.get("event").and_then(Value::as_str) {
        Some("progress") => Event::Progress {
            stage: text("stage"),
            percent: value.get("percent").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 100.0),
            message: text("message"),
        },
        Some("error") => Event::Error { message: text("message") },
        Some("log") => Event::Log(text("line")),
        Some("done") => Event::Done { ok: value.get("ok").and_then(Value::as_bool).unwrap_or(false) },
        _ => Event::Log(line.to_owned()),
    })
}

/// `check --json`'s object: the plan, or zyme-update's message on an error.
/// `None` when the text holds no such object.
pub fn parse_check(stdout: &str) -> Option<Result<Plan, String>> {
    let value = stdout.lines().rev().find_map(|line| serde_json::from_str::<Value>(line.trim()).ok())?;
    match value.get("status").and_then(Value::as_str)? {
        "error" => Some(Err(value.get("message").and_then(Value::as_str).unwrap_or_default().to_owned())),
        "none" | "updates" => {
            let changes = value
                .get("changes")
                .and_then(Value::as_array)
                .map(|changes| changes.iter().filter_map(change).collect())
                .unwrap_or_default();
            let download = value.get("download").and_then(Value::as_u64).unwrap_or(0);
            Some(Ok(Plan { changes, download }))
        }
        _ => None,
    }
}

fn change(value: &Value) -> Option<Change> {
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    Some(Change {
        package: text("package")?,
        action: text("action").unwrap_or_else(|| "upgrade".to_owned()),
        installed: text("installed"),
        new: text("new"),
        size: value.get("size").and_then(Value::as_u64).unwrap_or(0),
    })
}

/// Why something failed: one sentence in plain words, and what was said
/// (apt's own lines, sudo's), shown under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub words: String,
    pub detail: String,
}

impl Failure {
    /// From what was said: matched against [`plain`]'s table.
    pub fn from_said(said: &str) -> Failure {
        let detail = said.trim().to_owned();
        Failure { words: plain(&detail), detail }
    }
}

/// What went wrong, in plain words. The text is apt's lines as zyme-update
/// passes them on (`E:` and `W:`, in English: it runs apt-get with
/// `LC_ALL=C`) or sudo's; it is matched against a short table, the first
/// row that fits winning. Anything else is a plain "it failed", with the
/// text shown under it.
pub fn plain(said: &str) -> String {
    let lower = said.to_lowercase();
    let table: &[(&[&str], &str)] = &[
        (
            &[
                "a password is required",
                "a terminal is required",
                "not allowed to execute",
                "is not in the sudoers",
                "may not run sudo",
                "zyme-update needs root",
            ],
            "This account isn't allowed to update Zyme OS: sudo refused.",
        ),
        (
            &["command not found", "zyme-update isn't installed"],
            "zyme-update isn't installed, so Settings can't update Zyme OS.",
        ),
        (
            &["dpkg was interrupted"],
            "An earlier update was stopped half way. Run sudo dpkg --configure -a in Terminal, then check again.",
        ),
        (
            &[
                "could not get lock",
                "unable to acquire the dpkg frontend lock",
                "unable to lock",
                "is another process using it",
            ],
            "Another program is installing or updating software. Try again when it has finished.",
        ),
        (
            &["no space left on device", "you don't have enough free space", "not enough free space"],
            "The disk is full: there's no room for the updates. Free some space and try again.",
        ),
        (
            &["is not valid yet", "is expired"],
            "This computer's clock looks wrong, so the repository's signature can't be checked. Check Settings ▸ Date & Time.",
        ),
        (
            &[
                "no_pubkey",
                "is not signed",
                "signatures couldn't be verified",
                "signatures were invalid",
                "expkeysig",
                "is no longer signed",
                "hash sum mismatch",
                "message has been manipulated",
            ],
            "The repository isn't trusted: what it sent doesn't match its signature. Nothing was changed.",
        ),
        (
            &["temporary failure resolving", "could not resolve", "network is unreachable", "no route to host"],
            "This computer isn't online. Connect in Settings ▸ Network, then check again.",
        ),
        (
            &[
                "could not connect",
                "unable to connect",
                "connection refused",
                "connection timed out",
                "connection failed",
                "404",
                "failed to fetch",
                "some index files failed to download",
            ],
            "The update server can't be reached. It may be down for a while; try again later.",
        ),
    ];
    for (needles, words) in table {
        if needles.iter().any(|needle| lower.contains(needle)) {
            return (*words).to_owned();
        }
    }
    "The update didn't finish.".to_owned()
}

/// A program and the arguments it always starts with.
#[derive(Debug, Clone)]
struct Program {
    path: PathBuf,
    args: Vec<String>,
}

impl Program {
    fn new(path: impl Into<PathBuf>, args: &[&str]) -> Program {
        Program { path: path.into(), args: args.iter().map(|&arg| arg.to_owned()).collect() }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.path);
        command.args(&self.args).args(args).env("LC_ALL", "C.UTF-8").stdin(Stdio::null());
        command
    }
}

/// How the page reaches the machine: `zyme-update` through sudo, dpkg for
/// the installed version, and systemd for a restart. Each is a stand-in
/// script in the tests ([`Updater::at`]); the real ones are never run there.
#[derive(Debug, Clone)]
pub struct Updater {
    update: Program,
    query: Program,
    restart: Program,
}

impl Default for Updater {
    fn default() -> Updater {
        Updater {
            // `-n`: never ask for a password. The rule needs none; without
            // it sudo would wait on a terminal Settings hasn't got.
            update: Program::new("sudo", &["-n", ZYME_UPDATE]),
            query: Program::new("dpkg-query", &[]),
            // logind lets the active local session restart without a
            // password, as the shell's Restart does (`zyme-shell`'s power.rs).
            restart: Program::new("systemctl", &["reboot"]),
        }
    }
}

impl Updater {
    /// One stand-in script for all three, told apart by its first word:
    /// `check` or `apply` (with `--json`), `-W` (dpkg-query's) or `restart`.
    #[cfg(test)]
    pub fn at(script: impl Into<PathBuf>) -> Updater {
        let script = script.into();
        Updater {
            update: Program::new(&script, &[]),
            query: Program::new(&script, &[]),
            restart: Program::new(&script, &["restart"]),
        }
    }

    /// The installed Zyme OS: `zyme-desktop`'s version, else "not installed".
    pub fn version(&self) -> String {
        let output = self.query.command(&["-W", "-f", "${Version}", DESKTOP]).output();
        let version = output
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
            .unwrap_or_default();
        if version.is_empty() { "not installed (no zyme-desktop)".to_owned() } else { version }
    }

    /// `zyme-update check --json`: the plan, or why not.
    pub fn check(&self) -> Result<Plan, Failure> {
        let output = self.update.command(&["check", "--json"]).output().map_err(not_run)?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        match parse_check(&stdout) {
            Some(Ok(plan)) => Ok(plan),
            Some(Err(message)) => Err(Failure::from_said(&message)),
            None => Err(unexplained(output.status.code(), &stderr, &stdout)),
        }
    }

    /// `zyme-update apply --json`: each event handed to `each` as it comes,
    /// then whether apt-get succeeded and, if not, why.
    pub fn apply(&self, each: &mut dyn FnMut(Event)) -> Result<(), Failure> {
        let mut child = self
            .update
            .command(&["apply", "--json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(not_run)?;
        let mut done = None;
        let mut said = Vec::new();
        if let Some(stdout) = child.stdout.take() {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let Some(event) = parse_event(&line) else { continue };
                match &event {
                    Event::Done { ok } => done = Some(*ok),
                    Event::Error { message } => said.push(message.clone()),
                    Event::Log(line) if line.starts_with("E: ") || line.starts_with("W: ") => said.push(line.clone()),
                    Event::Progress { .. } | Event::Log(_) => {}
                }
                each(event);
            }
        }
        // sudo says why it refused on its own stderr, which nothing fills
        // while the update runs (zyme-update sends apt's there to stdout).
        let mut stderr = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            let _ = pipe.read_to_string(&mut stderr);
        }
        let status = child.wait().map_err(not_run)?;
        match done {
            Some(true) if status.success() => Ok(()),
            Some(_) => Err(Failure::from_said(&said.join("\n"))),
            None => Err(unexplained(status.code(), &stderr, &said.join("\n"))),
        }
    }

    /// Restarts the computer.
    pub fn restart(&self) -> Result<(), String> {
        match self.restart.command(&[]).output() {
            Ok(output) if output.status.success() => Ok(()),
            Ok(output) => Err(format!("The restart was refused: {}", String::from_utf8_lossy(&output.stderr).trim())),
            Err(err) => Err(format!("Couldn't restart: {err}.")),
        }
    }
}

/// The program couldn't be started at all.
fn not_run(err: io::Error) -> Failure {
    match err.kind() {
        io::ErrorKind::NotFound => Failure {
            words: "sudo isn't installed, so Settings can't update Zyme OS.".to_owned(),
            detail: String::new(),
        },
        _ => Failure { words: "Settings couldn't start zyme-update.".to_owned(), detail: err.to_string() },
    }
}

/// It ended without the JSON it promises: sudo refused, zyme-update isn't
/// there, or it was asked something it doesn't do (exit 2).
fn unexplained(code: Option<i32>, stderr: &str, stdout: &str) -> Failure {
    let said = if stderr.trim().is_empty() { stdout } else { stderr };
    let failure = Failure::from_said(said);
    if failure.words == plain("") && code == Some(2) {
        return Failure { words: "zyme-update didn't understand what it was asked.".to_owned(), ..failure };
    }
    failure
}

/// Bytes as apt says them, in thousands: `21.0 kB`, `1.2 MB`.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["kB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}
