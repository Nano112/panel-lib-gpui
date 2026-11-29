//! Offscreen target for hosts whose renderer has no OpenGL default framebuffer (Minecraft 26.3 on Vulkan): the overlay
//! is drawn into a texture-backed framebuffer of our own GL context and read back, and the host uploads the pixels.
use std::ffi::c_void;

const FRAMEBUFFER: u32 = 0x8D40;
const READ_FRAMEBUFFER: u32 = 0x8CA8;
const DRAW_FRAMEBUFFER: u32 = 0x8CA9;
const COLOR_ATTACHMENT0: u32 = 0x8CE0;
const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
const TEXTURE_2D: u32 = 0x0DE1;
const TEXTURE_MIN_FILTER: u32 = 0x2801;
const TEXTURE_MAG_FILTER: u32 = 0x2800;
const NEAREST: i32 = 0x2600;
const RGBA8: i32 = 0x8058;
const RGBA: u32 = 0x1908;
const UNSIGNED_BYTE: u32 = 0x1401;
const COLOR_BUFFER_BIT: u32 = 0x4000;
const PACK_ALIGNMENT: u32 = 0x0D05;
const SCISSOR_TEST: u32 = 0x0C11;

macro_rules! gl_fns {
    ($($field:ident: $name:literal fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        struct Fns { $($field: unsafe extern "system" fn($($arg),*) $(-> $ret)?,)* }
        impl Fns {
            fn load(loader: &mut dyn FnMut(&str) -> *const c_void) -> anyhow::Result<Self> {
                Ok(Self { $($field: {
                    let p = loader($name);
                    anyhow::ensure!(!p.is_null(), "missing GL function {}", $name);
                    unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn($($arg),*) $(-> $ret)?>(p) }
                },)* })
            }
        }
    };
}

gl_fns! {
    gen_framebuffers: "glGenFramebuffers" fn(i32, *mut u32);
    bind_framebuffer: "glBindFramebuffer" fn(u32, u32);
    framebuffer_texture_2d: "glFramebufferTexture2D" fn(u32, u32, u32, u32, i32);
    check_framebuffer_status: "glCheckFramebufferStatus" fn(u32) -> u32;
    gen_textures: "glGenTextures" fn(i32, *mut u32);
    delete_textures: "glDeleteTextures" fn(i32, *const u32);
    bind_texture: "glBindTexture" fn(u32, u32);
    tex_image_2d: "glTexImage2D" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
    tex_parameter_i: "glTexParameteri" fn(u32, u32, i32);
    viewport: "glViewport" fn(i32, i32, i32, i32);
    disable: "glDisable" fn(u32);
    clear_color: "glClearColor" fn(f32, f32, f32, f32);
    clear: "glClear" fn(u32);
    pixel_store_i: "glPixelStorei" fn(u32, i32);
    read_pixels: "glReadPixels" fn(i32, i32, i32, i32, u32, u32, *mut c_void);
}

pub struct Offscreen {
    f: Fns,
    fbo: u32,
    tex: u32,
    size: (i32, i32),
}

impl Offscreen {
    pub fn new(loader: &mut dyn FnMut(&str) -> *const c_void) -> anyhow::Result<Self> {
        let f = Fns::load(loader)?;
        let mut fbo = 0;
        unsafe { (f.gen_framebuffers)(1, &mut fbo) };
        Ok(Self { f, fbo, tex: 0, size: (0, 0) })
    }

    /// Bind a cleared, transparent w x h target as the draw framebuffer.
    pub fn begin(&mut self, w: i32, h: i32) -> anyhow::Result<()> {
        let f = &self.f;
        unsafe {
            if self.size != (w, h) {
                if self.tex != 0 {
                    (f.delete_textures)(1, &self.tex);
                }
                (f.gen_textures)(1, &mut self.tex);
                (f.bind_texture)(TEXTURE_2D, self.tex);
                (f.tex_image_2d)(TEXTURE_2D, 0, RGBA8, w, h, 0, RGBA, UNSIGNED_BYTE, std::ptr::null());
                (f.tex_parameter_i)(TEXTURE_2D, TEXTURE_MIN_FILTER, NEAREST);
                (f.tex_parameter_i)(TEXTURE_2D, TEXTURE_MAG_FILTER, NEAREST);
                (f.bind_texture)(TEXTURE_2D, 0);
                (f.bind_framebuffer)(FRAMEBUFFER, self.fbo);
                (f.framebuffer_texture_2d)(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, self.tex, 0);
                let status = (f.check_framebuffer_status)(FRAMEBUFFER);
                anyhow::ensure!(status == FRAMEBUFFER_COMPLETE, "offscreen framebuffer incomplete: {status:#x}");
                self.size = (w, h);
            }
            (f.bind_framebuffer)(FRAMEBUFFER, self.fbo);
            (f.viewport)(0, 0, w, h);
            (f.disable)(SCISSOR_TEST);
            (f.clear_color)(0., 0., 0., 0.);
            (f.clear)(COLOR_BUFFER_BIT);
        }
        Ok(())
    }

    /// Read the target back as RGBA8, premultiplied alpha, bottom row first.
    /// Leave our framebuffer without reading it.
    pub fn unbind(&mut self) {
        unsafe {
            (self.f.bind_framebuffer)(DRAW_FRAMEBUFFER, 0);
            (self.f.bind_framebuffer)(READ_FRAMEBUFFER, 0);
        }
    }

    pub fn read(&mut self, out: &mut [u8]) {
        let (w, h) = self.size;
        debug_assert!(out.len() >= (w * h * 4) as usize);
        unsafe {
            (self.f.bind_framebuffer)(READ_FRAMEBUFFER, self.fbo);
            (self.f.pixel_store_i)(PACK_ALIGNMENT, 1);
            (self.f.read_pixels)(0, 0, w, h, RGBA, UNSIGNED_BYTE, out.as_mut_ptr().cast());
            (self.f.bind_framebuffer)(DRAW_FRAMEBUFFER, 0);
            (self.f.bind_framebuffer)(READ_FRAMEBUFFER, 0);
        }
    }
}
