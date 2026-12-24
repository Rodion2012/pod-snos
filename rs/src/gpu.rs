//! Трассировка лучей на видеочипе (OpenGL ES 3.0): бывший gpu.c.
#![allow(non_upper_case_globals, static_mut_refs, clippy::missing_safety_doc)]
use crate::ffi::*;
use crate::render::{camera_basis, material_color};
use crate::screens::game_hud_stamp;
use crate::shaders::*;
use crate::types::*;
use core::ffi::c_void;
use core::ptr::{addr_of, addr_of_mut, null, null_mut};

type GLenum = u32;
type GLuint = u32;
type GLint = i32;
type GLsizei = i32;

extern "C" {
    // EGL (на iPhone контекст держит оболочка)
    #[cfg(not(target_os = "ios"))]
    fn eglGetDisplay(d: *mut c_void) -> *mut c_void;
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    fn eglGetPlatformDisplay(kind: u32, native: *mut c_void, attrs: *const isize) -> *mut c_void;
    #[cfg(not(target_os = "ios"))]
    fn eglInitialize(d: *mut c_void, a: *mut i32, b: *mut i32) -> u32;
    #[cfg(not(target_os = "ios"))]
    fn eglChooseConfig(d: *mut c_void, attrs: *const i32, cfg: *mut *mut c_void, size: i32, count: *mut i32) -> u32;
    #[cfg(not(target_os = "ios"))]
    fn eglGetConfigAttrib(d: *mut c_void, cfg: *mut c_void, attr: i32, v: *mut i32) -> u32;
    #[cfg(not(target_os = "ios"))]
    fn eglCreateContext(d: *mut c_void, cfg: *mut c_void, share: *mut c_void, attrs: *const i32) -> *mut c_void;
    #[cfg(not(target_os = "ios"))]
    fn eglCreateWindowSurface(d: *mut c_void, cfg: *mut c_void, win: *mut c_void, attrs: *const i32) -> *mut c_void;
    #[cfg(not(target_os = "ios"))]
    fn eglCreatePbufferSurface(d: *mut c_void, cfg: *mut c_void, attrs: *const i32) -> *mut c_void;
    #[cfg(not(target_os = "ios"))]
    fn eglMakeCurrent(d: *mut c_void, a: *mut c_void, b: *mut c_void, c: *mut c_void) -> u32;
    #[cfg(not(target_os = "ios"))]
    fn eglSwapBuffers(d: *mut c_void, s: *mut c_void) -> u32;
    #[cfg(not(target_os = "ios"))]
    fn eglDestroySurface(d: *mut c_void, s: *mut c_void) -> u32;
    #[cfg(not(target_os = "ios"))]
    fn eglDestroyContext(d: *mut c_void, c: *mut c_void) -> u32;
    #[cfg(not(target_os = "ios"))]
    fn eglQuerySurface(d: *mut c_void, s: *mut c_void, attr: i32, v: *mut i32) -> u32;
    #[cfg(not(target_os = "ios"))]
    fn eglGetError() -> i32;

    #[cfg(target_os = "ios")]
    fn ios_gl_create() -> i32;
    #[cfg(target_os = "ios")]
    fn ios_gl_destroy();
    #[cfg(target_os = "ios")]
    fn ios_gl_attach(layer: *mut c_void) -> bool;
    #[cfg(target_os = "ios")]
    fn ios_gl_detach();
    #[cfg(target_os = "ios")]
    fn ios_gl_size(w: *mut i32, h: *mut i32) -> bool;
    #[cfg(target_os = "ios")]
    fn ios_gl_fbo() -> u32;
    #[cfg(target_os = "ios")]
    fn ios_gl_present() -> bool;

    fn glGenTextures(n: GLsizei, t: *mut GLuint);
    fn glBindTexture(k: GLenum, t: GLuint);
    fn glActiveTexture(u: GLenum);
    fn glDeleteTextures(n: GLsizei, t: *const GLuint);
    fn glTexParameteri(k: GLenum, p: GLenum, v: GLint);
    fn glPixelStorei(p: GLenum, v: GLint);
    fn glTexStorage2D(k: GLenum, l: GLsizei, f: GLenum, w: GLsizei, h: GLsizei);
    fn glTexStorage3D(k: GLenum, l: GLsizei, f: GLenum, w: GLsizei, h: GLsizei, d: GLsizei);
    fn glTexSubImage2D(k: GLenum, l: GLint, x: GLint, y: GLint, w: GLsizei, h: GLsizei, f: GLenum, t: GLenum, p: *const c_void);
    fn glTexSubImage3D(k: GLenum, l: GLint, x: GLint, y: GLint, z: GLint, w: GLsizei, h: GLsizei, d: GLsizei, f: GLenum, t: GLenum, p: *const c_void);
    fn glGenFramebuffers(n: GLsizei, f: *mut GLuint);
    fn glBindFramebuffer(k: GLenum, f: GLuint);
    fn glDeleteFramebuffers(n: GLsizei, f: *const GLuint);
    fn glFramebufferTexture2D(k: GLenum, a: GLenum, t: GLenum, tex: GLuint, l: GLint);
    fn glCheckFramebufferStatus(k: GLenum) -> GLenum;
    fn glDrawBuffers(n: GLsizei, l: *const GLenum);
    fn glViewport(x: GLint, y: GLint, w: GLsizei, h: GLsizei);
    fn glCreateShader(k: GLenum) -> GLuint;
    fn glCreateProgram() -> GLuint;
    fn glShaderSource(s: GLuint, n: GLsizei, src: *const *const u8, len: *const GLint);
    fn glCompileShader(s: GLuint);
    fn glDeleteShader(s: GLuint);
    fn glGetShaderiv(s: GLuint, p: GLenum, v: *mut GLint);
    fn glGetShaderInfoLog(s: GLuint, n: GLsizei, len: *mut GLsizei, log: *mut u8);
    fn glAttachShader(p: GLuint, s: GLuint);
    fn glLinkProgram(p: GLuint);
    fn glUseProgram(p: GLuint);
    fn glGetProgramiv(p: GLuint, k: GLenum, v: *mut GLint);
    fn glGetProgramInfoLog(p: GLuint, n: GLsizei, len: *mut GLsizei, log: *mut u8);
    fn glGetUniformLocation(p: GLuint, name: *const u8) -> GLint;
    fn glUniform1i(l: GLint, v: GLint);
    fn glUniform1f(l: GLint, v: f32);
    fn glUniform2f(l: GLint, a: f32, b: f32);
    fn glUniform3f(l: GLint, a: f32, b: f32, c: f32);
    fn glUniform4fv(l: GLint, n: GLsizei, v: *const f32);
    fn glDrawArrays(m: GLenum, f: GLint, n: GLsizei);
    fn glDrawArraysInstanced(m: GLenum, f: GLint, n: GLsizei, c: GLsizei);
    fn glGenVertexArrays(n: GLsizei, a: *mut GLuint);
    fn glBindVertexArray(a: GLuint);
    fn glGenBuffers(n: GLsizei, b: *mut GLuint);
    fn glBindBuffer(k: GLenum, b: GLuint);
    fn glBufferData(k: GLenum, size: isize, data: *const c_void, usage: GLenum);
    fn glVertexAttribPointer(i: GLuint, n: GLint, k: GLenum, norm: u8, stride: GLsizei, p: *const c_void);
    fn glEnableVertexAttribArray(i: GLuint);
    fn glVertexAttribDivisor(i: GLuint, d: GLuint);
    fn glEnable(c: GLenum);
    fn glDisable(c: GLenum);
    fn glBlendFunc(a: GLenum, b: GLenum);
    fn glColorMask(r: u8, g: u8, b: u8, a: u8);
    fn glGetStringi(n: GLenum, i: GLuint) -> *const u8;
    fn glGetIntegerv(p: GLenum, v: *mut GLint);
    fn glReadPixels(x: GLint, y: GLint, w: GLsizei, h: GLsizei, f: GLenum, t: GLenum, p: *mut c_void);
    fn glGetError() -> GLenum;
    #[cfg(not(target_os = "android"))]
    fn printf(fmt: *const u8, ...) -> i32;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn getenv(name: *const u8) -> *const u8;
    fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32;
    fn memset(p: *mut u8, v: i32, n: usize) -> *mut u8;
}

macro_rules! cs { ($s:expr) => { concat!($s, "\0").as_ptr() }; }

const FOV: f32 = 0.72;
const BX: usize = SX / 4;
const BY: usize = SY / 4;
const BZ: usize = SZ / 4;
const SLOT: usize = 32;
const MAX_PARTICLES: usize = MAX_DEBRIS + MAX_SMOKE + 8;
const NEAR_LAMPS: usize = 32;
const SEG: usize = 128;

const P_SCENE: usize = 0;
const P_TEMPORAL: usize = 1;
const P_SMOOTH: usize = 2;
const P_COMPOSE: usize = 3;
const P_TAA: usize = 4;
const P_COPY: usize = 5;
const P_PARTICLE: usize = 6;
const P_DOWN: usize = 7;
const P_BLUR: usize = 8;
const P_FINAL: usize = 9;
const P_FIGURE: usize = 10;
const PROGRAMS: usize = 11;

#[derive(Clone, Copy)]
struct Target { tex: GLuint, fbo: GLuint, w: i32, h: i32 }
const NO_TARGET: Target = Target { tex: 0, fbo: 0, w: 0, h: 0 };

struct Gpu {
    display: *mut c_void,
    config: *mut c_void,
    context: *mut c_void,
    pbuffer: *mut c_void,
    surface: *mut c_void,
    program: [GLuint; PROGRAMS],
    vox: GLuint, occ: GLuint, hud: GLuint, atlas: GLuint, body_data: GLuint,
    atlas_version: [u32; MAX_BODIES],
    hud_w: i32, hud_h: i32,
    hud_stamp: u32,
    hud_old: *mut u8,
    rw: i32, rh: i32, height: i32,
    light_tex: GLuint, albedo_tex: GLuint, extra_tex: GLuint, scene_fbo: GLuint,
    acc_tex: [GLuint; 2], meta_tex: [GLuint; 2], acc_fbo: [GLuint; 2],
    smooth: [Target; 2], composed: Target, taa: [Target; 2], post: Target, glow: [Target; 2], wide: [Target; 2],
    particle_vao: GLuint, particle_vbo: GLuint,
    shadow: [u8; VOL], wet_shadow: [u8; VOL], occupied: [u8; BX * BY * BZ],
    have_shadow: bool, had_water: bool,
    wrap: [i32; 2],
    top: i32,
    which: i32, frame: i32,
    history: bool,
    prev_pos: [f32; 3], prev_f: [f32; 3], prev_r: [f32; 3], prev_u: [f32; 3], prev_jitter: [f32; 2], prev_k: f32,
    time: f32, exposure: f32, slow: f32,
    since_resize: i32,
}
static mut G: Gpu = unsafe { core::mem::zeroed() };

/// на компьютере: настоящее окно (стенд harness) вместо буфера в памяти; выставляет harness.c до gpu_init
#[no_mangle]
pub static mut gpu_windowed: bool = false;

#[inline(always)] fn fabsf(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7fff_ffff) }

// ---------- создание ----------
unsafe fn compile(kind: GLenum, source: &str) -> GLuint {
    let s = glCreateShader(kind);
    let p = source.as_ptr();
    glShaderSource(s, 1, &p, null());
    glCompileShader(s);
    let mut ok = 0;
    glGetShaderiv(s, 0x8B81, &mut ok);
    if ok == 0 {
        #[cfg(not(target_os = "android"))]
        {
            static mut LOG: [u8; 4000] = [0; 4000];
            glGetShaderInfoLog(s, 4000, null_mut(), addr_of_mut!(LOG) as *mut u8);
            printf(cs!("шейдер: %s\n"), addr_of!(LOG) as *const u8);
        }
        return 0;
    }
    s
}
unsafe fn link_program(vs: &str, fs: &str) -> GLuint {
    let v = compile(0x8B31, vs);
    let f = compile(0x8B30, fs);
    if v == 0 || f == 0 {
        return 0;
    }
    let p = glCreateProgram();
    glAttachShader(p, v);
    glAttachShader(p, f);
    glLinkProgram(p);
    let mut ok = 0;
    glGetProgramiv(p, 0x8B82, &mut ok);
    glDeleteShader(v);
    glDeleteShader(f);
    if ok == 0 {
        #[cfg(not(target_os = "android"))]
        {
            static mut LOG: [u8; 4000] = [0; 4000];
            glGetProgramInfoLog(p, 4000, null_mut(), addr_of_mut!(LOG) as *mut u8);
            printf(cs!("сборка: %s\n"), addr_of!(LOG) as *const u8);
        }
        return 0;
    }
    p
}
unsafe fn texture2d(format: GLenum, w: i32, h: i32, filter: GLenum) -> GLuint {
    let mut t = 0;
    glGenTextures(1, &mut t);
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x0DE1, t);
    glTexStorage2D(0x0DE1, 1, format, w, h);
    glTexParameteri(0x0DE1, 0x2801, filter as GLint);
    glTexParameteri(0x0DE1, 0x2800, filter as GLint);
    glTexParameteri(0x0DE1, 0x2802, 0x812F);
    glTexParameteri(0x0DE1, 0x2803, 0x812F);
    t
}
unsafe fn texture3d(w: i32, h: i32, d: i32) -> GLuint {
    let mut t = 0;
    glGenTextures(1, &mut t);
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x806F, t);
    glTexStorage3D(0x806F, 1, 0x8232, w, h, d); // R8UI
    glTexParameteri(0x806F, 0x2801, 0x2600);
    glTexParameteri(0x806F, 0x2800, 0x2600);
    t
}
unsafe fn framebuffer(tex: *const GLuint, n: usize) -> GLuint {
    let mut f = 0;
    glGenFramebuffers(1, &mut f);
    glBindFramebuffer(0x8D40, f);
    let mut list = [0u32; 4];
    for i in 0..n {
        list[i] = 0x8CE0 + i as u32;
        glFramebufferTexture2D(0x8D40, list[i], 0x0DE1, *tex.add(i), 0);
    }
    glDrawBuffers(n as i32, list.as_ptr());
    if glCheckFramebufferStatus(0x8D40) == 0x8CD5 { f } else { 0 }
}
unsafe fn target(t: *mut Target, w: i32, h: i32) -> bool {
    (*t).w = w;
    (*t).h = h;
    (*t).tex = texture2d(0x881A, w, h, 0x2601); // RGBA16F
    (*t).fbo = framebuffer(&(*t).tex, 1);
    (*t).fbo != 0
}
unsafe fn drop_target(t: *mut Target) {
    if (*t).tex != 0 {
        glDeleteTextures(1, &(*t).tex);
    }
    if (*t).fbo != 0 {
        glDeleteFramebuffers(1, &(*t).fbo);
    }
    *t = NO_TARGET;
}
unsafe fn drop_targets() {
    let tex = [G.light_tex, G.albedo_tex, G.extra_tex, G.acc_tex[0], G.acc_tex[1], G.meta_tex[0], G.meta_tex[1]];
    let fbo = [G.scene_fbo, G.acc_fbo[0], G.acc_fbo[1]];
    if G.rw != 0 {
        glDeleteTextures(7, tex.as_ptr());
        glDeleteFramebuffers(3, fbo.as_ptr());
    }
    let all: [*mut Target; 10] = [
        addr_of_mut!(G.smooth[0]), addr_of_mut!(G.smooth[1]), addr_of_mut!(G.composed), addr_of_mut!(G.taa[0]), addr_of_mut!(G.taa[1]),
        addr_of_mut!(G.post), addr_of_mut!(G.glow[0]), addr_of_mut!(G.glow[1]), addr_of_mut!(G.wide[0]), addr_of_mut!(G.wide[1]),
    ];
    for t in all {
        drop_target(t);
    }
    G.rw = 0;
    G.rh = 0;
}
unsafe fn make_targets(w: i32, h: i32) -> bool {
    drop_targets();
    G.rw = w;
    G.rh = h;
    G.light_tex = texture2d(0x881A, w, h, 0x2600);
    G.albedo_tex = texture2d(0x8058, w, h, 0x2600); // RGBA8
    G.extra_tex = texture2d(0x881A, w, h, 0x2600);
    let scene = [G.light_tex, G.albedo_tex, G.extra_tex];
    G.scene_fbo = framebuffer(scene.as_ptr(), 3);
    let mut ok = G.scene_fbo != 0;
    for i in 0..2 {
        G.acc_tex[i] = texture2d(0x881A, w, h, 0x2600);
        G.meta_tex[i] = texture2d(0x8058, w, h, 0x2600);
        let pair = [G.acc_tex[i], G.meta_tex[i]];
        G.acc_fbo[i] = framebuffer(pair.as_ptr(), 2);
        ok = ok && G.acc_fbo[i] != 0;
        ok = ok && target(addr_of_mut!(G.smooth[i]), w, h) && target(addr_of_mut!(G.taa[i]), w, h);
        ok = ok && target(addr_of_mut!(G.glow[i]), w / 4, h / 4) && target(addr_of_mut!(G.wide[i]), w / 12, h / 12);
    }
    ok = ok && target(addr_of_mut!(G.composed), w, h) && target(addr_of_mut!(G.post), w, h);
    G.history = false;
    ok
}

unsafe fn has_extension(want: &[u8]) -> bool {
    let mut n = 0;
    glGetIntegerv(0x821D, &mut n);
    for i in 0..n {
        let e = glGetStringi(0x1F03, i as u32);
        if e.is_null() {
            continue;
        }
        let mut k = 0;
        while k < want.len() && *e.add(k) == want[k] {
            k += 1;
        }
        if k == want.len() && *e.add(k) == 0 {
            return true;
        }
    }
    false
}

#[cfg(not(target_os = "ios"))]
unsafe fn create_context() -> i32 {
    #[cfg(target_os = "android")]
    let (display, types) = (eglGetDisplay(null_mut()), 0x4 | 0x1);
    #[cfg(not(target_os = "android"))]
    let (display, types) = if gpu_windowed {
        (eglGetDisplay(null_mut()), 0x4 | 0x1) // окно и буфер в памяти
    } else {
        (eglGetPlatformDisplay(0x31DD, null_mut(), null()), 0x1) // без окна
    };
    G.display = display;
    if G.display.is_null() || eglInitialize(G.display, null_mut(), null_mut()) == 0 {
        return 1;
    }
    let want = [0x3040, 0x40, 0x3033, types, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3038];
    let mut count = 0;
    if eglChooseConfig(G.display, want.as_ptr(), &mut G.config, 1, &mut count) == 0 || count < 1 {
        return 2;
    }
    let version = [0x3098, 3, 0x3038];
    G.context = eglCreateContext(G.display, G.config, null_mut(), version.as_ptr());
    if G.context.is_null() {
        return 3;
    }
    let size = [0x3057, 4, 0x3056, 4, 0x3038];
    G.pbuffer = eglCreatePbufferSurface(G.display, G.config, size.as_ptr());
    if G.pbuffer.is_null() || eglMakeCurrent(G.display, G.pbuffer, G.pbuffer, G.context) == 0 {
        return 4;
    }
    0
}
#[cfg(target_os = "ios")]
unsafe fn create_context() -> i32 {
    ios_gl_create()
}

#[no_mangle]
pub unsafe extern "C" fn gpu_init() -> i32 {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if !getenv(cs!("POD_NOGPU")).is_null() {
        return 10; // стенд без видеочипа: игра рисует на процессоре
    }
    memset(addr_of_mut!(G) as *mut u8, 0, core::mem::size_of::<Gpu>());
    let bad = create_context();
    if bad != 0 {
        gpu_shutdown();
        return bad;
    }
    if !has_extension(b"GL_EXT_color_buffer_float") && !has_extension(b"GL_EXT_color_buffer_half_float") {
        gpu_shutdown();
        return 5;
    }
    let sources: [[&str; 2]; PROGRAMS] = [
        [SCREEN_VS, SCENE_FS], [SCREEN_VS, TEMPORAL_FS], [SCREEN_VS, SMOOTH_FS], [SCREEN_VS, COMPOSE_FS], [SCREEN_VS, TAA_FS],
        [SCREEN_VS, COPY_FS], [PARTICLE_VS, PARTICLE_FS], [SCREEN_VS, DOWN_FS], [SCREEN_VS, BLUR_FS], [SCREEN_VS, FINAL_FS], [SCREEN_VS, FIGURE_FS],
    ];
    for i in 0..PROGRAMS {
        G.program[i] = link_program(sources[i][0], sources[i][1]);
        if G.program[i] == 0 {
            gpu_shutdown();
            return 10 + i as i32;
        }
    }
    glPixelStorei(0x0CF5, 1);
    let mut largest = 0;
    glGetIntegerv(0x8073, &mut largest); // MAX_3D_TEXTURE_SIZE
    if largest < SX as i32 {
        gpu_shutdown();
        return 9;
    }
    G.vox = texture3d(SX as i32, SZ as i32, SY as i32);
    G.occ = texture3d(BX as i32, BZ as i32, BY as i32);
    G.atlas = texture3d(SLOT as i32 * 4, SLOT as i32 * 4, SLOT as i32 * 4);
    G.body_data = texture2d(0x8814, 6, MAX_BODIES as i32, 0x2600); // RGBA32F
    glGenVertexArrays(1, &mut G.particle_vao);
    glBindVertexArray(G.particle_vao);
    glGenBuffers(1, &mut G.particle_vbo);
    glBindBuffer(0x8892, G.particle_vbo);
    for i in 0..3u32 {
        glEnableVertexAttribArray(i);
        glVertexAttribPointer(i, if i == 2 { 1 } else { 4 }, 0x1406, 0, 9 * 4, (i as usize * 4 * 4) as *const c_void);
        glVertexAttribDivisor(i, 1);
    }
    glBindVertexArray(0);
    if !make_targets(64, 64) {
        gpu_shutdown();
        return 6;
    }
    if glGetError() != 0 {
        gpu_shutdown();
        return 7;
    }
    G.height = 432;
    G.exposure = 1.0;
    G.slow = 0.028;
    0
}

#[no_mangle]
pub unsafe extern "C" fn gpu_shutdown() {
    #[cfg(target_os = "ios")]
    ios_gl_destroy();
    #[cfg(not(target_os = "ios"))]
    if !G.display.is_null() {
        eglMakeCurrent(G.display, null_mut(), null_mut(), null_mut());
        if !G.surface.is_null() {
            eglDestroySurface(G.display, G.surface);
        }
        if !G.pbuffer.is_null() {
            eglDestroySurface(G.display, G.pbuffer);
        }
        if !G.context.is_null() {
            eglDestroyContext(G.display, G.context);
        }
    }
    free(G.hud_old);
    memset(addr_of_mut!(G) as *mut u8, 0, core::mem::size_of::<Gpu>());
}

#[no_mangle]
pub unsafe extern "C" fn gpu_visual() -> i32 {
    #[cfg(target_os = "ios")]
    {
        0
    }
    #[cfg(not(target_os = "ios"))]
    {
        let mut format = 0;
        eglGetConfigAttrib(G.display, G.config, 0x302E, &mut format);
        format
    }
}

#[no_mangle]
pub unsafe extern "C" fn gpu_attach(window: *mut c_void) -> bool {
    #[cfg(target_os = "ios")]
    {
        if !ios_gl_attach(window) {
            return false;
        }
        G.surface = 1 as *mut c_void;
        G.history = false;
        true
    }
    #[cfg(not(target_os = "ios"))]
    {
        G.surface = eglCreateWindowSurface(G.display, G.config, window, null());
        if G.surface.is_null() {
            return false;
        }
        if eglMakeCurrent(G.display, G.surface, G.surface, G.context) == 0 {
            eglDestroySurface(G.display, G.surface);
            G.surface = null_mut();
            eglMakeCurrent(G.display, G.pbuffer, G.pbuffer, G.context);
            return false;
        }
        G.history = false;
        true
    }
}
#[no_mangle]
pub unsafe extern "C" fn gpu_detach() {
    #[cfg(target_os = "ios")]
    {
        ios_gl_detach();
        G.surface = null_mut();
    }
    #[cfg(not(target_os = "ios"))]
    {
        if G.surface.is_null() {
            return;
        }
        eglMakeCurrent(G.display, G.pbuffer, G.pbuffer, G.context);
        eglDestroySurface(G.display, G.surface);
        G.surface = null_mut();
    }
}
#[no_mangle]
pub unsafe extern "C" fn gpu_size(w: *mut i32, h: *mut i32) -> bool {
    #[cfg(target_os = "ios")]
    {
        !G.surface.is_null() && ios_gl_size(w, h)
    }
    #[cfg(not(target_os = "ios"))]
    {
        let mut a = 0;
        let mut b = 0;
        if G.surface.is_null() || eglQuerySurface(G.display, G.surface, 0x3057, &mut a) == 0 || eglQuerySurface(G.display, G.surface, 0x3056, &mut b) == 0 {
            return false;
        }
        *w = a;
        *h = b;
        a > 0 && b > 0
    }
}

// ---------- мир ----------
#[inline(always)]
unsafe fn get_voxel(w: *const World, x: i32, y: i32, z: i32) -> u8 {
    if inside(x, y, z) { (*w).v[idx(x, y, z)] } else { AIR }
}

/// в видеопамять уходят только изменившиеся куски слоёв.
/// Текстура мира лежит «по кругу»: клетка окна (x, z) хранится в ((x + wx) mod SX, (z + wz) mod SZ). Когда окно сдвигается на кусок,
/// старые клетки остаются на месте, и переписывается только новая полоса, а не весь мир.
unsafe fn upload_world(w: *const World) {
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x806F, G.vox);
    let top = if (*w).top < SY as i32 { (*w).top } else { SY as i32 };
    if top > G.top {
        G.top = top;
    }
    let water = (*w).nwet > 0 || G.had_water; // без воды сравнивать нечего
    G.had_water = (*w).nwet > 0;
    let offx = (((*w).ox % SX as i32) + SX as i32) % SX as i32;
    let offz = (((*w).oz % SZ as i32) + SZ as i32) % SZ as i32;
    G.wrap = [offx, offz];
    static mut MIX: [u8; SX * SZ] = [0; SX * SZ];
    let segs = SX / SEG;
    let mut bs0 = [segs as i32; BY];
    let mut bs1 = [-1i32; BY];
    let mut bz0 = [SZ as i32; BY];
    let mut bz1 = [-1i32; BY];
    glPixelStorei(0x0CF2, SX as i32); // UNPACK_ROW_LENGTH
    let ylimit = if G.have_shadow { G.top } else { SY as i32 };
    let mix = addr_of_mut!(MIX) as *mut u8;
    for y in 0..ylimit as usize {
        let layer = (*w).v.as_ptr().add(y * SX * SZ);
        let wet = (*w).water.as_ptr().add(y * SX * SZ);
        let old = (addr_of_mut!(G.shadow) as *mut u8).add(y * SX * SZ);
        let old_wet = (addr_of_mut!(G.wet_shadow) as *mut u8).add(y * SX * SZ);
        let mut s0 = segs as i32;
        let mut s1 = -1i32;
        let mut first = SZ as i32;
        let mut last = -1i32;
        for tz in 0..SZ as i32 {
            let mut z = tz - offz;
            if z < 0 {
                z += SZ as i32;
            }
            for s in 0..segs as i32 {
                let mut x = s * SEG as i32 - offx;
                if x < 0 {
                    x += SX as i32;
                }
                let src = layer.add(z as usize * SX + x as usize);
                let sw = wet.add(z as usize * SX + x as usize);
                let dst = old.add(tz as usize * SX + s as usize * SEG);
                let dw = old_wet.add(tz as usize * SX + s as usize * SEG);
                if G.have_shadow && memcmp(src, dst, SEG) == 0 && (!water || memcmp(sw, dw, SEG) == 0) {
                    continue;
                }
                core::ptr::copy_nonoverlapping(src, dst, SEG);
                core::ptr::copy_nonoverlapping(sw, dw, SEG);
                if s < s0 { s0 = s; }
                if s > s1 { s1 = s; }
                if tz < first { first = tz; }
                if tz > last { last = tz; }
            }
        }
        if last < 0 {
            continue;
        }
        // в текстуре в одной клетке и кубики, и вода (64 + уровень)
        for tz in first..=last {
            for tx in (s0 as usize * SEG)..((s1 + 1) as usize * SEG) {
                let i = tz as usize * SX + tx;
                let o = *old.add(i);
                let ow = *old_wet.add(i);
                *mix.add(i) = if o != 0 { o } else if ow != 0 { 64 + ow } else { 0 };
            }
        }
        glTexSubImage3D(0x806F, 0, s0 * SEG as i32, first, y as i32, (s1 - s0 + 1) * SEG as i32, last - first + 1, 1, 0x8D94, 0x1401,
                        mix.add(first as usize * SX + s0 as usize * SEG) as *const c_void);
        let b = y / 4;
        if s0 < bs0[b] { bs0[b] = s0; }
        if s1 > bs1[b] { bs1[b] = s1; }
        if first < bz0[b] { bz0[b] = first; }
        if last > bz1[b] { bz1[b] = last; }
    }
    G.have_shadow = true;
    // карта занятых блоков 4x4x4: пересчитываем только там, где что-то менялось
    glBindTexture(0x806F, G.occ);
    glPixelStorei(0x0CF2, BX as i32);
    let shadow = addr_of!(G.shadow) as *const u8;
    let wet_shadow = addr_of!(G.wet_shadow) as *const u8;
    for b in 0..BY {
        if bs1[b] < 0 {
            continue;
        }
        let o = (addr_of_mut!(G.occupied) as *mut u8).add(b * BX * BZ);
        let xb0 = bs0[b] as usize * SEG / 4;
        let xb1 = (bs1[b] as usize + 1) * SEG / 4 - 1;
        let zb0 = bz0[b] as usize / 4;
        let zb1 = bz1[b] as usize / 4;
        for bz in zb0..=zb1 {
            for bx in xb0..=xb1 {
                let mut any = 0u8;
                for yy in b * 4..b * 4 + 4 {
                    for dz in 0..4 {
                        let i = yy * SX * SZ + (bz * 4 + dz) * SX + bx * 4;
                        any |= *shadow.add(i) | *shadow.add(i + 1) | *shadow.add(i + 2) | *shadow.add(i + 3)
                            | *wet_shadow.add(i) | *wet_shadow.add(i + 1) | *wet_shadow.add(i + 2) | *wet_shadow.add(i + 3);
                    }
                }
                *o.add(bz * BX + bx) = (any != 0) as u8;
            }
        }
        glTexSubImage3D(0x806F, 0, xb0 as i32, zb0 as i32, b as i32, (xb1 - xb0 + 1) as i32, (zb1 - zb0 + 1) as i32, 1, 0x8D94, 0x1401,
                        o.add(zb0 * BX + xb0) as *const c_void);
    }
    glPixelStorei(0x0CF2, 0);
}

/// для проверок: следующий кадр записывает весь мир заново
#[no_mangle]
pub unsafe extern "C" fn gpu_force_upload() {
    G.have_shadow = false;
}

// ---------- кадр ----------
unsafe fn use_program(program: usize) {
    glUseProgram(G.program[program]);
}
unsafe fn at(program: usize, name: *const u8) -> GLint {
    glGetUniformLocation(G.program[program], name)
}
unsafe fn bind(program: usize, name: *const u8, unit: u32, kind: GLenum, tex: GLuint) {
    glActiveTexture(0x84C0 + unit);
    glBindTexture(kind, tex);
    glUniform1i(at(program, name), unit as i32);
}
unsafe fn set3(p: usize, name: *const u8, v: &[f32; 3]) {
    glUniform3f(at(p, name), v[0], v[1], v[2]);
}
unsafe fn camera_uniforms(p: usize, v: &View, f: &[f32; 3], r: &[f32; 3], u: &[f32; 3], jitter: &[f32; 2]) {
    set3(p, cs!("uCam"), &v.cam.pos);
    set3(p, cs!("uF"), f);
    set3(p, cs!("uR"), r);
    set3(p, cs!("uU"), u);
    set3(p, cs!("uPrevCam"), &G.prev_pos);
    set3(p, cs!("uPF"), &G.prev_f);
    set3(p, cs!("uPR"), &G.prev_r);
    set3(p, cs!("uPU"), &G.prev_u);
    glUniform2f(at(p, cs!("uRes")), G.rw as f32, G.rh as f32);
    glUniform2f(at(p, cs!("uJitter")), jitter[0], jitter[1]);
    glUniform2f(at(p, cs!("uPrevJitter")), G.prev_jitter[0], G.prev_jitter[1]);
}
unsafe fn draw_to(fbo: GLuint, w: i32, h: i32) {
    #[cfg(target_os = "ios")]
    let fbo = if fbo == 0 { ios_gl_fbo() } else { fbo }; // на iPhone «экран» — это буфер, а не нулевой кадр
    glBindFramebuffer(0x8D40, fbo);
    glViewport(0, 0, w, h);
}
unsafe fn full_screen() {
    glDrawArrays(0x0004, 0, 3);
}

fn halton(mut i: i32, base: i32) -> f32 {
    let mut f = 1.0f32;
    let mut r = 0.0f32;
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}
fn linear(c: f32) -> f32 {
    let x = c / 255.0;
    x * x * (0.25 + 0.75 * x) // близко к гамме 2.2
}

unsafe fn particles(v: &View, f: &[f32; 3], out: &mut [[f32; 9]; MAX_PARTICLES]) -> usize {
    let w = v.world;
    let mut n = 0usize;
    let mut i = 0;
    while i < (*w).ndebris as usize && n < MAX_PARTICLES {
        let d = &(*w).debris[i];
        i += 1;
        let mut c = [0.0f32; 3];
        material_color(d.mat, c.as_mut_ptr());
        if d.mat == WATER {
            c = [0.62, 0.78, 0.88]; // брызги светлее самой воды
        }
        let p = &mut out[n];
        n += 1;
        p[0] = d.pos[0];
        p[1] = d.pos[1];
        p[2] = d.pos[2];
        p[3] = if d.mat == WATER { 0.24 } else { 0.32 };
        for k in 0..3 {
            p[4 + k] = linear(c[k]) * 1.7;
        }
        p[7] = 1.0;
        p[8] = 0.0;
    }
    let mut i = 0;
    while i < v.ngrenades as usize && n < MAX_PARTICLES {
        let p = &mut out[n];
        n += 1;
        p[0] = v.grenade[i][0];
        p[1] = v.grenade[i][1];
        p[2] = v.grenade[i][2];
        p[3] = if v.rocket[i] { 0.6 } else { 0.55 };
        if v.rocket[i] {
            p[4] = 9.0; p[5] = 4.0; p[6] = 0.8;
        } else {
            p[4] = 0.1; p[5] = 0.18; p[6] = 0.07;
        }
        p[7] = 1.0;
        p[8] = 0.0;
        i += 1;
    }
    // дым — от дальнего к ближнему
    let mut order = [0usize; MAX_SMOKE];
    let mut depth = [0.0f32; MAX_SMOKE];
    let mut ns = 0usize;
    for i in 0..(*w).nsmoke as usize {
        let s = &(*w).smoke[i];
        let mut z = 0.0f32;
        for k in 0..3 {
            z += (s.pos[k] - v.cam.pos[k]) * f[k];
        }
        let mut k = ns;
        ns += 1;
        while k > 0 && depth[k - 1] < z {
            depth[k] = depth[k - 1];
            order[k] = order[k - 1];
            k -= 1;
        }
        depth[k] = z;
        order[k] = i;
    }
    let mut q = 0;
    while q < ns && n < MAX_PARTICLES {
        let s = &(*w).smoke[order[q]];
        q += 1;
        let age = clampf(s.life / s.max, 0.0, 1.0);
        let p = &mut out[n];
        n += 1;
        p[0] = s.pos[0];
        p[1] = s.pos[1];
        p[2] = s.pos[2];
        p[3] = s.radius * 1.15;
        if s.fire {
            let hot = age * age * age;
            p[4] = 0.08 + hot * 9.0; p[5] = 0.06 + hot * 3.6; p[6] = 0.05 + hot * 0.8;
        } else {
            p[4] = 0.42; p[5] = 0.36; p[6] = 0.29;
        }
        p[7] = (if age < 0.75 { age } else { 0.75 }) * (if s.fire { 1.0 } else { 0.75 });
        p[8] = 1.0;
    }
    n
}

/// ламп в городе много: в шейдер идут только ближайшие к камере
unsafe fn lamp_uniforms(w: *const World, eye: &[f32; 3]) {
    static mut LAMPS: [[f32; 4]; NEAR_LAMPS] = [[0.0; 4]; NEAR_LAMPS];
    static mut ZONES: [[f32; 4]; NEAR_LAMPS] = [[0.0; 4]; NEAR_LAMPS];
    let mut pick = [0usize; NEAR_LAMPS];
    let mut far = [0.0f32; NEAR_LAMPS];
    let mut n = 0usize;
    let mut count = 0usize;
    for i in 0..(*w).nlamps as usize {
        let l = &(*w).lamp[i];
        if get_voxel(w, l[0], l[1], l[2]) != LAMP {
            continue;
        }
        let mut d = 0.0f32;
        for k in 0..3 {
            let t = l[k] as f32 - eye[k];
            d += t * t;
        }
        if d > 160.0 * 160.0 || (count == NEAR_LAMPS && d >= far[count - 1]) {
            continue;
        }
        let mut a = if count < NEAR_LAMPS { count += 1; count - 1 } else { count - 1 };
        while a > 0 && far[a - 1] > d {
            far[a] = far[a - 1];
            pick[a] = pick[a - 1];
            a -= 1;
        }
        far[a] = d;
        pick[a] = i;
    }
    for j in 0..count {
        let l = &(*w).lamp[pick[j]];
        for k in 0..3 {
            LAMPS[n][k] = l[k] as f32 + 0.5;
        }
        ZONES[n][0] = -1e6;
        ZONES[n][1] = -1e6;
        ZONES[n][2] = 1e6;
        ZONES[n][3] = 1e6;
        for r in 0..(*w).nregions as usize {
            let g = &(*w).region[r];
            if l[0] >= g.x0 && l[0] <= g.x1 && l[2] >= g.z0 && l[2] <= g.z1 {
                ZONES[n][0] = g.x0 as f32;
                ZONES[n][1] = g.z0 as f32;
                ZONES[n][2] = g.x1 as f32 + 1.0;
                ZONES[n][3] = g.z1 as f32 + 1.0;
                break;
            }
        }
        n += 1;
    }
    glUniform1i(at(P_SCENE, cs!("uNumLamps")), n as i32);
    if n > 0 {
        glUniform4fv(at(P_SCENE, cs!("uLamps")), n as i32, addr_of!(LAMPS) as *const f32);
        glUniform4fv(at(P_SCENE, cs!("uZones")), n as i32, addr_of!(ZONES) as *const f32);
    }
}

/// тела: сетка уходит в память только когда меняется форма, положение — каждый кадр
unsafe fn body_uniforms(w: *const World) {
    static mut DATA: [[f32; 24]; MAX_BODIES] = [[0.0; 24]; MAX_BODIES];
    let mut all_lo = [1e9f32; 3];
    let mut all_hi = [-1e9f32; 3];
    let mut n = 0usize;
    for i in 0..MAX_BODIES {
        let b = &(*w).body[i];
        if !b.used {
            continue;
        }
        if G.atlas_version[i] != b.version {
            glActiveTexture(0x84C0 + 15);
            glBindTexture(0x806F, G.atlas);
            glTexSubImage3D(0x806F, 0, (i % 4 * SLOT) as i32, (i / 4 % 4 * SLOT) as i32, (i / 16 * SLOT) as i32, b.w, b.h, b.d, 0x8D94, 0x1401, b.vox as *const c_void);
            G.atlas_version[i] = b.version;
        }
        let d = &mut DATA[n];
        d[0..3].copy_from_slice(&b.pos);
        d[3] = i as f32;
        d[4..8].copy_from_slice(&b.q);
        d[8..11].copy_from_slice(&b.com);
        d[11] = b.d as f32;
        d[12] = if b.asleep { 0.0 } else { 1.0 };
        for k in 0..3 {
            d[16 + k] = b.lo[k];
            d[20 + k] = b.hi[k];
            if b.lo[k] < all_lo[k] { all_lo[k] = b.lo[k]; }
            if b.hi[k] > all_hi[k] { all_hi[k] = b.hi[k]; }
        }
        d[19] = b.w as f32;
        d[23] = b.h as f32;
        n += 1;
    }
    glUniform1i(at(P_SCENE, cs!("uNumBodies")), n as i32);
    bind(P_SCENE, cs!("uAtlas"), 2, 0x806F, G.atlas);
    bind(P_SCENE, cs!("uBodyData"), 3, 0x0DE1, G.body_data);
    if n == 0 {
        return;
    }
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x0DE1, G.body_data);
    glTexSubImage2D(0x0DE1, 0, 0, 0, 6, n as i32, 0x1908, 0x1406, addr_of!(DATA) as *const c_void);
    set3(P_SCENE, cs!("uAllLo"), &all_lo);
    set3(P_SCENE, cs!("uAllHi"), &all_hi);
}

unsafe fn upload_hud(hud: *const u32, w: i32, h: i32) {
    let bytes = w as usize * h as usize * 4;
    let mut fresh = false;
    if w != G.hud_w || h != G.hud_h {
        if G.hud != 0 {
            glDeleteTextures(1, &G.hud);
        }
        G.hud = texture2d(0x8058, w, h, 0x2601);
        G.hud_old = realloc(G.hud_old, bytes);
        G.hud_w = w;
        G.hud_h = h;
        fresh = true;
    }
    if !fresh && memcmp(hud as *const u8, G.hud_old, bytes) == 0 {
        return;
    }
    core::ptr::copy_nonoverlapping(hud as *const u8, G.hud_old, bytes);
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x0DE1, G.hud);
    glTexSubImage2D(0x0DE1, 0, 0, 0, w, h, 0x1908, 0x1401, hud as *const c_void);
}

unsafe fn render_view(v: &View, sw: i32, sh: i32, output: GLuint, dt: f32) {
    let w = v.world;
    // быстро: маленькая картинка; красиво: крупная; авто: по скорости
    let chosen = if v.quality == 1 { 324 } else if v.quality == 2 { 756 } else { G.height };
    let mut want_h = if chosen < sh { chosen } else { sh };
    let want_w = (want_h * sw / sh + 2) / 4 * 4;
    want_h = want_h / 4 * 4;
    if want_w != G.rw || want_h != G.rh {
        make_targets(want_w, want_h);
    }
    upload_world(w);

    let mut f = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    camera_basis(&v.cam, f.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    // обзор шире или уже обычного: вместо отдельной константы в каждом шейдере растягиваем базисные векторы.
    // Для лучей их умножаем на k, а для обратной проекции (прошлый кадр, частицы, солнце) делим.
    let kf = (if v.cam.fov > 0.0 { v.cam.fov } else { FOV }) / FOV;
    let mut rk = [0.0f32; 3];
    let mut uk = [0.0f32; 3];
    let mut rn = [0.0f32; 3];
    let mut un = [0.0f32; 3];
    for k in 0..3 {
        rk[k] = r[k] * kf;
        uk[k] = u[k] * kf;
        rn[k] = r[k] / kf;
        un[k] = u[k] / kf;
    }
    if fabsf(kf - G.prev_k) > 1e-4 {
        G.history = false;
    }
    G.frame += 1;
    G.time += dt;
    let jitter = [halton(G.frame % 8 + 1, 2) - 0.5, halton(G.frame % 8 + 1, 3) - 0.5];
    let mut sun = [(*w).sun[0], (*w).sun[1], (*w).sun[2]];
    let len = sqrtf(sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]);
    for k in 0..3 {
        sun[k] /= len;
    }
    // после прыжка камеры прошлые кадры не годятся
    let mut jump = 0.0f32;
    for k in 0..3 {
        jump += (v.cam.pos[k] - G.prev_pos[k]) * (v.cam.pos[k] - G.prev_pos[k]);
    }
    if jump > 100.0 {
        G.history = false;
    }
    let now = G.which as usize;
    let was = (G.which == 0) as usize;

    glDisable(0x0BE2);
    glBindVertexArray(0);
    draw_to(G.scene_fbo, G.rw, G.rh);
    use_program(P_SCENE);
    bind(P_SCENE, cs!("uVox"), 0, 0x806F, G.vox);
    bind(P_SCENE, cs!("uOcc"), 1, 0x806F, G.occ);
    camera_uniforms(P_SCENE, v, &f, &rk, &uk, &jitter);
    set3(P_SCENE, cs!("uSun"), &sun);
    glUniform2f(at(P_SCENE, cs!("uWrap")), G.wrap[0] as f32, G.wrap[1] as f32);
    glUniform1i(at(P_SCENE, cs!("uGround")), (*w).ground as i32);
    glUniform1i(at(P_SCENE, cs!("uFrame")), G.frame);
    glUniform1i(at(P_SCENE, cs!("uRays")), v.rays as i32);
    glUniform1i(at(P_SCENE, cs!("uUnder")), v.under as i32);
    glUniform1f(at(P_SCENE, cs!("uTime")), G.time);
    glUniform1f(at(P_SCENE, cs!("uTop")), (if (*w).top < SY as i32 { (*w).top } else { SY as i32 }) as f32);
    lamp_uniforms(w, &v.cam.pos);
    body_uniforms(w);
    let mut flash = [[0.0f32; 4]; 5];
    let mut nflash = 0usize;
    for i in 0..(*w).nflash as usize {
        flash[nflash][0..3].copy_from_slice(&(*w).flash[i].pos);
        flash[nflash][3] = (*w).flash[i].life;
        nflash += 1;
    }
    // пожар сам освещает всё вокруг мерцающим светом
    let mut k = 0;
    while k < 2 && (*w).nburn > k * 40 {
        let c = (*w).burn[((*w).nburn as usize * (2 * k as usize + 1) / 4)].i;
        flash[nflash][0] = (c % SX as i32) as f32 + 0.5;
        flash[nflash][1] = (c / (SX as i32 * SZ as i32)) as f32 + 2.0;
        flash[nflash][2] = (c / SX as i32 % SZ as i32) as f32 + 0.5;
        flash[nflash][3] = 0.2 + 0.045 * sinf(G.time * 17.0 + k as f32 * 2.0) + 0.03 * sinf(G.time * 31.0);
        k += 1;
        nflash += 1;
    }
    glUniform1i(at(P_SCENE, cs!("uNumFlash")), nflash as i32);
    if nflash > 0 {
        glUniform4fv(at(P_SCENE, cs!("uFlash")), nflash as i32, flash.as_ptr() as *const f32);
    }
    full_screen();

    draw_to(G.acc_fbo[now], G.rw, G.rh);
    use_program(P_TEMPORAL);
    bind(P_TEMPORAL, cs!("uLight"), 0, 0x0DE1, G.light_tex);
    bind(P_TEMPORAL, cs!("uAlbedo"), 1, 0x0DE1, G.albedo_tex);
    bind(P_TEMPORAL, cs!("uHist"), 2, 0x0DE1, G.acc_tex[was]);
    bind(P_TEMPORAL, cs!("uMeta"), 3, 0x0DE1, G.meta_tex[was]);
    camera_uniforms(P_TEMPORAL, v, &f, &rk, &uk, &jitter);
    glUniform1i(at(P_TEMPORAL, cs!("uValid")), G.history as i32);
    full_screen();

    use_program(P_SMOOTH);
    bind(P_SMOOTH, cs!("uAlbedo"), 1, 0x0DE1, G.albedo_tex);
    bind(P_SMOOTH, cs!("uMeta"), 3, 0x0DE1, G.meta_tex[now]);
    camera_uniforms(P_SMOOTH, v, &f, &rk, &uk, &jitter);
    let mut from = G.acc_tex[now];
    let steps = [1, 2, 4];
    for i in 0..3 {
        draw_to(G.smooth[i & 1].fbo, G.rw, G.rh);
        bind(P_SMOOTH, cs!("uLight"), 0, 0x0DE1, from);
        glUniform1i(at(P_SMOOTH, cs!("uStep")), steps[i]);
        full_screen();
        from = G.smooth[i & 1].tex;
    }

    draw_to(G.composed.fbo, G.rw, G.rh);
    use_program(P_COMPOSE);
    bind(P_COMPOSE, cs!("uLight"), 0, 0x0DE1, from);
    bind(P_COMPOSE, cs!("uAlbedo"), 1, 0x0DE1, G.albedo_tex);
    bind(P_COMPOSE, cs!("uExtra"), 2, 0x0DE1, G.extra_tex);
    camera_uniforms(P_COMPOSE, v, &f, &rk, &uk, &jitter);
    set3(P_COMPOSE, cs!("uSun"), &sun);
    {
        let mut fg = [-1e5f32, -1e5, 1e5, 1e5];
        if (*w).fog_on {
            fg = (*w).fog;
        }
        glUniform4fv(at(P_COMPOSE, cs!("uFog")), 1, fg.as_ptr());
    }
    full_screen();

    draw_to(G.taa[now].fbo, G.rw, G.rh);
    use_program(P_TAA);
    bind(P_TAA, cs!("uColor"), 0, 0x0DE1, G.composed.tex);
    bind(P_TAA, cs!("uHist"), 1, 0x0DE1, G.taa[was].tex);
    camera_uniforms(P_TAA, v, &f, &rk, &uk, &jitter);
    glUniform1i(at(P_TAA, cs!("uValid")), G.history as i32);
    full_screen();

    draw_to(G.post.fbo, G.rw, G.rh);
    use_program(P_COPY);
    bind(P_COPY, cs!("uColor"), 0, 0x0DE1, G.taa[now].tex);
    full_screen();

    if v.figure {
        // игрок от третьего лица: рисуем поверх готовой картинки, расстояние берём из неё же
        use_program(P_FIGURE);
        bind(P_FIGURE, cs!("uScene"), 0, 0x0DE1, G.taa[now].tex);
        let nojit = [0.0f32, 0.0];
        camera_uniforms(P_FIGURE, v, &f, &rk, &uk, &nojit);
        set3(P_FIGURE, cs!("uFeet"), &v.fig_pos);
        set3(P_FIGURE, cs!("uSide"), &v.fig_side);
        set3(P_FIGURE, cs!("uAhead"), &v.fig_ahead);
        set3(P_FIGURE, cs!("uSun"), &sun);
        glUniform1f(at(P_FIGURE, cs!("uSwing")), v.fig_swing);
        glEnable(0x0BE2);
        glBlendFunc(1, 0x0303);
        glColorMask(1, 1, 1, 0);
        full_screen();
        glColorMask(1, 1, 1, 1);
        glDisable(0x0BE2);
    }

    static mut LIST: [[f32; 9]; MAX_PARTICLES] = [[0.0; 9]; MAX_PARTICLES];
    let np = particles(v, &f, &mut *addr_of_mut!(LIST));
    if np > 0 {
        glBindVertexArray(G.particle_vao);
        glBindBuffer(0x8892, G.particle_vbo);
        glBufferData(0x8892, (np * 9 * 4) as isize, addr_of!(LIST) as *const c_void, 0x88E0);
        use_program(P_PARTICLE);
        bind(P_PARTICLE, cs!("uScene"), 0, 0x0DE1, G.taa[now].tex);
        set3(P_PARTICLE, cs!("uCam"), &v.cam.pos);
        set3(P_PARTICLE, cs!("uF"), &f);
        set3(P_PARTICLE, cs!("uR"), &rn);
        set3(P_PARTICLE, cs!("uU"), &un);
        glUniform2f(at(P_PARTICLE, cs!("uRes")), G.rw as f32, G.rh as f32);
        glEnable(0x0BE2);
        glBlendFunc(1, 0x0303);
        glColorMask(1, 1, 1, 0); // в прозрачности лежит расстояние
        glDrawArraysInstanced(0x0005, 0, 4, np as i32);
        glColorMask(1, 1, 1, 1);
        glDisable(0x0BE2);
        glBindVertexArray(0);
    }

    // свечение: маленькое и широкое
    let chain: [*mut Target; 2] = [addr_of_mut!(G.glow[0]), addr_of_mut!(G.wide[0])];
    let mut source = G.post.tex;
    let mut source_w = G.rw;
    let mut source_h = G.rh;
    for c in 0..2 {
        let t = chain[c];
        let t0 = *t;
        let t1 = *t.add(1);
        draw_to(t0.fbo, t0.w, t0.h);
        use_program(P_DOWN);
        bind(P_DOWN, cs!("uColor"), 0, 0x0DE1, source);
        glUniform2f(at(P_DOWN, cs!("uTexel")), 1.0 / source_w as f32, 1.0 / source_h as f32);
        glUniform2f(at(P_DOWN, cs!("uOut")), t0.w as f32, t0.h as f32);
        glUniform1f(at(P_DOWN, cs!("uCut")), if c != 0 { 0.0 } else { 1.3 });
        full_screen();
        use_program(P_BLUR);
        for i in 0..2 {
            let (src, dst) = if i == 0 { (t0, t1) } else { (t1, t0) };
            draw_to(dst.fbo, t0.w, t0.h);
            bind(P_BLUR, cs!("uColor"), 0, 0x0DE1, src.tex);
            glUniform2f(at(P_BLUR, cs!("uOut")), t0.w as f32, t0.h as f32);
            glUniform2f(at(P_BLUR, cs!("uDir")), if i != 0 { 0.0 } else { 1.0 / t0.w as f32 }, if i != 0 { 1.0 / t0.h as f32 } else { 0.0 });
            full_screen();
        }
        source = t0.tex;
        source_w = t0.w;
        source_h = t0.h;
    }

    // в помещении глаз привыкает к темноте
    let mut target_exposure = 0.82f32;
    let cx = v.cam.pos[0] as i32;
    let cy = v.cam.pos[1] as i32;
    let cz = v.cam.pos[2] as i32;
    for k in 2..24 {
        if get_voxel(w, cx, cy + k, cz) != AIR {
            target_exposure = 0.9;
            break;
        }
    }
    G.exposure += (target_exposure - G.exposure) * clampf(dt * 3.0, 0.0, 1.0);

    let z = sun[0] * f[0] + sun[1] * f[1] + sun[2] * f[2];
    let mut sx = 0.5f32;
    let mut sy = 0.5f32;
    let mut strength = 0.0f32;
    if z > 0.15 {
        let asp = G.rw as f32 / G.rh as f32;
        sx = 0.5 + 0.5 * (sun[0] * rn[0] + sun[1] * rn[1] + sun[2] * rn[2]) / (z * FOV * asp);
        sy = 0.5 + 0.5 * (sun[0] * un[0] + sun[1] * un[1] + sun[2] * un[2]) / (z * FOV);
        strength = clampf((z - 0.15) * 2.5, 0.0, 1.0);
    }

    draw_to(output, sw, sh);
    use_program(P_FINAL);
    bind(P_FINAL, cs!("uColor"), 0, 0x0DE1, G.post.tex);
    bind(P_FINAL, cs!("uGlow"), 1, 0x0DE1, G.glow[0].tex);
    bind(P_FINAL, cs!("uWide"), 2, 0x0DE1, G.wide[0].tex);
    bind(P_FINAL, cs!("uHud"), 3, 0x0DE1, G.hud);
    glUniform2f(at(P_FINAL, cs!("uScreen")), sw as f32, sh as f32);
    glUniform2f(at(P_FINAL, cs!("uRes")), G.rw as f32, G.rh as f32);
    glUniform3f(at(P_FINAL, cs!("uSunPos")), sx, sy, strength);
    glUniform1f(at(P_FINAL, cs!("uExposure")), G.exposure);
    glUniform1f(at(P_FINAL, cs!("uBlur")), if v.blur { 1.0 } else { 0.0 });
    glUniform3f(at(P_FINAL, cs!("uAnalog")), v.analog, v.noise, G.time);
    full_screen();

    G.which = was as i32;
    G.history = true;
    G.prev_pos = v.cam.pos;
    G.prev_f = f;
    G.prev_r = rn;
    G.prev_u = un;
    G.prev_k = kf;
    G.prev_jitter = jitter;
}

/// hud_w x hud_h — размер слоя с кнопками; false — контекст потерян
#[no_mangle]
pub unsafe extern "C" fn gpu_frame(game: *mut Game, hud: *mut u32, hud_w: i32, hud_h: i32, dt: f32) -> bool {
    let mut sw = 0;
    let mut sh = 0;
    if !gpu_size(&mut sw, &mut sh) {
        return true;
    }
    let stamp = game_hud_stamp(game, hud_w, hud_h);
    if stamp != G.hud_stamp || hud_w != G.hud_w || hud_h != G.hud_h {
        memset(hud as *mut u8, 0, hud_w as usize * hud_h as usize * 4);
        crate::game::game_hud(game, hud, hud_w, hud_h);
        upload_hud(hud, hud_w, hud_h);
        G.hud_stamp = stamp;
    }
    let mut v: View = core::mem::zeroed();
    crate::game::game_view(game, &mut v);
    render_view(&v, sw, sh, 0, dt);
    #[cfg(target_os = "ios")]
    {
        if !ios_gl_present() {
            return false;
        }
    }
    #[cfg(not(target_os = "ios"))]
    {
        if eglSwapBuffers(G.display, G.surface) == 0 {
            return eglGetError() != 0x300E;
        }
    }
    // подбираем разрешение, чтобы держать плавность
    G.slow += (clampf(dt, 0.0, 0.1) - G.slow) * 0.05;
    G.since_resize += 1;
    if G.since_resize > 45 {
        if G.slow > 0.037 && G.height > 270 {
            G.height -= 54;
            G.since_resize = 0;
        } else if G.slow < 0.019 && G.height < 864 {
            G.height += 54;
            G.since_resize = 0;
        }
    }
    true
}

/// для проверки на компьютере: кадр в память вместо окна
#[cfg(not(target_os = "android"))]
#[no_mangle]
pub unsafe extern "C" fn gpu_shot(v: *const View, hud: *const u32, hud_w: i32, hud_h: i32, w: i32, h: i32, height: i32, frames: i32, rgba: *mut u8) {
    static mut TEX: GLuint = 0;
    static mut FBO: GLuint = 0;
    static mut FW: i32 = 0;
    static mut FH: i32 = 0;
    if w != FW || h != FH {
        TEX = texture2d(0x8058, w, h, 0x2600);
        FBO = framebuffer(&TEX, 1);
        FW = w;
        FH = h;
    }
    G.height = height;
    upload_hud(hud, hud_w, hud_h);
    for _ in 0..frames {
        render_view(&*v, w, h, FBO, 1.0 / 30.0);
    }
    glBindFramebuffer(0x8D40, FBO);
    glReadPixels(0, 0, w, h, 0x1908, 0x1401, rgba as *mut c_void);
    let err = glGetError();
    if err != 0 {
        printf(cs!("GL ошибка %x\n"), err);
    }
}
#[cfg(not(target_os = "android"))]
#[no_mangle]
pub unsafe extern "C" fn gpu_reset_history() {
    G.history = false;
}
