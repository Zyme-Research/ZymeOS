//! NetworkManager through `nmcli` ([146], Linux only): what the Network page
//! reads and does, as plain data.
//!
//! Every call asks for a fixed field list in terse form (`-t -f …`), so the
//! parsing doesn't depend on nmcli's column widths or translations. In terse
//! output a `:` inside a value is written `\:` (and `\` as `\\`), which is
//! what [`fields`] undoes. A Wi-Fi password goes to `nmcli --ask` on its
//! standard input, so it never shows in `ps`. nmcli's errors come back as a
//! line in plain words ([`plain`]).

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// How long a join waits for the network before nmcli gives up, in seconds.
const JOIN_WAIT: &str = "45";

/// Splits one line of terse output into its fields, undoing nmcli's `\:`
/// and `\\`.
pub fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let (Some(next), Some(field)) = (chars.next(), out.last_mut()) {
                    field.push(next);
                }
            }
            ':' => out.push(String::new()),
            _ => {
                if let Some(field) = out.last_mut() {
                    field.push(c);
                }
            }
        }
    }
    out
}

/// A wired or Wi-Fi device.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub name: String,
    pub wifi: bool,
    /// NetworkManager's device state (100 is connected).
    pub state: u32,
    /// The connection on it, "" for none.
    pub connection: String,
    /// Its first IPv4 address, without the prefix length; "" for none.
    pub address: String,
}

impl Device {
    pub fn connected(&self) -> bool {
        self.state == 100
    }

    /// Its state in a word or two.
    pub fn state_words(&self) -> &'static str {
        match self.state {
            100 => "Connected",
            40..=90 => "Connecting…",
            110 | 120 => "Disconnecting…",
            30 => "Not connected",
            20 => "Unavailable",
            10 => "Not managed",
            _ => "Unknown",
        }
    }
}

/// The wired and Wi-Fi devices in `nmcli -t -f GENERAL.DEVICE,GENERAL.TYPE,
/// GENERAL.STATE,GENERAL.CONNECTION,IP4.ADDRESS device show`: one
/// `KEY:value` line each, a blank line between devices. Loopback, bridges,
/// tunnels and the rest are left out.
pub fn parse_devices(text: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    let mut current: Option<(Device, String)> = None;
    let mut finish = |current: &mut Option<(Device, String)>| {
        if let Some((device, kind)) = current.take()
            && (kind == "ethernet" || kind == "wifi")
        {
            devices.push(device);
        }
    };
    for line in text.lines() {
        // The key never has a colon; the value is unescaped as a field.
        let Some((key, value)) = line.split_once(':') else {
            finish(&mut current);
            continue;
        };
        let value = fields(value).join(":");
        if key == "GENERAL.DEVICE" {
            finish(&mut current);
            let device =
                Device { name: value, wifi: false, state: 0, connection: String::new(), address: String::new() };
            current = Some((device, String::new()));
            continue;
        }
        let Some((device, kind)) = current.as_mut() else { continue };
        match key {
            "GENERAL.TYPE" => {
                device.wifi = value == "wifi";
                *kind = value;
            }
            "GENERAL.STATE" => {
                device.state = value.split_whitespace().next().and_then(|code| code.parse().ok()).unwrap_or(0);
            }
            "GENERAL.CONNECTION" => device.connection = value,
            _ if key.starts_with("IP4.ADDRESS") && device.address.is_empty() => {
                device.address = value.split('/').next().unwrap_or_default().to_owned();
            }
            _ => {}
        }
    }
    finish(&mut current);
    devices
}

/// A Wi-Fi network in range, one per name.
#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    pub ssid: String,
    /// 0–100.
    pub signal: u32,
    /// nmcli's security words ("WPA2", "WPA1 WPA2", "WPA3 802.1X"), "" for
    /// an open network.
    pub security: String,
    pub connected: bool,
}

impl Network {
    pub fn secured(&self) -> bool {
        !self.security.is_empty()
    }

    /// A network that wants a user name and certificates, not a password.
    pub fn enterprise(&self) -> bool {
        self.security.contains("802.1X")
    }

    /// The signal as 0 to 4 bars.
    pub fn bars(&self) -> u32 {
        match self.signal {
            75.. => 4,
            50..=74 => 3,
            25..=49 => 2,
            1..=24 => 1,
            0 => 0,
        }
    }
}

/// The networks in `nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi
/// list`: each name once (several access points with one name are one
/// network, at the best signal), hidden ones left out, the connected one
/// first and the rest strongest first.
pub fn parse_wifi_list(text: &str) -> Vec<Network> {
    let mut networks: Vec<Network> = Vec::new();
    for line in text.lines() {
        let [in_use, ssid, signal, security] = <[String; 4]>::try_from(fields(line)).unwrap_or_default();
        if ssid.is_empty() || ssid == "--" {
            continue;
        }
        let security = if security.trim() == "--" { String::new() } else { security.trim().to_owned() };
        let network =
            Network { signal: signal.trim().parse().unwrap_or(0), security, connected: in_use.trim() == "*", ssid };
        match networks.iter_mut().find(|n| n.ssid == network.ssid) {
            Some(seen) => {
                seen.connected |= network.connected;
                seen.signal = seen.signal.max(network.signal);
                if seen.security.is_empty() {
                    seen.security = network.security;
                }
            }
            None => networks.push(network),
        }
    }
    networks.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.signal.cmp(&a.signal)).then(a.ssid.cmp(&b.ssid)));
    networks
}

/// The Wi-Fi connections NetworkManager keeps, as (uuid) from `nmcli -t -f
/// UUID,TYPE connection show`.
pub fn parse_wifi_uuids(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let [uuid, kind] = <[String; 2]>::try_from(fields(line)).ok()?;
            (kind == "802-11-wireless").then_some(uuid)
        })
        .collect()
}

/// A saved Wi-Fi connection: its uuid and the network name it joins.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub uuid: String,
    pub ssid: String,
}

/// The saved connections in `nmcli -t -f connection.uuid,
/// 802-11-wireless.ssid connection show <uuid>…`: pairs of `KEY:value`
/// lines, a blank line between connections.
pub fn parse_saved(text: &str) -> Vec<Saved> {
    let mut saved = Vec::new();
    let mut uuid = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else { continue };
        let value = fields(value).join(":");
        match key {
            "connection.uuid" => uuid = Some(value),
            "802-11-wireless.ssid" => {
                if let Some(uuid) = uuid.take()
                    && !value.is_empty()
                {
                    saved.push(Saved { uuid, ssid: value });
                }
            }
            _ => {}
        }
    }
    saved
}

/// nmcli's error, as a line for the page in plain words.
pub fn plain(error: &str) -> String {
    let line = error
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("Error:"))
        .or_else(|| error.lines().map(str::trim).find(|line| !line.is_empty()));
    let Some(line) = line else { return "nmcli failed.".to_owned() };
    let lower = line.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if says(&["networkmanager is not running", "could not create nmclient", "nm is not running"]) {
        "NetworkManager isn't running.".to_owned()
    } else if says(&["secrets were required", "802-11-wireless-security.psk", "psk: property is invalid"]) {
        "The password was wrong, or the network didn't take it.".to_owned()
    } else if says(&["no network with ssid", "could not be found", "not found in the scan"]) {
        "The network isn't in range any more.".to_owned()
    } else if says(&["not authorized", "insufficient privileges", "permission denied"]) {
        "You aren't allowed to change the network.".to_owned()
    } else if says(&["ip configuration could not be reserved", "dhcp"]) {
        "Joined, but the network gave out no address.".to_owned()
    } else if says(&["timeout", "timed out"]) {
        "The network didn't answer in time.".to_owned()
    } else if says(&["wi-fi radio is disabled", "radio is off", "rfkill"]) {
        "Wi-Fi is off.".to_owned()
    } else if says(&["no wi-fi device", "no suitable device"]) || (says(&["device"]) && says(&["not found"])) {
        "There's no Wi-Fi device to use.".to_owned()
    } else {
        // Anything else: nmcli's own line, without its "Error:", as a sentence.
        let words = line.trim_start_matches("Error:").trim().trim_end_matches('.');
        let mut chars = words.chars();
        match chars.next() {
            Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
            None => "nmcli failed.".to_owned(),
        }
    }
}

/// Everything the page shows, read at once.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    pub devices: Vec<Device>,
    /// The Wi-Fi radio is on (meaningless with no Wi-Fi device).
    pub radio: bool,
    pub networks: Vec<Network>,
    pub saved: Vec<Saved>,
}

impl Snapshot {
    /// The first Wi-Fi device, which joins go through.
    pub fn wifi_device(&self) -> Option<&Device> {
        self.devices.iter().find(|d| d.wifi)
    }

    /// The saved connections for a network.
    pub fn saved_for(&self, ssid: &str) -> Vec<&Saved> {
        self.saved.iter().filter(|s| s.ssid == ssid).collect()
    }
}

/// Something the page asks NetworkManager to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Turn the Wi-Fi radio on or off.
    Radio(bool),
    /// Join a network not saved yet, with its password if it has one.
    Join { ssid: String, password: Option<String>, device: Option<String> },
    /// Join a saved network again.
    Up { ssid: String, uuid: String },
    /// Forget a network's saved connections.
    Forget { ssid: String, uuids: Vec<String> },
}

impl Action {
    /// The page's busy line while it runs.
    pub fn busy(&self) -> String {
        match self {
            Action::Radio(true) => "Turning Wi-Fi on…".to_owned(),
            Action::Radio(false) => "Turning Wi-Fi off…".to_owned(),
            Action::Join { ssid, .. } | Action::Up { ssid, .. } => format!("Joining {ssid}…"),
            Action::Forget { ssid, .. } => format!("Forgetting {ssid}…"),
        }
    }
}

/// The `nmcli` program, run with English messages so [`plain`] can read
/// its errors.
#[derive(Debug, Clone)]
pub struct Nmcli {
    program: PathBuf,
}

impl Default for Nmcli {
    fn default() -> Nmcli {
        Nmcli { program: PathBuf::from("nmcli") }
    }
}

impl Nmcli {
    /// Another program in nmcli's place (a fake, in the tests).
    #[cfg(test)]
    pub fn at(program: impl Into<PathBuf>) -> Nmcli {
        Nmcli { program: program.into() }
    }

    /// Runs nmcli with `args`, `input` on its standard input; its output, or
    /// the error in plain words.
    fn run(&self, args: &[&str], input: Option<&str>) -> Result<String, String> {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .env("LC_ALL", "C.UTF-8")
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => "NetworkManager isn't installed (no nmcli).".to_owned(),
            _ => format!("Couldn't run nmcli: {err}."),
        })?;
        if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
            // nmcli may have stopped reading (it failed early): its own error
            // says why, so a broken pipe here is left to it.
            let _ = writeln!(stdin, "{input}");
        }
        let output = child.wait_with_output().map_err(|err| format!("Couldn't run nmcli: {err}."))?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            Ok(stdout)
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(plain(if stderr.trim().is_empty() { &stdout } else { &stderr }))
        }
    }

    /// Reads the devices and, where there's Wi-Fi with its radio on, the
    /// networks in range (asking for a fresh scan first with `rescan`) and
    /// the saved ones.
    pub fn read(&self, rescan: bool) -> Result<Snapshot, String> {
        let shown = self.run(
            &["-t", "-f", "GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,IP4.ADDRESS", "device", "show"],
            None,
        )?;
        let mut snapshot = Snapshot { devices: parse_devices(&shown), ..Snapshot::default() };
        if snapshot.wifi_device().is_none() {
            return Ok(snapshot);
        }
        snapshot.radio = self.run(&["-t", "radio", "wifi"], None)?.trim() == "enabled";
        if snapshot.radio {
            if rescan {
                // NetworkManager refuses a scan soon after another; the list
                // it has is then fresh enough.
                let _ = self.run(&["device", "wifi", "rescan"], None);
            }
            let list = self
                .run(&["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list", "--rescan", "no"], None)?;
            snapshot.networks = parse_wifi_list(&list);
        }
        let uuids = parse_wifi_uuids(&self.run(&["-t", "-f", "UUID,TYPE", "connection", "show"], None)?);
        if !uuids.is_empty() {
            let mut args = vec!["-t", "-f", "connection.uuid,802-11-wireless.ssid", "connection", "show"];
            args.extend(uuids.iter().map(String::as_str));
            snapshot.saved = parse_saved(&self.run(&args, None)?);
        }
        Ok(snapshot)
    }

    /// Does `action`; the error in plain words if it failed.
    pub fn act(&self, action: &Action) -> Result<(), String> {
        match action {
            Action::Radio(on) => self.run(&["radio", "wifi", if *on { "on" } else { "off" }], None).map(drop),
            Action::Join { ssid, password, device } => {
                let mut args = vec!["-w", JOIN_WAIT];
                if password.is_some() {
                    // The password goes on stdin, where `--ask` reads it.
                    args.push("--ask");
                }
                args.extend(["device", "wifi", "connect", ssid.as_str()]);
                if let Some(device) = device {
                    args.extend(["ifname", device.as_str()]);
                }
                self.run(&args, password.as_deref()).map(drop)
            }
            Action::Up { uuid, .. } => self.run(&["-w", JOIN_WAIT, "connection", "up", "uuid", uuid], None).map(drop),
            Action::Forget { uuids, .. } => {
                let mut args = vec!["connection", "delete"];
                for uuid in uuids {
                    args.extend(["uuid", uuid.as_str()]);
                }
                self.run(&args, None).map(drop)
            }
        }
    }
}
