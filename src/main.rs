//! Gizlet HW Info · 硬件检测: the board, clocks, GPU driver, screen,
//! controls, storage, battery and wireless chips of a Gizlet OS handheld.
//!
//! ```text
//! hw-info                      the pages
//! hw-info --summary            prints the text report, no window
//! hw-info --export PATH.json   writes the JSON report and PATH.txt, no window
//! hw-info --version
//! ```
//!
//! Without the window the OpenGL details and the screen size are left out.
//! `HW_INFO_ROOT` reads `/proc` and `/sys` from a copy instead of `/` (the
//! tests and Store screenshots use `fixtures/r36max2`); `HW_INFO_CAPTURE=FILE.png`
//! with `HW_INFO_TAB` (0–4) or `HW_INFO_ART` (`cover`, `icon`) saves a picture
//! from a hidden window.

mod app;
mod gl;
mod input;
mod probe;
mod report;
mod text;
mod ui;
mod vulkan;

use raylib_sys::{self as ffi, ConfigFlags as F};
use rayui::paint::Painter;
use rayui::platform::fonts::Fonts;
use rayui::theme::Theme;
use report::{Graphics, Report};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const VERSION: &str = match option_env!("GIZLET_APP_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
const KMS: bool = cfg!(feature = "gizlet-os");

fn env_size(name: &str) -> Option<(i32, i32)> {
    let v = std::env::var(name).ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn main() {
    let root = std::env::var_os("HW_INFO_ROOT").map(PathBuf::from);
    let fixture = root.is_some();
    let root = root.unwrap_or_else(|| PathBuf::from("/"));
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The Vulkan probe forks, so it runs before any thread or window exists.
    let probe_vulkan = || {
        if fixture {
            vulkan::Vulkan { note: "not probed for a copy of /sys".into(), ..vulkan::Vulkan::default() }
        } else {
            vulkan::probe()
        }
    };
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            println!("hw-info {VERSION}");
            return;
        }
        Some("--help" | "-h") => {
            println!("usage: hw-info [--summary | --export PATH.json | --version]");
            return;
        }
        Some("--summary") => {
            print!("{}", Report::collect(&root, probe_vulkan()).text());
            return;
        }
        Some("--export") => {
            let Some(path) = args.get(1).map(PathBuf::from) else {
                eprintln!("usage: hw-info --export PATH.json");
                std::process::exit(2);
            };
            let r = Report::collect(&root, probe_vulkan());
            let json = serde_json::to_string_pretty(&r).unwrap_or_default() + "\n";
            let written =
                std::fs::write(&path, json).and_then(|_| std::fs::write(path.with_extension("txt"), r.text()));
            match written {
                Ok(()) => println!("{}", path.display()),
                Err(e) => {
                    eprintln!("hw-info: {}: {e}", path.display());
                    std::process::exit(1);
                }
            }
            return;
        }
        Some(other) => {
            eprintln!("hw-info: unknown argument {other}");
            std::process::exit(2);
        }
        None => {}
    }
    let vulkan = probe_vulkan();
    let mut report = Report::collect(&root, vulkan);

    let capture = std::env::var("HW_INFO_CAPTURE").ok();
    let art = std::env::var("HW_INFO_ART").ok();
    let asked = env_size("HW_INFO_WINDOW");
    let mut batch = unsafe {
        ffi::SetTraceLogLevel(if KMS { ffi::TraceLogLevel::LOG_INFO } else { ffi::TraceLogLevel::LOG_ERROR } as i32);
        let mut flags = F::FLAG_VSYNC_HINT as u32;
        if !KMS {
            flags |= F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
            if capture.is_some() {
                flags |= F::FLAG_WINDOW_HIDDEN as u32;
                #[cfg(target_os = "macos")]
                {
                    unsafe extern "C" {
                        fn glfwInitHint(hint: i32, value: i32);
                    }
                    // GLFW_COCOA_MENUBAR off: no Dock icon, never frontmost.
                    glfwInitHint(0x0005_1002, 0);
                }
            }
        }
        ffi::SetConfigFlags(flags);
        let (w, h) = if KMS { (0, 0) } else { asked.unwrap_or((960, 720)) };
        ffi::InitWindow(w, h, c"HW Info · 硬件检测".as_ptr());
        if !ffi::IsWindowReady() {
            eprintln!("hw-info: could not open the display; try --summary");
            std::process::exit(1);
        }
        if KMS {
            ffi::SetTraceLogLevel(ffi::TraceLogLevel::LOG_ERROR as i32);
        }
        let mut batch = Box::new(rayui::paint::load_render_batch(24, 4096));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
        if !KMS {
            ffi::SetWindowMinSize(480, 360);
        }
        batch
    };
    graphics(&mut report, &root, fixture);

    // Clocks, temperatures and the battery are read every second on a thread
    // of their own: some sensors block for tens of milliseconds.
    let live: Arc<Mutex<Option<probe::Live>>> = Arc::new(Mutex::new(Some(probe::live(&root))));
    {
        let weak = Arc::downgrade(&live);
        let root = root.clone();
        let _ = std::thread::Builder::new().name("live".into()).spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let next = probe::live(&root);
            let Some(cell) = weak.upgrade() else { break };
            if let Ok(mut slot) = cell.lock() {
                *slot = Some(next);
            };
        });
    }

    let now = unsafe { ffi::GetTime() };
    let mut app = app::App::new(report, now);
    if capture.is_some() {
        app.tab = std::env::var("HW_INFO_TAB").ok().and_then(|v| v.parse().ok()).unwrap_or(0).min(app::TABS - 1);
        app.since = -10.0;
    }
    let mut painter = Painter::new(Fonts::new([text::SEED]), Theme::default());
    let mut controls = input::Controls::new();
    let mut last = now;
    let mut frames = 0u32;
    loop {
        let now = unsafe { ffi::GetTime() };
        let dt = ((now - last) as f32).clamp(0.0, 0.1);
        last = now;
        frames += 1;
        controls.poll(dt, now);
        if capture.is_none() {
            app.update(&mut controls, now, dt);
        } else {
            app.now = now;
        }
        if let Some(l) = live.lock().ok().and_then(|mut slot| slot.take()) {
            app.report.refresh(&l);
            app.uptime_s = l.uptime_s;
            app.load = l.load;
        }
        painter.resize();
        painter.begin_frame();
        let shoot = capture.is_some() && frames >= 6;
        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(ui::BG);
            match art.as_deref() {
                Some(kind) if capture.is_some() => art::draw(&mut painter, kind == "icon", &app.report),
                _ => ui::draw(&app, &mut painter, &controls),
            }
            ffi::rlDrawRenderBatchActive();
            if let (true, Some(path)) = (shoot, &capture) {
                let image = ffi::LoadImageFromScreen();
                if image.format == ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32 && !image.data.is_null() {
                    let len = (image.width * image.height * 4) as usize;
                    let px = std::slice::from_raw_parts_mut(image.data as *mut u8, len);
                    px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
                }
                if let Ok(c) = std::ffi::CString::new(path.as_str()) {
                    ffi::ExportImage(image, c.as_ptr());
                }
                ffi::UnloadImage(image);
            }
            ffi::EndDrawing();
        }
        if shoot || app.quit || unsafe { ffi::WindowShouldClose() } {
            break;
        }
    }
    drop(painter);
    drop(controls);
    unsafe {
        ffi::rlSetRenderBatchActive(std::ptr::null_mut());
        ffi::rlUnloadRenderBatch(*batch.as_mut());
        ffi::CloseWindow();
    }
}

/// Fills in the OpenGL details and the screen, from the context raylib made
/// or, for a copy of `/sys`, from its `gl.json`.
fn graphics(report: &mut Report, root: &Path, fixture: bool) {
    if fixture {
        let json: serde_json::Value = std::fs::read_to_string(root.join("gl.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let s = |k: &str| json[k].as_str().unwrap_or_default().to_string();
        let n = |k: &str| json[k].as_i64().map(|v| v as i32);
        report.gpu = Graphics {
            vendor: s("vendor"),
            renderer: s("renderer"),
            version: s("version"),
            glsl: s("glsl"),
            etc2: s("version").starts_with("OpenGL ES 3"),
            astc: json["astc"].as_bool().unwrap_or(false),
            max_texture: n("max_texture"),
            max_samples: n("max_samples"),
            ..Graphics::default()
        };
        report.display.width = n("width").unwrap_or(0);
        report.display.height = n("height").unwrap_or(0);
        report.display.refresh_hz = n("refresh_hz").unwrap_or(0);
        return;
    }
    let version = gl::string(gl::VERSION);
    let extensions = gl::string(gl::EXTENSIONS);
    let renderer = gl::string(gl::RENDERER);
    report.gpu = Graphics {
        vendor: gl::string(gl::VENDOR),
        software: gl::is_software(&renderer),
        renderer,
        glsl: gl::string(gl::SHADING_LANGUAGE_VERSION),
        max_texture: gl::integer(gl::MAX_TEXTURE_SIZE),
        max_samples: gl::integer(gl::MAX_SAMPLES),
        extensions: extensions.split_whitespace().count(),
        etc2: version.starts_with("OpenGL ES 3")
            || extensions.contains("ETC2")
            || extensions.contains("ES3_compatibility"),
        astc: extensions.contains("texture_compression_astc"),
        version,
    };
    unsafe {
        let m = ffi::GetCurrentMonitor();
        report.display.width = ffi::GetMonitorWidth(m);
        report.display.height = ffi::GetMonitorHeight(m);
        report.display.refresh_hz = ffi::GetMonitorRefreshRate(m);
    }
}

/// Store art drawn by the app.
mod art {
    use crate::report::Report;
    use raylib_sys::Color;
    use rayui::paint::Painter;
    use rayui::platform::fonts::Weight;

    const fn rgb(hex: u32) -> Color {
        Color { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 255 }
    }

    const CYAN: Color = rgb(0x22d3ee);
    const PIN: Color = rgb(0x93a3b8);

    fn background(p: &mut Painter) {
        let (w, h) = (p.w, p.h);
        p.gradient_v(0.0, 0.0, w, h, rgb(0x14202c), rgb(0x0b0f14));
        let step = w.min(h) / 12.0;
        let mut x = 0.0;
        while x < w {
            p.rect(x, 0.0, 2.0, h, 0.0, Color { r: 38, g: 52, b: 71, a: 110 });
            x += step;
        }
        let mut y = 0.0;
        while y < h {
            p.rect(0.0, y, w, 2.0, 0.0, Color { r: 38, g: 52, b: 71, a: 110 });
            y += step;
        }
    }

    fn chip(p: &mut Painter, cx: f32, cy: f32, size: f32) {
        let s = size;
        for k in 0..5 {
            let t = (k as f32 + 0.5) / 5.0 * s - s / 2.0;
            for (dx, dy, pw, ph) in [
                (t - s * 0.035, -s / 2.0 - s * 0.16, s * 0.07, s * 0.16),
                (t - s * 0.035, s / 2.0, s * 0.07, s * 0.16),
                (-s / 2.0 - s * 0.16, t - s * 0.035, s * 0.16, s * 0.07),
                (s / 2.0, t - s * 0.035, s * 0.16, s * 0.07),
            ] {
                p.rect(cx + dx, cy + dy, pw, ph, s * 0.02, PIN);
            }
        }
        p.rect(cx - s / 2.0, cy - s / 2.0, s, s, s * 0.1, rgb(0x141c27));
        p.outline(cx - s / 2.0, cy - s / 2.0, s, s, s * 0.1, s * 0.03, rgb(0x3a4d66));
    }

    fn magnifier(p: &mut Painter, cx: f32, cy: f32, r: f32) {
        let a = std::f32::consts::FRAC_PI_4;
        p.line(
            cx + a.cos() * r * 0.9,
            cy + a.sin() * r * 0.9,
            cx + a.cos() * r * 1.9,
            cy + a.sin() * r * 1.9,
            r * 0.32,
            CYAN,
        );
        p.circle(cx, cy, r * 0.86, Color { r: 34, g: 211, b: 238, a: 46 });
        p.ring(cx, cy, r * 0.78, r, 0.0, 360.0, CYAN);
    }

    pub fn draw(p: &mut Painter, icon: bool, report: &Report) {
        background(p);
        let (w, h) = (p.w, p.h);
        if icon {
            let s = w.min(h);
            chip(p, w / 2.0 - s * 0.06, h / 2.0 - s * 0.06, s * 0.5);
            magnifier(p, w / 2.0 + s * 0.08, h / 2.0 + s * 0.02, s * 0.2);
            return;
        }
        // Cover: the name, and a chip with its facts around it like a pinout.
        let (cx, cy, s) = (w * 0.5, h * 0.6, h * 0.34);
        let g = &report.gpu;
        let facts = [
            report.system.soc.clone(),
            report.cpu.name.clone(),
            g.renderer.clone(),
            format!("{}×{}", report.display.width, report.display.height),
            report.peripherals.chips.iter().find_map(|c| c.chip.clone()).unwrap_or_default(),
            report.system.gizlet_os.as_ref().map(|v| format!("Gizlet OS v{v}")).unwrap_or_default(),
        ];
        for (k, fact) in facts.iter().filter(|f| !f.is_empty()).enumerate() {
            let right = k % 2 == 1;
            let row = (k / 2) as f32;
            let y = cy - s * 0.55 + row * s * 0.55;
            let x_edge = if right { cx + s * 0.75 } else { cx - s * 0.75 };
            let tw = p.measure(fact, 26.0, Weight::Bold) + 32.0;
            let x = if right { x_edge } else { x_edge - tw };
            p.line(
                if right { cx + s * 0.5 } else { cx - s * 0.5 },
                y + 22.0,
                x_edge,
                y + 22.0,
                3.0,
                Color { r: 34, g: 211, b: 238, a: 140 },
            );
            p.rect(x, y, tw, 44.0, 22.0, rgb(0x141c27));
            p.outline(x, y, tw, 44.0, 22.0, 2.0, CYAN);
            p.text_mid(fact, x + 16.0, y + 22.0, 26.0, Weight::Bold, rgb(0xe6edf6));
        }
        chip(p, cx, cy, s);
        magnifier(p, cx + s * 0.12, cy + s * 0.08, s * 0.24);
        let x = w * 0.06;
        p.rect(x, h * 0.09, 12.0, 96.0, 4.0, CYAN);
        let tw = p.text("硬件检测", x + 34.0, h * 0.075, 84.0, Weight::Display, rgb(0xe6edf6));
        p.text("HW INFO", x + 58.0 + tw, h * 0.075 + 40.0, 40.0, Weight::Bold, CYAN);
    }
}
