//! Reads what Linux tells about the handheld, from a root folder: `/` on the
//! device, or a copy of its `/proc` and `/sys` in tests and screenshots.
//!
//! Everything is read-only and allowed to be missing: a file an app cannot
//! read becomes "N/A", never an error. Nothing that identifies the owner is
//! read: no MAC or IP addresses, SSIDs, serial numbers, card IDs or host names.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize)]
pub struct System {
    pub model: String,
    pub compatible: Vec<String>,
    pub soc: String,
    pub os: String,
    pub gizlet_os: Option<String>,
    pub kernel: String,
    pub arch: String,
    pub glibc: String,
    /// The kernel command line without anything that could identify the card or device.
    pub cmdline: String,
    /// SARADC channels and their raw readings.
    pub saradc: Vec<(u32, i64)>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct CpuPolicy {
    pub cpus: String,
    pub cur_mhz: Option<u32>,
    pub min_mhz: Option<u32>,
    pub max_mhz: Option<u32>,
    /// The top clock the hardware table allows, before any software cap.
    pub hw_max_mhz: Option<u32>,
    pub governor: String,
    pub available_mhz: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Cpu {
    pub name: String,
    pub cores: usize,
    pub policies: Vec<CpuPolicy>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Memory {
    pub total_mib: Option<u32>,
    pub available_mib: Option<u32>,
    pub swap_mib: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Thermal {
    pub zone: String,
    pub kind: String,
    pub celsius: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Devfreq {
    pub name: String,
    pub cur_mhz: Option<u32>,
    pub min_mhz: Option<u32>,
    pub max_mhz: Option<u32>,
    pub governor: String,
    pub available_mhz: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Connector {
    pub name: String,
    pub status: String,
    pub modes: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Backlight {
    pub name: String,
    pub brightness: Option<u32>,
    pub max: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct InputDevice {
    pub event: String,
    pub name: String,
    pub vid_pid: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Mount {
    pub path: String,
    pub fs: String,
    pub total_mib: Option<u64>,
    pub free_mib: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Storage {
    pub device: String,
    /// `eMMC`, `SD` or the kernel's type.
    pub kind: String,
    pub size_mib: u64,
    pub removable: bool,
    pub name: String,
    pub manufacturer_id: String,
    pub mounts: Vec<Mount>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct PowerSupply {
    pub name: String,
    pub kind: String,
    pub capacity: Option<u32>,
    pub voltage_mv: Option<i64>,
    pub current_ma: Option<i64>,
    pub status: String,
    pub health: String,
    pub design_mah: Option<i64>,
    pub online: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Chip {
    /// `usb`, `sdio`.
    pub bus: String,
    pub id: String,
    pub product: String,
    /// A known Wi-Fi or Bluetooth chip for this ID.
    pub chip: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Interface {
    pub name: String,
    pub kind: String,
    pub driver: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Peripherals {
    pub storage: Vec<Storage>,
    pub power: Vec<PowerSupply>,
    pub audio: Vec<String>,
    pub chips: Vec<Chip>,
    pub network: Vec<Interface>,
    pub bluetooth: Vec<String>,
    pub inputs: Vec<InputDevice>,
}

fn read(root: &Path, path: &str) -> Option<String> {
    std::fs::read_to_string(root.join(path)).ok()
}

fn read_at(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn number_at(path: &Path) -> Option<i64> {
    read_at(path)?.parse().ok()
}

fn entries(root: &Path, dir: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> =
        std::fs::read_dir(root.join(dir)).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    out.sort_by(|a, b| natural(&a.to_string_lossy()).cmp(&natural(&b.to_string_lossy())));
    out
}

/// Sort key that puts `zone2` before `zone10`.
fn natural(s: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut digits = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else {
            if !digits.is_empty() || !text.is_empty() {
                out.push((std::mem::take(&mut text), digits.parse().unwrap_or(0)));
                digits.clear();
            }
            text.push(c);
        }
    }
    out.push((text, digits.parse().unwrap_or(0)));
    out
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn mhz_from_khz(v: Option<i64>) -> Option<u32> {
    v.filter(|v| *v > 0).map(|v| (v / 1000) as u32)
}

fn mhz_from_hz(v: Option<i64>) -> Option<u32> {
    v.filter(|v| *v > 0).map(|v| (v / 1_000_000) as u32)
}

pub fn system(root: &Path) -> System {
    let model =
        read(root, "proc/device-tree/model").map(|m| m.trim_end_matches('\0').trim().to_string()).unwrap_or_default();
    let compatible: Vec<String> = read(root, "proc/device-tree/compatible")
        .map(|c| c.split('\0').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect())
        .unwrap_or_default();
    let soc = compatible.last().map(|c| soc_name(c)).unwrap_or_default();
    let gizlet_os = ["run/gizlet-launcher-release", "run/gizlet-factory-version"]
        .iter()
        .find_map(|p| read(root, p).map(|v| v.trim().trim_start_matches('v').to_string()).filter(|v| !v.is_empty()));
    let os = read(root, "etc/os-release")
        .and_then(|t| {
            t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim().trim_matches('"').to_string())
        })
        .unwrap_or_default();
    let mut saradc = Vec::new();
    for dev in entries(root, "sys/bus/iio/devices") {
        let name = read_at(&dev.join("name")).unwrap_or_default();
        if !name.contains("saradc") && !name.contains("adc") {
            continue;
        }
        for ch in 0..8u32 {
            if let Some(v) = number_at(&dev.join(format!("in_voltage{ch}_raw"))) {
                saradc.push((ch, v));
            }
        }
        if !saradc.is_empty() {
            break;
        }
    }
    System {
        model,
        compatible,
        soc,
        os,
        gizlet_os,
        kernel: read(root, "proc/sys/kernel/osrelease").map(|v| v.trim().to_string()).unwrap_or_default(),
        arch: std::env::consts::ARCH.to_string(),
        glibc: glibc(),
        cmdline: read(root, "proc/cmdline").map(|c| sanitize_cmdline(&c)).unwrap_or_default(),
        saradc,
    }
}

/// `Rockchip RK3326` from `rockchip,rk3326`.
pub fn soc_name(compatible: &str) -> String {
    let (vendor, part) = compatible.split_once(',').unwrap_or(("", compatible));
    let vendor = match vendor {
        "rockchip" => "Rockchip",
        "allwinner" => "Allwinner",
        "amlogic" => "Amlogic",
        "qcom" => "Qualcomm",
        "mediatek" => "MediaTek",
        "" => "",
        other => other,
    };
    format!("{vendor} {}", part.to_uppercase()).trim().to_string()
}

fn glibc() -> String {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        let p = libc::gnu_get_libc_version();
        if !p.is_null() {
            return std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
        }
    }
    String::new()
}

/// Drops boot arguments that could identify the card or the device.
pub fn sanitize_cmdline(cmdline: &str) -> String {
    const PRIVATE: [&str; 12] =
        ["serial", "uuid", "mac", "addr", "ether", "wlan", "wifi", "ssid", "token", "key", "pass", "cid"];
    cmdline
        .split_whitespace()
        .filter(|token| {
            let key = token.split('=').next().unwrap_or("").to_lowercase();
            let value = token.split_once('=').map(|(_, v)| v.to_lowercase()).unwrap_or_default();
            !PRIVATE.iter().any(|p| key.contains(p) || value.starts_with("partuuid") || value.starts_with("uuid"))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn cpu(root: &Path) -> Cpu {
    let info = read(root, "proc/cpuinfo").unwrap_or_default();
    let cores = info.lines().filter(|l| l.starts_with("processor")).count();
    let policies = entries(root, "sys/devices/system/cpu/cpufreq")
        .into_iter()
        .filter(|p| file_name(p).starts_with("policy"))
        .map(|p| CpuPolicy {
            cpus: read_at(&p.join("affected_cpus")).unwrap_or_default(),
            cur_mhz: mhz_from_khz(number_at(&p.join("scaling_cur_freq"))),
            min_mhz: mhz_from_khz(number_at(&p.join("scaling_min_freq"))),
            max_mhz: mhz_from_khz(number_at(&p.join("scaling_max_freq"))),
            hw_max_mhz: mhz_from_khz(number_at(&p.join("cpuinfo_max_freq"))),
            governor: read_at(&p.join("scaling_governor")).unwrap_or_default(),
            available_mhz: read_at(&p.join("scaling_available_frequencies"))
                .map(|s| {
                    s.split_whitespace().filter_map(|v| v.parse::<u64>().ok()).map(|k| (k / 1000) as u32).collect()
                })
                .unwrap_or_default(),
        })
        .collect();
    Cpu { name: cpu_name(&info), cores, policies }
}

/// `4× Cortex-A35`, or `4× Cortex-A55 + 2× Cortex-A76` on mixed clusters.
pub fn cpu_name(cpuinfo: &str) -> String {
    let mut groups: Vec<(String, usize)> = Vec::new();
    for block in cpuinfo.split("\n\n").filter(|b| b.lines().any(|l| l.starts_with("processor"))) {
        let field = |key: &str| {
            block.lines().find_map(|l| {
                let (k, v) = l.split_once(':')?;
                (k.trim() == key).then(|| v.trim().to_string())
            })
        };
        let name = field("CPU part")
            .and_then(|p| arm_core(&p.to_lowercase()).map(str::to_string))
            .or_else(|| field("model name"))
            .unwrap_or_else(|| "CPU".into());
        match groups.iter_mut().find(|(n, _)| *n == name) {
            Some(g) => g.1 += 1,
            None => groups.push((name, 1)),
        }
    }
    groups.iter().map(|(n, c)| format!("{c}× {n}")).collect::<Vec<_>>().join(" + ")
}

fn arm_core(part: &str) -> Option<&'static str> {
    Some(match part {
        "0xd03" => "Cortex-A53",
        "0xd04" => "Cortex-A35",
        "0xd05" => "Cortex-A55",
        "0xd07" => "Cortex-A57",
        "0xd08" => "Cortex-A72",
        "0xd09" => "Cortex-A73",
        "0xd0a" => "Cortex-A75",
        "0xd0b" => "Cortex-A76",
        "0xd0d" => "Cortex-A77",
        "0xd41" => "Cortex-A78",
        "0xd44" => "Cortex-X1",
        "0xd46" => "Cortex-A510",
        "0xd47" => "Cortex-A710",
        "0xd4d" => "Cortex-A715",
        "0xd80" => "Cortex-A520",
        "0xd81" => "Cortex-A720",
        _ => return None,
    })
}

pub fn memory(root: &Path) -> Memory {
    let info = read(root, "proc/meminfo").unwrap_or_default();
    let field = |key: &str| -> Option<u32> {
        let kb: u64 =
            info.lines().find_map(|l| l.strip_prefix(key))?.trim().trim_end_matches("kB").trim().parse().ok()?;
        Some((kb / 1024) as u32)
    };
    Memory { total_mib: field("MemTotal:"), available_mib: field("MemAvailable:"), swap_mib: field("SwapTotal:") }
}

pub fn thermals(root: &Path) -> Vec<Thermal> {
    entries(root, "sys/class/thermal")
        .into_iter()
        .filter(|p| file_name(p).starts_with("thermal_zone"))
        .map(|p| Thermal {
            zone: file_name(&p),
            kind: read_at(&p.join("type")).unwrap_or_default(),
            celsius: number_at(&p.join("temp")).filter(|v| *v > -40_000 && *v < 150_000).map(|v| v as f32 / 1000.0),
        })
        .collect()
}

/// The GPU's and the memory controller's frequency scaling.
pub fn devfreqs(root: &Path) -> (Option<Devfreq>, Option<Devfreq>) {
    let mut gpu = None;
    let mut dmc = None;
    for p in entries(root, "sys/class/devfreq") {
        let name = file_name(&p);
        let d = Devfreq {
            name: name.clone(),
            cur_mhz: mhz_from_hz(number_at(&p.join("cur_freq"))),
            min_mhz: mhz_from_hz(number_at(&p.join("min_freq"))),
            max_mhz: mhz_from_hz(number_at(&p.join("max_freq"))),
            governor: read_at(&p.join("governor")).unwrap_or_default(),
            available_mhz: read_at(&p.join("available_frequencies"))
                .map(|s| {
                    s.split_whitespace().filter_map(|v| v.parse::<u64>().ok()).map(|h| (h / 1_000_000) as u32).collect()
                })
                .unwrap_or_default(),
        };
        if name.contains("gpu") && gpu.is_none() {
            gpu = Some(d);
        } else if (name.contains("dmc") || name.contains("ddr")) && dmc.is_none() {
            dmc = Some(d);
        }
    }
    (gpu, dmc)
}

pub fn connectors(root: &Path) -> Vec<Connector> {
    entries(root, "sys/class/drm")
        .into_iter()
        .filter(|p| {
            let n = file_name(p);
            n.starts_with("card") && n.contains('-')
        })
        .map(|p| Connector {
            name: file_name(&p).split_once('-').map(|(_, c)| c.to_string()).unwrap_or_default(),
            status: read_at(&p.join("status")).unwrap_or_default(),
            modes: read_at(&p.join("modes")).map(|m| m.lines().map(String::from).collect()).unwrap_or_default(),
        })
        .collect()
}

pub fn backlight(root: &Path) -> Option<Backlight> {
    let p = entries(root, "sys/class/backlight").into_iter().next()?;
    Some(Backlight {
        name: file_name(&p),
        brightness: number_at(&p.join("brightness")).map(|v| v as u32),
        max: number_at(&p.join("max_brightness")).map(|v| v as u32),
    })
}

pub fn inputs(root: &Path) -> Vec<InputDevice> {
    entries(root, "sys/class/input")
        .into_iter()
        .filter(|p| file_name(p).starts_with("event"))
        .map(|p| {
            let dev = p.join("device");
            let id = |f: &str| read_at(&dev.join("id").join(f)).unwrap_or_default();
            InputDevice {
                event: file_name(&p),
                name: read_at(&dev.join("name")).unwrap_or_default(),
                vid_pid: format!("{}:{}", id("vendor"), id("product")),
            }
        })
        .collect()
}

/// Known Wi-Fi and Bluetooth chips by bus ID.
pub fn known_chip(id: &str) -> Option<&'static str> {
    Some(match id.to_lowercase().as_str() {
        "0bda:8179" => "Realtek RTL8188EUS",
        "0bda:0179" => "Realtek RTL8188ETV",
        "0bda:f179" => "Realtek RTL8188FU",
        "0bda:c811" => "Realtek RTL8821CU",
        "0bda:c820" => "Realtek RTL8821CU",
        "0bda:b812" => "Realtek RTL8812BU",
        "0bda:8812" => "Realtek RTL8812AU",
        "0bda:a811" => "Realtek RTL8811AU",
        "0bda:8153" => "Realtek RTL8153 Ethernet",
        "0bda:8152" => "Realtek RTL8152 Ethernet",
        "0b95:1790" => "ASIX AX88179 Ethernet",
        "0a12:0001" => "CSR8510 Bluetooth",
        "a69c:88dc" => "AICSemi AIC8800DC",
        "a69c:8d80" => "AICSemi AIC8800D80",
        "024c:b723" => "Realtek RTL8723BS (SDIO)",
        "024c:d723" => "Realtek RTL8723DS (SDIO)",
        "02d0:a9bf" => "Broadcom BCM43455 (SDIO)",
        "02d0:4335" => "Broadcom BCM4335 (SDIO)",
        _ => return None,
    })
}

fn hex4(s: &str) -> String {
    let s = s.trim().trim_start_matches("0x");
    format!("{:0>4}", s.to_lowercase())
}

pub fn peripherals(root: &Path) -> Peripherals {
    let mounts = read(root, "proc/mounts").unwrap_or_default();
    let storage = entries(root, "sys/block")
        .into_iter()
        .filter(|p| {
            let n = file_name(p);
            (n.starts_with("mmcblk") && !n.contains("boot") && !n.contains("rpmb"))
                || n.starts_with("sd")
                || n.starts_with("nvme")
        })
        .map(|p| {
            let device = file_name(&p);
            let kind_raw = read_at(&p.join("device").join("type")).unwrap_or_default();
            let kind = match kind_raw.as_str() {
                "MMC" => "eMMC".to_string(),
                "SD" => "SD".to_string(),
                "" if device.starts_with("sd") => "USB".to_string(),
                other => other.to_string(),
            };
            let partitions: Vec<String> = mounts
                .lines()
                .filter_map(|l| {
                    let mut f = l.split_whitespace();
                    let (dev, path, fs) = (f.next()?, f.next()?, f.next()?);
                    dev.strip_prefix("/dev/").filter(|d| d.starts_with(&device)).map(|_| format!("{path}\t{fs}"))
                })
                .collect();
            Storage {
                size_mib: number_at(&p.join("size")).map(|s| (s as u64) * 512 / (1024 * 1024)).unwrap_or(0),
                removable: number_at(&p.join("removable")) == Some(1),
                name: read_at(&p.join("device").join("name")).unwrap_or_default(),
                manufacturer_id: read_at(&p.join("device").join("manfid")).unwrap_or_default(),
                mounts: partitions
                    .iter()
                    .map(|m| {
                        let (path, fs) = m.split_once('\t').unwrap_or((m.as_str(), ""));
                        let (total, free) = space(root, path);
                        Mount { path: path.to_string(), fs: fs.to_string(), total_mib: total, free_mib: free }
                    })
                    .collect(),
                device,
                kind,
            }
        })
        .filter(|s| s.size_mib > 0)
        .collect();
    let power = peripherals_power(root);
    let audio = read(root, "proc/asound/cards")
        .map(|t| {
            t.lines()
                .filter(|l| l.trim_start().chars().next().is_some_and(|c| c.is_ascii_digit()))
                .map(|l| l.split_once("]:").map(|(_, d)| d.trim().to_string()).unwrap_or_else(|| l.trim().to_string()))
                .collect()
        })
        .unwrap_or_default();
    let mut chips = Vec::new();
    for p in entries(root, "sys/bus/usb/devices") {
        let (Some(v), Some(d)) = (read_at(&p.join("idVendor")), read_at(&p.join("idProduct"))) else { continue };
        let id = format!("{}:{}", hex4(&v), hex4(&d));
        if id.starts_with("1d6b:") {
            continue; // Linux's own root hubs.
        }
        chips.push(Chip {
            bus: "usb".into(),
            product: read_at(&p.join("product")).unwrap_or_default(),
            chip: known_chip(&id).map(String::from),
            id,
        });
    }
    for p in entries(root, "sys/bus/sdio/devices") {
        let (Some(v), Some(d)) = (read_at(&p.join("vendor")), read_at(&p.join("device"))) else { continue };
        let id = format!("{}:{}", hex4(&v), hex4(&d));
        if chips.iter().any(|c| c.id == id) {
            continue;
        }
        chips.push(Chip { bus: "sdio".into(), product: String::new(), chip: known_chip(&id).map(String::from), id });
    }
    let network = entries(root, "sys/class/net")
        .into_iter()
        .filter(|p| file_name(p) != "lo")
        .map(|p| {
            let name = file_name(&p);
            let kind = if p.join("wireless").exists() || p.join("phy80211").exists() || name.starts_with("wl") {
                "Wi-Fi"
            } else if name.starts_with("usb") {
                "USB"
            } else {
                "Ethernet"
            };
            let driver =
                std::fs::read_link(p.join("device").join("driver")).ok().map(|l| file_name(&l)).unwrap_or_default();
            Interface { name, kind: kind.into(), driver }
        })
        .collect();
    let bluetooth =
        entries(root, "sys/class/bluetooth").iter().map(|p| file_name(p)).filter(|n| !n.contains(':')).collect();
    Peripherals { storage, power, audio, chips, network, bluetooth, inputs: inputs(root) }
}

/// Total and free MiB of the file system mounted at `path`. A copy of `/sys`
/// gives its own numbers in `space.json`, since the copy's disk is not the device's.
fn space(root: &Path, path: &str) -> (Option<u64>, Option<u64>) {
    if root != Path::new("/") {
        let json: serde_json::Value = std::fs::read_to_string(root.join("space.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let pair = &json[path];
        return (pair[0].as_u64(), pair[1].as_u64());
    }
    #[cfg(unix)]
    {
        let full = root.join(path.trim_start_matches('/'));
        if let Ok(c) = std::ffi::CString::new(full.to_string_lossy().as_bytes()) {
            let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
            if unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0 && s.f_blocks > 0 {
                let unit = s.f_frsize as u64;
                return (Some(s.f_blocks as u64 * unit / 1_048_576), Some(s.f_bavail as u64 * unit / 1_048_576));
            }
        }
    }
    let _ = (root, path);
    (None, None)
}

/// What changes while the app runs: clocks, temperatures, battery, memory.
#[derive(Clone, Debug, Default)]
pub struct Live {
    pub cpu: Vec<Option<u32>>,
    pub gpu_mhz: Option<u32>,
    pub thermals: Vec<Thermal>,
    pub power: Vec<PowerSupply>,
    pub memory: Memory,
    pub load: String,
    pub uptime_s: Option<u64>,
}

pub fn live(root: &Path) -> Live {
    Live {
        cpu: cpu(root).policies.iter().map(|p| p.cur_mhz).collect(),
        gpu_mhz: devfreqs(root).0.and_then(|g| g.cur_mhz),
        thermals: thermals(root),
        power: peripherals_power(root),
        memory: memory(root),
        load: read(root, "proc/loadavg")
            .map(|l| l.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
            .unwrap_or_default(),
        uptime_s: read(root, "proc/uptime")
            .and_then(|u| u.split_whitespace().next()?.parse::<f64>().ok())
            .map(|s| s as u64),
    }
}

fn peripherals_power(root: &Path) -> Vec<PowerSupply> {
    entries(root, "sys/class/power_supply")
        .into_iter()
        .map(|p| {
            let num = |f: &str| number_at(&p.join(f));
            PowerSupply {
                name: file_name(&p),
                kind: read_at(&p.join("type")).unwrap_or_default(),
                capacity: num("capacity").map(|v| v.clamp(0, 100) as u32),
                voltage_mv: num("voltage_now").map(|v| v / 1000),
                current_ma: num("current_now").map(|v| v / 1000),
                status: read_at(&p.join("status")).unwrap_or_default(),
                health: read_at(&p.join("health")).unwrap_or_default(),
                design_mah: num("charge_full_design").map(|v| v / 1000),
                online: num("online").map(|v| v == 1),
            }
        })
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A copy of an R36MAX2's `/proc` and `/sys`, as `fixtures/r36max2` has.
    pub fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/r36max2")
    }

    #[test]
    fn reads_the_board() {
        let s = system(&fixture());
        assert_eq!(s.model, "R36MAX2 (1024x768)");
        assert_eq!(s.soc, "Rockchip RK3326");
        assert_eq!(s.gizlet_os.as_deref(), Some("0.13.1"));
        assert_eq!(s.saradc, vec![(0, 510), (1, 1023), (2, 1020)]);
        assert!(!s.cmdline.contains("uuid") && !s.cmdline.contains("serial"), "{}", s.cmdline);
        assert!(s.cmdline.contains("console=ttyS2"), "{}", s.cmdline);
    }

    #[test]
    fn reads_clocks_memory_and_heat() {
        let root = fixture();
        let c = cpu(&root);
        assert_eq!(c.name, "4× Cortex-A35");
        assert_eq!(c.policies[0].max_mhz, Some(1296));
        assert_eq!(c.policies[0].available_mhz, vec![600, 816, 1008, 1200, 1296]);
        let (gpu, dmc) = devfreqs(&root);
        assert_eq!(gpu.unwrap().available_mhz, vec![200, 300, 400, 480]);
        assert!(dmc.is_none());
        assert_eq!(memory(&root).total_mib, Some(981));
        let t = thermals(&root);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].celsius, Some(44.2));
    }

    #[test]
    fn reads_peripherals_without_private_data() {
        let root = fixture();
        let p = peripherals(&root);
        let emmc = p.storage.iter().find(|s| s.kind == "eMMC").expect("eMMC");
        assert_eq!(emmc.size_mib, 3776);
        assert!(p.storage.iter().any(|s| s.kind == "SD" && s.removable));
        let battery = p.power.iter().find(|s| s.kind == "Battery").expect("battery");
        assert_eq!(battery.capacity, Some(87));
        assert_eq!(battery.design_mah, Some(2867));
        assert_eq!(p.audio.len(), 1);
        assert!(
            p.chips.iter().any(|c| c.bus == "usb" && c.chip.as_deref() == Some("AICSemi AIC8800DC")),
            "{:?}",
            p.chips
        );
        assert_eq!(p.network[0].kind, "Wi-Fi");
        assert_eq!(p.inputs[0].name, "GO-Super Gamepad");
        let json = serde_json::to_string(&p).unwrap();
        assert!(!json.contains("02:67") && !json.contains("address"), "{json}");
    }

    #[test]
    fn names_and_sanitizes() {
        assert_eq!(soc_name("allwinner,sun50i-h700"), "Allwinner SUN50I-H700");
        assert_eq!(
            sanitize_cmdline("root=PARTUUID=abc rootwait androidboot.serialno=123 console=ttyS2,1500000 quiet"),
            "rootwait console=ttyS2,1500000 quiet"
        );
        assert_eq!(
            cpu_name("processor : 0\nCPU part : 0xd05\n\nprocessor : 1\nCPU part : 0xd0b\n"),
            "1× Cortex-A55 + 1× Cortex-A76"
        );
        let mut v = vec!["zone10", "zone2", "zone1"];
        v.sort_by(|a, b| natural(a).cmp(&natural(b)));
        assert_eq!(v, ["zone1", "zone2", "zone10"]);
    }
}
