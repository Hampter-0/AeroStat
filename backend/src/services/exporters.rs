//! Reads the figures of a server from its exporters: small programs that
//! answer with one line per figure, like `node_load1 0.42`. Linux and Windows
//! have an exporter of their own, and disk health and GPUs come from extra
//! ones. All of them are read into one `Reading`.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::checker::{failed, fetch, CheckableService, Failure};

/// Windows servers with many services answer with a few megabytes.
const MAX_ANSWER_BYTES: usize = 8 * 1024 * 1024;
/// More disks, drives or GPUs than this are left out, the largest disks stay.
const MAX_TARGETS: usize = 16;
pub const MAX_EXTRA: usize = 4;

/// File systems without space of their own, or that are always full.
const SKIP_FILE_SYSTEMS: [&str; 19] = [
    "tmpfs",
    "devtmpfs",
    "overlay",
    "squashfs",
    "ramfs",
    "iso9660",
    "udf",
    "erofs",
    "proc",
    "sysfs",
    "autofs",
    "nsfs",
    "efivarfs",
    "rpc_pipefs",
    "mqueue",
    "devpts",
    "tracefs",
    "fuse.lxcfs",
    "fuse.portal",
];
const SKIP_MOUNTS: [&str; 10] = [
    "/dev",
    "/proc",
    "/sys",
    "/run",
    "/snap",
    "/boot/efi",
    "/efi",
    "/var/lib/docker",
    "/var/lib/containers",
    "/var/lib/kubelet",
];
/// Virtual network cards. Their traffic also passes a real card, so it would
/// count twice.
const SKIP_NETWORK: [&str; 21] = [
    "lo",
    "veth",
    "docker",
    "br-",
    "virbr",
    "vmbr",
    "cali",
    "flannel",
    "cni",
    "tap",
    "tun",
    "wg",
    "tailscale",
    "kube",
    "ifb",
    "dummy",
    "vnet",
    "fwbr",
    "fwpr",
    "fwln",
    "bond",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Reading {
    pub figures: Figures,
    pub counters: Counters,
}

/// Counters that only go up. Two readings together say how busy it was.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Counters {
    /// Seconds of all cores together: idle and everything.
    pub cpu: Option<(f64, f64)>,
    /// Bytes received and sent.
    pub network: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Figures {
    pub host: Option<String>,
    pub system: Option<String>,
    /// Unix time of the last start.
    pub booted_at: Option<f64>,
    pub cores: Option<usize>,
    pub load: Option<[f64; 3]>,
    /// Percent, from two readings.
    pub cpu: Option<f64>,
    pub memory: Option<Space>,
    /// Bytes per second, from two readings.
    pub received: Option<f64>,
    pub sent: Option<f64>,
    pub disks: Vec<Space>,
    pub drives: Vec<Drive>,
    pub gpus: Vec<Gpu>,
    /// Extra exporters that did not answer, in words.
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Space {
    pub name: String,
    pub used: f64,
    pub total: f64,
    pub percent: f64,
}

/// A physical drive, with what it says about its own health.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Drive {
    pub name: String,
    pub model: Option<String>,
    pub healthy: Option<bool>,
    pub temperature: Option<f64>,
    /// How much of its life an SSD has used, in percent.
    pub worn: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Gpu {
    pub name: String,
    pub temperature: Option<f64>,
    pub busy: Option<f64>,
    pub memory: Option<Space>,
}

/// Reads all exporters of a server. The first address must answer. An extra
/// one that doesn't is only mentioned, since the server itself is up.
pub(super) async fn read(
    client: &reqwest::Client,
    service: &CheckableService,
    timeout: Duration,
) -> Result<Reading, Failure> {
    let extra: Vec<&str> = extra_addresses(service.extra_exporters.as_deref().unwrap_or(""));
    let others = futures_util::future::join_all(
        extra
            .iter()
            .map(|url| read_one(client, service, url, timeout)),
    );
    let (main, others) = tokio::join!(read_one(client, service, &service.url, timeout), others);

    let mut collected = Collected::default();
    if !collected.add(&main?) {
        return Err(failed(
            "This address has no server figures. Enter the address of node_exporter or windows_exporter.",
        ));
    }
    let mut problems = Vec::new();
    for (url, answer) in extra.iter().zip(others) {
        match answer {
            Ok(text) if collected.add(&text) => {}
            Ok(_) => problems.push(format!("{} has no figures AeroStatus knows.", host_of(url))),
            Err(failure) => problems.push(format!("{}: {}", host_of(url), failure.reason)),
        }
    }
    let mut reading = collected.finish();
    reading.figures.problems = problems;
    Ok(reading)
}

async fn read_one(
    client: &reqwest::Client,
    service: &CheckableService,
    url: &str,
    timeout: Duration,
) -> Result<String, Failure> {
    match tokio::time::timeout(timeout, fetch(client, service, url, MAX_ANSWER_BYTES)).await {
        Ok(result) => result,
        Err(_) => Err(failed(super::checker::timeout_text(timeout))),
    }
}

pub fn extra_addresses(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

/// "10.0.0.5:9633", without a password that may be in the address.
fn host_of(url: &str) -> String {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return "An extra exporter".to_string();
    };
    let host = parsed.host_str().unwrap_or_default();
    match parsed.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    }
}

/// One line: a name, its labels and a value. The label values are unescaped.
struct Sample<'a> {
    name: &'a str,
    labels: Vec<(&'a str, String)>,
    value: f64,
}

impl Sample<'_> {
    fn label(&self, name: &str) -> &str {
        self.labels
            .iter()
            .find(|(label, _)| *label == name)
            .map(|(_, value)| value.as_str())
            .unwrap_or_default()
    }
}

/// None for comments, broken lines and values that are not a number.
fn parse_line(line: &str) -> Option<Sample<'_>> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let end = line.find(|c: char| c == '{' || c.is_whitespace())?;
    let (name, mut rest) = line.split_at(end);
    let mut labels = Vec::new();
    if let Some(inner) = rest.strip_prefix('{') {
        rest = inner;
        loop {
            rest = rest.trim_start_matches([',', ' ']);
            if let Some(after) = rest.strip_prefix('}') {
                rest = after;
                break;
            }
            let (label, after) = rest.split_once('=')?;
            let after = after.trim_start().strip_prefix('"')?;
            let mut value = String::new();
            let mut chars = after.char_indices();
            loop {
                match chars.next()? {
                    (index, '"') => {
                        rest = &after[index + 1..];
                        break;
                    }
                    (_, '\\') => match chars.next()?.1 {
                        'n' => value.push('\n'),
                        other => value.push(other),
                    },
                    (_, other) => value.push(other),
                }
            }
            labels.push((label.trim(), value));
        }
    }
    let value: f64 = rest.split_whitespace().next()?.parse().ok()?;
    value.is_finite().then_some(Sample {
        name,
        labels,
        value,
    })
}

#[derive(Default)]
struct Mount {
    device: String,
    size: f64,
    free: f64,
    available: Option<f64>,
}

#[derive(Default)]
struct GpuParts {
    name: Option<String>,
    temperature: Option<f64>,
    busy: Option<f64>,
    used: Option<f64>,
    total: Option<f64>,
}

/// Everything found so far, before it is turned into figures.
#[derive(Default)]
struct Collected {
    figures: Figures,
    known: usize,
    cpu_idle: f64,
    cpu_total: f64,
    cores: std::collections::BTreeSet<String>,
    received: BTreeMap<String, f64>,
    sent: BTreeMap<String, f64>,
    memory_total: Option<f64>,
    memory_free: Option<f64>,
    load: [Option<f64>; 3],
    mounts: BTreeMap<String, Mount>,
    drives: BTreeMap<String, Drive>,
    gpus: BTreeMap<String, GpuParts>,
}

impl Collected {
    /// Adds one exporter's answer. False when nothing in it is known.
    fn add(&mut self, text: &str) -> bool {
        let before = self.known;
        for line in text.lines() {
            let wanted = ["node_", "windows_", "smartctl_", "nvidia_smi_"]
                .iter()
                .any(|prefix| line.starts_with(prefix));
            if !wanted {
                continue;
            }
            if let Some(sample) = parse_line(line) {
                if self.take(&sample) {
                    self.known += 1;
                }
            }
        }
        self.known > before
    }

    fn take(&mut self, sample: &Sample) -> bool {
        let value = sample.value;
        match sample.name {
            "node_cpu_seconds_total" => {
                // Time of virtual machines is already part of user and nice.
                let mode = sample.label("mode");
                if mode != "guest" && mode != "guest_nice" {
                    self.cpu(
                        sample.label("cpu"),
                        value,
                        matches!(mode, "idle" | "iowait"),
                    );
                }
            }
            "windows_cpu_time_total" | "windows_cpu_time_seconds_total" => {
                // Time for interrupts is already part of privileged.
                let mode = sample.label("mode");
                if matches!(mode, "idle" | "privileged" | "user") {
                    self.cpu(sample.label("core"), value, mode == "idle");
                }
            }
            "node_memory_MemTotal_bytes"
            | "windows_memory_physical_total_bytes"
            | "windows_cs_physical_memory_bytes" => self.memory_total = Some(value),
            "node_memory_MemAvailable_bytes" | "windows_memory_available_bytes" => {
                self.memory_free = Some(value)
            }
            "node_load1" => self.load[0] = Some(value),
            "node_load5" => self.load[1] = Some(value),
            "node_load15" => self.load[2] = Some(value),
            "node_boot_time_seconds"
            | "windows_system_boot_time_timestamp"
            | "windows_system_boot_time_timestamp_seconds"
            | "windows_system_system_up_time" => self.figures.booted_at = Some(value),
            "node_uname_info" => self.host(sample.label("nodename")),
            "windows_os_hostname" | "windows_cs_hostname" => self.host(sample.label("hostname")),
            "node_os_info" => self.system(sample.label("pretty_name")),
            "windows_os_info" => self.system(sample.label("product")),
            "node_network_receive_bytes_total" => {
                self.received
                    .insert(sample.label("device").to_string(), value);
            }
            "node_network_transmit_bytes_total" => {
                self.sent.insert(sample.label("device").to_string(), value);
            }
            "windows_net_bytes_received_total" => {
                self.received.insert(sample.label("nic").to_string(), value);
            }
            "windows_net_bytes_sent_total" => {
                self.sent.insert(sample.label("nic").to_string(), value);
            }
            "node_filesystem_size_bytes"
            | "node_filesystem_free_bytes"
            | "node_filesystem_avail_bytes" => {
                let mount = sample.label("mountpoint");
                if skip_mount(mount, sample.label("fstype")) {
                    return true;
                }
                let entry = self.mounts.entry(mount.to_string()).or_default();
                entry.device = sample.label("device").to_string();
                match sample.name {
                    "node_filesystem_size_bytes" => entry.size = value,
                    "node_filesystem_free_bytes" => entry.free = value,
                    _ => entry.available = Some(value),
                }
            }
            "windows_logical_disk_size_bytes" | "windows_logical_disk_free_bytes" => {
                let volume = sample.label("volume");
                if volume.starts_with("HarddiskVolume") {
                    return true;
                }
                let entry = self.mounts.entry(volume.to_string()).or_default();
                entry.device = volume.to_string();
                if sample.name == "windows_logical_disk_size_bytes" {
                    entry.size = value;
                } else {
                    entry.free = value;
                }
            }
            "smartctl_device" => {
                let model = sample.label("model_name").to_string();
                self.drive(sample).model = Some(model).filter(|text| !text.is_empty());
            }
            "smartctl_device_smart_status" => self.drive(sample).healthy = Some(value > 0.0),
            "smartctl_device_temperature" => {
                if sample.label("temperature_type") == "current" {
                    self.drive(sample).temperature = Some(value);
                }
            }
            "smartctl_device_percentage_used" => self.drive(sample).worn = Some(value),
            "nvidia_smi_gpu_info" => {
                let name = sample.label("name").to_string();
                self.gpu(sample).name = Some(name).filter(|text| !text.is_empty());
            }
            "nvidia_smi_temperature_gpu" => self.gpu(sample).temperature = Some(value),
            "nvidia_smi_utilization_gpu_ratio" => self.gpu(sample).busy = Some(value * 100.0),
            "nvidia_smi_memory_used_bytes" => self.gpu(sample).used = Some(value),
            "nvidia_smi_memory_total_bytes" => self.gpu(sample).total = Some(value),
            _ => return false,
        }
        true
    }

    fn cpu(&mut self, core: &str, seconds: f64, idle: bool) {
        self.cpu_total += seconds;
        if idle {
            self.cpu_idle += seconds;
        }
        if !self.cores.contains(core) {
            self.cores.insert(core.to_string());
        }
    }

    fn host(&mut self, name: &str) {
        if !name.is_empty() {
            self.figures.host = Some(cut(name));
        }
    }

    fn system(&mut self, name: &str) {
        if !name.is_empty() {
            self.figures.system = Some(cut(name));
        }
    }

    fn drive(&mut self, sample: &Sample) -> &mut Drive {
        self.drives.entry(cut(sample.label("device"))).or_default()
    }

    fn gpu(&mut self, sample: &Sample) -> &mut GpuParts {
        self.gpus.entry(cut(sample.label("uuid"))).or_default()
    }

    fn finish(self) -> Reading {
        let mut figures = self.figures;
        let mut counters = Counters::default();
        if self.cpu_total > 0.0 {
            counters.cpu = Some((self.cpu_idle, self.cpu_total));
            figures.cores = Some(self.cores.len());
        }
        if !self.received.is_empty() || !self.sent.is_empty() {
            counters.network = Some((traffic(&self.received), traffic(&self.sent)));
        }
        if let (Some(total), Some(free)) = (self.memory_total, self.memory_free) {
            figures.memory = space("", total - free, total, total);
        }
        if let [Some(one), Some(five), Some(fifteen)] = self.load {
            figures.load = Some([one, five, fifteen]);
        }
        figures.disks = disks(self.mounts);
        figures.drives = self
            .drives
            .into_iter()
            .map(|(name, drive)| Drive { name, ..drive })
            .take(MAX_TARGETS)
            .collect();
        figures.gpus = gpus(self.gpus);
        Reading { figures, counters }
    }
}

fn cut(text: &str) -> String {
    text.chars().take(100).collect()
}

/// `room` is what used is compared with, which can be less than the size.
fn space(name: &str, used: f64, total: f64, room: f64) -> Option<Space> {
    if total <= 0.0 || room <= 0.0 {
        return None;
    }
    let used = used.max(0.0);
    Some(Space {
        name: cut(name),
        used,
        total,
        percent: (used * 100.0 / room).clamp(0.0, 100.0),
    })
}

fn skip_mount(mount: &str, file_system: &str) -> bool {
    mount.is_empty()
        || SKIP_FILE_SYSTEMS.contains(&file_system)
        || file_system.starts_with("cgroup")
        || SKIP_MOUNTS.iter().any(|skip| {
            mount
                .strip_prefix(skip)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
}

/// A device can be mounted in more places. It counts once, with its shortest
/// path. Space that is reserved for root counts as neither used nor free, so
/// the percentage is the same as the one `df` shows.
fn disks(mounts: BTreeMap<String, Mount>) -> Vec<Space> {
    let mut by_device: BTreeMap<String, (String, Mount)> = BTreeMap::new();
    for (path, mount) in mounts {
        let shorter = by_device
            .get(&mount.device)
            .is_none_or(|(existing, _)| path.len() < existing.len());
        if shorter {
            by_device.insert(mount.device.clone(), (path, mount));
        }
    }
    let mut disks: Vec<Space> = by_device
        .into_values()
        .filter_map(|(path, mount)| {
            let used = mount.size - mount.free;
            let room = match mount.available {
                Some(available) => used + available,
                None => mount.size,
            };
            space(&path, used, mount.size, room)
        })
        .collect();
    disks.sort_by(|a, b| b.total.total_cmp(&a.total));
    disks.truncate(MAX_TARGETS);
    disks.sort_by(|a, b| a.name.cmp(&b.name));
    disks
}

/// Two cards of the same model get a number, so they can be told apart.
fn gpus(parts: BTreeMap<String, GpuParts>) -> Vec<Gpu> {
    let mut gpus: Vec<Gpu> = Vec::new();
    for (_, part) in parts.into_iter().take(MAX_TARGETS) {
        let base = cut(part.name.as_deref().unwrap_or("GPU"));
        let mut name = base.clone();
        let mut number = 2;
        while gpus.iter().any(|gpu| gpu.name == name) {
            name = format!("{base} #{number}");
            number += 1;
        }
        let memory = match (part.used, part.total) {
            (Some(used), Some(total)) => space("", used, total, total),
            _ => None,
        };
        gpus.push(Gpu {
            name,
            temperature: part.temperature,
            busy: part.busy,
            memory,
        });
    }
    gpus
}

/// A VLAN like eth0.100 and a bridge like br0 repeat the traffic of a card.
fn is_virtual(name: &str) -> bool {
    let bridge = name
        .strip_prefix("br")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()));
    let vlan = name
        .rsplit_once('.')
        .is_some_and(|(_, id)| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()));
    bridge || vlan || SKIP_NETWORK.iter().any(|skip| name.starts_with(skip))
}

/// The bytes of the real cards, or of all but loopback when there is no real
/// one.
fn traffic(cards: &BTreeMap<String, f64>) -> f64 {
    let real: Vec<f64> = cards
        .iter()
        .filter(|(name, _)| !is_virtual(name))
        .map(|(_, bytes)| *bytes)
        .collect();
    if real.is_empty() {
        return cards
            .iter()
            .filter(|(name, _)| name.as_str() != "lo")
            .map(|(_, bytes)| *bytes)
            .sum();
    }
    real.iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_text(texts: &[&str]) -> Reading {
        let mut collected = Collected::default();
        for text in texts {
            assert!(collected.add(text));
        }
        collected.finish()
    }

    const LINUX: &str = r#"
# HELP node_cpu_seconds_total Seconds the CPUs spent in each mode.
# TYPE node_cpu_seconds_total counter
node_cpu_seconds_total{cpu="0",mode="idle"} 800
node_cpu_seconds_total{cpu="0",mode="iowait"} 50
node_cpu_seconds_total{cpu="0",mode="user"} 100
node_cpu_seconds_total{cpu="1",mode="idle"} 900
node_cpu_seconds_total{cpu="1",mode="system"} 1.5e+02
node_memory_MemTotal_bytes 8e+09
node_memory_MemAvailable_bytes 2e+09
node_load1 0.5
node_load5 0.4
node_load15 0.3
node_boot_time_seconds 1.7e+09
node_uname_info{machine="x86_64",nodename="web-1",sysname="Linux"} 1
node_os_info{id="debian",pretty_name="Debian GNU/Linux 13 (trixie)"} 13
node_filesystem_size_bytes{device="/dev/sda1",device_error="",fstype="ext4",mountpoint="/"} 100
node_filesystem_free_bytes{device="/dev/sda1",device_error="",fstype="ext4",mountpoint="/"} 25
node_filesystem_avail_bytes{device="/dev/sda1",device_error="",fstype="ext4",mountpoint="/"} 20
node_filesystem_size_bytes{device="/dev/sda1",fstype="ext4",mountpoint="/var/bind"} 100
node_filesystem_size_bytes{device="tmpfs",fstype="tmpfs",mountpoint="/tmp"} 100
node_filesystem_size_bytes{device="/dev/sda15",fstype="vfat",mountpoint="/boot/efi"} 100
node_network_receive_bytes_total{device="eth0"} 1000
node_network_receive_bytes_total{device="lo"} 5
node_network_receive_bytes_total{device="veth12ab"} 7
node_network_transmit_bytes_total{device="eth0"} 400
"#;

    #[test]
    fn reads_linux() {
        let reading = read_text(&[LINUX]);
        assert_eq!(reading.counters.cpu, Some((1750.0, 2000.0)));
        assert_eq!(reading.counters.network, Some((1000.0, 400.0)));
        let figures = reading.figures;
        assert_eq!(figures.cores, Some(2));
        assert_eq!(figures.host.as_deref(), Some("web-1"));
        assert_eq!(
            figures.system.as_deref(),
            Some("Debian GNU/Linux 13 (trixie)")
        );
        assert_eq!(figures.memory.unwrap().percent, 75.0);
        assert_eq!(figures.load, Some([0.5, 0.4, 0.3]));
        assert_eq!(figures.disks.len(), 1);
        assert_eq!(figures.disks[0].name, "/");
        // 75 used of the 95 that can be used.
        assert!((figures.disks[0].percent - 78.947).abs() < 0.01);
    }

    #[test]
    fn reads_windows() {
        let reading = read_text(&[r#"
windows_cpu_time_total{core="0,0",mode="dpc"} 5
windows_cpu_time_total{core="0,0",mode="idle"} 60
windows_cpu_time_total{core="0,0",mode="interrupt"} 5
windows_cpu_time_total{core="0,0",mode="privileged"} 20
windows_cpu_time_total{core="0,0",mode="user"} 20
windows_memory_physical_total_bytes 1.6e+10
windows_memory_available_bytes 4e+09
windows_logical_disk_size_bytes{volume="C:"} 200
windows_logical_disk_free_bytes{volume="C:"} 20
windows_logical_disk_size_bytes{volume="HarddiskVolume1"} 10
windows_net_bytes_received_total{nic="Intel_R__Ethernet"} 10
windows_net_bytes_sent_total{nic="Intel_R__Ethernet"} 20
windows_os_hostname{domain="",fqdn="PC",hostname="PC"} 1
windows_os_info{product="Microsoft Windows Server 2025 Standard",version="10.0.26100"} 1
"#]);
        assert_eq!(reading.counters.cpu, Some((60.0, 100.0)));
        assert_eq!(reading.counters.network, Some((10.0, 20.0)));
        assert_eq!(reading.figures.memory.unwrap().percent, 75.0);
        assert_eq!(reading.figures.disks.len(), 1);
        assert_eq!(reading.figures.disks[0].percent, 90.0);
        assert_eq!(reading.figures.host.as_deref(), Some("PC"));
    }

    #[test]
    fn joins_drives_and_gpus() {
        let drives = r#"
smartctl_device{device="nvme0",model_name="Samsung SSD 990 PRO 2TB",serial_number="S1"} 1
smartctl_device_smart_status{device="nvme0"} 1
smartctl_device_temperature{device="nvme0",temperature_type="current"} 41
smartctl_device_temperature{device="nvme0",temperature_type="drive_trip"} 85
smartctl_device_percentage_used{device="nvme0"} 3
smartctl_device_smart_status{device="sda"} 0
"#;
        let gpus = r#"
nvidia_smi_gpu_info{driver_version="580.1",name="NVIDIA GeForce RTX 4090",uuid="a"} 1
nvidia_smi_gpu_info{driver_version="580.1",name="NVIDIA GeForce RTX 4090",uuid="b"} 1
nvidia_smi_temperature_gpu{uuid="a"} 65
nvidia_smi_utilization_gpu_ratio{uuid="a"} 0.5
nvidia_smi_memory_used_bytes{uuid="a"} 6
nvidia_smi_memory_total_bytes{uuid="a"} 24
"#;
        let figures = read_text(&[LINUX, drives, gpus]).figures;
        assert_eq!(figures.drives.len(), 2);
        assert_eq!(figures.drives[0].healthy, Some(true));
        assert_eq!(figures.drives[0].temperature, Some(41.0));
        assert_eq!(figures.drives[1].healthy, Some(false));
        assert_eq!(figures.gpus[0].busy, Some(50.0));
        assert_eq!(figures.gpus[0].memory.as_ref().unwrap().percent, 25.0);
        assert_eq!(figures.gpus[1].name, "NVIDIA GeForce RTX 4090 #2");
        assert_eq!(figures.disks.len(), 1);
    }

    #[test]
    fn odd_lines() {
        let sample = parse_line(r#"a{path="C:\\x \"y\", z}",b="2",} 3 1700000000"#).unwrap();
        assert_eq!(sample.label("path"), r#"C:\x "y", z}"#);
        assert_eq!(sample.label("b"), "2");
        assert_eq!(sample.value, 3.0);
        assert!(parse_line("a NaN").is_none());
        assert!(parse_line("a{b=\"c").is_none());
        assert!(parse_line("a").is_none());
        assert!(!Collected::default().add("<html>\nnode_unknown 1\n"));
    }

    #[test]
    fn only_real_network_cards() {
        for name in ["eth0", "enp3s0", "wlan0", "bridge", "Intel_R__Ethernet"] {
            assert!(!is_virtual(name), "{name}");
        }
        for name in ["lo", "br0", "br-12ab", "eth0.100", "docker0", "wg0"] {
            assert!(is_virtual(name), "{name}");
        }
    }
}
