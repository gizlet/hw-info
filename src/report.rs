//! Everything hw-info knows, as JSON (`schema: 1`) and as a short text for
//! pasting into an issue, and where reports are written.

use crate::probe::{self, Connector, Cpu, Devfreq, Memory, Peripherals, System, Thermal};
use crate::vulkan::Vulkan;
use serde::Serialize;
use std::fmt::Write;
use std::path::{Path, PathBuf};

pub const APP_ID: &str = "io.gizlet.hw-info";
/// The folder in the profile's home folder that a computer can reach.
pub const SHARED_FOLDER: &str = "Gizlet HW Info";

#[derive(Clone, Debug, Default, Serialize)]
pub struct Graphics {
    pub vendor: String,
    pub renderer: String,
    pub version: String,
    pub glsl: String,
    pub max_texture: Option<i32>,
    pub max_samples: Option<i32>,
    pub extensions: usize,
    pub etc2: bool,
    pub astc: bool,
    pub software: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Display {
    pub width: i32,
    pub height: i32,
    pub refresh_hz: i32,
    pub connectors: Vec<Connector>,
    pub backlight: Option<probe::Backlight>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Report {
    pub schema: u32,
    pub app: String,
    pub app_version: String,
    pub collected_at: String,
    pub system: System,
    pub cpu: Cpu,
    pub memory: Memory,
    pub thermals: Vec<Thermal>,
    pub gpu: Graphics,
    pub gpu_clock: Option<Devfreq>,
    pub memory_clock: Option<Devfreq>,
    pub vulkan: Vulkan,
    pub display: Display,
    pub peripherals: Peripherals,
}

impl Report {
    /// Collects everything but the GPU's OpenGL details and the screen, which
    /// need the window.
    pub fn collect(root: &Path, vulkan: Vulkan) -> Report {
        let (gpu_clock, memory_clock) = probe::devfreqs(root);
        Report {
            schema: 1,
            app: APP_ID.into(),
            app_version: crate::VERSION.into(),
            collected_at: utc_now(),
            system: probe::system(root),
            cpu: probe::cpu(root),
            memory: probe::memory(root),
            thermals: probe::thermals(root),
            gpu: Graphics::default(),
            gpu_clock,
            memory_clock,
            vulkan,
            display: Display {
                connectors: probe::connectors(root),
                backlight: probe::backlight(root),
                ..Display::default()
            },
            peripherals: probe::peripherals(root),
        }
    }

    /// Takes in what changed since `collect`.
    pub fn refresh(&mut self, live: &probe::Live) {
        for (policy, cur) in self.cpu.policies.iter_mut().zip(&live.cpu) {
            policy.cur_mhz = *cur;
        }
        if let Some(g) = &mut self.gpu_clock {
            g.cur_mhz = live.gpu_mhz;
        }
        self.thermals = live.thermals.clone();
        self.memory = live.memory.clone();
        self.peripherals.power = live.power.clone();
        self.collected_at = utc_now();
    }

    pub fn board(&self) -> String {
        let m = self.system.model.trim();
        if m.is_empty() {
            "Linux device".into()
        } else {
            m.to_string()
        }
    }

    /// `hw-report-r36max2-1024x768-20261215-071842`.
    pub fn file_stem(&self) -> String {
        let slug: String = self
            .board()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|s| !s.is_empty())
            .take(5)
            .collect::<Vec<_>>()
            .join("-");
        let stamp: String = self.collected_at.chars().filter(|c| c.is_ascii_digit()).take(14).collect();
        let (date, time) = stamp.split_at(stamp.len().min(8));
        format!("hw-report-{slug}-{date}-{time}")
    }

    /// The short text for an issue or a forum post.
    pub fn text(&self) -> String {
        let mut o = String::new();
        let na = |s: &str| if s.trim().is_empty() { "N/A".to_string() } else { s.to_string() };
        let mhz = |v: Option<u32>| v.map(|v| format!("{v} MHz")).unwrap_or_else(|| "N/A".into());
        let _ = writeln!(o, "Gizlet HW Info {} report, {}", self.app_version, self.collected_at);
        let _ = writeln!(o, "\n[System]");
        let _ = writeln!(o, "Board: {}", self.board());
        let _ = writeln!(o, "Compatible: {}", na(&self.system.compatible.join(", ")));
        let _ = writeln!(o, "SoC: {}", na(&self.system.soc));
        let os = match &self.system.gizlet_os {
            Some(v) => format!("Gizlet OS v{v} ({})", na(&self.system.os)),
            None => na(&self.system.os),
        };
        let _ = writeln!(o, "OS: {os}");
        let _ = writeln!(o, "Kernel: {} {}", na(&self.system.kernel), self.system.arch);
        let _ = writeln!(o, "glibc: {}", na(&self.system.glibc));
        let adc: Vec<String> = self.system.saradc.iter().map(|(c, v)| format!("ADC{c}={v}")).collect();
        let _ = writeln!(o, "SARADC: {}", na(&adc.join(" ")));
        let _ = writeln!(o, "Boot args: {}", na(&self.system.cmdline));
        let _ = writeln!(o, "\n[CPU and memory]");
        let _ = writeln!(o, "CPU: {} ({} cores)", na(&self.cpu.name), self.cpu.cores);
        for p in &self.cpu.policies {
            let steps: Vec<String> = p.available_mhz.iter().map(u32::to_string).collect();
            let _ = writeln!(
                o,
                "  CPUs {}: {} now, {}–{} ({} in hardware), {}, steps {}",
                na(&p.cpus),
                mhz(p.cur_mhz),
                mhz(p.min_mhz),
                mhz(p.max_mhz),
                mhz(p.hw_max_mhz),
                na(&p.governor),
                na(&steps.join(" "))
            );
        }
        let mib = |v: Option<u32>| v.map(|v| format!("{v} MiB")).unwrap_or_else(|| "N/A".into());
        let _ = writeln!(
            o,
            "Memory: {} total, {} available, swap {}",
            mib(self.memory.total_mib),
            mib(self.memory.available_mib),
            mib(self.memory.swap_mib)
        );
        for t in &self.thermals {
            let _ = writeln!(
                o,
                "  {} ({}): {}",
                t.kind,
                t.zone,
                t.celsius.map(|c| format!("{c:.1} °C")).unwrap_or_else(|| "N/A".into())
            );
        }
        let _ = writeln!(o, "\n[GPU and screen]");
        let g = &self.gpu;
        let _ = writeln!(o, "GL: {} · {} · {}", na(&g.vendor), na(&g.renderer), na(&g.version));
        let _ = writeln!(o, "GLSL: {}", na(&g.glsl));
        let _ = writeln!(
            o,
            "Limits: texture {}, MSAA {}, {} extensions, ETC2 {}, ASTC {}{}",
            g.max_texture.map(|v| v.to_string()).unwrap_or_else(|| "N/A".into()),
            g.max_samples.map(|v| format!("{v}x")).unwrap_or_else(|| "N/A".into()),
            g.extensions,
            yes(g.etc2),
            yes(g.astc),
            if g.software { ", SOFTWARE RENDERER" } else { "" }
        );
        if let Some(d) = &self.gpu_clock {
            let steps: Vec<String> = d.available_mhz.iter().map(u32::to_string).collect();
            let _ = writeln!(
                o,
                "GPU clock: {} now, max {}, {}, steps {}",
                mhz(d.cur_mhz),
                mhz(d.max_mhz),
                na(&d.governor),
                na(&steps.join(" "))
            );
        }
        if let Some(d) = &self.memory_clock {
            let _ = writeln!(o, "Memory clock: {} now, max {}", mhz(d.cur_mhz), mhz(d.max_mhz));
        }
        let v = &self.vulkan;
        if v.devices.is_empty() {
            let _ =
                writeln!(o, "Vulkan: {}", if v.note.is_empty() { "no devices".to_string() } else { v.note.clone() });
        } else {
            for d in &v.devices {
                let _ = writeln!(
                    o,
                    "Vulkan: {} ({}, Vulkan {}, driver {}), loader {}",
                    d.name,
                    d.kind,
                    d.api,
                    d.driver,
                    na(&v.instance)
                );
            }
        }
        let _ = writeln!(o, "Screen: {}x{} @ {} Hz", self.display.width, self.display.height, self.display.refresh_hz);
        for c in &self.display.connectors {
            let _ = writeln!(o, "  {}: {} {}", c.name, c.status, c.modes.join(" "));
        }
        if let Some(b) = &self.display.backlight {
            let _ = writeln!(
                o,
                "Backlight: {}/{}",
                b.brightness.map(|v| v.to_string()).unwrap_or_default(),
                b.max.map(|v| v.to_string()).unwrap_or_default()
            );
        }
        let p = &self.peripherals;
        let _ = writeln!(o, "\n[Controls]");
        for i in &p.inputs {
            let _ = writeln!(o, "  {}: {} ({})", i.event, na(&i.name), i.vid_pid);
        }
        let _ = writeln!(o, "\n[Storage, power, sound, wireless]");
        for s in &p.storage {
            let _ = writeln!(
                o,
                "{} {}: {} MiB{}, {} (maker {})",
                s.kind,
                s.device,
                s.size_mib,
                if s.removable { ", removable" } else { "" },
                na(&s.name),
                na(&s.manufacturer_id)
            );
            for m in &s.mounts {
                let free = match (m.total_mib, m.free_mib) {
                    (Some(t), Some(f)) => format!("{f} of {t} MiB free"),
                    _ => "N/A".into(),
                };
                let _ = writeln!(o, "  {} ({}): {free}", m.path, m.fs);
            }
        }
        for s in &p.power {
            let mut parts = vec![s.kind.clone()];
            if let Some(c) = s.capacity {
                parts.push(format!("{c}%"));
            }
            if let Some(v) = s.voltage_mv {
                parts.push(format!("{v} mV"));
            }
            if let Some(c) = s.current_ma {
                parts.push(format!("{c} mA"));
            }
            if !s.status.is_empty() {
                parts.push(s.status.clone());
            }
            if let Some(d) = s.design_mah {
                parts.push(format!("{d} mAh design"));
            }
            if let Some(on) = s.online {
                parts.push(if on { "connected".into() } else { "not connected".into() });
            }
            let _ = writeln!(o, "{}: {}", s.name, parts.join(", "));
        }
        for a in &p.audio {
            let _ = writeln!(o, "Sound: {a}");
        }
        for c in &p.chips {
            let _ =
                writeln!(o, "{} {}: {}", c.bus.to_uppercase(), c.id, c.chip.clone().unwrap_or_else(|| na(&c.product)));
        }
        for n in &p.network {
            let _ = writeln!(o, "Network {}: {} ({})", n.name, n.kind, na(&n.driver));
        }
        if !p.bluetooth.is_empty() {
            let _ = writeln!(o, "Bluetooth: {}", p.bluetooth.join(", "));
        }
        o
    }
}

fn yes(v: bool) -> &'static str {
    if v {
        "yes"
    } else {
        "no"
    }
}

pub fn save_dir() -> PathBuf {
    match std::env::var_os("GIZLET_SAVE_DIR").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from("save"),
    }
}

/// Writes the report as JSON and text into the save folder and, on Gizlet OS,
/// into `~/Gizlet HW Info`. Returns the text file a person would open.
pub fn export(report: &Report) -> Result<PathBuf, String> {
    let json = serde_json::to_string_pretty(report).map_err(|e| e.to_string())? + "\n";
    let text = report.text();
    let stem = report.file_stem();
    let mut dirs = vec![save_dir().join("reports")];
    if cfg!(feature = "gizlet-os") {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_dir()) {
            dirs.push(home.join(SHARED_FOLDER));
        }
    }
    let mut last = Err("no folder to write to".to_string());
    for dir in dirs {
        let written = std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(dir.join(format!("{stem}.json")), &json))
            .and_then(|_| std::fs::write(dir.join(format!("{stem}.txt")), &text));
        last = match written {
            Ok(()) => Ok(dir.join(format!("{stem}.txt"))),
            Err(e) => last.or(Err(format!("{}: {e}", dir.display()))),
        };
    }
    last
}

/// `path` with the home folder written as `~`.
pub fn tilde(path: &Path) -> String {
    let p = path.display().to_string();
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && p.starts_with(&home) => format!("~{}", &p[home.len()..]),
        _ => p,
    }
}

pub fn utc_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_the_fixture_without_private_data() {
        let root = crate::probe::tests::fixture();
        let mut r = Report::collect(&root, Vulkan { note: "not probed in tests".into(), ..Vulkan::default() });
        r.collected_at = "2026-12-15T07:18:42Z".into();
        assert_eq!(r.file_stem(), "hw-report-r36max2-1024x768-20261215-071842");
        let text = r.text();
        assert!(text.contains("Board: R36MAX2 (1024x768)"), "{text}");
        assert!(text.contains("SARADC: ADC0=510 ADC1=1023 ADC2=1020"), "{text}");
        assert!(text.contains("USB a69c:88dc: AICSemi AIC8800DC"), "{text}");
        let json = serde_json::to_string(&r).unwrap();
        for private in ["serialno", "abc123", "PARTUUID", "6c5f2ad0"] {
            assert!(!json.contains(private) && !text.contains(private), "{private} leaked");
        }
    }

    #[test]
    fn exports_json_and_text() {
        let dir = std::env::temp_dir().join(format!("hw-info-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // SAFETY: tests in this module do not read GIZLET_SAVE_DIR concurrently.
        unsafe { std::env::set_var("GIZLET_SAVE_DIR", &dir) };
        let r = Report::collect(&crate::probe::tests::fixture(), Vulkan::default());
        let path = export(&r).unwrap();
        assert!(path.ends_with(format!("{}.txt", r.file_stem())));
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path.with_extension("json")).unwrap()).unwrap();
        assert_eq!(json["schema"], 1);
        assert_eq!(json["app"], APP_ID);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
