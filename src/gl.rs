//! The OpenGL strings and limits of the context raylib made.

use std::ffi::CStr;

pub const VENDOR: u32 = 0x1F00;
pub const RENDERER: u32 = 0x1F01;
pub const VERSION: u32 = 0x1F02;
pub const EXTENSIONS: u32 = 0x1F03;
pub const SHADING_LANGUAGE_VERSION: u32 = 0x8B8C;
pub const MAX_TEXTURE_SIZE: u32 = 0x0D33;
pub const MAX_SAMPLES: u32 = 0x8D57;

#[cfg(all(target_os = "linux", feature = "gizlet-os"))]
mod imp {
    //! Runtime 1's raylib loads libGLESv2; its entry points are found there,
    //! since the device libraries are not available when linking.
    use std::ffi::c_void;
    use std::sync::OnceLock;

    struct Api {
        get_string: unsafe extern "C" fn(u32) -> *const u8,
        get_integerv: unsafe extern "C" fn(u32, *mut i32),
    }

    fn api() -> Option<&'static Api> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        API.get_or_init(|| unsafe {
            let mut handle = libc::RTLD_DEFAULT;
            if libc::dlsym(handle, c"glGetString".as_ptr()).is_null() {
                handle = [c"libGLESv2.so.2", c"libGLESv2.so"]
                    .iter()
                    .map(|name| libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL))
                    .find(|h| !h.is_null())?;
            }
            let sym = |name: &std::ffi::CStr| {
                let p = libc::dlsym(handle, name.as_ptr());
                (!p.is_null()).then_some(p)
            };
            Some(Api {
                get_string: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(u32) -> *const u8>(sym(
                    c"glGetString",
                )?),
                get_integerv: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(u32, *mut i32)>(sym(
                    c"glGetIntegerv",
                )?),
            })
        })
        .as_ref()
    }

    pub unsafe fn get_string(name: u32) -> *const u8 {
        api().map_or(std::ptr::null(), |a| (a.get_string)(name))
    }
    pub unsafe fn get_integerv(name: u32, data: *mut i32) {
        if let Some(a) = api() {
            (a.get_integerv)(name, data)
        }
    }
}

#[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
mod imp {
    #[cfg_attr(windows, link(name = "opengl32"))]
    #[cfg_attr(all(target_os = "linux", not(feature = "gizlet-os")), link(name = "GL"))]
    unsafe extern "system" {
        #[link_name = "glGetString"]
        fn gl_get_string(name: u32) -> *const u8;
        #[link_name = "glGetIntegerv"]
        fn gl_get_integerv(name: u32, data: *mut i32);
    }

    pub unsafe fn get_string(name: u32) -> *const u8 {
        gl_get_string(name)
    }
    pub unsafe fn get_integerv(name: u32, data: *mut i32) {
        gl_get_integerv(name, data)
    }
}

pub fn string(name: u32) -> String {
    let p = unsafe { imp::get_string(name) };
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p.cast()) }.to_string_lossy().trim().to_string()
}

pub fn integer(name: u32) -> Option<i32> {
    let mut v = -1;
    unsafe { imp::get_integerv(name, &mut v) };
    (v > 0).then_some(v)
}

/// Software rasterizers that run on the CPU.
pub fn is_software(renderer: &str) -> bool {
    let r = renderer.to_lowercase();
    ["llvmpipe", "softpipe", "swiftshader", "software", "lavapipe", "swrast"].iter().any(|s| r.contains(s))
}
