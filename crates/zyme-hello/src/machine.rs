//! This machine's hardware, read once: the CPU, the RAM, the free space on
//! the home disk, and each GPU wgpu sees. Linux's `/proc` gives the CPU and
//! the RAM, `df` the disk (any Unix), wgpu the GPUs (everywhere); what a
//! platform doesn't give is left out, never guessed. The parsing is plain
//! functions over text, tested on stand-in files.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::verdict::{Graphics, Machine, gb};

/// One GPU as wgpu names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adapter {
    pub backend: String,
    pub name: String,
    /// wgpu's device type, as it prints it: `DiscreteGpu`, `Cpu`…
    pub kind: String,
    pub driver: String,
    /// Software rendering: the CPU draws, there is no card behind it.
    pub software: bool,
}

impl Adapter {
    /// The console's line, as `zyme-hello` has always printed it.
    pub fn line(&self) -> String {
        format!("{} · {} · {} · {}", self.backend, self.name, self.kind, self.driver)
    }
}

/// Everything the window shows about the machine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hardware {
    pub cpu: Option<String>,
    /// Physical cores, where `/proc/cpuinfo` tells them apart.
    pub cores: Option<usize>,
    pub threads: Option<usize>,
    /// Bytes of RAM.
    pub ram: Option<u64>,
    /// Bytes free on the disk the home folder is on.
    pub disk_free: Option<u64>,
    pub adapters: Vec<Adapter>,
}

impl Hardware {
    /// Read from this machine. Slow for a moment (wgpu loads the drivers).
    pub fn read() -> Self {
        let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        Self {
            cpu: cpu_name(&cpuinfo),
            cores: cores(&cpuinfo),
            threads: std::thread::available_parallelism().map(std::num::NonZero::get).ok(),
            ram: fs::read_to_string("/proc/meminfo").ok().and_then(|text| mem_total(&text)),
            disk_free: std::env::home_dir().and_then(|home| disk_free(&home)),
            adapters: adapters(),
        }
    }

    /// The facts the verdicts read.
    pub fn machine(&self) -> Machine {
        let graphics = if self.adapters.iter().any(|adapter| !adapter.software) {
            Graphics::Real
        } else if self.adapters.is_empty() {
            Graphics::None
        } else {
            Graphics::Software
        };
        Machine { graphics, ram: self.ram }
    }

    /// The window's rows, as (label, value): what couldn't be read is left
    /// out, except the graphics, whose absence is itself a fact.
    pub fn facts(&self) -> Vec<(&'static str, String)> {
        let mut facts = Vec::new();
        let counts = match (self.cores, self.threads) {
            (Some(cores), Some(threads)) if cores != threads => {
                Some(format!("{}, {}", count(cores, "core"), count(threads, "thread")))
            }
            (Some(cores), _) => Some(count(cores, "core")),
            (None, Some(threads)) => Some(count(threads, "thread")),
            (None, None) => None,
        };
        let cpu: Vec<String> = self.cpu.iter().cloned().chain(counts).collect();
        if !cpu.is_empty() {
            facts.push(("CPU", cpu.join(" · ")));
        }
        facts.extend(self.ram.map(|ram| ("Memory", gb(ram))));
        facts.extend(self.disk_free.map(|free| ("Home disk", format!("{} free", gb(free)))));
        if self.adapters.is_empty() {
            facts.push(("Graphics", "none found".to_owned()));
        }
        facts.extend(self.adapters.iter().map(|adapter| {
            let kind = if adapter.software { "software rendering" } else { "graphics card" };
            ("Graphics", format!("{} · {} · {kind}", adapter.name, adapter.backend))
        }));
        facts
    }
}

/// `3 cores`, `1 core`.
fn count(n: usize, what: &str) -> String {
    if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") }
}

/// The value of the first `key: value` line in a `/proc` file.
fn field<'a>(text: &'a str, wanted: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == wanted && !value.trim().is_empty()).then(|| value.trim())
    })
}

/// The name in `/proc/cpuinfo`: x86's `model name`, else an ARM board's
/// `Model` (a Raspberry Pi's) or `Hardware`.
pub fn cpu_name(cpuinfo: &str) -> Option<String> {
    ["model name", "Model", "Hardware"].iter().find_map(|key| field(cpuinfo, key)).map(str::to_owned)
}

/// Physical cores in `/proc/cpuinfo`: the distinct (`physical id`,
/// `core id`) pairs over its processors. `None` where it doesn't name them
/// (ARM), so only the threads are shown.
pub fn cores(cpuinfo: &str) -> Option<usize> {
    let pairs: HashSet<(&str, &str)> = cpuinfo
        .split("\n\n")
        .filter_map(|processor| Some((field(processor, "physical id")?, field(processor, "core id")?)))
        .collect();
    (!pairs.is_empty()).then_some(pairs.len())
}

/// `MemTotal` in `/proc/meminfo`, which is in KiB, as bytes.
pub fn mem_total(meminfo: &str) -> Option<u64> {
    let kib: u64 = field(meminfo, "MemTotal")?.split_whitespace().next()?.parse().ok()?;
    Some(kib * 1024)
}

/// Bytes free for the person on the disk `folder` is on, asked of `df`
/// (POSIX, so Linux and macOS; elsewhere it isn't there and nothing shows).
/// *std has no call for it, and `df` costs no dependency.*
fn disk_free(folder: &Path) -> Option<u64> {
    let output = Command::new("df").arg("-Pk").arg(folder).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
        .and_then(|text| df_free(&text))
}

/// The `Available` column of `df -Pk`'s one row, which is in KiB, as bytes.
/// Found from the capacity (`41%`) after it, since a file system's or a
/// mount point's name may hold spaces.
pub fn df_free(df: &str) -> Option<u64> {
    let fields: Vec<&str> = df.lines().nth(1)?.split_whitespace().collect();
    let capacity = fields.iter().rposition(|field| field.strip_suffix('%').is_some_and(|n| n.parse::<u8>().is_ok()))?;
    let kib: u64 = fields.get(capacity.checked_sub(1)?)?.parse().ok()?;
    Some(kib * 1024)
}

/// Whether an adapter is software rendering: wgpu's `Cpu` type, or a name
/// that is one of Mesa's or Google's CPU renderers (the GL backend doesn't
/// always type them).
pub fn is_software(cpu_type: bool, name: &str) -> bool {
    let name = name.to_lowercase();
    cpu_type || ["llvmpipe", "lavapipe", "softpipe", "swiftshader"].iter().any(|renderer| name.contains(renderer))
}

/// Every GPU wgpu can see, on every backend.
fn adapters() -> Vec<Adapter> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
        .iter()
        .map(|adapter| {
            let info = adapter.get_info();
            Adapter {
                backend: format!("{:?}", info.backend),
                kind: format!("{:?}", info.device_type),
                software: is_software(info.device_type == wgpu::DeviceType::Cpu, &info.name),
                name: info.name,
                driver: info.driver_info,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two cores of two threads each, as x86 lists them.
    const CPUINFO: &str = "processor\t: 0\nmodel name\t: Intel(R) Core(TM) i5-1035G7 CPU @ 1.20GHz\nphysical id\t: 0\ncore id\t\t: 0\n\nprocessor\t: 1\nmodel name\t: Intel(R) Core(TM) i5-1035G7 CPU @ 1.20GHz\nphysical id\t: 0\ncore id\t\t: 1\n\nprocessor\t: 2\nmodel name\t: Intel(R) Core(TM) i5-1035G7 CPU @ 1.20GHz\nphysical id\t: 0\ncore id\t\t: 0\n\nprocessor\t: 3\nmodel name\t: Intel(R) Core(TM) i5-1035G7 CPU @ 1.20GHz\nphysical id\t: 0\ncore id\t\t: 1\n\n";
    /// A Raspberry Pi's: no model name per processor, no core ids.
    const PI: &str = "processor\t: 0\nBogoMIPS\t: 108.00\n\nprocessor\t: 1\nBogoMIPS\t: 108.00\n\nRevision\t: c03111\nModel\t\t: Raspberry Pi 4 Model B Rev 1.1\n";

    fn adapter(name: &str, software: bool) -> Adapter {
        let kind = if software { "Cpu" } else { "IntegratedGpu" };
        Adapter { backend: "Vulkan".into(), name: name.into(), kind: kind.into(), driver: "Mesa".into(), software }
    }

    #[test]
    fn the_cpu_is_named_and_its_cores_counted() {
        assert_eq!(cpu_name(CPUINFO).as_deref(), Some("Intel(R) Core(TM) i5-1035G7 CPU @ 1.20GHz"));
        assert_eq!(cores(CPUINFO), Some(2));
        assert_eq!(cpu_name(PI).as_deref(), Some("Raspberry Pi 4 Model B Rev 1.1"));
        assert_eq!(cores(PI), None);
        assert_eq!((cpu_name(""), cores("")), (None, None));
    }

    #[test]
    fn memory_and_free_space_are_read_as_bytes() {
        let meminfo = "MemTotal:       16260472 kB\nMemFree:         1 kB\n";
        assert_eq!(mem_total(meminfo), Some(16_260_472 * 1024));
        assert_eq!(mem_total("MemFree: 1 kB\n"), None);
        let df = "Filesystem     1024-blocks      Used Available Capacity Mounted on\n/dev/nvme0n1p2   487652000 198000000 264800000      43% /\n";
        assert_eq!(df_free(df), Some(264_800_000 * 1024));
        // Names with spaces, as macOS has them.
        let mac = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s5 My Disk 1000 400 600 40% /System/Volumes/My Data\n";
        assert_eq!(df_free(mac), Some(600 * 1024));
        assert_eq!(df_free("Filesystem 1024-blocks Used Available Capacity Mounted on\n"), None);
        assert_eq!(df_free("df: no such file\n"), None);
    }

    #[test]
    fn software_rendering_is_told_from_a_card() {
        assert!(is_software(true, "anything"));
        assert!(is_software(false, "llvmpipe (LLVM 19.1.7, 256 bits)"));
        assert!(is_software(false, "Lavapipe"));
        assert!(!is_software(false, "Intel(R) Iris(R) Plus Graphics (ICL GT2)"));
        assert_eq!(adapter("x", true).line(), "Vulkan · x · Cpu · Mesa");
    }

    #[test]
    fn the_best_graphics_decide_what_the_verdicts_read() {
        let with = |adapters: Vec<Adapter>| Hardware { adapters, ram: Some(7), ..Hardware::default() }.machine();
        assert_eq!(with(Vec::new()), Machine { graphics: Graphics::None, ram: Some(7) });
        assert_eq!(with(vec![adapter("llvmpipe", true)]).graphics, Graphics::Software);
        // A card beside the software renderer, as Mesa lists both.
        assert_eq!(with(vec![adapter("llvmpipe", true), adapter("Iris", false)]).graphics, Graphics::Real);
    }

    #[test]
    fn the_facts_show_what_was_read_and_leave_out_the_rest() {
        let all = Hardware {
            cpu: Some("Intel i5".into()),
            cores: Some(4),
            threads: Some(8),
            ram: Some(16 << 30),
            disk_free: Some(212 << 30),
            adapters: vec![adapter("Iris", false), adapter("llvmpipe", true)],
        };
        assert_eq!(
            all.facts(),
            [
                ("CPU", "Intel i5 · 4 cores, 8 threads".to_owned()),
                ("Memory", "16 GB".to_owned()),
                ("Home disk", "212 GB free".to_owned()),
                ("Graphics", "Iris · Vulkan · graphics card".to_owned()),
                ("Graphics", "llvmpipe · Vulkan · software rendering".to_owned()),
            ]
        );
        // Another platform: only what the portable calls give.
        let little = Hardware { threads: Some(1), ..Hardware::default() };
        assert_eq!(little.facts(), [("CPU", "1 thread".to_owned()), ("Graphics", "none found".to_owned())]);
        let same = Hardware { cores: Some(4), threads: Some(4), ..Hardware::default() };
        assert_eq!(same.facts()[0], ("CPU", "4 cores".to_owned()));
    }
}
