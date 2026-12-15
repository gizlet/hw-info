//! The pages, drawn with rayui's painter in logical units: the screen's short
//! side is 720 units and its long side at least 960.

use crate::app::{App, CONTROLS_TAB, EXIT_HOLD, TABS};
use crate::input::{Button, Controls};
use crate::text::Lang;
use raylib_sys::Color;
use rayui::paint::Painter;
use rayui::platform::fonts::Weight;

const M: f32 = 40.0;
const TOP: f32 = 168.0;

const fn rgb(hex: u32) -> Color {
    Color { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 255 }
}

pub const BG: Color = rgb(0x0b0f14);
const BG2: Color = rgb(0x111b25);
const PANEL: Color = rgb(0x141c27);
const PANEL_HI: Color = rgb(0x1c2836);
const LINE: Color = rgb(0x263447);
const LINE_HI: Color = rgb(0x3a4d66);
const TEXT: Color = rgb(0xe6edf6);
const MUTED: Color = rgb(0x93a3b8);
const FAINT: Color = rgb(0x5e6e83);
const CYAN: Color = rgb(0x22d3ee);
const LIME: Color = rgb(0xa3e635);
const AMBER: Color = rgb(0xf59e0b);
const CORAL: Color = rgb(0xfb7185);
const INK: Color = rgb(0x061018);

fn alpha(c: Color, a: f32) -> Color {
    Color { a: (c.a as f32 * a.clamp(0.0, 1.0)) as u8, ..c }
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Plain,
    Accent,
    Good,
    Warn,
    Faint,
}

impl Tone {
    fn color(self) -> Color {
        match self {
            Tone::Plain => TEXT,
            Tone::Accent => CYAN,
            Tone::Good => LIME,
            Tone::Warn => AMBER,
            Tone::Faint => FAINT,
        }
    }
}

struct Section {
    title: String,
    rows: Vec<(String, String, Tone)>,
}

fn tab_name(lang: Lang, tab: usize) -> &'static str {
    match tab {
        0 => lang.pick("系统", "System"),
        1 => lang.pick("处理器与内存", "CPU & memory"),
        2 => lang.pick("显卡与屏幕", "GPU & screen"),
        3 => lang.pick("按键测试", "Controls"),
        _ => lang.pick("存储与外设", "Storage & more"),
    }
}

fn na(s: &str) -> String {
    if s.trim().is_empty() {
        "N/A".into()
    } else {
        s.to_string()
    }
}

fn mhz(v: Option<u32>) -> String {
    v.map(|v| format!("{v} MHz")).unwrap_or_else(|| "N/A".into())
}

fn duration(lang: Lang, secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3600, secs % 3600 / 60);
    match (lang, d) {
        (Lang::Zh, 0) => format!("{h} 小时 {m} 分钟"),
        (Lang::Zh, _) => format!("{d} 天 {h} 小时 {m} 分钟"),
        (Lang::En, 0) => format!("{h} h {m} min"),
        (Lang::En, _) => format!("{d} d {h} h {m} min"),
    }
}

fn sections(app: &App) -> Vec<Section> {
    let lang = app.lang;
    let r = &app.report;
    let l = |zh: &str, en: &str| lang.pick(zh, en).to_string();
    let sec = |title: String, rows: Vec<(String, String, Tone)>| Section { title, rows };
    match app.tab {
        0 => {
            let s = &r.system;
            let adc = s.saradc.iter().map(|(c, v)| format!("ADC{c} {v}")).collect::<Vec<_>>().join(" · ");
            let os = match &s.gizlet_os {
                Some(v) if s.os.is_empty() => format!("Gizlet OS v{v}"),
                Some(v) => format!("Gizlet OS v{v} · {}", s.os),
                None => na(&s.os),
            };
            vec![
                sec(
                    l("板卡", "Board"),
                    vec![
                        (l("型号", "Model"), na(&s.model), Tone::Accent),
                        (l("兼容串", "Compatible"), na(&s.compatible.join(", ")), Tone::Plain),
                        (l("芯片", "SoC"), na(&s.soc), Tone::Plain),
                        ("SARADC".into(), na(&adc), Tone::Plain),
                    ],
                ),
                sec(
                    l("系统", "Software"),
                    vec![
                        (l("系统", "System"), os, Tone::Good),
                        (l("内核", "Kernel"), format!("{} · {}", na(&s.kernel), s.arch), Tone::Plain),
                        ("glibc".into(), na(&s.glibc), Tone::Plain),
                        (
                            l("开机时长", "Uptime"),
                            app.uptime_s.map(|u| duration(lang, u)).unwrap_or_else(|| "N/A".into()),
                            Tone::Plain,
                        ),
                        (l("启动参数", "Boot args"), na(&s.cmdline), Tone::Faint),
                    ],
                ),
            ]
        }
        1 => {
            let c = &r.cpu;
            let mut cpu = vec![(l("核心", "Cores"), na(&c.name), Tone::Accent)];
            for p in &c.policies {
                let prefix = if c.policies.len() > 1 { format!("CPU {} ", p.cpus) } else { String::new() };
                cpu.push((format!("{prefix}{}", l("当前频率", "Now")), mhz(p.cur_mhz), Tone::Good));
                let capped = match (p.max_mhz, p.hw_max_mhz) {
                    (Some(a), Some(b)) if a < b => format!(" · {} {b} MHz", l("硬件上限", "hardware")),
                    _ => String::new(),
                };
                cpu.push((
                    format!("{prefix}{}", l("范围", "Range")),
                    format!("{} – {}{capped}", mhz(p.min_mhz), mhz(p.max_mhz)),
                    Tone::Plain,
                ));
                cpu.push((format!("{prefix}{}", l("调频", "Governor")), na(&p.governor), Tone::Plain));
                let steps = p.available_mhz.iter().map(u32::to_string).collect::<Vec<_>>().join(" · ");
                cpu.push((
                    format!("{prefix}{}", l("档位", "Steps")),
                    if steps.is_empty() { "N/A".into() } else { format!("{steps} MHz") },
                    Tone::Plain,
                ));
            }
            let mib = |v: Option<u32>| v.map(|v| format!("{v} MiB")).unwrap_or_else(|| "N/A".into());
            let m = &r.memory;
            let temps = r
                .thermals
                .iter()
                .map(|t| {
                    let tone = match t.celsius {
                        Some(c) if c >= 75.0 => Tone::Warn,
                        Some(_) => Tone::Good,
                        None => Tone::Faint,
                    };
                    (na(&t.kind), t.celsius.map(|c| format!("{c:.1} °C")).unwrap_or_else(|| "N/A".into()), tone)
                })
                .collect();
            vec![
                sec(l("处理器", "CPU"), cpu),
                sec(
                    l("内存", "Memory"),
                    vec![
                        (l("总共", "Total"), mib(m.total_mib), Tone::Accent),
                        (l("可用", "Available"), mib(m.available_mib), Tone::Plain),
                        (l("交换", "Swap"), mib(m.swap_mib), Tone::Plain),
                        (l("负载", "Load"), na(&app.load), Tone::Plain),
                    ],
                ),
                sec(l("温度", "Temperatures"), temps),
            ]
        }
        2 => {
            let g = &r.gpu;
            let yes = |v: bool| if v { l("支持", "yes") } else { l("不支持", "no") };
            let mut gl = vec![
                (l("厂商", "Vendor"), na(&g.vendor), Tone::Plain),
                (l("渲染器", "Renderer"), na(&g.renderer), if g.software { Tone::Warn } else { Tone::Accent }),
                (l("版本", "Version"), na(&g.version), Tone::Good),
                ("GLSL".into(), na(&g.glsl), Tone::Plain),
                (
                    l("上限", "Limits"),
                    format!(
                        "{} {} · MSAA {}",
                        l("纹理", "texture"),
                        g.max_texture.map(|v| v.to_string()).unwrap_or_else(|| "N/A".into()),
                        g.max_samples.map(|v| format!("{v}×")).unwrap_or_else(|| "N/A".into())
                    ),
                    Tone::Plain,
                ),
                (l("压缩纹理", "Compression"), format!("ETC2 {} · ASTC {}", yes(g.etc2), yes(g.astc)), Tone::Plain),
            ];
            if g.extensions > 0 {
                gl.push((l("扩展", "Extensions"), g.extensions.to_string(), Tone::Plain));
            }
            if g.software {
                gl.push((
                    l("注意", "Note"),
                    l("软件渲染：显卡没有参与绘制", "Software renderer: the GPU is not drawing"),
                    Tone::Warn,
                ));
            }
            let mut clock = Vec::new();
            for (label, d) in [(l("显卡", "GPU"), &r.gpu_clock), (l("内存", "Memory"), &r.memory_clock)] {
                if let Some(d) = d {
                    let steps = d.available_mhz.iter().map(u32::to_string).collect::<Vec<_>>().join(" · ");
                    clock.push((format!("{label} {}", l("当前", "now")), mhz(d.cur_mhz), Tone::Good));
                    clock.push((
                        format!("{label} {}", l("最高", "max")),
                        format!("{} · {}", mhz(d.max_mhz), na(&d.governor)),
                        Tone::Plain,
                    ));
                    if !steps.is_empty() {
                        clock.push((format!("{label} {}", l("档位", "steps")), format!("{steps} MHz"), Tone::Plain));
                    }
                }
            }
            if clock.is_empty() {
                clock.push((l("频率", "Clock"), "N/A".into(), Tone::Faint));
            }
            let v = &r.vulkan;
            let mut vk: Vec<(String, String, Tone)> = v
                .devices
                .iter()
                .map(|d| {
                    (
                        format!("{} {}", l("设备", "Device"), d.kind),
                        format!("{} · Vulkan {} · {} {}", d.name, d.api, l("驱动", "driver"), d.driver),
                        Tone::Accent,
                    )
                })
                .collect();
            if vk.is_empty() {
                vk.push((
                    "Vulkan".into(),
                    if v.note.is_empty() { "N/A".into() } else { format!("N/A · {}", v.note) },
                    Tone::Faint,
                ));
            } else if !v.instance.is_empty() {
                vk.push((l("加载器", "Loader"), v.instance.clone(), Tone::Plain));
            }
            let d = &r.display;
            let mut screen = vec![(
                l("分辨率", "Resolution"),
                format!("{}×{} @ {} Hz", d.width, d.height, d.refresh_hz),
                Tone::Accent,
            )];
            for c in &d.connectors {
                screen.push((c.name.clone(), format!("{} · {}", na(&c.status), na(&c.modes.join(" "))), Tone::Plain));
            }
            if let Some(b) = &d.backlight {
                screen.push((
                    l("背光", "Backlight"),
                    format!(
                        "{} / {}",
                        b.brightness.map(|v| v.to_string()).unwrap_or_else(|| "N/A".into()),
                        b.max.map(|v| v.to_string()).unwrap_or_else(|| "N/A".into())
                    ),
                    Tone::Plain,
                ));
            }
            vec![
                sec("OpenGL ES".into(), gl),
                sec(l("频率", "Clocks"), clock),
                sec("Vulkan".into(), vk),
                sec(l("屏幕", "Screen"), screen),
            ]
        }
        _ => {
            let p = &r.peripherals;
            let mut storage = Vec::new();
            for s in &p.storage {
                let size = if s.size_mib >= 10_240 {
                    format!("{:.1} GB", s.size_mib as f64 / 1024.0)
                } else {
                    format!("{} MiB", s.size_mib)
                };
                let removable =
                    if s.removable { format!(" · {}", l("可移除", "removable")) } else { String::new() };
                storage.push((
                    format!("{} {}", s.kind, s.device),
                    format!("{size}{removable} · {} · {} {}", na(&s.name), l("厂商", "maker"), na(&s.manufacturer_id)),
                    Tone::Accent,
                ));
                for m in &s.mounts {
                    let free = match (m.total_mib, m.free_mib) {
                        (Some(t), Some(f)) => match lang {
                            Lang::Zh => format!("剩余 {f} / {t} MiB"),
                            Lang::En => format!("{f} of {t} MiB free"),
                        },
                        _ => "N/A".into(),
                    };
                    storage.push((format!("  {}", m.path), format!("{} · {free}", m.fs), Tone::Plain));
                }
            }
            if storage.is_empty() {
                storage.push((l("存储", "Storage"), "N/A".into(), Tone::Faint));
            }
            let mut power = Vec::new();
            for s in &p.power {
                let mut parts = Vec::new();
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
                    parts.push(format!("{} {d} mAh", l("设计", "design")));
                }
                if let Some(on) = s.online {
                    parts.push(if on { l("已连接", "connected") } else { l("未连接", "not connected") });
                }
                let tone = if s.kind == "Battery" { Tone::Good } else { Tone::Plain };
                let kind = match s.kind.as_str() {
                    "Battery" => l("电池", "Battery"),
                    "Mains" => l("充电器", "Charger"),
                    other => other.to_string(),
                };
                let label = if s.name.eq_ignore_ascii_case(&s.kind) { kind } else { format!("{kind} {}", s.name) };
                power.push((label, na(&parts.join(" · ")), tone));
            }
            if power.is_empty() {
                power.push((l("电源", "Power"), "N/A".into(), Tone::Faint));
            }
            let mut other: Vec<(String, String, Tone)> =
                p.audio.iter().map(|a| (l("声卡", "Sound"), a.clone(), Tone::Plain)).collect();
            for c in &p.chips {
                other.push((
                    format!("{} {}", c.bus.to_uppercase(), c.id),
                    c.chip.clone().unwrap_or_else(|| na(&c.product)),
                    if c.chip.is_some() { Tone::Accent } else { Tone::Plain },
                ));
            }
            for n in &p.network {
                other.push((
                    format!("{} {}", l("网卡", "Network"), n.name),
                    format!("{} · {}", n.kind, na(&n.driver)),
                    Tone::Plain,
                ));
            }
            if !p.bluetooth.is_empty() {
                other.push((l("蓝牙", "Bluetooth"), p.bluetooth.join(", "), Tone::Plain));
            }
            other.push((
                l("隐私", "Privacy"),
                l(
                    "不读取 MAC、IP、Wi-Fi 名称、序列号和存储卡 ID",
                    "No MAC or IP addresses, Wi-Fi names, serial numbers or card IDs are read",
                ),
                Tone::Faint,
            ));
            vec![
                sec(l("存储", "Storage"), storage),
                sec(l("电源", "Power"), power),
                sec(l("声音、无线与 USB", "Sound, wireless and USB"), other),
            ]
        }
    }
}

pub fn draw(app: &App, p: &mut Painter, c: &Controls) {
    let (w, h) = (p.w, p.h);
    let lang = app.lang;
    p.gradient_v(0.0, 0.0, w, h, BG2, BG);
    let grid = alpha(LINE, 0.28);
    let mut x = 0.0;
    while x < w {
        p.rect(x, 0.0, 1.0, h, 0.0, grid);
        x += 60.0;
    }
    let mut y = 0.0;
    while y < h {
        p.rect(0.0, y, w, 1.0, 0.0, grid);
        y += 60.0;
    }

    // Header.
    p.rect(M, 30.0, 8.0, 36.0, 3.0, CYAN);
    let tw = p.text(lang.pick("硬件检测", "HW Info"), M + 22.0, 24.0, 36.0, Weight::Display, TEXT);
    p.text(lang.pick("HW INFO", "硬件检测"), M + 38.0 + tw, 40.0, 17.0, Weight::Bold, CYAN);
    let board = p.fit(&app.report.board(), (w * 0.42).min(520.0), 18.0, Weight::Regular);
    let bw = p.measure(&board, 18.0, Weight::Regular) + 30.0;
    p.rect(w - M - bw, 28.0, bw, 38.0, 19.0, PANEL);
    p.outline(w - M - bw, 28.0, bw, 38.0, 19.0, 1.5, LINE);
    p.text_mid(&board, w - M - bw + 15.0, 47.0, 18.0, Weight::Regular, MUTED);

    // Tabs, with the shoulder buttons that switch them at both ends.
    let ty = 104.0;
    let l1 = keycap(p, M, ty + 20.0, c.label(Button::L1));
    let r1w = (p.measure(c.label(Button::R1), 16.0, Weight::Bold) + 18.0).max(32.0);
    keycap(p, w - M - r1w, ty + 20.0, c.label(Button::R1));
    let (x0, x1) = (M + l1 + 14.0, w - M - r1w - 14.0);
    let tab_w = (x1 - x0) / TABS as f32;
    for t in 0..TABS {
        let x = x0 + t as f32 * tab_w;
        let name = tab_name(lang, t);
        let active = t == app.tab;
        if active {
            p.rect(x + 3.0, ty, tab_w - 6.0, 40.0, 20.0, CYAN);
        } else {
            p.rect(x + 3.0, ty, tab_w - 6.0, 40.0, 20.0, PANEL);
        }
        let name = p.fit(name, tab_w - 20.0, 18.0, Weight::Bold);
        p.text_center(&name, x + tab_w / 2.0, ty + 20.0, 18.0, Weight::Bold, if active { INK } else { MUTED });
    }

    p.opacity = ease(((app.now - app.since) / 0.2) as f32);
    let bottom = h - 88.0;
    if app.tab == CONTROLS_TAB {
        app.max_scroll.set(0.0);
        controls(app, p, c, TOP, bottom);
    } else {
        p.push_clip(rayui::geom::Rect { x: 0.0, y: TOP - 4.0, w, h: bottom - TOP + 8.0 });
        let height = page(app, p, TOP - app.scroll[app.tab], bottom);
        p.pop_clip();
        let view = bottom - TOP;
        app.max_scroll.set((height - view).max(0.0));
        if height > view {
            let track = bottom - TOP;
            let thumb = (track * view / height).max(40.0);
            let at = (app.scroll[app.tab] / (height - view)).clamp(0.0, 1.0) * (track - thumb);
            p.rect(w - M + 16.0, TOP, 4.0, track, 2.0, alpha(LINE, 0.8));
            p.rect(w - M + 16.0, TOP + at, 4.0, thumb, 2.0, CYAN);
        }
    }
    p.opacity = 1.0;

    if let Some(t) = &app.toast {
        let text = p.fit(&t.text, w - 4.0 * M, 18.0, Weight::Bold);
        let tw = p.measure(&text, 18.0, Weight::Bold) + 40.0;
        let (x, y) = ((w - tw) / 2.0, h - 132.0);
        p.shadow(x, y, tw, 44.0, 22.0, 12.0, 0.6);
        p.rect(x, y, tw, 44.0, 22.0, if t.error { CORAL } else { LIME });
        p.text_center(&text, w / 2.0, y + 22.0, 18.0, Weight::Bold, INK);
    }

    // Footer.
    let fy = h - 38.0;
    p.rect(M, h - 72.0, w - 2.0 * M, 1.5, 0.0, LINE);
    let mut hints: Vec<(String, String)> = Vec::new();
    if app.testing {
        hints.push((c.label(Button::Start).into(), lang.pick("长按退出按键测试", "Hold to leave the test").into()));
    } else {
        hints.push(("L1/R1".into(), lang.pick("切换", "Pages").into()));
        if app.tab == CONTROLS_TAB {
            hints.push((c.label(Button::A).into(), lang.pick("按键测试", "Test buttons").into()));
            hints.push((c.label(Button::Y).into(), lang.pick("震动", "Rumble").into()));
        } else {
            hints.push(("↑↓".into(), lang.pick("滚动", "Scroll").into()));
        }
        hints.push((c.label(Button::X).into(), lang.pick("导出报告", "Export").into()));
        hints.push((c.label(Button::B).into(), lang.pick("退出", "Quit").into()));
    }
    let mut x = M;
    for (key, label) in &hints {
        x += keycap(p, x, fy, key) + 10.0;
        x += p.text_mid(label, x, fy, 19.0, Weight::Regular, MUTED) + 26.0;
    }
}

fn keycap(p: &mut Painter, x: f32, cy: f32, key: &str) -> f32 {
    let w = (p.measure(key, 16.0, Weight::Bold) + 18.0).max(32.0);
    p.rect(x, cy - 15.0, w, 30.0, 7.0, PANEL_HI);
    p.outline(x, cy - 15.0, w, 30.0, 7.0, 1.5, LINE_HI);
    p.text_center(key, x + w / 2.0, cy, 16.0, Weight::Bold, TEXT);
    w
}

/// Draws the page's sections from `y` and returns their total height.
fn page(app: &App, p: &mut Painter, y0: f32, bottom: f32) -> f32 {
    let w = p.w;
    let label_w = if app.lang == Lang::Zh { 150.0 } else { 170.0 };
    let value_w = w - 2.0 * M - label_w - 56.0;
    let mut y = y0;
    for s in sections(app) {
        p.text(&s.title, M, y, 19.0, Weight::Bold, CYAN);
        y += 32.0;
        let top = y;
        let mut lines_all = Vec::new();
        for (label, value, tone) in &s.rows {
            let lines = p.wrap(value, value_w, 18.0, Weight::Regular);
            lines_all.push((label.clone(), lines, *tone));
        }
        let height: f32 =
            lines_all.iter().map(|(_, lines, _)| 16.0 + 26.0 * lines.len().max(1) as f32).sum::<f32>() + 8.0;
        if top + height > TOP - 40.0 && top < bottom + 40.0 {
            p.rect(M, top, w - 2.0 * M, height, 14.0, PANEL);
            p.outline(M, top, w - 2.0 * M, height, 14.0, 1.5, LINE);
        }
        let mut ry = top + 4.0;
        for (k, (label, lines, tone)) in lines_all.iter().enumerate() {
            let rh = 16.0 + 26.0 * lines.len().max(1) as f32;
            if ry + rh > TOP - 40.0 && ry < bottom + 40.0 {
                if k > 0 {
                    p.rect(M + 20.0, ry, w - 2.0 * M - 40.0, 1.0, 0.0, alpha(LINE, 0.7));
                }
                let label = p.fit(label, label_w - 8.0, 17.0, Weight::Regular);
                p.text(&label, M + 22.0, ry + 10.0, 17.0, Weight::Regular, MUTED);
                for (n, line) in lines.iter().enumerate() {
                    p.text(line, M + 22.0 + label_w, ry + 9.0 + n as f32 * 26.0, 18.0, Weight::Regular, tone.color());
                }
            }
            ry += rh;
        }
        y = top + height + 22.0;
    }
    y - y0
}

/// The live picture of the controls.
fn controls(app: &App, p: &mut Painter, c: &Controls, top: f32, bottom: f32) {
    let lang = app.lang;
    let w = p.w;
    let f = &c.last;
    let lw = ((w - 3.0 * M) * 0.62).min(620.0);
    let (x0, y0, ch) = (M, top, bottom - top);
    p.rect(x0, y0, lw, ch, 18.0, PANEL);
    p.outline(x0, y0, lw, ch, 18.0, 1.5, if app.testing { CYAN } else { LINE });
    let lit = |b: Button| c.down(b);
    let key = |p: &mut Painter, x: f32, y: f32, kw: f32, kh: f32, r: f32, label: &str, on: bool| {
        p.rect(x, y, kw, kh, r, if on { CYAN } else { PANEL_HI });
        p.outline(x, y, kw, kh, r, 1.5, if on { CYAN } else { LINE_HI });
        p.text_center(label, x + kw / 2.0, y + kh / 2.0, 16.0, Weight::Bold, if on { INK } else { MUTED });
    };
    // Shoulders.
    let sw = 92.0;
    key(p, x0 + 24.0, y0 + 18.0, sw, 30.0, 10.0, "L2", lit(Button::L2));
    key(p, x0 + 24.0 + sw + 10.0, y0 + 18.0, sw, 30.0, 10.0, "L1", lit(Button::L1));
    key(p, x0 + lw - 24.0 - 2.0 * sw - 10.0, y0 + 18.0, sw, 30.0, 10.0, "R1", lit(Button::R1));
    key(p, x0 + lw - 24.0 - sw, y0 + 18.0, sw, 30.0, 10.0, "R2", lit(Button::R2));
    // D-pad.
    let (dx, dy, d) = (x0 + lw * 0.2, y0 + ch * 0.33, 34.0);
    key(p, dx - d / 2.0, dy - d * 1.5, d, d, 6.0, "▲", lit(Button::Up));
    key(p, dx - d / 2.0, dy + d * 0.5, d, d, 6.0, "▼", lit(Button::Down));
    key(p, dx - d * 1.5, dy - d / 2.0, d, d, 6.0, "◀", lit(Button::Left));
    key(p, dx + d * 0.5, dy - d / 2.0, d, d, 6.0, "▶", lit(Button::Right));
    // Face buttons: X north, Y west, A east, B south.
    let (fx, fy, r) = (x0 + lw * 0.8, y0 + ch * 0.33, 20.0);
    for (b, ox, oy, label) in [
        (Button::X, 0.0, -1.0, "X"),
        (Button::Y, -1.0, 0.0, "Y"),
        (Button::A, 1.0, 0.0, "A"),
        (Button::B, 0.0, 1.0, "B"),
    ] {
        let (cx, cy) = (fx + ox * 40.0, fy + oy * 40.0);
        let on = lit(b);
        p.circle(cx, cy, r, if on { CYAN } else { PANEL_HI });
        p.ring(cx, cy, r - 1.5, r, 0.0, 360.0, if on { CYAN } else { LINE_HI });
        p.text_center(label, cx, cy, 18.0, Weight::Bold, if on { INK } else { TEXT });
    }
    // Select and Start, with a ring that fills while START is held in the test.
    let (mx, my) = (x0 + lw / 2.0, y0 + ch * 0.5);
    key(p, mx - 92.0, my - 14.0, 82.0, 28.0, 14.0, "SELECT", lit(Button::Select));
    key(p, mx + 10.0, my - 14.0, 82.0, 28.0, 14.0, "START", lit(Button::Start));
    if app.testing && app.exit_hold > 0.0 {
        p.ring(mx + 51.0, my, 46.0, 50.0, -90.0, -90.0 + 360.0 * (app.exit_hold / EXIT_HOLD).min(1.0), AMBER);
    }
    // Sticks.
    for (k, (stick, button, label)) in [(0usize, Button::L3, "L3"), (1, Button::R3, "R3")].into_iter().enumerate() {
        let cx = x0 + lw * if k == 0 { 0.3 } else { 0.7 };
        let cy = y0 + ch * 0.8;
        let rr = 44.0;
        let on = lit(button);
        p.circle(cx, cy, rr, if on { alpha(CYAN, 0.25) } else { BG });
        p.ring(cx, cy, rr - 2.0, rr, 0.0, 360.0, if on { CYAN } else { LINE_HI });
        p.rect(cx - rr, cy, 2.0 * rr, 1.0, 0.0, alpha(LINE_HI, 0.8));
        p.rect(cx, cy - rr, 1.0, 2.0 * rr, 0.0, alpha(LINE_HI, 0.8));
        let (sx, sy) = f.mapped.raw[stick];
        p.circle(cx + sx.clamp(-1.0, 1.0) * (rr - 8.0), cy + sy.clamp(-1.0, 1.0) * (rr - 8.0), 9.0, LIME);
        p.text_center(&format!("{label}  X {sx:+.2}  Y {sy:+.2}"), cx, cy + rr + 18.0, 15.0, Weight::Regular, MUTED);
    }
    // Triggers as analog bars, when the controller has them.
    for (k, label) in ["L2", "R2"].into_iter().enumerate() {
        let t = f.mapped.triggers[k];
        let bx = x0 + 24.0 + k as f32 * (lw - 48.0 - 92.0);
        p.rect(bx, y0 + 56.0, 92.0, 6.0, 3.0, alpha(LINE, 0.9));
        if t > 0.0 {
            p.rect(bx, y0 + 56.0, 92.0 * t.min(1.0), 6.0, 3.0, LIME);
        }
        let _ = label;
    }
    // Keys that are not Gizlet buttons.
    let extras = [
        ("VOL+", f.extras.held[0] || f.extras.system[0]),
        ("VOL−", f.extras.held[1] || f.extras.system[1]),
        ("POWER", f.extras.held[2] || f.extras.system[2]),
        ("FN", f.guide),
    ];
    let ew = 80.0;
    let ex0 = x0 + (lw - 4.0 * ew - 30.0) / 2.0;
    for (k, (label, on)) in extras.into_iter().enumerate() {
        key(p, ex0 + k as f32 * (ew + 10.0), y0 + ch * 0.6, ew, 26.0, 13.0, label, on);
    }

    // What the system reports about the controls.
    let x1 = x0 + lw + M;
    let w1 = w - x1 - M;
    p.rect(x1, y0, w1, ch, 18.0, PANEL);
    p.outline(x1, y0, w1, ch, 18.0, 1.5, LINE);
    let mut y = y0 + 20.0;
    if app.testing {
        p.text(lang.pick("按键测试中", "Testing buttons"), x1 + 22.0, y, 24.0, Weight::Bold, CYAN);
        y += 40.0;
        for line in p.wrap(
            lang.pick(
                "所有按键都只亮灯，不会执行操作。长按 START 1.5 秒退出。",
                "Every button only lights up here. Hold START for 1.5 s to leave.",
            ),
            w1 - 44.0,
            17.0,
            Weight::Regular,
        ) {
            p.text(&line, x1 + 22.0, y, 17.0, Weight::Regular, MUTED);
            y += 26.0;
        }
        y += 14.0;
    } else {
        for line in p.wrap(
            lang.pick(
                "按 A 进入按键测试：所有按键都只亮灯。",
                "Press A to test every button without leaving the page.",
            ),
            w1 - 44.0,
            17.0,
            Weight::Regular,
        ) {
            p.text(&line, x1 + 22.0, y, 17.0, Weight::Regular, MUTED);
            y += 26.0;
        }
        y += 14.0;
    }
    let rumble = match app.can_rumble {
        Some(true) => lang.pick("有震动马达", "Rumble motor found"),
        Some(false) => lang.pick("没有找到震动马达", "No rumble motor found"),
        None => "",
    };
    if !rumble.is_empty() {
        p.text(rumble, x1 + 22.0, y, 18.0, Weight::Bold, if app.can_rumble == Some(true) { LIME } else { FAINT });
        y += 38.0;
    }
    p.text(lang.pick("输入设备", "Input devices"), x1 + 22.0, y, 18.0, Weight::Bold, CYAN);
    y += 32.0;
    let devices = &app.report.peripherals.inputs;
    if devices.is_empty() && f.controllers.is_empty() {
        p.text("N/A", x1 + 22.0, y, 17.0, Weight::Regular, FAINT);
    }
    for d in devices.iter().take(6) {
        let line = p.fit(&format!("{} · {}", d.name, d.vid_pid), w1 - 44.0, 16.0, Weight::Regular);
        p.text(&line, x1 + 22.0, y, 16.0, Weight::Regular, TEXT);
        y += 26.0;
        if y > bottom - 40.0 {
            break;
        }
    }
    for name in f.controllers.iter().take(3) {
        if y > bottom - 40.0 {
            break;
        }
        let line = p.fit(name, w1 - 44.0, 16.0, Weight::Regular);
        p.text(&line, x1 + 22.0, y, 16.0, Weight::Regular, LIME);
        y += 26.0;
    }
}
