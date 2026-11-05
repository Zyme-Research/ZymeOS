//! The About page's facts: what this machine is and which Zyme it runs.
//! Each is read without a helper program where the platform has a file for
//! it (Linux's `/proc`), and falls back to "—" where it can't be known.

use std::fs;
use std::process::Command;

/// What a fact reads while it can't be known.
pub const UNKNOWN: &str = "—";

/// One row of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub label: &'static str,
    pub value: String,
}

/// Every fact, in the page's order. Slow (dpkg, the GPU), so it's read off
/// the UI thread.
pub fn facts() -> Vec<Fact> {
    let desktop = package_version("zyme-desktop");
    vec![
        Fact {
            label: "Zyme",
            value: desktop.clone().unwrap_or_else(|| format!("{} (Settings)", env!("CARGO_PKG_VERSION"))),
        },
        Fact { label: "zyme-desktop", value: desktop.unwrap_or_else(|| "not installed".to_owned()) },
        Fact { label: "Hostname", value: hostname().unwrap_or_else(|| UNKNOWN.to_owned()) },
        Fact { label: "CPU", value: cpu() },
        Fact { label: "Memory", value: memory().map_or_else(|| UNKNOWN.to_owned(), gib) },
        Fact { label: "GPU", value: gpu().unwrap_or_else(|| UNKNOWN.to_owned()) },
    ]
}

/// The same rows before they're read: labels with "…".
pub fn placeholders() -> Vec<Fact> {
    ["Zyme", "zyme-desktop", "Hostname", "CPU", "Memory", "GPU"]
        .into_iter()
        .map(|label| Fact { label, value: "…".to_owned() })
        .collect()
}

/// A Debian package's installed version, where dpkg knows it.
fn package_version(package: &str) -> Option<String> {
    let output = Command::new("dpkg-query").args(["-W", "-f", "${Version}", package]).output().ok()?;
    let version = String::from_utf8(output.stdout).ok()?;
    let version = version.trim();
    (output.status.success() && !version.is_empty()).then(|| version.to_owned())
}

fn first_line(text: &str) -> Option<String> {
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// What a program prints, its first line.
fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
        .and_then(|text| first_line(&text))
}

fn hostname() -> Option<String> {
    fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .and_then(|text| first_line(&text))
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| run("hostname", &[]))
}

/// The processor's name and how many threads it runs.
fn cpu() -> String {
    let name = fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| cpu_name(&text))
        .or_else(|| run("sysctl", &["-n", "machdep.cpu.brand_string"]))
        .or_else(|| std::env::var("PROCESSOR_IDENTIFIER").ok());
    let threads = std::thread::available_parallelism().map(|n| n.get()).ok();
    match (name, threads) {
        (Some(name), Some(threads)) => format!("{name} × {threads}"),
        (Some(name), None) => name,
        (None, Some(threads)) => format!("{threads} threads"),
        (None, None) => UNKNOWN.to_owned(),
    }
}

/// The name in `/proc/cpuinfo`: x86's `model name`, else an ARM board's
/// `Model` (a Raspberry Pi's) or `Hardware`.
pub fn cpu_name(cpuinfo: &str) -> Option<String> {
    let field = |wanted: &str| {
        cpuinfo.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            (key.trim() == wanted && !value.trim().is_empty()).then(|| value.trim().to_owned())
        })
    };
    field("model name").or_else(|| field("Model")).or_else(|| field("Hardware"))
}

/// The machine's memory, in bytes.
fn memory() -> Option<u64> {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| mem_total(&text))
        .or_else(|| run("sysctl", &["-n", "hw.memsize"]).and_then(|text| text.parse().ok()))
}

/// `MemTotal` in `/proc/meminfo`, which is in KiB, as bytes.
pub fn mem_total(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib * 1024)
}

/// Bytes as GiB, one decimal: `15.5 GB`.
pub fn gib(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / f64::from(1u32 << 30))
}

/// The GPU wgpu would draw on: the first that isn't a CPU renderer, else
/// the CPU one (llvmpipe, lavapipe), with the backend it was found through.
fn gpu() -> Option<String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    let infos: Vec<wgpu::AdapterInfo> = adapters.iter().map(wgpu::Adapter::get_info).collect();
    let chosen = infos.iter().find(|info| info.device_type != wgpu::DeviceType::Cpu).or_else(|| infos.first())?;
    Some(format!("{} ({:?})", chosen.name, chosen.backend))
}
