//! Прослойка над NativeActivity: окно, касания, игровой поток (бывший android.c).
#![allow(non_upper_case_globals, static_mut_refs, non_snake_case, clippy::missing_safety_doc)]
use crate::ffi::*;
use crate::font::draw_text;
use crate::game::*;
use crate::gpu::*;
use crate::screens::{game_back, game_pad, game_suspend};
use crate::types::*;
use core::ffi::c_void;
use core::ptr::{addr_of_mut, null, null_mut};
use core::sync::atomic::{AtomicI32, Ordering::SeqCst};

#[repr(C)]
struct Callbacks {
    on_start: *const c_void,
    on_resume: Option<unsafe extern "C" fn(*mut Activity)>,
    on_save: *const c_void,
    on_pause: Option<unsafe extern "C" fn(*mut Activity)>,
    on_stop: *const c_void,
    on_destroy: Option<unsafe extern "C" fn(*mut Activity)>,
    on_focus: *const c_void,
    on_window_created: Option<unsafe extern "C" fn(*mut Activity, *mut c_void)>,
    on_window_resized: Option<unsafe extern "C" fn(*mut Activity, *mut c_void)>,
    on_window_redraw: Option<unsafe extern "C" fn(*mut Activity, *mut c_void)>,
    on_window_destroyed: Option<unsafe extern "C" fn(*mut Activity, *mut c_void)>,
    on_input_created: Option<unsafe extern "C" fn(*mut Activity, *mut c_void)>,
    on_input_destroyed: Option<unsafe extern "C" fn(*mut Activity, *mut c_void)>,
    on_content_rect: *const c_void,
    on_config: *const c_void,
    on_low_memory: *const c_void,
}
#[repr(C)]
pub struct Activity {
    callbacks: *mut Callbacks,
    vm: *mut c_void,
    env: *mut c_void,
    clazz: *mut c_void,
    internal_data_path: *const u8,
}
#[repr(C)]
struct Buffer { width: i32, height: i32, stride: i32, format: i32, bits: *mut u32, reserved: [u32; 6] }

extern "C" {
    fn ANativeActivity_setWindowFlags(a: *mut Activity, add: u32, remove: u32);
    fn ANativeWindow_getWidth(w: *mut c_void) -> i32;
    fn ANativeWindow_getHeight(w: *mut c_void) -> i32;
    fn ANativeWindow_setBuffersGeometry(w: *mut c_void, width: i32, height: i32, format: i32) -> i32;
    fn ANativeWindow_lock(w: *mut c_void, b: *mut Buffer, rect: *mut c_void) -> i32;
    fn ANativeWindow_unlockAndPost(w: *mut c_void) -> i32;
    fn ALooper_forThread() -> *mut c_void;
    fn AInputQueue_attachLooper(q: *mut c_void, l: *mut c_void, id: i32, cb: unsafe extern "C" fn(i32, i32, *mut c_void) -> i32, data: *mut c_void);
    fn AInputQueue_detachLooper(q: *mut c_void);
    fn AInputQueue_getEvent(q: *mut c_void, ev: *mut *mut c_void) -> i32;
    fn AInputQueue_preDispatchEvent(q: *mut c_void, ev: *mut c_void) -> i32;
    fn AInputQueue_finishEvent(q: *mut c_void, ev: *mut c_void, handled: i32);
    fn AInputEvent_getType(e: *const c_void) -> i32;
    fn AInputEvent_getSource(e: *const c_void) -> i32;
    fn AMotionEvent_getAction(e: *const c_void) -> i32;
    fn AMotionEvent_getPointerCount(e: *const c_void) -> usize;
    fn AMotionEvent_getPointerId(e: *const c_void, i: usize) -> i32;
    fn AMotionEvent_getX(e: *const c_void, i: usize) -> f32;
    fn AMotionEvent_getY(e: *const c_void, i: usize) -> f32;
    fn AMotionEvent_getAxisValue(e: *const c_void, axis: i32, pointer: usize) -> f32;
    fn AKeyEvent_getKeyCode(e: *const c_void) -> i32;
    fn AKeyEvent_getAction(e: *const c_void) -> i32;

    fn pthread_mutex_lock(m: *mut u64) -> i32;
    fn pthread_mutex_unlock(m: *mut u64) -> i32;
    fn usleep(us: u32) -> i32;
    fn sysconf(name: i32) -> isize;
    fn clock_gettime(clock: i32, t: *mut [i64; 2]) -> i32;
    fn snprintf(buf: *mut u8, n: usize, fmt: *const u8, ...) -> i32;
}

macro_rules! cs { ($s:expr) => { concat!($s, "\0").as_ptr() }; }

const QUEUE: usize = 512;
const PHASE_DOWN: i32 = 0; const PHASE_MOVE: i32 = 1; const PHASE_UP: i32 = 2;
const PAD_A: u32 = 1; const PAD_B: u32 = 2; const PAD_X: u32 = 4; const PAD_Y: u32 = 8; const PAD_LB: u32 = 16; const PAD_RB: u32 = 32;
const PAD_BACK: u32 = 64; const PAD_START: u32 = 128; const PAD_LS: u32 = 256; const PAD_RS: u32 = 512;
const PAD_UP: u32 = 1024; const PAD_DOWN: u32 = 2048; const PAD_LEFT: u32 = 4096; const PAD_RIGHT: u32 = 8192;
#[cfg(target_os = "android")]
const NPROC: i32 = 97; // _SC_NPROCESSORS_ONLN в Bionic
#[cfg(not(target_os = "android"))]
const NPROC: i32 = 84;

// замки: нулевая память — готовый pthread_mutex_t и в Bionic, и в glibc
static mut WINDOW_LOCK: [u64; 8] = [0; 8];
static mut TOUCH_LOCK: [u64; 8] = [0; 8];
unsafe fn lock(m: *mut u64) { pthread_mutex_lock(m); }
unsafe fn unlock(m: *mut u64) { pthread_mutex_unlock(m); }

static mut WINDOW: *mut c_void = null_mut();
static mut WINDOW_CHANGED: bool = false;
static mut TOUCHES: [Touch; QUEUE] = [Touch { id: 0, phase: 0, x: 0.0, y: 0.0 }; QUEUE]; // координаты в долях экрана
static mut NTOUCHES: usize = 0;
static mut SCREEN_W: f32 = 1.0;
static mut SCREEN_H: f32 = 1.0;
static RUNNING: AtomicI32 = AtomicI32::new(0);
static QUIT: AtomicI32 = AtomicI32::new(0);
static mut THREAD: usize = 0;
static mut HAS_THREAD: bool = false;
static mut GAME: *mut Game = null_mut(); // переживает пересоздание Activity
static mut WINDOW_GENERATION: i32 = 0; // растёт с каждым новым окном
static UI_WAITING: AtomicI32 = AtomicI32::new(0); // системе нужен замок окна: уступаем
static TAKES_BACK: AtomicI32 = AtomicI32::new(0);
static BACK_PRESSES: AtomicI32 = AtomicI32::new(0);
static SUSPENDED: AtomicI32 = AtomicI32::new(0);
static mut DATA_PATH: [u8; 240] = [0; 240];

// геймпад: состояние собирает поток ввода, игровой поток раз в кадр забирает его целиком
static mut PAD_STATE: Pad = Pad { connected: false, lx: 0.0, ly: 0.0, rx: 0.0, ry: 0.0, lt: 0.0, rt: 0.0, buttons: 0 };
static mut PAD_KEYS: u32 = 0;
static mut PAD_HAT: u32 = 0;
static mut PAD_KEY_LT: f32 = 0.0;
static mut PAD_KEY_RT: f32 = 0.0;
static mut PAD_SEEN: bool = false;

fn pad_button_bit(key: i32) -> u32 {
    match key {
        96 => PAD_A,       // A, на DualSense — крест
        97 => PAD_B,       // B, круг
        99 => PAD_X,       // X, квадрат
        100 => PAD_Y,      // Y, треугольник
        102 => PAD_LB,
        103 => PAD_RB,
        106 => PAD_LS,
        107 => PAD_RS,
        108 => PAD_START,  // Options
        109 => PAD_BACK,   // Create/Share
        19 => PAD_UP,
        20 => PAD_DOWN,
        21 => PAD_LEFT,
        22 => PAD_RIGHT,
        _ => 0,
    }
}
unsafe fn pad_axis(ev: *const c_void, a: i32) -> f32 { AMotionEvent_getAxisValue(ev, a, 0) }
fn fabs(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7fff_ffff) }
fn pad_big(a: f32, b: f32) -> f32 { if fabs(a) >= fabs(b) { a } else { b } }
fn pad_pos(a: f32, b: f32) -> f32 { if a > b { a } else { b } }
unsafe fn pad_motion(ev: *const c_void) {
    lock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
    PAD_SEEN = true;
    PAD_STATE.lx = pad_axis(ev, 0);
    PAD_STATE.ly = pad_axis(ev, 1);
    PAD_STATE.rx = pad_big(pad_axis(ev, 11), pad_axis(ev, 12));
    PAD_STATE.ry = pad_big(pad_axis(ev, 14), pad_axis(ev, 13));
    PAD_STATE.lt = pad_pos(pad_axis(ev, 17), pad_axis(ev, 23));
    PAD_STATE.rt = pad_pos(pad_axis(ev, 18), pad_axis(ev, 22));
    let hx = pad_axis(ev, 15);
    let hy = pad_axis(ev, 16);
    PAD_HAT = (if hx < -0.5 { PAD_LEFT } else { 0 }) | (if hx > 0.5 { PAD_RIGHT } else { 0 }) | (if hy < -0.5 { PAD_UP } else { 0 }) | (if hy > 0.5 { PAD_DOWN } else { 0 });
    unlock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
}
unsafe fn pad_key(key: i32, action: i32) {
    let down = action == 0;
    lock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
    PAD_SEEN = true;
    if key == 104 {
        PAD_KEY_LT = if down { 1.0 } else { 0.0 };
    } else if key == 105 {
        PAD_KEY_RT = if down { 1.0 } else { 0.0 };
    } else {
        let bit = pad_button_bit(key);
        if down { PAD_KEYS |= bit; } else { PAD_KEYS &= !bit; }
    }
    unlock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
}
unsafe fn pad_clear() {
    lock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
    PAD_KEYS = 0;
    PAD_HAT = 0;
    PAD_KEY_LT = 0.0;
    PAD_KEY_RT = 0.0;
    PAD_STATE = core::mem::zeroed();
    unlock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
}
fn is_pad_key(key: i32) -> bool { key == 104 || key == 105 || pad_button_bit(key) != 0 }

unsafe fn seconds() -> f64 {
    let mut t = [0i64; 2];
    clock_gettime(1, &mut t); // CLOCK_MONOTONIC
    t[0] as f64 + t[1] as f64 * 1e-9
}

unsafe fn take_touches(width: i32, height: i32) {
    if SUSPENDED.swap(0, SeqCst) != 0 {
        game_suspend(GAME);
    }
    static mut TAKEN: [Touch; QUEUE] = [Touch { id: 0, phase: 0, x: 0.0, y: 0.0 }; QUEUE];
    lock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
    let n = NTOUCHES;
    core::ptr::copy_nonoverlapping(addr_of_mut!(TOUCHES) as *const Touch, addr_of_mut!(TAKEN) as *mut Touch, n);
    NTOUCHES = 0;
    unlock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
    for i in 0..n {
        let mut t = TAKEN[i];
        t.x *= width as f32;
        t.y *= height as f32;
        game_touch(GAME, t);
    }
    static mut PAD_LAST: f64 = 0.0;
    let now = seconds();
    let mut pad_dt = if PAD_LAST > 0.0 { (now - PAD_LAST) as f32 } else { 0.016 };
    PAD_LAST = now;
    if pad_dt > 0.1 {
        pad_dt = 0.1;
    }
    lock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
    let mut p = PAD_STATE;
    p.connected = PAD_SEEN;
    p.buttons = PAD_KEYS | PAD_HAT;
    if PAD_KEY_LT > p.lt { p.lt = PAD_KEY_LT; }
    if PAD_KEY_RT > p.rt { p.rt = PAD_KEY_RT; }
    unlock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
    game_pad(GAME, &p, pad_dt);
    let mut back = BACK_PRESSES.swap(0, SeqCst);
    while back > 0 {
        game_back(GAME);
        back -= 1;
    }
    TAKES_BACK.store(game_takes_back(GAME) as i32, SeqCst);
}

/// Основной путь: всё считает видеочип. Возвращает false, если он не справился.
unsafe fn gpu_loop() -> bool {
    let mut attached = 0;
    let mut sw = 0;
    let mut sh = 0;
    let mut width = 0;
    let mut height = 0;
    let mut capacity = 0;
    let mut lost = 0;
    let mut hud: *mut u8 = null_mut();
    let mut last = seconds();
    let mut alive = true;
    while alive && QUIT.load(SeqCst) == 0 {
        if UI_WAITING.load(SeqCst) != 0 {
            usleep(2000);
        }
        audio_check();
        lock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
        if attached != 0 && (WINDOW.is_null() || attached != WINDOW_GENERATION || RUNNING.load(SeqCst) == 0) {
            gpu_detach();
            attached = 0;
        }
        if WINDOW.is_null() || RUNNING.load(SeqCst) == 0 {
            unlock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
            usleep(30000);
            last = seconds();
            continue;
        }
        if attached == 0 {
            ANativeWindow_setBuffersGeometry(WINDOW, 0, 0, gpu_visual());
            if gpu_attach(WINDOW) {
                attached = WINDOW_GENERATION;
            } else {
                alive = false;
            }
        }
        if alive && gpu_size(&mut sw, &mut sh) {
            height = if sh < 720 { sh } else { 720 }; // слой интерфейса
            width = height * sw / sh / 2 * 2;
            lock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
            SCREEN_W = sw as f32;
            SCREEN_H = sh as f32;
            unlock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
            let now = seconds();
            let dt = (now - last) as f32;
            last = now;
            take_touches(width, height);
            game_update(GAME, dt);
            if width * height > capacity {
                capacity = width * height;
                hud = realloc(hud, capacity as usize * 4);
            }
            if !gpu_frame(GAME, hud as *mut u32, width, height, dt) {
                // контекст пропал: создаём всё заново
                gpu_shutdown();
                attached = 0;
                lost += 1;
                alive = lost < 3 && gpu_init() == 0;
            } else {
                WINDOW_CHANGED = false;
            }
        }
        unlock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
    }
    lock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
    gpu_shutdown();
    unlock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
    free(hud);
    alive
}

extern "C" fn game_loop(_arg: *mut u8) -> *mut u8 {
    unsafe {
        if GAME.is_null() {
            GAME = game_new(if DATA_PATH[0] != 0 { DATA_PATH.as_ptr() } else { null() });
        }
        audio_open();
        let mut reason = gpu_init();
        if reason == 0 {
            if gpu_loop() {
                return null_mut();
            }
            reason = 8;
        }
        WINDOW_CHANGED = true;
        let cores = sysconf(NPROC);
        let threads = if cores < 1 { 4 } else if cores > 8 { 8 } else { cores as i32 };
        let mut height = 270;
        let mut width = 480;
        let mut applied = 0;
        let mut capacity = 0;
        let mut frame: *mut u32 = null_mut();
        let mut overlay: *mut u32 = null_mut();
        let mut hud_capacity = 0;
        let mut last = seconds();
        let mut slow = 0.025f32;
        while QUIT.load(SeqCst) == 0 {
            audio_check();
            lock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
            if WINDOW.is_null() || RUNNING.load(SeqCst) == 0 {
                unlock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
                usleep(30000);
                last = seconds();
                continue;
            }
            if WINDOW_CHANGED || applied != height {
                ANativeWindow_setBuffersGeometry(WINDOW, 0, 0, 0);
                let mut sw = ANativeWindow_getWidth(WINDOW);
                let mut sh = ANativeWindow_getHeight(WINDOW);
                if sw < 1 { sw = 1; }
                if sh < 1 { sh = 1; }
                lock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
                SCREEN_W = sw as f32;
                SCREEN_H = sh as f32;
                unlock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
                width = height * sw / sh;
                width = (if width < 160 { 160 } else if width > 1000 { 1000 } else { width }) / 2 * 2;
                // 2 = RGBX_8888; картинку растягивает сама система
                ANativeWindow_setBuffersGeometry(WINDOW, width, height, 2);
                WINDOW_CHANGED = false;
                applied = height;
            }
            unlock(addr_of_mut!(WINDOW_LOCK) as *mut u64);

            let now = seconds();
            let dt = (now - last) as f32;
            last = now;

            take_touches(width, height);
            game_update(GAME, dt);
            if width * height > capacity {
                capacity = width * height;
                frame = realloc(frame as *mut u8, capacity as usize * 4) as *mut u32;
            }
            let started = seconds();
            game_draw(GAME, frame, width, height, threads);
            if width * height > hud_capacity {
                hud_capacity = width * height;
                overlay = realloc(overlay as *mut u8, hud_capacity as usize * 4) as *mut u32;
            }
            core::ptr::write_bytes(overlay, 0, (width * height) as usize);
            game_hud(GAME, overlay, width, height);
            for i in 0..(width * height) as usize {
                let o = *overlay.add(i);
                if o == 0 {
                    continue;
                }
                let p = *frame.add(i);
                let k = 256 - (o >> 24);
                *frame.add(i) = 0xFF000000u32
                    | (((p & 0xFF00FF).wrapping_mul(k) >> 8) & 0xFF00FF).wrapping_add(o & 0xFF00FF)
                    | (((p & 0xFF00).wrapping_mul(k) >> 8) & 0xFF00).wrapping_add(o & 0xFF00);
            }
            let mut note = [0u8; 48];
            snprintf(note.as_mut_ptr(), 48, cs!("БЕЗ ВИДЕОЧИПА, КОД %d"), reason);
            draw_text(frame, width, height, 8, height - 14, 1, 0xFFFFFFFF, note.as_ptr());
            slow = slow * 0.95 + (seconds() - started) as f32 * 0.05;

            lock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
            if !WINDOW.is_null() && !WINDOW_CHANGED {
                let mut b: Buffer = core::mem::zeroed();
                if ANativeWindow_lock(WINDOW, &mut b, null_mut()) == 0 {
                    let rows = if height < b.height { height } else { b.height };
                    let cols = if width < b.width { width } else { b.width };
                    for y in 0..rows as usize {
                        core::ptr::copy_nonoverlapping(frame.add(y * width as usize), b.bits.add(y * b.stride as usize), cols as usize);
                    }
                    ANativeWindow_unlockAndPost(WINDOW);
                }
            }
            unlock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
            // подбираем разрешение под скорость телефона
            if slow > 0.040 && height > 180 {
                height -= 45;
                slow = 0.028;
            } else if slow < 0.018 && height < 450 {
                height += 45;
                slow = 0.025;
            }
        }
        free(frame as *mut u8);
        free(overlay as *mut u8);
        null_mut()
    }
}

unsafe fn push_touch(id: i32, phase: i32, x: f32, y: f32) {
    if NTOUCHES < QUEUE {
        TOUCHES[NTOUCHES] = Touch { id, phase, x, y };
        NTOUCHES += 1;
    }
}
unsafe extern "C" fn on_input(_fd: i32, _events: i32, queue: *mut c_void) -> i32 {
    let mut ev: *mut c_void = null_mut();
    while AInputQueue_getEvent(queue, &mut ev) >= 0 {
        if AInputQueue_preDispatchEvent(queue, ev) != 0 {
            continue;
        }
        let mut handled = 0;
        let source = AInputEvent_getSource(ev);
        if AInputEvent_getType(ev) == 1 && (source & 0x401) != 0 && is_pad_key(AKeyEvent_getKeyCode(ev)) {
            pad_key(AKeyEvent_getKeyCode(ev), AKeyEvent_getAction(ev));
            AInputQueue_finishEvent(queue, ev, 1);
            continue;
        }
        if AInputEvent_getType(ev) == 2 && (source & 0x10) != 0 {
            // стики и триггеры
            if AMotionEvent_getAction(ev) == 2 {
                pad_motion(ev);
            }
            AInputQueue_finishEvent(queue, ev, 1);
            continue;
        }
        if AInputEvent_getType(ev) == 1 && AKeyEvent_getKeyCode(ev) == 4 {
            // назад
            handled = TAKES_BACK.load(SeqCst);
            if handled != 0 && AKeyEvent_getAction(ev) == 1 {
                BACK_PRESSES.fetch_add(1, SeqCst);
            }
        }
        if AInputEvent_getType(ev) == 2 {
            handled = 1;
            let action = AMotionEvent_getAction(ev);
            let kind = action & 0xff;
            let index = ((action >> 8) & 0xff) as usize;
            let count = AMotionEvent_getPointerCount(ev);
            lock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
            for i in 0..count {
                let mut phase = -1;
                if (kind == 0 || kind == 5) && i == index {
                    phase = PHASE_DOWN;
                } else if (kind == 1 || kind == 6) && i == index {
                    phase = PHASE_UP;
                } else if kind == 2 {
                    phase = PHASE_MOVE;
                } else if kind == 3 {
                    phase = PHASE_UP;
                }
                if phase >= 0 {
                    push_touch(AMotionEvent_getPointerId(ev, i), phase, AMotionEvent_getX(ev, i) / SCREEN_W, AMotionEvent_getY(ev, i) / SCREEN_H);
                }
            }
            unlock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
        }
        // громкость и «назад» из главного меню оставляем системе
        AInputQueue_finishEvent(queue, ev, handled);
    }
    1
}

unsafe extern "C" fn on_resume(_a: *mut Activity) {
    RUNNING.store(1, SeqCst);
    audio_pause(false);
}
unsafe extern "C" fn on_pause(_a: *mut Activity) {
    RUNNING.store(0, SeqCst);
    SUSPENDED.store(1, SeqCst);
    audio_pause(true);
    lock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
    for id in 0..10 {
        push_touch(id, PHASE_UP, 0.0, 0.0);
    }
    unlock(addr_of_mut!(TOUCH_LOCK) as *mut u64);
    pad_clear();
}
unsafe fn lock_window() {
    UI_WAITING.fetch_add(1, SeqCst);
    lock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
}
unsafe fn unlock_window() {
    unlock(addr_of_mut!(WINDOW_LOCK) as *mut u64);
    UI_WAITING.fetch_sub(1, SeqCst);
}
unsafe extern "C" fn on_window_created(_a: *mut Activity, w: *mut c_void) {
    lock_window();
    WINDOW = w;
    WINDOW_GENERATION += 1;
    WINDOW_CHANGED = true;
    unlock_window();
}
unsafe extern "C" fn on_window_changed(_a: *mut Activity, _w: *mut c_void) {
    lock_window();
    WINDOW_CHANGED = true;
    unlock_window();
}
unsafe extern "C" fn on_window_destroyed(_a: *mut Activity, _w: *mut c_void) {
    // замок гарантирует, что поток сейчас не рисует в это окно
    lock_window();
    WINDOW = null_mut();
    WINDOW_GENERATION += 1;
    unlock_window();
}
unsafe extern "C" fn on_input_created(_a: *mut Activity, q: *mut c_void) {
    AInputQueue_attachLooper(q, ALooper_forThread(), 1, on_input, q);
}
unsafe extern "C" fn on_input_destroyed(_a: *mut Activity, q: *mut c_void) {
    AInputQueue_detachLooper(q);
}
unsafe extern "C" fn on_destroy(_a: *mut Activity) {
    QUIT.store(1, SeqCst);
    if HAS_THREAD {
        pthread_join(THREAD, null_mut());
    }
    HAS_THREAD = false;
    audio_close();
}

extern "C" {
    fn audio_check();
    fn audio_open();
    fn audio_close();
    fn audio_pause(p: bool);
    fn net_set_activity(vm: *mut c_void, activity: *mut c_void);
}

#[no_mangle]
pub unsafe extern "C" fn ANativeActivity_onCreate(a: *mut Activity, _state: *mut c_void, _size: usize) {
    let c = (*a).callbacks;
    (*c).on_resume = Some(on_resume);
    (*c).on_pause = Some(on_pause);
    (*c).on_destroy = Some(on_destroy);
    (*c).on_window_created = Some(on_window_created);
    (*c).on_window_resized = Some(on_window_changed);
    (*c).on_window_redraw = Some(on_window_changed);
    (*c).on_window_destroyed = Some(on_window_destroyed);
    (*c).on_input_created = Some(on_input_created);
    (*c).on_input_destroyed = Some(on_input_destroyed);
    net_set_activity((*a).vm, (*a).clazz);
    if !(*a).internal_data_path.is_null() {
        snprintf(addr_of_mut!(DATA_PATH) as *mut u8, 240, cs!("%s"), (*a).internal_data_path);
    }
    ANativeActivity_setWindowFlags(a, 0x400 | 0x80, 0); // полный экран, не гаснет
    QUIT.store(0, SeqCst);
    HAS_THREAD = pthread_create(addr_of_mut!(THREAD), null(), game_loop, null_mut()) == 0;
}
