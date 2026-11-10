//! BlueZ through `bluetoothctl` ([193], Linux only): what the Bluetooth page
//! reads and does, as plain data.
//!
//! Reads and most actions are one `bluetoothctl <command>` each, which
//! prints its result and quits. Two things need it to stay running:
//! looking for devices (`bluetoothctl --timeout 60 scan on`, whose discovery
//! BlueZ ends when the process goes, so [`Bluetoothctl::scan`] hands back
//! the child to keep and kill) and pairing, which runs `bluetoothctl` with
//! its commands on standard input, so the agent it registers can ask for a
//! PIN or a confirmation on its standard output and take the answer back
//! ([`Bluetoothctl::pair`], [`Transcript`]).
//!
//! bluetoothctl waits for `bluetoothd` for ever when it isn't running, so
//! every run has a deadline and is killed after it. Its output is coloured
//! and, when it stays running, drawn by readline (prompts redrawn, lines
//! cleared with `\r`), so it is [`clean`]ed before it's read. Errors are
//! BlueZ's D-Bus names (`org.bluez.Error.AuthenticationFailed`,
//! `br-connection-page-timeout`), said in plain words by [`plain`]. The
//! formats are bluez 5.82's (trixie), from `client/main.c`, `client/agent.c`
//! and `src/shared/shell.c`.

use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long a read waits for bluetoothd before saying it isn't running.
pub const READ_WAIT: Duration = Duration::from_secs(5);
/// How long connecting, disconnecting, forgetting or the switch may take.
pub const ACT_WAIT: Duration = Duration::from_secs(40);
/// How long a pairing may take, a PIN typed on a keyboard included.
pub const PAIR_WAIT: Duration = Duration::from_secs(90);
/// How long one `scan on` runs (bluetoothctl's own `--timeout`): the page
/// starts another while it's open, and a scanner left behind stops by
/// itself.
pub const SCAN_FOR: &str = "60";

/// What the page says with no adapter.
pub const NO_ADAPTER: &str = "This computer has no Bluetooth adapter.";
/// What the page says when bluetoothd doesn't answer.
pub const NOT_RUNNING: &str = "Bluetooth isn't running (bluetoothd didn't answer).";

/// bluetoothctl's output as text to read: colours (`ESC [ … m`, and any
/// other CSI sequence readline writes) and readline's `\x01`/`\x02` prompt
/// markers taken out, `\r` (readline clearing a line) made a line break.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => {
                // CSI: ESC [ parameters… final byte (@ to ~).
                if chars.peek() == Some(&'[') {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
            }
            '\x01' | '\x02' => {}
            '\r' => out.push('\n'),
            _ => out.push(c),
        }
    }
    out
}

/// Whether `text` is a Bluetooth address, `AA:BB:CC:DD:EE:FF`.
pub fn is_address(text: &str) -> bool {
    text.len() == 17
        && text.split(':').count() == 6
        && text.split(':').all(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The devices in `bluetoothctl devices`: one `Device <address> <name>`
/// line each, as (address, name). A device with no name is listed under
/// its address (BlueZ's alias is then the address with dashes).
pub fn parse_devices(text: &str) -> Vec<(String, String)> {
    clean(text)
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("Device ")?;
            let (address, name) = rest.split_once(' ').unwrap_or((rest, ""));
            if !is_address(address) {
                return None;
            }
            let name = name.trim();
            Some((address.to_owned(), if name.is_empty() { address.to_owned() } else { name.to_owned() }))
        })
        .collect()
}

/// The default adapter, as `bluetoothctl show` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Adapter {
    pub powered: bool,
    /// Off by rfkill (a switch, airplane mode): `PowerState: off-blocked`.
    pub blocked: bool,
}

/// `bluetoothctl show`: `Controller <address> (public)`, then tab-indented
/// `Key: value` lines. None with no adapter ("No default controller
/// available").
pub fn parse_show(text: &str) -> Option<Adapter> {
    let text = clean(text);
    if !text.lines().any(|line| line.trim_start().starts_with("Controller ")) {
        return None;
    }
    let mut adapter = Adapter::default();
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once(':') else { continue };
        match key {
            "Powered" => adapter.powered = value.trim() == "yes",
            "PowerState" => adapter.blocked = value.trim() == "off-blocked",
            _ => {}
        }
    }
    Some(adapter)
}

/// A device BlueZ knows: paired, or seen while looking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub address: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
}

impl Device {
    /// Whether it has a name of its own, not just its address: an unnamed
    /// device in range (a beacon, a phone's anonymous advertising) isn't
    /// listed.
    pub fn named(&self) -> bool {
        let dashed = self.address.replace(':', "-");
        !(self.name.eq_ignore_ascii_case(&self.address) || self.name.eq_ignore_ascii_case(&dashed))
    }
}

/// Everything the page shows, read at once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    pub adapter: Adapter,
    /// The paired ones first, then the rest; each by name.
    pub devices: Vec<Device>,
}

impl Snapshot {
    /// From `devices`, `devices Paired` and `devices Connected`.
    pub fn new(adapter: Adapter, all: &str, paired: &str, connected: &str) -> Snapshot {
        let paired: HashSet<String> = parse_devices(paired).into_iter().map(|(address, _)| address).collect();
        let connected: HashSet<String> = parse_devices(connected).into_iter().map(|(address, _)| address).collect();
        let mut devices: Vec<Device> = Vec::new();
        for (address, name) in parse_devices(all) {
            if devices.iter().any(|d| d.address == address) {
                continue;
            }
            let device =
                Device { paired: paired.contains(&address), connected: connected.contains(&address), address, name };
            devices.push(device);
        }
        devices.sort_by(|a, b| b.paired.cmp(&a.paired).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        Snapshot { adapter, devices }
    }

    pub fn device(&self, address: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.address == address)
    }

    pub fn paired(&self) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(|d| d.paired)
    }

    /// The devices in range that aren't paired, named ones only.
    pub fn nearby(&self) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(|d| !d.paired && d.named())
    }
}

/// bluetoothctl's complaint as a line for the page in plain words. It says
/// what went wrong on standard output ("Failed to pair: org.bluez.Error.
/// AuthenticationFailed", "Failed to connect: org.bluez.Error.Failed
/// br-connection-page-timeout", "Device … not available", "No default
/// controller available"); the line that says so is read, else the last.
pub fn plain(said: &str) -> String {
    let text = clean(said);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let line = lines
        .iter()
        .find(|line| {
            line.starts_with("Failed to")
                || line.contains("not available")
                || line.contains("org.bluez.Error")
                || line.contains("No default controller")
        })
        .or_else(|| lines.last())
        .copied()
        .unwrap_or("");
    let lower = line.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if line.is_empty() || says(&["waiting to connect to bluetoothd"]) {
        NOT_RUNNING.to_owned()
    } else if says(&["no default controller"]) {
        NO_ADAPTER.to_owned()
    } else if says(&["blocked", "rfkill"]) {
        "Bluetooth is turned off by a switch or airplane mode (rfkill).".to_owned()
    } else if says(&["notready", "not-powered"]) {
        "Bluetooth is off.".to_owned()
    } else if says(&["authenticationfailed", "authenticationrejected"]) {
        "The device turned pairing down, or the codes didn't match.".to_owned()
    } else if says(&["authenticationcanceled", "connection-canceled"]) {
        "Pairing was cancelled.".to_owned()
    } else if says(&["key-missing"]) {
        "The device has forgotten this computer. Forget it here and pair again.".to_owned()
    } else if says(&["page-timeout", "authenticationtimeout", "connectionattemptfailed", "timeout", "timed out"]) {
        "The device didn't answer. Check it's on and close by.".to_owned()
    } else if says(&["profile-unavailable", "notavailable", "notsupported", "not-supported"]) {
        "This computer has nothing that can use that device.".to_owned()
    } else if says(&["inprogress", "busy"]) {
        "Bluetooth is busy with that device. Try again in a moment.".to_owned()
    } else if says(&["refused", "aborted-by-remote", "abort-by-remote"]) {
        "The device refused the connection.".to_owned()
    } else if says(&["aborted-by-local", "abort-by-local"]) {
        "The connection dropped before it was made. Try again.".to_owned()
    } else if says(&["doesnotexist", "not available"]) {
        "The device isn't in range any more.".to_owned()
    } else if says(&["notpermitted", "accessdenied", "not authorized", "permission denied"]) {
        "This account isn't allowed to change Bluetooth.".to_owned()
    } else {
        // Anything else: BlueZ's own words, its error's last part.
        let words = line.rsplit(": ").next().unwrap_or(line);
        let words = words.split_whitespace().last().unwrap_or(words);
        let words = words.rsplit('.').next().unwrap_or(words);
        format!("Bluetooth failed ({words}).")
    }
}

/// Something the page asks BlueZ to do, to a device by its address (its
/// name for the busy line).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Turn the adapter on or off.
    Power(bool),
    /// Pair, then trust (so it reconnects by itself) and connect.
    Pair {
        address: String,
        name: String,
    },
    Connect {
        address: String,
        name: String,
    },
    Disconnect {
        address: String,
        name: String,
    },
    /// Remove it: unpaired and forgotten.
    Forget {
        address: String,
        name: String,
    },
}

impl Action {
    /// The page's busy line while it runs.
    pub fn busy(&self) -> String {
        match self {
            Action::Power(true) => "Turning Bluetooth on…".to_owned(),
            Action::Power(false) => "Turning Bluetooth off…".to_owned(),
            Action::Pair { name, .. } => format!("Pairing with {name}…"),
            Action::Connect { name, .. } => format!("Connecting {name}…"),
            Action::Disconnect { name, .. } => format!("Disconnecting {name}…"),
            Action::Forget { name, .. } => format!("Forgetting {name}…"),
        }
    }
}

/// What pairing asks of the person, or tells them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    /// Does this number show on the device? Yes or no.
    Confirm(String),
    /// Pair with a device that asked, with no number: yes or no.
    Accept,
    /// Type the device's PIN (an old keyboard's or car kit's, `0000`).
    Pin,
    /// Type the six-digit number the device shows.
    Passkey,
    /// Type this PIN on the device.
    ShowPin(String),
    /// Type this number on the device (a keyboard), then Enter.
    ShowPasskey(String),
}

impl Prompt {
    /// Answered with Yes or No.
    pub fn yes_no(&self) -> bool {
        matches!(self, Prompt::Confirm(_) | Prompt::Accept)
    }

    /// Answered by typing.
    pub fn typed(&self) -> bool {
        matches!(self, Prompt::Pin | Prompt::Passkey)
    }

    /// What the page says, for the device `name`.
    pub fn words(&self, name: &str) -> String {
        match self {
            Prompt::Confirm(code) => format!("Does {name} show {code}?"),
            Prompt::Accept => format!("Pair with {name}?"),
            Prompt::Pin => format!("Type {name}'s PIN (often 0000 or 1234)."),
            Prompt::Passkey => format!("Type the number {name} shows."),
            Prompt::ShowPin(code) => format!("Type {code} on {name}, then Enter."),
            Prompt::ShowPasskey(code) => format!("Type {code} on {name}, then Enter."),
        }
    }
}

/// What was heard from a pairing session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    Prompt(Prompt),
    /// The agent asks to authorise a service of the device being paired:
    /// answered yes without asking.
    Authorize,
    /// The device took its question back.
    Canceled,
    Paired,
    Failed(String),
}

/// A pairing session's output, read as it comes. Prompts end with no line
/// break (readline draws them), so the unfinished last line is read for
/// them too; readline redraws a prompt after any other line, and echoes
/// what's typed after it, so a prompt is only heard with nothing after its
/// colon, and the session ignores a prompt it has already shown.
#[derive(Debug, Default)]
pub struct Transcript {
    /// The unfinished last line, cleaned.
    partial: String,
    /// A colour code cut off at the end of the last chunk, kept for the
    /// next.
    held: String,
}

/// Where an escape sequence `text` ends with is cut off, if it is.
fn cut_escape(text: &str) -> Option<usize> {
    let at = text.rfind('\x1b')?;
    let rest = &text[at + 1..];
    let finished = rest.strip_prefix('[').is_some_and(|params| params.chars().any(|c| ('@'..='~').contains(&c)));
    (!finished && (rest.is_empty() || rest.starts_with('['))).then_some(at)
}

impl Transcript {
    pub fn feed(&mut self, chunk: &str) -> Vec<Heard> {
        let mut raw = std::mem::take(&mut self.held) + chunk;
        if let Some(at) = cut_escape(&raw) {
            self.held = raw.split_off(at);
        }
        let text = format!("{}{}", self.partial, clean(&raw));
        let mut heard = Vec::new();
        let mut lines: Vec<&str> = text.split('\n').collect();
        let last = lines.pop().unwrap_or("");
        for line in lines {
            if let Some(h) = prompt_in(line).or_else(|| result_in(line)) {
                heard.push(h);
            }
        }
        match prompt_in(last) {
            Some(h) => {
                heard.push(h);
                self.partial.clear();
            }
            None => self.partial = last.to_owned(),
        }
        heard
    }
}

/// The agent's prompt in a line, if one ends it: `[agent] Confirm passkey
/// 048213 (yes/no): `, `[agent] Enter PIN code: `….
fn prompt_in(line: &str) -> Option<Heard> {
    let at = line.rfind("[agent] ")?;
    let prompt = line[at + "[agent] ".len()..].trim_end();
    let (question, after) = prompt.rsplit_once(':')?;
    if !after.trim().is_empty() {
        // An answer echoed after it, or a line the agent printed
        // ("PIN code: 0000", "Passkey: 123456"), read by `result_in`.
        return None;
    }
    if let Some(rest) = question.strip_prefix("Confirm passkey ") {
        let code = rest.strip_suffix(" (yes/no)")?.trim();
        return Some(Heard::Prompt(Prompt::Confirm(code.to_owned())));
    }
    match question {
        "Accept pairing (yes/no)" => Some(Heard::Prompt(Prompt::Accept)),
        "Enter PIN code" => Some(Heard::Prompt(Prompt::Pin)),
        "Enter passkey (number in 0-999999)" => Some(Heard::Prompt(Prompt::Passkey)),
        _ if question.starts_with("Authorize service ") => Some(Heard::Authorize),
        _ => None,
    }
}

/// A finished line that says how pairing went, or a code to type on the
/// device.
fn result_in(line: &str) -> Option<Heard> {
    let line = line.trim();
    if line.contains("Pairing successful") {
        Some(Heard::Paired)
    } else if line.contains("Failed to pair") {
        // Already paired is as good as paired.
        if line.contains("AlreadyExists") { Some(Heard::Paired) } else { Some(Heard::Failed(plain(line))) }
    } else if line.starts_with("Device ") && line.ends_with("not available") {
        Some(Heard::Failed(plain(line)))
    } else if line.contains("Request canceled") {
        Some(Heard::Canceled)
    } else if let Some((_, code)) = line.split_once("[agent] PIN code: ") {
        Some(Heard::Prompt(Prompt::ShowPin(code.trim().to_owned())))
    } else if let Some((_, code)) = line.split_once("[agent] Passkey: ") {
        Some(Heard::Prompt(Prompt::ShowPasskey(code.trim().to_owned())))
    } else {
        None
    }
}

/// What the person said to a prompt, or that they gave up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Answer(String),
    Cancel,
}

/// The `bluetoothctl` program, and where the kernel lists the adapters.
#[derive(Debug, Clone)]
pub struct Bluetoothctl {
    program: PathBuf,
    sysfs: PathBuf,
}

impl Default for Bluetoothctl {
    fn default() -> Bluetoothctl {
        Bluetoothctl { program: PathBuf::from("bluetoothctl"), sysfs: PathBuf::from("/sys/class/bluetooth") }
    }
}

/// Reads a pipe to its end on a thread of its own, so a full pipe never
/// holds the child up while the deadline is watched.
fn drain(pipe: Option<impl Read + Send + 'static>) -> Receiver<String> {
    let (send, text) = mpsc::channel();
    if let Some(mut pipe) = pipe {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            let _ = send.send(String::from_utf8_lossy(&bytes).into_owned());
        });
    }
    text
}

/// Waits for `child` until `deadline`; killed after it. Whether it ended by
/// itself, and how.
fn wait_until(child: &mut Child, deadline: Instant) -> Option<bool> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.success()),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

impl Bluetoothctl {
    /// Another program in bluetoothctl's place and another adapter list (a
    /// fake, in the tests).
    #[cfg(test)]
    pub fn at(program: impl Into<PathBuf>, sysfs: impl Into<PathBuf>) -> Bluetoothctl {
        Bluetoothctl { program: program.into(), sysfs: sysfs.into() }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.env("LC_ALL", "C.UTF-8");
        command
    }

    fn missing(err: &io::Error) -> String {
        match err.kind() {
            io::ErrorKind::NotFound => "BlueZ isn't installed (no bluetoothctl).".to_owned(),
            _ => format!("Couldn't run bluetoothctl: {err}."),
        }
    }

    /// Whether the kernel has an adapter: an `hci<N>` in
    /// `/sys/class/bluetooth`, which is there only once one is (and gone
    /// with no Bluetooth driver at all, where bluetoothd can't start).
    pub fn has_adapter(&self) -> bool {
        has_adapter(&self.sysfs)
    }

    /// Runs `bluetoothctl <args>`, killed at `wait` (saying `late`).
    fn run(&self, args: &[&str], wait: Duration, late: &str) -> Result<String, String> {
        let mut child = self
            .command()
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| Self::missing(&err))?;
        let (stdout, stderr) = (drain(child.stdout.take()), drain(child.stderr.take()));
        let ended = wait_until(&mut child, Instant::now() + wait);
        let text = stdout.recv().unwrap_or_default() + &stderr.recv().unwrap_or_default();
        match ended {
            Some(true) => Ok(text),
            Some(false) => Err(plain(&text)),
            None => Err(late.to_owned()),
        }
    }

    /// The adapter and the devices BlueZ knows.
    pub fn read(&self) -> Result<Snapshot, String> {
        if !self.has_adapter() {
            return Err(NO_ADAPTER.to_owned());
        }
        let adapter = parse_show(&self.run(&["show"], READ_WAIT, NOT_RUNNING)?).ok_or_else(|| NO_ADAPTER.to_owned())?;
        let all = self.run(&["devices"], READ_WAIT, NOT_RUNNING)?;
        let paired = self.run(&["devices", "Paired"], READ_WAIT, NOT_RUNNING)?;
        let connected = self.run(&["devices", "Connected"], READ_WAIT, NOT_RUNNING)?;
        Ok(Snapshot::new(adapter, &all, &paired, &connected))
    }

    /// Starts looking for devices: `bluetoothctl --timeout 60 scan on`,
    /// which BlueZ stops when the process ends.
    pub fn scan(&self) -> io::Result<Child> {
        self.command()
            .args(["--timeout", SCAN_FOR, "scan", "on"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    }

    /// Does `action`; the error in plain words if it failed. Pairing asks
    /// through `heard` and takes the answers from `reply`.
    pub fn act(
        &self,
        action: &Action,
        heard: &mut dyn FnMut(Option<Prompt>),
        reply: &mut dyn FnMut() -> Option<Reply>,
    ) -> Result<(), String> {
        let late = "The device didn't answer in time.";
        match action {
            Action::Power(on) => self.run(&["power", if *on { "on" } else { "off" }], ACT_WAIT, late).map(drop),
            Action::Pair { address, .. } => {
                self.pair(address, heard, reply)?;
                // Trusted, it may connect by itself after a restart.
                self.run(&["trust", address], ACT_WAIT, late)?;
                self.run(&["connect", address], ACT_WAIT, late)
                    .map(drop)
                    .map_err(|why| format!("Paired, but it didn't connect: {why}"))
            }
            Action::Connect { address, .. } => self.run(&["connect", address], ACT_WAIT, late).map(drop),
            Action::Disconnect { address, .. } => self.run(&["disconnect", address], ACT_WAIT, late).map(drop),
            Action::Forget { address, .. } => self.run(&["remove", address], ACT_WAIT, late).map(drop),
        }
    }

    /// Pairs with `address` through a `bluetoothctl` kept running, its agent
    /// registered: each prompt goes to `heard` (None once it's answered or
    /// withdrawn) and its answer comes from `reply`, asked every 50 ms.
    pub fn pair(
        &self,
        address: &str,
        heard: &mut dyn FnMut(Option<Prompt>),
        reply: &mut dyn FnMut() -> Option<Reply>,
    ) -> Result<(), String> {
        let mut child = self
            .command()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| Self::missing(&err))?;
        let Some(mut stdin) = child.stdin.take() else { return Err("Couldn't talk to bluetoothctl.".to_owned()) };
        let chunks = stream(child.stdout.take());
        let said = session(&mut stdin, &chunks, address, heard, reply);
        // Done: ask it to quit, then make sure.
        let _ = writeln!(stdin, "quit");
        drop(stdin);
        let _ = wait_until(&mut child, Instant::now() + Duration::from_secs(2));
        if said.is_err() {
            // A pairing left half done is called off, so the next try starts
            // clean.
            let _ = self.run(&["cancel-pairing", address], READ_WAIT, NOT_RUNNING);
        }
        said
    }
}

/// Whether `/sys/class/bluetooth` (or a stand-in) lists an `hci<N>`.
pub fn has_adapter(sysfs: &Path) -> bool {
    std::fs::read_dir(sysfs).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.strip_prefix("hci").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
    })
}

/// A pipe read as it comes, chunk by chunk, on a thread of its own.
fn stream(pipe: Option<impl Read + Send + 'static>) -> Receiver<String> {
    let (send, chunks) = mpsc::channel();
    if let Some(mut pipe) = pipe {
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while let Ok(n) = pipe.read(&mut buffer) {
                if n == 0 || send.send(String::from_utf8_lossy(&buffer[..n]).into_owned()).is_err() {
                    break;
                }
            }
        });
    }
    chunks
}

/// The pairing conversation: `pair <address>`, then each prompt out and
/// its answer in, until BlueZ says how it went, the person cancels, or
/// [`PAIR_WAIT`] runs out.
fn session(
    stdin: &mut ChildStdin,
    chunks: &Receiver<String>,
    address: &str,
    heard: &mut dyn FnMut(Option<Prompt>),
    reply: &mut dyn FnMut() -> Option<Reply>,
) -> Result<(), String> {
    let write = |stdin: &mut ChildStdin, line: &str| {
        writeln!(stdin, "{line}").and_then(|()| stdin.flush()).map_err(|_| "bluetoothctl stopped.".to_owned())
    };
    write(stdin, &format!("pair {address}"))?;
    let deadline = Instant::now() + PAIR_WAIT;
    let mut transcript = Transcript::default();
    // The prompt shown and not answered yet; the last one answered.
    let mut shown: Option<Prompt> = None;
    let mut answered: Option<Prompt> = None;
    loop {
        if Instant::now() >= deadline {
            return Err("Pairing took too long. Try again.".to_owned());
        }
        match chunks.recv_timeout(Duration::from_millis(50)) {
            Ok(chunk) => {
                for h in transcript.feed(&chunk) {
                    match h {
                        Heard::Paired => return Ok(()),
                        Heard::Failed(why) => return Err(why),
                        Heard::Authorize => write(stdin, "yes")?,
                        Heard::Canceled => {
                            shown = None;
                            heard(None);
                        }
                        Heard::Prompt(prompt) => {
                            // readline redraws a prompt after other lines.
                            if shown.as_ref() == Some(&prompt) || answered.as_ref() == Some(&prompt) {
                                continue;
                            }
                            heard(Some(prompt.clone()));
                            shown = Some(prompt);
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                return Err("bluetoothctl stopped before pairing finished.".to_owned());
            }
        }
        match reply() {
            Some(Reply::Cancel) => {
                if shown.as_ref().is_some_and(Prompt::yes_no) {
                    let _ = write(stdin, "no");
                }
                heard(None);
                return Err("Pairing was cancelled.".to_owned());
            }
            Some(Reply::Answer(text)) => {
                // Only a question takes an answer; a code to type on the
                // device is answered there.
                if let Some(prompt) = shown.take_if(|p| p.yes_no() || p.typed()) {
                    write(stdin, &text)?;
                    heard(None);
                    answered = Some(prompt);
                }
            }
            None => {}
        }
    }
}
