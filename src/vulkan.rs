//! Lists Vulkan devices through the system's loader (`libvulkan.so.1`).
//!
//! The probe runs in a child process, forked before the window or any thread
//! exists, so a driver that crashes or hangs while enumerating cannot take the
//! app down: the parent waits up to four seconds and reports what it got.

use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Device {
    pub name: String,
    /// `integrated`, `discrete`, `virtual`, `cpu` or `other`.
    pub kind: String,
    pub api: String,
    pub driver: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Vulkan {
    /// The loader's instance version, or empty when there is no loader.
    pub instance: String,
    pub devices: Vec<Device>,
    /// Why there is nothing to show.
    pub note: String,
}

#[cfg(any(target_os = "linux", test))]
fn version(v: u32) -> String {
    format!("{}.{}.{}", (v >> 22) & 0x7f, (v >> 12) & 0x3ff, v & 0xfff)
}

#[cfg(any(target_os = "linux", test))]
fn kind(t: u32) -> &'static str {
    match t {
        1 => "integrated",
        2 => "discrete",
        3 => "virtual",
        4 => "cpu",
        _ => "other",
    }
}

/// Parses the child's report: `instance=...` and `device=name|kind|api|driver` lines.
#[cfg(any(target_os = "linux", test))]
pub fn parse(text: &str) -> Vulkan {
    let mut out = Vulkan::default();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("instance=") {
            out.instance = v.to_string();
        } else if let Some(v) = line.strip_prefix("device=") {
            let f: Vec<&str> = v.split('|').collect();
            if f.len() == 4 {
                out.devices.push(Device {
                    name: f[0].into(),
                    kind: f[1].into(),
                    api: f[2].into(),
                    driver: f[3].into(),
                });
            }
        } else if let Some(v) = line.strip_prefix("note=") {
            out.note = v.to_string();
        }
    }
    out
}

#[cfg(target_os = "linux")]
pub fn probe() -> Vulkan {
    use std::io::Read;
    use std::os::fd::FromRawFd;
    let mut fds = [0; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Vulkan { note: "could not start the probe".into(), ..Vulkan::default() };
    }
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        return Vulkan { note: "could not start the probe".into(), ..Vulkan::default() };
    }
    if pid == 0 {
        unsafe {
            libc::close(fds[0]);
            let text = child::run();
            libc::write(fds[1], text.as_ptr().cast(), text.len());
            libc::_exit(0);
        }
    }
    unsafe { libc::close(fds[1]) };
    let mut file = unsafe { std::fs::File::from_raw_fd(fds[0]) };
    let mut pfd = libc::pollfd { fd: fds[0], events: libc::POLLIN, revents: 0 };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
    let mut text = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now()).as_millis() as i32;
        if left <= 0 || unsafe { libc::poll(&mut pfd, 1, left) } <= 0 {
            unsafe { libc::kill(pid, libc::SIGKILL) };
            break;
        }
        let mut buf = [0u8; 4096];
        match file.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => text.extend_from_slice(&buf[..n]),
        }
    }
    let mut status = 0;
    unsafe { libc::waitpid(pid, &mut status, 0) };
    let mut out = parse(&String::from_utf8_lossy(&text));
    if out.instance.is_empty() && out.note.is_empty() {
        out.note =
            if libc::WIFSIGNALED(status) { "the Vulkan driver crashed".into() } else { "the probe timed out".into() };
    }
    out
}

#[cfg(not(target_os = "linux"))]
pub fn probe() -> Vulkan {
    Vulkan { note: "only probed on Linux".into(), ..Vulkan::default() }
}

#[cfg(target_os = "linux")]
mod child {
    use super::{kind, version};
    use std::ffi::{c_char, c_void, CStr};

    type GetInstanceProcAddr = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;

    #[repr(C)]
    struct ApplicationInfo {
        s_type: u32,
        p_next: *const c_void,
        app_name: *const c_char,
        app_version: u32,
        engine_name: *const c_char,
        engine_version: u32,
        api_version: u32,
    }

    #[repr(C)]
    struct InstanceCreateInfo {
        s_type: u32,
        p_next: *const c_void,
        flags: u32,
        app: *const ApplicationInfo,
        layer_count: u32,
        layers: *const *const c_char,
        extension_count: u32,
        extensions: *const *const c_char,
    }

    /// Runs in the child: everything it learns as text.
    pub unsafe fn run() -> String {
        let lib = [c"libvulkan.so.1", c"libvulkan.so"]
            .iter()
            .map(|n| libc::dlopen(n.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL))
            .find(|h| !h.is_null());
        let Some(lib) = lib else { return "note=no Vulkan loader\n".into() };
        let gipa = libc::dlsym(lib, c"vkGetInstanceProcAddr".as_ptr());
        if gipa.is_null() {
            return "note=no Vulkan loader\n".into();
        }
        let gipa: GetInstanceProcAddr = std::mem::transmute(gipa);
        let mut out = String::new();
        let mut api = 1 << 22; // 1.0
        let ev = gipa(std::ptr::null_mut(), c"vkEnumerateInstanceVersion".as_ptr());
        if !ev.is_null() {
            let ev: unsafe extern "C" fn(*mut u32) -> i32 = std::mem::transmute(ev);
            let mut v = 0u32;
            if ev(&mut v) == 0 {
                api = v;
            }
        }
        out.push_str(&format!("instance={}\n", version(api)));
        let create = gipa(std::ptr::null_mut(), c"vkCreateInstance".as_ptr());
        if create.is_null() {
            out.push_str("note=no vkCreateInstance\n");
            return out;
        }
        let create: unsafe extern "C" fn(*const InstanceCreateInfo, *const c_void, *mut *mut c_void) -> i32 =
            std::mem::transmute(create);
        let app = ApplicationInfo {
            s_type: 0,
            p_next: std::ptr::null(),
            app_name: c"hw-info".as_ptr(),
            app_version: 1,
            engine_name: std::ptr::null(),
            engine_version: 0,
            api_version: if api >= (1 << 22 | 1 << 12) { 1 << 22 | 1 << 12 } else { 1 << 22 },
        };
        let info = InstanceCreateInfo {
            s_type: 1,
            p_next: std::ptr::null(),
            flags: 0,
            app: &app,
            layer_count: 0,
            layers: std::ptr::null(),
            extension_count: 0,
            extensions: std::ptr::null(),
        };
        let mut instance = std::ptr::null_mut();
        let r = create(&info, std::ptr::null(), &mut instance);
        if r != 0 || instance.is_null() {
            out.push_str(&format!("note=vkCreateInstance failed ({r})\n"));
            return out;
        }
        let enumerate = gipa(instance, c"vkEnumeratePhysicalDevices".as_ptr());
        let props = gipa(instance, c"vkGetPhysicalDeviceProperties".as_ptr());
        if !enumerate.is_null() && !props.is_null() {
            let enumerate: unsafe extern "C" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(enumerate);
            let props: unsafe extern "C" fn(*mut c_void, *mut c_void) = std::mem::transmute(props);
            let mut count = 0u32;
            enumerate(instance, &mut count, std::ptr::null_mut());
            let mut devices = vec![std::ptr::null_mut(); count.min(16) as usize];
            count = devices.len() as u32;
            if count > 0 && enumerate(instance, &mut count, devices.as_mut_ptr()) >= 0 {
                for &d in devices.iter().take(count as usize) {
                    // VkPhysicalDeviceProperties is 824 bytes; only the start is read.
                    let mut buf = [0u64; 128];
                    props(d, buf.as_mut_ptr().cast());
                    let bytes = std::slice::from_raw_parts(buf.as_ptr() as *const u8, 1024);
                    let word = |i: usize| u32::from_ne_bytes(bytes[i..i + 4].try_into().unwrap());
                    let name = CStr::from_bytes_until_nul(&bytes[20..276])
                        .map(|c| c.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    out.push_str(&format!(
                        "device={}|{}|{}|{}\n",
                        name.replace('|', "/"),
                        kind(word(16)),
                        version(word(0)),
                        version(word(4))
                    ));
                }
            }
        }
        let destroy = gipa(instance, c"vkDestroyInstance".as_ptr());
        if !destroy.is_null() {
            let destroy: unsafe extern "C" fn(*mut c_void, *const c_void) = std::mem::transmute(destroy);
            destroy(instance, std::ptr::null());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_childs_report() {
        let v = parse("instance=1.4.304\ndevice=Mali-G31 (Panfrost)|integrated|1.1.0|26.3.2\ndevice=llvmpipe (LLVM 19)|cpu|1.4.305|0.0.1\n");
        assert_eq!(v.instance, "1.4.304");
        assert_eq!(v.devices.len(), 2);
        assert_eq!(v.devices[1].kind, "cpu");
        assert_eq!(parse("note=no Vulkan loader\n").note, "no Vulkan loader");
        assert_eq!(version(1 << 22 | 3 << 12 | 290), "1.3.290");
    }
}
