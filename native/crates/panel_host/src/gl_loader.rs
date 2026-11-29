//! Resolve OpenGL entry points of the host's (Minecraft's) current context.
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A GetProcAddress function supplied by the host (for a context it created itself, e.g. through SDL), used
/// instead of looking one up in the system GL libraries. 0 when unset.
static HOST_GET_PROC: AtomicUsize = AtomicUsize::new(0);

pub fn set_host_get_proc(f: usize) {
    HOST_GET_PROC.store(f, Ordering::SeqCst);
}

pub struct GlLoader {
    libs: Vec<libloading::Library>,
    #[allow(clippy::type_complexity)]
    get_proc: Option<unsafe extern "C" fn(*const std::ffi::c_char) -> *const c_void>,
}

impl GlLoader {
    pub fn new() -> anyhow::Result<Self> {
        let mut libs = Vec::new();
        #[cfg(target_os = "macos")]
        let candidates: &[&str] = &["/System/Library/Frameworks/OpenGL.framework/OpenGL"];
        #[cfg(target_os = "linux")]
        let candidates: &[&str] = &["libGL.so.1", "libGL.so", "libEGL.so.1"];
        #[cfg(target_os = "windows")]
        let candidates: &[&str] = &["opengl32.dll"];
        for c in candidates {
            if let Ok(lib) = unsafe { libloading::Library::new(c) } {
                libs.push(lib);
            }
        }
        let host = HOST_GET_PROC.load(Ordering::SeqCst);
        if host != 0 {
            let f = unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*const std::ffi::c_char) -> *const c_void>(host) };
            return Ok(Self { libs, get_proc: Some(f) });
        }
        anyhow::ensure!(!libs.is_empty(), "no OpenGL library found");
        let mut get_proc = None;
        for name in [&b"glXGetProcAddressARB\0"[..], b"eglGetProcAddress\0", b"wglGetProcAddress\0"] {
            for lib in &libs {
                if let Ok(sym) = unsafe { lib.get::<unsafe extern "C" fn(*const std::ffi::c_char) -> *const c_void>(name) } {
                    get_proc = Some(*sym);
                    break;
                }
            }
            if get_proc.is_some() {
                break;
            }
        }
        Ok(Self { libs, get_proc })
    }

    pub fn load(&self, name: &str) -> *const c_void {
        let cname = std::ffi::CString::new(name).unwrap();
        if let Some(get_proc) = self.get_proc {
            let p = unsafe { get_proc(cname.as_ptr()) };
            // wglGetProcAddress returns small sentinel values for failure.
            if !p.is_null() && (p as usize) > 3 && (p as isize) != -1 {
                return p;
            }
        }
        for lib in &self.libs {
            if let Ok(sym) = unsafe { lib.get::<*const c_void>(cname.as_bytes_with_nul()) } {
                return *sym;
            }
        }
        std::ptr::null()
    }
}
