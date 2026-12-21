//! Меню, выбор карты, настройки, пауза, победа и кнопки во время игры (бывший screens.c).
#![allow(non_upper_case_globals)]
use crate::audio::{audio_options, audio_play};
use crate::drone::{bots_alive, drone_mode_name, drone_rates, drone_rates_name, drone_tilt_deg, drone_upside_down};
use crate::ffi::*;
use crate::gundata::*;
use crate::render::camera_basis;
use crate::thumbs::{THUMBS, THUMB_H, THUMB_W};
use crate::types::*;
use crate::ui::*;
use crate::update::{rs_game_version, update_check, update_open, update_state};

extern "C" {
    static LEVEL_NAMES: [*const u8; LEVELS];
    fn snprintf(buf: *mut u8, n: usize, fmt: *const u8, ...) -> i32;
    fn game_save(g: *const Game);
    fn game_load(g: *mut Game, level: i32);
    fn game_use_tool(g: *mut Game);
    fn game_detonate(g: *mut Game);
    fn game_jump(g: *mut Game);
    fn game_view_toggle(g: *mut Game);
    fn game_drone_detonate(g: *mut Game);
    fn game_travel(g: *mut Game);
    fn game_on_highway(g: *const Game) -> bool;
    fn game_spawn_vehicle(g: *mut Game, t: i32);
    fn game_toggle_slow(g: *mut Game);
    fn game_car(g: *mut Game);
    fn game_drone(g: *mut Game);
    fn game_drone_mode(g: *mut Game);
    fn game_drone_tilt(g: *mut Game);
    fn game_drone_return(g: *mut Game);
    fn game_drone_drop(g: *mut Game);
    fn game_drone_rates(g: *mut Game);
    fn game_uav_view(g: *mut Game);
    fn game_race(g: *mut Game);
    fn game_drone_flip(g: *mut Game);
}
use crate::car::{car_paint_rgb, VTYPES};

macro_rules! s { ($s:expr) => { concat!($s, "\0").as_ptr() }; }
macro_rules! sp {
    ($buf:expr, $fmt:expr $(, $a:expr)*) => { snprintf($buf.as_mut_ptr(), $buf.len(), concat!($fmt, "\0").as_ptr() $(, $a)*) };
}

const FOV: f32 = 0.72;
const TARGET: f32 = 0.80;
const PLAYER_HP: f32 = 100.0;
const RING_R: f32 = 7.0;
const VT_COUNT: usize = 13;
const VT_VAN: usize = 4; const VT_TAXI: usize = 5; const VT_POLICE: usize = 6; const VT_AMBULANCE: usize = 7;
const VT_FIRE: usize = 8; const VT_TRUCK: usize = 9; const VT_BUS: usize = 10; const VT_PICKUP: usize = 3;
const VT_SCOOTER: usize = 11; const VT_MOPED: usize = 12;
const DM_ACRO: u8 = 2;

const HAMMER: i32 = 0; const GRENADE: i32 = 1; const LAUNCHER: i32 = 3; const SALVO: i32 = 4; const SHAHED: i32 = 5;
const MENU_TOOLS: i32 = 5;
const TOOLS: usize = 6;
const SCR_MENU: i32 = 0; const SCR_MAPS: i32 = 1; const SCR_SETTINGS: i32 = 2; const SCR_PLAY: i32 = 3; const SCR_PAUSE: i32 = 4;
const PHASE_DOWN: i32 = 0; const PHASE_MOVE: i32 = 1;
const PAD_ID: i32 = 900;
const PAD_A: u32 = 1; const PAD_B: u32 = 2; const PAD_START: u32 = 128; const PAD_LS: u32 = 256; const PAD_RS: u32 = 512;
const PAD_UP: u32 = 1024; const PAD_DOWN: u32 = 2048; const PAD_LEFT: u32 = 4096; const PAD_RIGHT: u32 = 8192;
const S_CLICK: i32 = 12; const S_CONFIRM: i32 = 13;
const UPD_BUSY: i32 = 1; const UPD_NEW: i32 = 2; const UPD_CURRENT: i32 = 3; const UPD_FAIL: i32 = 4;

const ACCENT: u32 = 0xFFB22E;
const ACCENT2: u32 = 0xFF7A1A;
const INK: u32 = 0x0E1116;
const PANEL: u32 = 0x141A22;
const SOFT: u32 = 0xB8C2D0;
const RED: u32 = 0xE8432F;

const B_NONE: i32 = 0; const B_USE: i32 = 1; const B_JUMP: i32 = 2; const B_SLOW: i32 = 3; const B_PAUSE: i32 = 4; const B_DETONATE: i32 = 5;
const B_HAMMER: i32 = 6; const B_GRENADE: i32 = 7; const B_DYNAMITE: i32 = 8; const B_LAUNCHER: i32 = 9; const B_SALVO: i32 = 10; const B_SHAHED: i32 = 11;
const B_UAVCAM: i32 = 12; const B_CAR: i32 = 13; const B_DRONE: i32 = 14; const B_DMODE: i32 = 15; const B_DROP: i32 = 16; const B_RTH: i32 = 17;
const B_GIMBAL: i32 = 18; const B_RATES: i32 = 19; const B_RACE: i32 = 20; const B_FLIP: i32 = 21; const B_VIEW: i32 = 22;
const B_PLAY: i32 = 23; const B_MAPS: i32 = 24; const B_SETTINGS: i32 = 25; const B_RESUME: i32 = 26; const B_RESTART: i32 = 27; const B_TO_MENU: i32 = 28;
const B_NEXT: i32 = 29; const B_BACK: i32 = 30; const B_SPAWN: i32 = 31; const B_VCLOSE: i32 = 32; const B_HWY: i32 = 33; const B_UPD_CHECK: i32 = 34;
const B_UPD_OPEN: i32 = 35; const B_BOOM: i32 = 36;
const B_CARD: i32 = 40; const B_SET: i32 = 64; const B_VEH: i32 = 200;

static ROWS: [&str; 5] = ["Звук\0", "Музыка\0", "Графика\0", "Лучи\0", "Камера\0"];
static OPTIONS: [[&str; 3]; 5] = [
    ["Выкл\0", "Вкл\0", ""], ["Выкл\0", "Вкл\0", ""], ["Авто\0", "Быстро\0", "Красиво\0"], ["Выкл\0", "Вкл\0", ""], ["Плавно\0", "Обычно\0", "Резко\0"],
];

#[inline(always)] fn maxf(a: f32, b: f32) -> f32 { if a > b { a } else { b } }
#[inline(always)] fn fabsf(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7fff_ffff) }
const BTN0: Btn = Btn { b: 0, x: 0.0, y: 0.0, w: 0.0, h: 0.0 };

#[no_mangle]
pub unsafe extern "C" fn screens_go(g: *mut Game, screen: i32) {
    (*g).screen = screen;
    (*g).screen_time = 0.0;
    (*g).nheld = 0;
    (*g).moving = false;
    (*g).looking = false;
}

unsafe fn win_panel(g: *const Game) -> bool { (*g).screen == SCR_PLAY && (*g).won && (*g).win_time > 3.5 }

unsafe fn add(out: *mut Btn, n: i32, id: i32, x: f32, y: f32, w: f32, h: f32) -> i32 {
    *out.add(n as usize) = Btn { b: id, x, y, w, h };
    n + 1
}
unsafe fn circle_button(out: *mut Btn, n: i32, id: i32, cx: f32, cy: f32, r: f32) -> i32 { add(out, n, id, cx - r, cy - r, r * 2.0, r * 2.0) }

/// раскладка: одна и та же для рисования и для касаний; u — сотая часть высоты
#[no_mangle]
pub unsafe extern "C" fn screens_layout(g: *const Game, out: *mut Btn) -> i32 {
    let g = &*g;
    let w_ = g.w as f32;
    let u = g.h as f32 / 100.0;
    let mut n = 0;
    match g.screen {
        SCR_MENU => {
            n = add(out, n, B_PLAY, 9.0 * u, 47.0 * u, 62.0 * u, 13.5 * u);
            n = add(out, n, B_MAPS, 9.0 * u, 63.0 * u, 62.0 * u, 11.0 * u);
            n = add(out, n, B_SETTINGS, 9.0 * u, 77.0 * u, 62.0 * u, 11.0 * u);
        }
        SCR_MAPS => {
            n = add(out, n, B_BACK, 5.0 * u, 5.0 * u, 24.0 * u, 11.0 * u);
            let gap = 2.5 * u;
            let cw = (w_ - 10.0 * u - gap * 3.0) / LEVELS as f32;
            for i in 0..LEVELS as i32 {
                n = add(out, n, B_CARD + i, 5.0 * u + i as f32 * (cw + gap), 24.0 * u, cw, 66.0 * u);
            }
        }
        SCR_SETTINGS => {
            let pw = if 138.0 * u < w_ - 6.0 * u { 138.0 * u } else { w_ - 6.0 * u };
            let px = (w_ - pw) / 2.0;
            n = add(out, n, B_BACK, px, 4.0 * u, 24.0 * u, 11.0 * u);
            for row in 0..5 {
                let count = if !OPTIONS[row][2].is_empty() { 3 } else { 2 };
                let x0 = px + pw * 0.34;
                let sw = (pw * 0.64) / count as f32;
                for k in 0..count {
                    n = add(out, n, B_SET + row as i32 * 8 + k, x0 + k as f32 * sw, (19.0 + row as f32 * 12.4) * u, sw, 9.6 * u);
                }
            }
            {
                // обновления: проверить и открыть страницу релизов
                let x0 = px + pw * 0.34;
                let sw = (pw * 0.64) / 2.0;
                n = add(out, n, B_UPD_CHECK, x0, (19.0 + 5.0 * 12.4) * u, sw, 9.6 * u);
                n = add(out, n, B_UPD_OPEN, x0 + sw, (19.0 + 5.0 * 12.4) * u, sw, 9.6 * u);
            }
        }
        SCR_PAUSE => {
            let x = w_ / 2.0 - 34.0 * u;
            n = add(out, n, B_RESUME, x, 26.0 * u, 68.0 * u, 12.5 * u);
            n = add(out, n, B_RESTART, x, 41.0 * u, 68.0 * u, 10.5 * u);
            n = add(out, n, B_SETTINGS, x, 53.5 * u, 68.0 * u, 10.5 * u);
            n = add(out, n, B_SLOW, x, 66.0 * u, 68.0 * u, 10.5 * u);
            n = add(out, n, B_TO_MENU, x, 78.5 * u, 68.0 * u, 10.5 * u);
        }
        SCR_PLAY => 'play: {
            if g.veh_open {
                // меню транспорта: сетка карточек 4 в ряд и «закрыть»
                let pw = if 150.0 * u < w_ - 8.0 * u { 150.0 * u } else { w_ - 8.0 * u };
                let px = (w_ - pw) / 2.0;
                let gap = 2.2 * u;
                let cw = (pw - 6.0 * gap) / 5.0;
                let ch = 22.0 * u;
                n = add(out, n, B_VCLOSE, px + pw - 24.0 * u, 7.5 * u, 22.0 * u, 9.0 * u);
                for i in 0..VT_COUNT {
                    n = add(out, n, B_VEH + i as i32, px + gap + (i % 5) as f32 * (cw + gap), 20.0 * u + (i / 5) as f32 * (ch + gap), cw, ch);
                }
                n = add(out, n, B_HWY, px + gap + (VT_COUNT % 5) as f32 * (cw + gap), 20.0 * u + (VT_COUNT / 5) as f32 * (ch + gap), cw, ch);
                break 'play;
            }
            if win_panel(g) {
                n = add(out, n, B_NEXT, w_ / 2.0 - 34.0 * u, 55.0 * u, 68.0 * u, 13.0 * u);
                n = add(out, n, B_RESTART, w_ / 2.0 - 34.0 * u, 71.0 * u, 32.5 * u, 11.0 * u);
                n = add(out, n, B_TO_MENU, w_ / 2.0 + 1.5 * u, 71.0 * u, 32.5 * u, 11.0 * u);
                break 'play;
            }
            if g.uav_view {
                // вид с борта шахеда: только пауза, замедление и возврат к себе
                n = circle_button(out, n, B_UAVCAM, w_ - 26.0 * u, 10.0 * u, 6.5 * u);
                n = circle_button(out, n, B_PAUSE, w_ - 10.0 * u, 10.0 * u, 6.5 * u);
                break 'play;
            }
            if g.piloting {
                n = circle_button(out, n, B_DRONE, w_ - 26.0 * u, 10.0 * u, 6.5 * u);
                n = circle_button(out, n, B_DMODE, w_ - 42.0 * u, 10.0 * u, 6.5 * u);
                n = circle_button(out, n, B_PAUSE, w_ - 10.0 * u, 10.0 * u, 6.5 * u);
                n = circle_button(out, n, B_RTH, w_ - 13.0 * u, 29.0 * u, 7.2 * u);
                n = circle_button(out, n, B_GIMBAL, w_ - 29.0 * u, 29.0 * u, 6.5 * u);
                n = circle_button(out, n, B_DROP, w_ - 13.0 * u, 52.0 * u, 9.5 * u);
                n = circle_button(out, n, B_RATES, w_ - 45.0 * u, 29.0 * u, 6.5 * u);
                n = circle_button(out, n, B_RACE, w_ - 61.0 * u, 29.0 * u, 6.5 * u);
                if drone_upside_down(&g.world) {
                    n = circle_button(out, n, B_FLIP, w_ - 29.0 * u, 52.0 * u, 8.5 * u);
                }
                n = circle_button(out, n, B_BOOM, w_ - 13.0 * u, 74.0 * u, 7.2 * u);
                break 'play;
            }
            if g.driving != 0 {
                n = circle_button(out, n, B_CAR, w_ - 20.0 * u, 62.0 * u, 10.5 * u);
                n = circle_button(out, n, B_JUMP, w_ - 22.0 * u, 85.0 * u, 11.0 * u);
                n = circle_button(out, n, B_PAUSE, w_ - 10.0 * u, 10.0 * u, 6.5 * u);
                break 'play;
            }
            n = circle_button(out, n, B_USE, w_ - 20.0 * u, 73.0 * u, 12.5 * u);
            n = circle_button(out, n, B_JUMP, w_ - 46.0 * u, 85.0 * u, 9.0 * u);
            if g.near_car != 0 {
                n = circle_button(out, n, B_CAR, w_ - 43.0 * u, 66.0 * u, 9.0 * u);
            }
            n = circle_button(out, n, B_PAUSE, w_ - 10.0 * u, 10.0 * u, 6.5 * u);
            n = circle_button(out, n, B_DRONE, w_ - 26.0 * u, 10.0 * u, 6.5 * u);
            n = circle_button(out, n, B_VIEW, w_ - 42.0 * u, 10.0 * u, 6.5 * u);
            if g.uav_eta > 0.0 {
                n = circle_button(out, n, B_UAVCAM, w_ - 58.0 * u, 10.0 * u, 6.5 * u);
            }
            // оружие по краям: три слева, три справа; пальцы лежат на краях, середина экрана свободна
            for k in 0..MENU_TOOLS {
                let left = k < 3;
                n = add(out, n, B_HAMMER + k, if left { 2.0 * u } else { w_ - 14.5 * u }, (if left { 33.0 } else { 21.0 }) * u + (k % 3) as f32 * 14.2 * u, 12.5 * u, 13.0 * u);
            }
            n = add(out, n, B_SPAWN, w_ - 14.5 * u, 21.0 * u + 2.0 * 14.2 * u, 12.5 * u, 13.0 * u);
            if g.nplaced != 0 {
                n = circle_button(out, n, B_DETONATE, w_ - 63.0 * u, 82.0 * u, 8.5 * u);
            }
        }
        _ => {}
    }
    n
}

fn hit(b: &Btn, x: f32, y: f32, pad: f32) -> bool {
    x >= b.x - pad && y >= b.y - pad && x <= b.x + b.w + pad && y <= b.y + b.h + pad
}
unsafe fn is_held(g: *const Game, b: i32) -> bool {
    for i in 0..(*g).nheld as usize {
        if (*g).held[i].b == b {
            return true;
        }
    }
    false
}

unsafe fn start_level(g: *mut Game, level: i32) {
    (*g).set.level = level;
    game_save(g);
    game_load(g, level);
    screens_go(g, SCR_PLAY);
}
unsafe fn to_menu(g: *mut Game) {
    game_load(g, 0); // на заднем плане снова целый городок
    screens_go(g, SCR_MENU);
}

unsafe fn setting(g: *mut Game, row: i32, k: i32) {
    let set = &mut (*g).set;
    match row {
        0 => set.sound = k,
        1 => set.music = k,
        2 => set.quality = k,
        3 => set.rays = k,
        _ => set.sense = k,
    }
    audio_options((*g).set.sound != 0, (*g).set.music != 0);
    game_save(g);
}

/// кнопки меню срабатывают, когда палец отпустили на них же
unsafe fn activate(g: *mut Game, b: i32) {
    if b >= B_SET && b < B_VEH {
        setting(g, (b - B_SET) / 8, (b - B_SET) % 8);
        audio_play(S_CLICK, 1.0, 0.0, 0.0, 0.0);
        return;
    }
    audio_play(if b == B_PLAY || b == B_RESUME || b == B_NEXT || (b >= B_CARD && b < B_SET) { S_CONFIRM } else { S_CLICK }, 1.0, 0.0, 0.0, 0.0);
    if b >= B_CARD && b < B_SET {
        start_level(g, b - B_CARD);
        return;
    }
    match b {
        B_PLAY => start_level(g, (*g).set.level),
        B_MAPS => screens_go(g, SCR_MAPS),
        B_SETTINGS => {
            (*g).back_to = (*g).screen;
            screens_go(g, SCR_SETTINGS);
        }
        B_RESUME => screens_go(g, SCR_PLAY),
        B_SLOW => game_toggle_slow(g),
        B_RESTART => start_level(g, (*g).level),
        B_TO_MENU => to_menu(g),
        B_NEXT => start_level(g, ((*g).level + 1) % LEVELS as i32),
        B_BACK => game_back(g),
        B_UPD_CHECK => update_check(),
        B_UPD_OPEN => update_open(),
        _ => {}
    }
}

#[no_mangle]
pub unsafe extern "C" fn game_back(g: *mut Game) {
    match (*g).screen {
        SCR_PLAY => {
            if (*g).veh_open {
                (*g).veh_open = false;
            } else {
                screens_go(g, SCR_PAUSE);
            }
        }
        SCR_PAUSE => screens_go(g, SCR_PLAY),
        SCR_MAPS => screens_go(g, SCR_MENU),
        SCR_SETTINGS => screens_go(g, (*g).back_to),
        _ => {}
    }
}
#[no_mangle]
pub unsafe extern "C" fn game_suspend(g: *mut Game) {
    if (*g).screen == SCR_PLAY && !(*g).won {
        screens_go(g, SCR_PAUSE);
    }
}

unsafe fn press(g: *mut Game, b: i32) {
    if b >= B_VEH && b < B_VEH + VT_COUNT as i32 {
        game_spawn_vehicle(g, b - B_VEH);
        return;
    }
    match b {
        B_SPAWN => {
            (*g).veh_open = true;
            audio_play(S_CLICK, 0.8, 0.0, 0.0, 0.0);
        }
        B_HWY => game_travel(g),
        B_VCLOSE => {
            (*g).veh_open = false;
            audio_play(S_CLICK, 0.8, 0.0, 0.0, 0.0);
        }
        B_USE => game_use_tool(g),
        B_JUMP => game_jump(g),
        B_SLOW => game_toggle_slow(g),
        B_PAUSE => {
            audio_play(S_CLICK, 1.0, 0.0, 0.0, 0.0);
            screens_go(g, SCR_PAUSE);
        }
        B_DETONATE => game_detonate(g),
        B_CAR => game_car(g),
        B_DRONE => game_drone(g),
        B_DMODE => game_drone_mode(g),
        B_GIMBAL => game_drone_tilt(g),
        B_RTH => game_drone_return(g),
        B_DROP => game_drone_drop(g),
        B_RATES => game_drone_rates(g),
        B_UAVCAM => game_uav_view(g),
        B_RACE => game_race(g),
        B_FLIP => game_drone_flip(g),
        B_BOOM => game_drone_detonate(g),
        B_VIEW => game_view_toggle(g),
        B_HAMMER | B_GRENADE | B_DYNAMITE | B_LAUNCHER | B_SALVO | B_SHAHED => {
            (*g).tool = b - B_HAMMER;
            audio_play(S_CLICK, 0.8, 0.0, 0.0, 0.0);
        }
        _ => {}
    }
}

// ---------- геймпад ----------
fn dead(v: f32) -> f32 {
    let mut a = fabsf(v);
    if a < 0.16 {
        return 0.0;
    }
    a = (a - 0.16) / 0.84;
    if v < 0.0 { -a } else { a }
}
unsafe fn pad_release(g: *mut Game, b: i32) {
    let mut n = 0usize;
    for i in 0..(*g).nheld as usize {
        if !((*g).held[i].id == PAD_ID && (*g).held[i].b == b) {
            (*g).held[n] = (*g).held[i];
            n += 1;
        }
    }
    (*g).nheld = n as i32;
}
/// нажатие «пальцем» в центре кнопки: так меню работают одинаково и с касанием, и с геймпадом
unsafe fn pad_tap(g: *mut Game, k: &Btn) {
    let x = k.x + k.w / 2.0;
    let y = k.y + k.h / 2.0;
    screens_touch(g, Touch { id: PAD_ID, phase: PHASE_DOWN, x, y });
    screens_touch(g, Touch { id: PAD_ID, phase: 2, x, y });
}
unsafe fn pad_focus_move(g: *mut Game, b: &[Btn], n: usize, dx: i32, dy: i32) {
    let mut cur: i32 = -1;
    for i in 0..n {
        if b[i].b == (*g).focus {
            cur = i as i32;
        }
    }
    if cur < 0 {
        (*g).focus = if n != 0 { b[0].b } else { B_NONE };
        return;
    }
    let cu = cur as usize;
    let cx = b[cu].x + b[cu].w / 2.0;
    let cy = b[cu].y + b[cu].h / 2.0;
    let mut best = 1e18f32;
    let mut pick: i32 = -1;
    for i in 0..n {
        if i == cu {
            continue;
        }
        let ex = b[i].x + b[i].w / 2.0 - cx;
        let ey = b[i].y + b[i].h / 2.0 - cy;
        let along = ex * dx as f32 + ey * dy as f32;
        let across = fabsf(if dx != 0 { ey } else { ex });
        if along < 2.0 {
            continue;
        }
        let cost = along + across * 2.2;
        if cost < best {
            best = cost;
            pick = i as i32;
        }
    }
    if pick >= 0 {
        (*g).focus = b[pick as usize].b;
        audio_play(S_CLICK, 0.5, 0.0, 0.0, 0.0);
    }
}
unsafe fn pad_tool_step(g: *mut Game, d: i32) -> i32 {
    let mut t = ((*g).tool + d + MENU_TOOLS) % MENU_TOOLS;
    if (*g).tool >= MENU_TOOLS {
        t = 0;
    }
    B_HAMMER + t
}

#[no_mangle]
pub unsafe extern "C" fn game_pad(g: *mut Game, p: *const Pad, dt: f32) {
    let p = &*p;
    if !p.connected {
        if (*g).pad.connected {
            if (*g).moving && (*g).move_id == PAD_ID {
                (*g).moving = false;
            }
            if (*g).looking && (*g).look_id == PAD_ID {
                (*g).looking = false;
            }
            pad_release(g, B_USE);
        }
        (*g).pad.connected = false;
        (*g).pad.buttons = 0;
        return;
    }
    let edge = p.buttons & !(*g).pad.buttons;
    let active = edge != 0 || fabsf(p.lx) > 0.4 || fabsf(p.ly) > 0.4 || fabsf(p.rx) > 0.4 || fabsf(p.ry) > 0.4 || p.rt > 0.4;
    if active {
        (*g).pad_used = true;
    }
    let playing = (*g).screen == SCR_PLAY && !win_panel(g);
    let mut b = [BTN0; 24];
    let n = screens_layout(g, b.as_mut_ptr()) as usize;
    if !playing || (*g).veh_open {
        // меню: крестовина или левый стик двигают выбор, A нажимает, B — назад
        let mut known = false;
        for i in 0..n {
            if b[i].b == (*g).focus {
                known = true;
            }
        }
        if !known {
            (*g).focus = if n != 0 { b[0].b } else { B_NONE };
        }
        let mut dx = 0;
        let mut dy = 0;
        let sx = dead(p.lx);
        let sy = dead(p.ly);
        if (p.buttons & PAD_LEFT) != 0 || sx < -0.6 { dx = -1; }
        if (p.buttons & PAD_RIGHT) != 0 || sx > 0.6 { dx = 1; }
        if (p.buttons & PAD_UP) != 0 || sy < -0.6 { dy = -1; }
        if (p.buttons & PAD_DOWN) != 0 || sy > 0.6 { dy = 1; }
        if dx != 0 || dy != 0 {
            (*g).pad_nav -= dt;
            let fresh = (edge & (PAD_LEFT | PAD_RIGHT | PAD_UP | PAD_DOWN)) != 0;
            if fresh || (*g).pad_nav <= 0.0 {
                pad_focus_move(g, &b, n, dx, dy);
                (*g).pad_nav = if fresh { 0.38 } else { 0.14 };
            }
        } else {
            (*g).pad_nav = 0.0;
        }
        if (edge & PAD_A) != 0 {
            for i in 0..n {
                if b[i].b == (*g).focus {
                    let k = b[i];
                    pad_tap(g, &k);
                    break;
                }
            }
        }
        if (edge & PAD_B) != 0 {
            game_back(g);
        }
        if (*g).screen == SCR_PLAY && (edge & PAD_START) != 0 && !(*g).veh_open {
            press(g, B_PAUSE);
        }
        (*g).pad = *p;
        return;
    }
    // игра: стики
    let max = (*g).h as f32 * 0.14;
    let u = (*g).h as f32 / 100.0;
    let lx = dead(p.lx);
    let ly = dead(p.ly);
    let rx = dead(p.rx);
    let ry = dead(p.ry);
    let lmoved = lx != 0.0 || ly != 0.0;
    if lmoved && (!(*g).moving || (*g).move_id == PAD_ID) {
        (*g).moving = true;
        (*g).move_id = PAD_ID;
        (*g).move_start[0] = 22.0 * u;
        (*g).move_start[1] = 76.0 * u;
        (*g).move_now[0] = (*g).move_start[0] + lx * max;
        (*g).move_now[1] = (*g).move_start[1] + ly * max;
    } else if !lmoved && (*g).moving && (*g).move_id == PAD_ID {
        (*g).moving = false;
    }
    if (*g).piloting {
        let rmoved = rx != 0.0 || ry != 0.0;
        if rmoved && (!(*g).looking || (*g).look_id == PAD_ID) {
            (*g).looking = true;
            (*g).look_id = PAD_ID;
            (*g).look_start[0] = (*g).w as f32 - 22.0 * u;
            (*g).look_start[1] = 76.0 * u;
            (*g).look_now[0] = (*g).look_start[0] + rx * max;
            (*g).look_now[1] = (*g).look_start[1] + ry * max;
        } else if !rmoved && (*g).looking && (*g).look_id == PAD_ID {
            (*g).looking = false;
        }
    } else if rx != 0.0 || ry != 0.0 {
        const RATE: [f32; 3] = [0.7, 1.0, 1.45];
        let k = RATE[(*g).set.sense as usize] * dt * 2.7;
        let ax = rx * fabsf(rx);
        let ay = ry * fabsf(ry);
        (*g).cam.yaw += ax * k;
        (*g).cam.pitch = clampf((*g).cam.pitch - ay * k * 0.8, -1.35, 1.35);
    }
    // кнопки
    let mut map = [0i32; 16];
    if (*g).piloting {
        map[0] = B_DROP; map[1] = B_RTH; map[2] = B_DMODE; map[3] = B_DRONE;
        map[4] = B_GIMBAL; map[5] = B_FLIP; map[6] = B_UAVCAM; map[7] = B_PAUSE;
    } else {
        map[0] = B_JUMP; map[1] = B_CAR; map[2] = B_VIEW; map[3] = B_DRONE;
        map[4] = -1; map[5] = -2; map[6] = B_UAVCAM; map[7] = B_PAUSE;
    }
    for i in 0..8 {
        if (edge & (1u32 << i)) == 0 || map[i] == 0 {
            continue;
        }
        if map[i] == -1 {
            press(g, pad_tool_step(g, -1));
        } else if map[i] == -2 {
            press(g, pad_tool_step(g, 1));
        } else {
            press(g, map[i]);
        }
    }
    if (edge & PAD_LS) != 0 { press(g, B_SLOW); }
    if (edge & PAD_RS) != 0 { press(g, if (*g).piloting { B_BOOM } else { B_VIEW }); }
    if (edge & PAD_UP) != 0 { press(g, B_SPAWN); }
    if (edge & PAD_DOWN) != 0 { press(g, B_DETONATE); }
    if (edge & PAD_LEFT) != 0 { press(g, pad_tool_step(g, -1)); }
    if (edge & PAD_RIGHT) != 0 { press(g, pad_tool_step(g, 1)); }
    // правый курок — действие, удерживается (стрельба, бросок, удар)
    let fire = p.rt > 0.45;
    let was = (*g).pad.rt > 0.45 && (*g).pad.connected;
    if fire && !was {
        if (*g).nheld < 16 {
            let k = (*g).nheld as usize;
            (*g).held[k].id = PAD_ID;
            (*g).held[k].b = B_USE;
            (*g).nheld += 1;
        }
        press(g, B_USE);
    } else if !fire && was {
        pad_release(g, B_USE);
    }
    if p.lt > 0.45 && !((*g).pad.lt > 0.45 && (*g).pad.connected) {
        press(g, B_SLOW);
    }
    (*g).pad = *p;
}
#[no_mangle]
pub unsafe extern "C" fn game_pad_active(g: *const Game) -> bool { (*g).pad.connected && (*g).pad_used }

/// рамка выбора в меню
unsafe fn pad_focus_draw(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    if !game_pad_active(g) {
        return;
    }
    let menu = (*g).screen != SCR_PLAY || (*g).veh_open;
    if !menu {
        return;
    }
    let u = c.h as f32 / 100.0;
    for i in 0..n {
        if b[i].b == (*g).focus {
            ui_frame(c, b[i].x - 0.8 * u, b[i].y - 0.8 * u, b[i].w + 1.6 * u, b[i].h + 1.6 * u, 3.0 * u, 0.7 * u, 0xFFD24A, 1.0);
            return;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn screens_touch(g: *mut Game, t: Touch) {
    let playing = (*g).screen == SCR_PLAY && !win_panel(g);
    if t.phase == PHASE_DOWN {
        let mut b = [BTN0; 24];
        let n = screens_layout(g, b.as_mut_ptr());
        let mut id = B_NONE;
        let mut i = n - 1;
        while i >= 0 {
            if hit(&b[i as usize], t.x, t.y, (*g).h as f32 * 0.012) {
                id = b[i as usize].b;
                break;
            }
            i -= 1;
        }
        if id != 0 {
            if (*g).nheld < 16 {
                let k = (*g).nheld as usize;
                (*g).held[k].id = t.id;
                (*g).held[k].b = id;
                (*g).nheld += 1;
            }
            if playing {
                press(g, id);
            }
        } else if (*g).screen == SCR_PLAY && !(*g).veh_open {
            if t.x < (*g).w as f32 * 0.45 && !(*g).moving {
                (*g).moving = true;
                (*g).move_id = t.id;
                (*g).move_start[0] = t.x;
                (*g).move_now[0] = t.x;
                (*g).move_start[1] = t.y;
                (*g).move_now[1] = t.y;
            } else if !(*g).looking {
                (*g).looking = true;
                (*g).look_id = t.id;
                (*g).look_start[0] = t.x;
                (*g).look_now[0] = t.x;
                (*g).look_at[0] = t.x;
                (*g).look_start[1] = t.y;
                (*g).look_now[1] = t.y;
                (*g).look_at[1] = t.y;
            }
        }
    } else if t.phase == PHASE_MOVE {
        if (*g).moving && (*g).move_id == t.id {
            (*g).move_now[0] = t.x;
            (*g).move_now[1] = t.y;
        }
        if (*g).looking && (*g).look_id == t.id && (*g).piloting {
            // у дрона справа второй стик, а не обзор
            (*g).look_now[0] = t.x;
            (*g).look_now[1] = t.y;
        } else if (*g).looking && (*g).look_id == t.id {
            const RATE: [f32; 3] = [0.6, 1.0, 1.5];
            let h = (*g).h as f32 * (1.0 / RATE[(*g).set.sense as usize]);
            (*g).cam.yaw += (t.x - (*g).look_at[0]) / h * 2.6;
            (*g).cam.pitch = clampf((*g).cam.pitch - (t.y - (*g).look_at[1]) / h * 2.2, -1.35, 1.35);
            (*g).look_at[0] = t.x;
            (*g).look_at[1] = t.y;
        }
    } else {
        if (*g).moving && (*g).move_id == t.id {
            (*g).moving = false;
        }
        if (*g).looking && (*g).look_id == t.id {
            (*g).looking = false;
        }
        let mut n = 0usize;
        let mut released = B_NONE;
        for i in 0..(*g).nheld as usize {
            if (*g).held[i].id != t.id {
                (*g).held[n] = (*g).held[i];
                n += 1;
            } else {
                released = (*g).held[i].b;
            }
        }
        (*g).nheld = n as i32;
        if released != 0 && !playing {
            let mut b = [BTN0; 24];
            let count = screens_layout(g, b.as_mut_ptr());
            for i in 0..count as usize {
                if b[i].b == released && hit(&b[i], t.x, t.y, (*g).h as f32 * 0.03) {
                    activate(g, released);
                    break;
                }
            }
        }
    }
}

// ---------- рисование ----------
fn find(b: &[Btn], n: usize, id: i32) -> Option<&Btn> {
    for i in 0..n {
        if b[i].b == id {
            return Some(&b[i]);
        }
    }
    None
}
fn ease(t: f32) -> f32 {
    let t = clampf(t, 0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

/// обычная широкая кнопка
unsafe fn button(c: Canvas, g: *const Game, b: Option<&Btn>, label: *const u8, accent: bool, shift: f32, alpha: f32) {
    let b = match b { Some(b) => b, None => return };
    let u = c.h as f32 / 100.0;
    let x = b.x + shift;
    let r = 2.6 * u;
    let down = is_held(g, b.b);
    if accent {
        ui_rect(c, x, b.y + 0.9 * u, b.w, b.h, r, 0x000000, 0x000000, 0.35 * alpha);
        ui_rect(c, x, b.y, b.w, b.h, r, if down { 0xE89A14 } else { 0xFFC44A }, if down { 0xD9650E } else { ACCENT2 }, alpha);
        ui_frame(c, x, b.y, b.w, b.h, r, 0.35 * u, 0xFFE3A8, 0.7 * alpha);
        ui_text(c, x + b.w / 2.0, b.y + b.h / 2.0, 4.2 * u, 1, 0xFFFFFF, alpha, label);
    } else {
        ui_rect(c, x, b.y, b.w, b.h, r, if down { 0x3A475A } else { PANEL }, if down { 0x2C3646 } else { INK }, (if down { 0.92 } else { 0.68 }) * alpha);
        ui_frame(c, x, b.y, b.w, b.h, r, 0.3 * u, 0xFFFFFF, 0.2 * alpha);
        ui_text(c, x + b.w / 2.0, b.y + b.h / 2.0, 3.4 * u, 1, 0xFFFFFF, alpha, label);
    }
}

unsafe fn clock_text(out: &mut [u8], sec: i32) { sp!(out, "%d:%02d", sec / 60, sec % 60); }

unsafe fn draw_menu(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let t = (*g).screen_time;
    ui_shade(c, 0.82, 0.0, 0x05070B);
    let inn = ease(t * 2.2);
    let shift = (inn - 1.0) * 22.0 * u;
    ui_title(c, 9.0 * u + shift, 19.0 * u, 15.0 * u, 0, 0xFFE08A, ACCENT2, inn, s!("ПОД СНОС"));
    ui_rect(c, 9.3 * u + shift, 30.5 * u, 20.0 * u, 1.1 * u, 0.5 * u, ACCENT, ACCENT2, inn);
    ui_text(c, 9.3 * u + shift, 37.0 * u, 3.0 * u, 0, SOFT, inn, s!("Разбери город по кирпичику"));
    button(c, g, find(b, n, B_PLAY), s!("ИГРАТЬ"), true, shift, inn);
    button(c, g, find(b, n, B_MAPS), s!("КАРТЫ"), false, (ease(t * 2.2 - 0.15) - 1.0) * 22.0 * u, ease(t * 2.2 - 0.15));
    button(c, g, find(b, n, B_SETTINGS), s!("НАСТРОЙКИ"), false, (ease(t * 2.2 - 0.3) - 1.0) * 22.0 * u, ease(t * 2.2 - 0.3));
    let mut ver = [0u8; 48];
    sp!(ver, "версия %s", rs_game_version());
    ui_text(c, c.w as f32 - 4.0 * u, c.h as f32 - 5.0 * u, 2.2 * u, 2, SOFT, 0.7, ver.as_ptr());
    ui_text(c, c.w as f32 - 4.0 * u, c.h as f32 - 10.0 * u, 2.4 * u, 2, 0xFFFFFF, 0.8, LEVEL_NAMES[(*g).set.level as usize]);
}

/// название карты в одну или две строки
unsafe fn card_name(c: Canvas, cx: f32, cy: f32, u: f32, width: f32, name: *const u8) {
    let mut size = 2.7 * u;
    if ui_width(size, name) <= width {
        ui_text(c, cx, cy + 2.2 * u, size, 1, 0xFFFFFF, 1.0, name);
        return;
    }
    let mut first = [0u8; 64];
    let mut cut = 0usize;
    while *name.add(cut) != 0 && *name.add(cut) != b' ' && cut < 62 {
        first[cut] = *name.add(cut);
        cut += 1;
    }
    first[cut] = 0;
    let second: *const u8 = if *name.add(cut) != 0 { name.add(cut + 1) } else { s!("") };
    let w1 = ui_width(size, first.as_ptr());
    let w2 = ui_width(size, second);
    let widest = if w1 > w2 { w1 } else { w2 };
    if widest > width {
        size *= width / widest;
    }
    ui_text(c, cx, cy, size, 1, 0xFFFFFF, 1.0, first.as_ptr());
    ui_text(c, cx, cy + 4.6 * u, size, 1, 0xFFFFFF, 1.0, second);
}

unsafe fn draw_maps(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    ui_rect(c, 0.0, 0.0, c.w as f32, c.h as f32, 0.0, 0x05070B, 0x0B1018, 0.62);
    ui_title(c, c.w as f32 / 2.0, 11.0 * u, 7.0 * u, 1, 0xFFFFFF, 0xC9D4E4, 1.0, s!("КАРТЫ"));
    button(c, g, find(b, n, B_BACK), s!("НАЗАД"), false, 0.0, 1.0);
    let about: [*const u8; LEVELS] = [s!("свободная игра"), s!("взрывчатки: 4"), s!("взрывчатки: 6"), s!("взрывчатки: 8")];
    for i in 0..LEVELS {
        let k = match find(b, n, B_CARD + i as i32) { Some(k) => *k, None => continue };
        let inn = ease((*g).screen_time * 2.5 - i as f32 * 0.12);
        let y = k.y + (1.0 - inn) * 14.0 * u;
        let down = is_held(g, k.b);
        let chosen = i as i32 == (*g).set.level;
        ui_rect(c, k.x, y, k.w, k.h, 2.8 * u, if down { 0x37445A } else { 0x1B232F }, INK, 0.93 * inn);
        let pad = 1.2 * u;
        let iw = k.w - pad * 2.0;
        let ih = 36.0 * u;
        ui_image(c, k.x + pad, y + pad, iw, ih, 2.0 * u, THUMBS[i].as_ptr(), THUMB_W, THUMB_H, inn);
        card_name(c, k.x + k.w / 2.0, y + 43.0 * u, u, iw - 2.0 * u, LEVEL_NAMES[i]);
        ui_text(c, k.x + k.w / 2.0, y + 54.0 * u, 2.2 * u, 1, SOFT, inn, about[i]);
        if i != 0 {
            let mut text = [0u8; 48];
            let mut when = [0u8; 16];
            if (*g).set.best[i] != 0 {
                clock_text(&mut when, (*g).set.best[i]);
                sp!(text, "рекорд %s", when.as_ptr());
            } else {
                sp!(text, "ещё не снесено");
            }
            ui_text(c, k.x + k.w / 2.0, y + 60.0 * u, 2.2 * u, 1, if (*g).set.best[i] != 0 { ACCENT } else { 0x6F7B8C }, inn, text.as_ptr());
        }
        ui_frame(c, k.x, y, k.w, k.h, 2.8 * u, (if chosen { 0.65 } else { 0.3 }) * u, if chosen { ACCENT } else { 0xFFFFFF }, (if chosen { 1.0 } else { 0.18 }) * inn);
    }
}

unsafe fn draw_settings(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let pw = if 138.0 * u < w_ - 6.0 * u { 138.0 * u } else { w_ - 6.0 * u };
    let px = (w_ - pw) / 2.0;
    ui_rect(c, 0.0, 0.0, w_, c.h as f32, 0.0, 0x05070B, 0x0B1018, 0.6);
    ui_title(c, w_ / 2.0, 10.0 * u, 6.0 * u, 1, 0xFFFFFF, 0xC9D4E4, 1.0, s!("НАСТРОЙКИ"));
    button(c, g, find(b, n, B_BACK), s!("НАЗАД"), false, 0.0, 1.0);
    let set = &(*g).set;
    let value = [set.sound, set.music, set.quality, set.rays, set.sense];
    for row in 0..5usize {
        let y = (19.0 + row as f32 * 12.4) * u;
        ui_rect(c, px, y - 1.0 * u, pw, 11.6 * u, 3.0 * u, PANEL, INK, 0.8);
        ui_text(c, px + 4.0 * u, y + 5.0 * u, 3.3 * u, 0, 0xFFFFFF, 1.0, ROWS[row].as_ptr());
        let first = *find(b, n, B_SET + row as i32 * 8).unwrap();
        let count = if !OPTIONS[row][2].is_empty() { 3 } else { 2 };
        ui_rect(c, first.x, y, first.w * count as f32, 9.6 * u, 4.8 * u, 0x070A0F, 0x070A0F, 0.75);
        for k in 0..count {
            let o = *find(b, n, B_SET + row as i32 * 8 + k).unwrap();
            let on = value[row] == k;
            if on {
                ui_rect(c, o.x + 0.6 * u, o.y + 0.6 * u, o.w - 1.2 * u, o.h - 1.2 * u, 4.4 * u, 0xFFC44A, ACCENT2, 1.0);
            }
            ui_text(c, o.x + o.w / 2.0, o.y + o.h / 2.0, 2.8 * u, 1, if on { 0xFFFFFF } else { SOFT }, 1.0, OPTIONS[row][k as usize].as_ptr());
        }
    }
    {
        // обновления
        let y = (19.0 + 5.0 * 12.4) * u;
        let mut tag = [0u8; 24];
        let mut text = [0u8; 64];
        let st = update_state(tag.as_mut_ptr());
        ui_rect(c, px, y - 1.0 * u, pw, 11.6 * u, 3.0 * u, PANEL, INK, 0.8);
        ui_text(c, px + 4.0 * u, y + 3.3 * u, 3.3 * u, 0, 0xFFFFFF, 1.0, s!("Обновление"));
        let arg: *const u8 = if st == UPD_NEW || st == UPD_CURRENT { tag.as_ptr() } else { rs_game_version() };
        if st == UPD_BUSY { sp!(text, "проверяю…", arg); }
        else if st == UPD_NEW { sp!(text, "вышла версия %s", arg); }
        else if st == UPD_CURRENT { sp!(text, "версия %s — свежая", arg); }
        else if st == UPD_FAIL { sp!(text, "нет связи с GitHub", arg); }
        else { sp!(text, "сейчас %s", arg); }
        ui_text(c, px + 4.0 * u, y + 7.4 * u, 2.1 * u, 0, if st == UPD_NEW { ACCENT } else { SOFT }, 1.0, text.as_ptr());
        let k1 = *find(b, n, B_UPD_CHECK).unwrap();
        let k2 = *find(b, n, B_UPD_OPEN).unwrap();
        ui_rect(c, k1.x, y, k1.w * 2.0, 9.6 * u, 4.8 * u, 0x070A0F, 0x070A0F, 0.75);
        let d1 = is_held(g, B_UPD_CHECK);
        let d2 = is_held(g, B_UPD_OPEN);
        ui_rect(c, k1.x + 0.6 * u, k1.y + 0.6 * u, k1.w - 1.2 * u, k1.h - 1.2 * u, 4.4 * u, if d1 { 0x3A4658 } else { 0x1F2733 }, 0x1F2733, 1.0);
        ui_text(c, k1.x + k1.w / 2.0, k1.y + k1.h / 2.0, 2.8 * u, 1, 0xFFFFFF, 1.0, if st == UPD_BUSY { s!("ЖДУ…") } else { s!("ПРОВЕРИТЬ") });
        let hot = st == UPD_NEW;
        ui_rect(c, k2.x + 0.6 * u, k2.y + 0.6 * u, k2.w - 1.2 * u, k2.h - 1.2 * u, 4.4 * u, if hot { 0xFFC44A } else if d2 { 0x3A4658 } else { 0x1F2733 }, if hot { ACCENT2 } else { 0x1F2733 }, 1.0);
        ui_text(c, k2.x + k2.w / 2.0, k2.y + k2.h / 2.0, 2.8 * u, 1, 0xFFFFFF, 1.0, if hot { s!("СКАЧАТЬ") } else { s!("РЕЛИЗЫ") });
    }
    ui_text(c, w_ / 2.0, 96.5 * u, 2.2 * u, 1, 0x8B97A8, 1.0, s!("«Быстро» — для слабого телефона или если он греется"));
}

unsafe fn draw_pause(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    ui_rect(c, 0.0, 0.0, w_, c.h as f32, 0.0, 0x05070B, 0x05070B, 0.45);
    ui_rect(c, w_ / 2.0 - 40.0 * u, 7.0 * u, 80.0 * u, 85.0 * u, 5.0 * u, PANEL, INK, 0.82);
    ui_frame(c, w_ / 2.0 - 40.0 * u, 7.0 * u, 80.0 * u, 85.0 * u, 5.0 * u, 0.3 * u, 0xFFFFFF, 0.16);
    ui_title(c, w_ / 2.0, 18.0 * u, 7.5 * u, 1, 0xFFE08A, ACCENT2, 1.0, s!("ПАУЗА"));
    button(c, g, find(b, n, B_RESUME), s!("ПРОДОЛЖИТЬ"), true, 0.0, 1.0);
    button(c, g, find(b, n, B_RESTART), s!("ЗАНОВО"), false, 0.0, 1.0);
    button(c, g, find(b, n, B_SETTINGS), s!("НАСТРОЙКИ"), false, 0.0, 1.0);
    button(c, g, find(b, n, B_SLOW), if (*g).slow { s!("ЗАМЕДЛЕНИЕ: ВКЛ") } else { s!("ЗАМЕДЛЕНИЕ: ВЫКЛ") }, false, 0.0, 1.0);
    button(c, g, find(b, n, B_TO_MENU), s!("В МЕНЮ"), false, 0.0, 1.0);
}

unsafe fn draw_win(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let inn = ease(((*g).win_time - 3.5) * 2.5);
    let drop = (1.0 - inn) * -12.0 * u;
    ui_rect(c, 0.0, 0.0, w_, c.h as f32, 0.0, 0x05070B, 0x05070B, 0.35 * inn);
    ui_rect(c, w_ / 2.0 - 46.0 * u, 11.0 * u + drop, 92.0 * u, 78.0 * u, 5.0 * u, PANEL, INK, 0.86 * inn);
    ui_frame(c, w_ / 2.0 - 46.0 * u, 11.0 * u + drop, 92.0 * u, 78.0 * u, 5.0 * u, 0.45 * u, ACCENT, 0.8 * inn);
    ui_title(c, w_ / 2.0, 23.0 * u + drop, 6.2 * u, 1, 0xFFE08A, ACCENT2, inn, s!("ОБЪЕКТ СНЕСЁН!"));
    let mut when = [0u8; 16];
    let mut text = [0u8; 64];
    clock_text(&mut when, (*g).time as i32);
    ui_title(c, w_ / 2.0, 38.0 * u + drop, 9.0 * u, 1, 0xFFFFFF, 0xD5DEEA, inn, when.as_ptr());
    clock_text(&mut when, (*g).set.best[(*g).level as usize]);
    sp!(text, "лучшее время: %s", when.as_ptr());
    ui_text(c, w_ / 2.0, 49.0 * u + drop, 2.6 * u, 1, SOFT, inn, text.as_ptr());
    button(c, g, find(b, n, B_NEXT), s!("СЛЕДУЮЩАЯ КАРТА"), true, 0.0, inn);
    button(c, g, find(b, n, B_RESTART), s!("ЗАНОВО"), false, 0.0, inn);
    button(c, g, find(b, n, B_TO_MENU), s!("В МЕНЮ"), false, 0.0, inn);
}

/// значки инструментов; s — половина размера значка
unsafe fn icon_tool(c: Canvas, tool: i32, x: f32, y: f32, s: f32, color: u32, alpha: f32) {
    if tool == HAMMER {
        ui_line(c, x - 0.7 * s, y + 0.75 * s, x + 0.2 * s, y - 0.2 * s, 0.26 * s, color, alpha);
        ui_line(c, x - 0.15 * s, y - 0.75 * s, x + 0.75 * s, y + 0.15 * s, 0.55 * s, color, alpha);
    } else if tool == GRENADE {
        ui_circle(c, x - 0.05 * s, y + 0.2 * s, 0.58 * s, color, alpha);
        ui_line(c, x - 0.05 * s, y - 0.4 * s, x - 0.05 * s, y - 0.62 * s, 0.42 * s, color, alpha);
        ui_ring(c, x + 0.42 * s, y - 0.58 * s, 0.26 * s, 0.11 * s, color, alpha);
    } else if tool == LAUNCHER {
        ui_line(c, x - 0.05 * s, y + 0.05 * s, x + 0.78 * s, y - 0.55 * s, 0.34 * s, color, alpha);
        ui_line(c, x - 0.5 * s, y + 0.38 * s, x - 0.02 * s, y + 0.03 * s, 0.66 * s, color, alpha);
        ui_line(c, x - 0.45 * s, y + 0.5 * s, x - 0.62 * s, y + 0.88 * s, 0.24 * s, color, alpha);
        ui_line(c, x + 0.3 * s, y - 0.12 * s, x + 0.45 * s, y + 0.3 * s, 0.18 * s, color, alpha);
        ui_circle(c, x + 0.84 * s, y - 0.6 * s, 0.2 * s, ACCENT, alpha);
    } else if tool == SALVO {
        // пакет направляющих: две строки по три ракеты, летящие вверх вправо
        for row in 0..2 {
            for col in 0..3 {
                let ox = x + (col - 1) as f32 * 0.5 * s - 0.2 * s;
                let oy = y + (row as f32 - 0.5) * 0.62 * s + 0.2 * s;
                ui_line(c, ox - 0.28 * s, oy + 0.2 * s, ox + 0.32 * s, oy - 0.2 * s, 0.2 * s, color, alpha);
                ui_circle(c, ox + 0.38 * s, oy - 0.24 * s, 0.12 * s, ACCENT, alpha);
            }
        }
    } else if tool == SHAHED {
        // треугольное крыло сверху, мотор сзади
        ui_triangle(c, x, y - 0.85 * s, x - 0.85 * s, y + 0.7 * s, x + 0.85 * s, y + 0.7 * s, color, alpha);
        ui_line(c, x, y - 0.5 * s, x, y + 0.95 * s, 0.2 * s, INK, alpha);
        ui_circle(c, x, y + 0.95 * s, 0.18 * s, ACCENT, alpha);
    } else {
        for k in -1..=1 {
            ui_rect(c, x + k as f32 * 0.42 * s - 0.17 * s, y - 0.3 * s, 0.34 * s, 1.05 * s, 0.1 * s, color, color, alpha);
        }
        ui_rect(c, x - 0.66 * s, y + 0.12 * s, 1.32 * s, 0.2 * s, 0.0, INK, INK, alpha);
        ui_line(c, x, y - 0.3 * s, x + 0.3 * s, y - 0.72 * s, 0.1 * s, color, alpha);
        ui_circle(c, x + 0.34 * s, y - 0.76 * s, 0.14 * s, ACCENT, alpha);
    }
}

unsafe fn round_button(c: Canvas, g: *const Game, b: &Btn, fill: u32, alpha: f32, rim: u32) {
    let r = b.w / 2.0;
    let x = b.x + r;
    let y = b.y + r;
    let u = c.h as f32 / 100.0;
    let down = is_held(g, b.b);
    ui_circle(c, x, y, r, fill, if down { alpha + 0.3 } else { alpha });
    ui_ring(c, x, y, r, 0.55 * u, rim, if down { 1.0 } else { 0.6 });
}

unsafe fn icon_car(c: Canvas, x: f32, y: f32, s: f32, color: u32) {
    ui_rect(c, x - 0.5 * s, y - 0.62 * s, 1.0 * s, 0.55 * s, 0.22 * s, color, color, 1.0);
    ui_rect(c, x - 0.34 * s, y - 0.48 * s, 0.68 * s, 0.24 * s, 0.06 * s, INK, INK, 0.9);
    ui_rect(c, x - 0.95 * s, y - 0.15 * s, 1.9 * s, 0.55 * s, 0.2 * s, color, color, 1.0);
    let mut k = -1;
    while k <= 1 {
        ui_circle(c, x + k as f32 * 0.52 * s, y + 0.45 * s, 0.27 * s, INK, 1.0);
        ui_circle(c, x + k as f32 * 0.52 * s, y + 0.45 * s, 0.17 * s, color, 1.0);
        k += 2;
    }
}

unsafe fn stick_draw(c: Canvas, g: *const Game) {
    let u = c.h as f32 / 100.0;
    if (*g).moving {
        let mut dx = (*g).move_now[0] - (*g).move_start[0];
        let mut dy = (*g).move_now[1] - (*g).move_start[1];
        let len = sqrtf(dx * dx + dy * dy);
        let max = 14.0 * u;
        if len > max {
            dx *= max / len;
            dy *= max / len;
        }
        ui_circle(c, (*g).move_start[0], (*g).move_start[1], 14.0 * u, 0xFFFFFF, 0.1);
        ui_ring(c, (*g).move_start[0], (*g).move_start[1], 14.0 * u, 0.5 * u, 0xFFFFFF, 0.45);
        ui_circle(c, (*g).move_start[0] + dx, (*g).move_start[1] + dy, 6.0 * u, 0xFFFFFF, 0.6);
    } else {
        ui_ring(c, 22.0 * u, 76.0 * u, 12.0 * u, 0.45 * u, 0xFFFFFF, 0.22);
        ui_circle(c, 22.0 * u, 76.0 * u, 4.5 * u, 0xFFFFFF, 0.18);
    }
}
unsafe fn pause_slow(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let k = *find(b, n, B_PAUSE).unwrap();
    round_button(c, g, &k, INK, 0.55, 0xFFFFFF);
    let x = k.x + k.w / 2.0;
    let y = k.y + k.h / 2.0;
    let mut i = -1;
    while i <= 1 {
        ui_rect(c, x + i as f32 * 1.4 * u - 0.75 * u, y - 2.6 * u, 1.5 * u, 5.2 * u, 0.5 * u, 0xFFFFFF, 0xFFFFFF, 0.95);
        i += 2;
    }
    if (*g).slow {
        ui_text(c, c.w as f32 - 10.0 * u, 20.0 * u, 2.2 * u, 1, 0x9FD0FF, 1.0, s!("замедление"));
    }
}

/// дрон: корпус, четыре луча и круги лопастей
unsafe fn icon_drone(c: Canvas, x: f32, y: f32, s: f32, color: u32) {
    for k in 0..4 {
        let sx = if k & 1 != 0 { 1.0 } else { -1.0 };
        let sy = if k & 2 != 0 { 1.0 } else { -1.0 };
        ui_line(c, x, y, x + sx * 0.85 * s, y + sy * 0.6 * s, 0.2 * s, color, 1.0);
        ui_ring(c, x + sx * 0.85 * s, y + sy * 0.6 * s, 0.34 * s, 0.12 * s, color, 1.0);
    }
    ui_rect(c, x - 0.33 * s, y - 0.2 * s, 0.66 * s, 0.4 * s, 0.12 * s, color, color, 1.0);
}

/// экранные координаты точки мира, false — если она позади камеры
unsafe fn project(cam: *const Camera, w_: f32, h_: f32, p: &[f32; 3], sx: &mut f32, sy: &mut f32) -> bool {
    let mut f = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    let mut d = [0.0f32; 3];
    camera_basis(cam, f.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    for k in 0..3 {
        d[k] = p[k] - (*cam).pos[k];
    }
    let z = f[0] * d[0] + f[1] * d[1] + f[2] * d[2];
    if z < 1.0 {
        return false;
    }
    let scale = h_ / (2.0 * (if (*cam).fov > 0.0 { (*cam).fov } else { FOV }) * z);
    *sx = w_ / 2.0 + (r[0] * d[0] + r[1] * d[1] + r[2] * d[2]) * scale;
    *sy = h_ / 2.0 - (u[0] * d[0] + u[1] * d[1] + u[2] * d[2]) * scale;
    true
}

unsafe fn signal_bars(c: Canvas, x: f32, y: f32, u: f32, level: f32) {
    for i in 0..4 {
        let h = (1.2 + i as f32 * 0.95) * u;
        let on = level > 0.12 + i as f32 * 0.22;
        let col = if on { 0xFFFFFF } else { 0x6F7A88 };
        ui_rect(c, x + i as f32 * 1.7 * u, y - h, 1.2 * u, h, 0.3 * u, col, col, if on { 0.95 } else { 0.45 });
    }
}

/// искусственный горизонт: линия и шкала наклона по реальному положению камеры
unsafe fn horizon(c: Canvas, g: *const Game, u: f32) {
    let w_ = c.w as f32;
    let h_ = c.h as f32;
    let mut f = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut up = [0.0f32; 3];
    camera_basis(&(*g).cam, f.as_mut_ptr(), r.as_mut_ptr(), up.as_mut_ptr());
    let fh = sqrtf(f[0] * f[0] + f[2] * f[2]);
    if fh < 0.25 {
        return;
    }
    let mut gx = r[1];
    let mut gy = up[1];
    let gl = sqrtf(gx * gx + gy * gy);
    if gl < 1e-3 {
        return;
    }
    gx /= gl;
    gy /= gl;
    let dir = [gy, gx]; // вдоль горизонта в экранных координатах, y вниз
    for i in -2..=2i32 {
        let a = i as f32 * 0.2618;
        let mut p = [0.0f32; 3];
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        for k in 0..3 {
            p[k] = (*g).cam.pos[k] + 120.0 * (if k == 1 { sinf(a) } else { cosf(a) * f[k] / fh });
        }
        if !project(&(*g).cam, w_, h_, &p, &mut sx, &mut sy) {
            continue;
        }
        let half = (if i != 0 { 4.5 } else { 13.0 }) * u;
        let gap = if i != 0 { 0.0 } else { 3.2 * u };
        let cx = w_ / 2.0;
        let cy = h_ / 2.0;
        if fabsf(sx - cx) > 40.0 * u || fabsf(sy - cy) > 42.0 * u {
            continue;
        }
        let alpha = if i != 0 { 0.55 } else { 0.9 };
        ui_line(c, sx - dir[0] * half, sy - dir[1] * half, sx - dir[0] * gap, sy - dir[1] * gap, 0.28 * u, 0xE6FFEA, alpha);
        ui_line(c, sx + dir[0] * gap, sy + dir[1] * gap, sx + dir[0] * half, sy + dir[1] * half, 0.28 * u, 0xE6FFEA, alpha);
    }
}

/// кольцо гонки: окружность в плоскости, перпендикулярной направлению пролёта
unsafe fn draw_ring(c: Canvas, g: *const Game, i: i32, color: u32, alpha: f32, weight: f32) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let h_ = c.h as f32;
    let mut px = 0.0f32;
    let mut py = 0.0f32;
    let mut have = false;
    let o = (*g).ring[i as usize];
    let n = (*g).ring_n[i as usize];
    let side = [-n[2], 0.0, n[0]];
    let dx = o[0] - (*g).cam.pos[0];
    let dy = o[1] - (*g).cam.pos[1];
    let dz = o[2] - (*g).cam.pos[2];
    let dist = sqrtf(dx * dx + dy * dy + dz * dz);
    let thick = clampf(weight * 26.0 / (dist + 8.0), 0.22, 0.9) * u;
    for k in 0..=28 {
        let a = k as f32 * 6.2831853 / 28.0;
        let ca = cosf(a) * RING_R;
        let sa = sinf(a) * RING_R;
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        let p = [o[0] + side[0] * ca, o[1] + sa, o[2] + side[2] * ca];
        let ok = project(&(*g).cam, w_, h_, &p, &mut sx, &mut sy);
        if ok && have && fabsf(sx - px) < w_ && fabsf(sy - py) < h_ {
            ui_line(c, px, py, sx, sy, thick, color, alpha);
        }
        have = ok;
        px = sx;
        py = sy;
    }
}
/// куда лететь к кольцу: на экране подпись с расстоянием, за кадром — стрелка у края
unsafe fn ring_pointer(c: Canvas, g: *const Game, i: i32, color: u32) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let h_ = c.h as f32;
    let mut f = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut up = [0.0f32; 3];
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    camera_basis(&(*g).cam, f.as_mut_ptr(), r.as_mut_ptr(), up.as_mut_ptr());
    let o = (*g).ring[i as usize];
    let v = [o[0] - (*g).cam.pos[0], o[1] - (*g).cam.pos[1], o[2] - (*g).cam.pos[2]];
    let dist = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    let mut text = [0u8; 32];
    sp!(text, "%d м", (dist * 0.3 + 0.5) as i32);
    if project(&(*g).cam, w_, h_, &o, &mut sx, &mut sy) && sx > 8.0 * u && sx < w_ - 8.0 * u && sy > 12.0 * u && sy < h_ - 12.0 * u {
        ui_text(c, sx, sy + 5.5 * u, 2.4 * u, 1, color, 0.95, text.as_ptr());
        return;
    }
    let mut x = v[0] * r[0] + v[1] * r[1] + v[2] * r[2];
    let mut y = v[0] * up[0] + v[1] * up[1] + v[2] * up[2];
    let mut len = sqrtf(x * x + y * y);
    if len < 1e-3 {
        x = 1.0;
        y = 0.0;
        len = 1.0;
    }
    x /= len;
    y /= len;
    let sx_lim = if fabsf(x) > 1e-3 { (w_ / 2.0 - 14.0 * u) / fabsf(x) } else { 1e9 };
    let sy_lim = if fabsf(y) > 1e-3 { (h_ / 2.0 - 18.0 * u) / fabsf(y) } else { 1e9 };
    let s = if sx_lim < sy_lim { sx_lim } else { sy_lim };
    let ax = w_ / 2.0 + x * s;
    let ay = h_ / 2.0 - y * s;
    let sz = 3.2 * u;
    ui_triangle(c, ax + x * sz, ay - y * sz, ax - x * sz * 0.4 - y * sz * 0.9, ay + y * sz * 0.4 - x * sz * 0.9, ax - x * sz * 0.4 + y * sz * 0.9, ay + y * sz * 0.4 + x * sz * 0.9, color, 0.95);
    ui_text(c, ax - x * 5.5 * u, ay + y * 5.5 * u + 1.0 * u, 2.2 * u, 1, color, 0.95, text.as_ptr());
}

/// тревога при запуске дрона: красная плашка «опасность БПЛА», пока дрон в воздухе — метка сверху
unsafe fn draw_uav(c: Canvas, g: *const Game) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let blink = fmodf((*g).clock, 0.7) < 0.42;
    if (*g).uav_alert > 0.0 {
        let fade = clampf((*g).uav_alert * 2.0, 0.0, 1.0);
        ui_rect(c, w_ / 2.0 - 40.0 * u, 15.0 * u, 80.0 * u, 19.0 * u, 3.0 * u, if blink { 0xD8281C } else { 0x8E1A12 }, 0xFF8A70, 0.9 * fade);
        ui_frame(c, w_ / 2.0 - 40.0 * u, 15.0 * u, 80.0 * u, 19.0 * u, 3.0 * u, 0.45 * u, 0xFFFFFF, 0.8 * fade);
        ui_text(c, w_ / 2.0, 20.0 * u, 3.0 * u, 1, 0xFFE3A8, fade, s!("ВНИМАНИЕ!"));
        ui_text(c, w_ / 2.0, 27.5 * u, 4.6 * u, 1, 0xFFFFFF, fade, s!("ОПАСНОСТЬ БПЛА"));
    } else if (*g).uav_eta <= 0.0 && (*g).world.drone.on && (*g).world.drone.armed {
        ui_text(c, w_ / 2.0, 6.0 * u, 2.4 * u, 1, 0xFF6A4D, if blink { 0.95 } else { 0.55 }, s!("БПЛА В ВОЗДУХЕ"));
    }
    if (*g).uav_eta > 0.0 {
        let mut t = [0u8; 48];
        sp!(t, "ШАХЕД: УДАР ЧЕРЕЗ %.1f с", (*g).uav_eta as f64);
        ui_text(c, w_ / 2.0, if (*g).uav_alert > 0.6 { 37.5 * u } else { 6.0 * u }, 3.0 * u, 1, 0xFFFFFF, 1.0, t.as_ptr());
    }
}

unsafe fn draw_flight(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let h_ = c.h as f32;
    let w = &(*g).world;
    let d = &w.drone;
    let body: Option<&Body> = if d.on { Some(&w.body[d.body as usize]) } else { None };
    let mut text = [0u8; 96];
    const OSD: u32 = 0xE6FFEA;
    horizon(c, g, u);
    ui_circle(c, w_ / 2.0, h_ / 2.0, 0.35 * u, OSD, 0.9);
    // прицел сброса
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    if (*g).sight_ok && (*g).charges > 0 && project(&(*g).cam, w_, h_, &(*g).sight, &mut sx, &mut sy) && sx > 0.0 && sx < w_ && sy > 0.0 && sy < h_ {
        ui_ring(c, sx, sy, 2.6 * u, 0.4 * u, 0xFF6A4D, 0.95);
        ui_circle(c, sx, sy, 0.35 * u, 0xFF6A4D, 1.0);
        for k in 0..4 {
            let dx = if k & 1 != 0 { if k & 2 != 0 { 1.0 } else { -1.0 } } else { 0.0 };
            let dy = if k & 1 != 0 { 0.0 } else if k & 2 != 0 { 1.0 } else { -1.0 };
            ui_line(c, sx + dx * 2.9 * u, sy + dy * 2.9 * u, sx + dx * 4.4 * u, sy + dy * 4.4 * u, 0.35 * u, 0xFF6A4D, 0.95);
        }
    }
    // сведения слева сверху
    ui_rect(c, 3.0 * u, 3.0 * u, 62.0 * u, 28.0 * u, 2.6 * u, PANEL, INK, 0.62);
    sp!(text, "ДРОН · %s", drone_mode_name(d.mode as i32));
    ui_text(c, 6.0 * u, 7.5 * u, 2.6 * u, 0, 0xFFFFFF, 1.0, text.as_ptr());
    signal_bars(c, 53.0 * u, 9.2 * u, u, d.signal);
    let bat = clampf(d.battery, 0.0, 1.0);
    let bw = 40.0 * u;
    ui_rect(c, 6.0 * u, 12.6 * u, bw, 2.2 * u, 1.1 * u, 0x000000, 0x000000, 0.55);
    let tone: u32 = if bat > 0.4 { 0x5FD36A } else if bat > 0.18 { 0xFFC44A } else { 0xFF5A45 };
    if bat > 0.01 {
        ui_rect(c, 6.0 * u, 12.6 * u, if bat * bw < 2.2 * u { 2.2 * u } else { bat * bw }, 2.2 * u, 1.1 * u, tone, tone, 1.0);
    }
    sp!(text, "%d%%", (bat * 100.0 + 0.5) as i32);
    ui_text(c, 62.0 * u, 13.7 * u, 2.6 * u, 2, tone, 1.0, text.as_ptr());
    sp!(text, "%.1f В", (13.2f32 + 3.6 * bat) as f64);
    ui_text(c, 6.0 * u, 18.6 * u, 2.2 * u, 0, tone, 1.0, text.as_ptr());
    sp!(text, "сигнал %d%%", (clampf(d.signal, 0.0, 1.0) * 100.0 + 0.5) as i32);
    ui_text(c, 62.0 * u, 18.6 * u, 2.2 * u, 2, SOFT, 1.0, text.as_ptr());
    sp!(text, "корпус %d%%  ·  заряды %d", clampf(d.hp, 0.0, 100.0) as i32, (*g).charges);
    ui_text(c, 6.0 * u, 23.6 * u, 2.2 * u, 0, SOFT, 1.0, text.as_ptr());
    let secs = (*g).flight_time as i32;
    sp!(text, "полёт %d:%02d  ·  рекорд скорости %d км/ч", secs / 60, secs % 60, ((*g).top_speed * 3.6 + 0.5) as i32);
    ui_text(c, 6.0 * u, 28.4 * u, 2.0 * u, 0, SOFT, 0.85, text.as_ptr());
    // предупреждения посередине сверху
    let blink = fmodf((*g).clock, 0.8) < 0.5;
    let mut warn: *const u8 = core::ptr::null();
    let mut warn_color: u32 = 0xFFC44A;
    if d.battery <= 0.0 { warn = s!("МОТОРЫ ОТКЛЮЧИЛИСЬ"); warn_color = 0xFF5A45; }
    else if d.rth && d.failsafe == 1 { warn = s!("НИЗКИЙ ЗАРЯД — ВОЗВРАТ"); warn_color = 0xFF5A45; }
    else if d.rth && d.failsafe == 2 { warn = s!("НЕТ СВЯЗИ — ВОЗВРАТ"); warn_color = 0xFF5A45; }
    else if d.rth { warn = s!("ВОЗВРАТ ДОМОЙ"); warn_color = 0x7CE08A; }
    else if drone_upside_down(w) { warn = s!("ПЕРЕВЁРНУТ: НАЖМИ ПЕРЕВОРОТ"); warn_color = 0xFF9A3D; }
    else if d.signal < 0.25 { warn = s!("СЛАБЫЙ СИГНАЛ"); }
    else if d.battery < 0.28 { warn = s!("ЗАРЯД НА ИСХОДЕ"); }
    if !warn.is_null() && (blink || d.battery > 0.18) {
        ui_text(c, w_ / 2.0, 14.0 * u, 3.2 * u, 1, warn_color, 1.0, warn);
    }
    if !(*g).msg.is_null() && (*g).msg_time > 0.0 {
        ui_text(c, w_ / 2.0, 22.0 * u, 2.8 * u, 1, 0xFFFFFF, clampf((*g).msg_time * 2.0, 0.0, 1.0), (*g).msg);
    }
    if (*g).uav_alert > 0.0 || (*g).uav_eta > 0.0 {
        draw_uav(c, g);
    }
    // телеметрия внизу
    if let Some(body) = body {
        let alt = (body.pos[1] - GROUND as f32) * 0.3;
        let speed = sqrtf(body.vel[0] * body.vel[0] + body.vel[1] * body.vel[1] + body.vel[2] * body.vel[2]) * 0.3;
        let dx = body.pos[0] - d.home[0];
        let dz = body.pos[2] - d.home[2];
        let home = sqrtf(dx * dx + dz * dz) * 0.3;
        ui_rect(c, w_ / 2.0 - 36.0 * u, 82.5 * u, 86.0 * u, 16.5 * u, 3.0 * u, PANEL, INK, 0.4);
        sp!(text, "%d", (speed * 3.6 + 0.5) as i32);
        ui_text(c, w_ / 2.0, 87.5 * u, 6.4 * u, 1, OSD, 0.97, text.as_ptr());
        ui_text(c, w_ / 2.0, 91.5 * u, 2.1 * u, 1, SOFT, 0.9, s!("км/ч"));
        sp!(text, "ВЫС %d м", (alt + 0.5) as i32);
        ui_text(c, w_ / 2.0 - 26.0 * u, 95.5 * u, 2.7 * u, 1, OSD, 0.95, text.as_ptr());
        sp!(text, "ДОМ %d м", (home + 0.5) as i32);
        ui_text(c, w_ / 2.0 + 26.0 * u, 95.5 * u, 2.7 * u, 1, OSD, 0.95, text.as_ptr());
        // стрелка к дому относительно носа: вверх — прямо, вправо — вправо
        let bearing = atan2f(-dx, -dz) - d.heading;
        let ax = w_ / 2.0 + 43.0 * u;
        let ay = 93.2 * u;
        let s = 3.2 * u;
        let sn = sinf(bearing);
        let cs = cosf(bearing);
        let tx = sn;
        let ty = -cs;
        let qx = cs;
        let qy = sn;
        ui_triangle(c, ax + tx * s, ay + ty * s, ax - tx * s * 0.6 - qx * s * 0.6, ay - ty * s * 0.6 - qy * s * 0.6,
                    ax - tx * s * 0.6 + qx * s * 0.6, ay - ty * s * 0.6 + qy * s * 0.6, 0x7CE08A, 0.95);
    }
    // гонка: кольца, счёт и время
    if (*g).race_on || (*g).race_done {
        if (*g).race_on {
            let i = (*g).race_next;
            draw_ring(c, g, i, 0xFFD23F, 1.0, 1.0 + (*g).race_flash);
            ring_pointer(c, g, i, 0xFFD23F);
            if (i as usize) + 1 < RINGS {
                draw_ring(c, g, i + 1, 0x6BD6FF, 0.5, 0.6);
            }
            sp!(text, "КОЛЬЦО %d/%d  ·  %d.%d с", i + 1, RINGS as i32, (*g).race_time as i32, ((*g).race_time * 10.0) as i32 % 10);
            ui_text(c, w_ / 2.0, 7.0 * u, 3.3 * u, 1, 0xFFE9A0, 1.0, text.as_ptr());
        }
        if (*g).race_best > 0.0 {
            sp!(text, "лучшее время %d.%d с", (*g).race_best as i32, ((*g).race_best * 10.0) as i32 % 10);
            ui_text(c, w_ / 2.0, if (*g).race_on { 11.6 * u } else { 7.0 * u }, 2.2 * u, 1, SOFT, 0.9, text.as_ptr());
        }
    }
    pause_slow(c, g, b, n);
    let mut k = *find(b, n, B_DRONE).unwrap();
    round_button(c, g, &k, INK, 0.6, 0xFFFFFF);
    let mut x = k.x + k.w / 2.0;
    let mut y = k.y + k.h / 2.0;
    icon_drone(c, x, y - 1.2 * u, 3.2 * u, 0xFFFFFF);
    ui_text(c, x, y + 4.4 * u, 1.8 * u, 1, 0xFFFFFF, 1.0, s!("ВЫЙТИ"));
    k = *find(b, n, B_DMODE).unwrap();
    round_button(c, g, &k, if d.mode == DM_ACRO { 0xC2381F } else { ACCENT2 }, 0.6, 0xFFE3A8);
    x = k.x + k.w / 2.0;
    y = k.y + k.h / 2.0;
    ui_text(c, x, y - 2.6 * u, 1.7 * u, 1, 0xFFE3A8, 1.0, s!("РЕЖИМ"));
    ui_text(c, x, y + 1.9 * u, 2.7 * u, 1, 0xFFFFFF, 1.0, drone_mode_name(d.mode as i32));
    k = *find(b, n, B_GIMBAL).unwrap();
    round_button(c, g, &k, INK, 0.6, 0xFFFFFF);
    x = k.x + k.w / 2.0;
    y = k.y + k.h / 2.0;
    ui_text(c, x, y - 2.6 * u, 1.7 * u, 1, SOFT, 1.0, s!("КАМЕРА"));
    sp!(text, "%+d°", drone_tilt_deg(d.tilt as i32));
    ui_text(c, x, y + 1.9 * u, 2.7 * u, 1, 0xFFFFFF, 1.0, text.as_ptr());
    k = *find(b, n, B_RTH).unwrap();
    round_button(c, g, &k, if d.rth { 0x1E9E5A } else { INK }, if d.rth { 0.85 } else { 0.6 }, if d.rth { 0xB8FFD0 } else { 0xFFFFFF });
    x = k.x + k.w / 2.0;
    y = k.y + k.h / 2.0;
    ui_triangle(c, x - 2.7 * u, y - 0.4 * u, x + 2.7 * u, y - 0.4 * u, x, y - 4.4 * u, 0xFFFFFF, 0.95);
    ui_rect(c, x - 1.9 * u, y - 0.4 * u, 3.8 * u, 2.6 * u, 0.3 * u, 0xFFFFFF, 0xFFFFFF, 0.95);
    ui_text(c, x, y + 4.3 * u, 1.8 * u, 1, 0xFFFFFF, 1.0, if d.rth { s!("ОТМЕНА") } else { s!("ДОМОЙ") });
    k = *find(b, n, B_RATES).unwrap();
    round_button(c, g, &k, INK, 0.6, 0xFFFFFF);
    x = k.x + k.w / 2.0;
    y = k.y + k.h / 2.0;
    ui_text(c, x, y - 2.6 * u, 1.7 * u, 1, SOFT, 1.0, s!("СТИКИ"));
    ui_text(c, x, y + 1.9 * u, 2.0 * u, 1, 0xFFFFFF, 1.0, drone_rates_name(d));
    k = *find(b, n, B_RACE).unwrap();
    round_button(c, g, &k, if (*g).race_on { 0xC2381F } else { INK }, if (*g).race_on { 0.85 } else { 0.6 }, if (*g).race_on { 0xFFD0C0 } else { 0xFFD23F });
    x = k.x + k.w / 2.0;
    y = k.y + k.h / 2.0;
    ui_ring(c, x, y - 1.4 * u, 2.6 * u, 0.5 * u, if (*g).race_on { 0xFFFFFF } else { 0xFFD23F }, 1.0);
    ui_text(c, x, y + 4.4 * u, 1.8 * u, 1, 0xFFFFFF, 1.0, if (*g).race_on { s!("СТОП") } else { s!("КОЛЬЦА") });
    if let Some(&k) = find(b, n, B_FLIP) {
        round_button(c, g, &k, 0xE07A1F, 0.9, 0xFFE0B8);
        x = k.x + k.w / 2.0;
        y = k.y + k.h / 2.0;
        ui_ring(c, x, y - 1.8 * u, 3.2 * u, 0.6 * u, 0xFFFFFF, 1.0);
        ui_text(c, x, y + 5.2 * u, 1.7 * u, 1, 0xFFFFFF, 1.0, s!("ПЕРЕВОРОТ"));
    }
    if let Some(&k) = find(b, n, B_BOOM) {
        round_button(c, g, &k, 0x8A1F12, 0.9, 0xFFC0B5);
        x = k.x + k.w / 2.0;
        y = k.y + k.h / 2.0;
        for i in 0..8 {
            let a = i as f32 * 0.7854;
            ui_line(c, x + cosf(a) * 1.3 * u, y - 1.4 * u + sinf(a) * 1.3 * u, x + cosf(a) * 3.3 * u, y - 1.4 * u + sinf(a) * 3.3 * u, 0.55 * u, 0xFFFFFF, 1.0);
        }
        ui_text(c, x, y + 4.4 * u, 1.8 * u, 1, 0xFFFFFF, 1.0, s!("ПОДРЫВ"));
    }
    k = *find(b, n, B_DROP).unwrap();
    round_button(c, g, &k, if (*g).charges > 0 { RED } else { 0x4A525E }, 0.82, 0xFFC0B5);
    x = k.x + k.w / 2.0;
    y = k.y + k.h / 2.0;
    icon_tool(c, GRENADE, x, y - 2.0 * u, 4.6 * u, 0xFFFFFF, 1.0);
    sp!(text, "СБРОС %d", (*g).charges);
    ui_text(c, x, y + 5.8 * u, 2.1 * u, 1, 0xFFFFFF, 1.0, text.as_ptr());
    // стики: слева тяга и поворот, справа наклон
    stick_draw(c, g);
    ui_text(c, 22.0 * u, 95.0 * u, 2.1 * u, 1, SOFT, 0.85, s!("тяга и поворот"));
    if (*g).looking {
        let mut dx = (*g).look_now[0] - (*g).look_start[0];
        let mut dy = (*g).look_now[1] - (*g).look_start[1];
        let len = sqrtf(dx * dx + dy * dy);
        let max = 14.0 * u;
        if len > max {
            dx *= max / len;
            dy *= max / len;
        }
        ui_circle(c, (*g).look_start[0], (*g).look_start[1], 14.0 * u, 0xFFFFFF, 0.1);
        ui_ring(c, (*g).look_start[0], (*g).look_start[1], 14.0 * u, 0.5 * u, 0xFFFFFF, 0.45);
        ui_circle(c, (*g).look_start[0] + dx, (*g).look_start[1] + dy, 6.0 * u, 0xFFFFFF, 0.6);
    } else {
        ui_ring(c, w_ - 42.0 * u, 76.0 * u, 12.0 * u, 0.45 * u, 0xFFFFFF, 0.22);
        ui_circle(c, w_ - 42.0 * u, 76.0 * u, 4.5 * u, 0xFFFFFF, 0.18);
        ui_text(c, w_ - 42.0 * u, 95.0 * u, 2.1 * u, 1, SOFT, 0.85, s!("наклон"));
    }
}

unsafe fn draw_drive(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let car = &(*g).world.car[((*g).driving - 1) as usize];
    let mut text = [0u8; 64];
    ui_rect(c, 3.0 * u, 3.0 * u, 58.0 * u, 16.5 * u, 2.6 * u, PANEL, INK, 0.62);
    ui_text(c, 6.0 * u, 7.5 * u, 2.6 * u, 0, 0xFFFFFF, 1.0, if car.flooded > 0.7 { s!("МОТОР ЗАЛИТ") } else { s!("МАШИНА") });
    let hp = clampf(car.hp / 100.0, 0.0, 1.0);
    let bw = 40.0 * u;
    ui_rect(c, 6.0 * u, 12.6 * u, bw, 2.2 * u, 1.1 * u, 0x000000, 0x000000, 0.55);
    let tone: u32 = if hp > 0.55 { 0x5FD36A } else if hp > 0.25 { 0xFFC44A } else { 0xFF5A45 };
    if hp > 0.01 {
        ui_rect(c, 6.0 * u, 12.6 * u, if hp * bw < 2.2 * u { 2.2 * u } else { hp * bw }, 2.2 * u, 1.1 * u, tone, tone, 1.0);
    }
    sp!(text, "%d%%", (hp * 100.0 + 0.5) as i32);
    ui_text(c, 57.5 * u, 13.7 * u, 2.6 * u, 2, tone, 1.0, text.as_ptr());
    pause_slow(c, g, b, n);
    sp!(text, "%d", (fabsf(car.speed) * 1.3 + 0.5) as i32);
    ui_title(c, w_ / 2.0, 87.0 * u, 9.0 * u, 1, 0xFFFFFF, 0xD5DEEA, 1.0, text.as_ptr());
    ui_text(c, w_ / 2.0, 95.0 * u, 2.3 * u, 1, SOFT, 1.0, s!("км/ч"));
    let mut k = *find(b, n, B_CAR).unwrap();
    round_button(c, g, &k, INK, 0.6, 0xFFFFFF);
    let x = k.x + k.w / 2.0;
    let y = k.y + k.h / 2.0;
    icon_car(c, x, y - 1.8 * u, 4.6 * u, 0xFFFFFF);
    ui_text(c, x, y + 5.6 * u, 2.2 * u, 1, 0xFFFFFF, 1.0, s!("ВЫЙТИ"));
    k = *find(b, n, B_JUMP).unwrap();
    round_button(c, g, &k, ACCENT2, 0.55, 0xFFE3A8);
    ui_text(c, k.x + k.w / 2.0, k.y + k.h / 2.0, 2.5 * u, 1, 0xFFFFFF, 1.0, s!("РУЧНИК"));
    stick_draw(c, g);
    ui_text(c, 22.0 * u, 95.0 * u, 2.2 * u, 1, SOFT, 0.9, s!("газ и руль"));
}

/// вид с борта шахеда: прицельная рамка, высота, дальность до цели
unsafe fn draw_uav_view(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let h_ = c.h as f32;
    let blink = fmodf((*g).clock, 0.8) < 0.5;
    let mut t = [0u8; 64];
    pause_slow(c, g, b, n);
    if let Some(&k) = find(b, n, B_UAVCAM) {
        round_button(c, g, &k, 0x2A5E86, 0.8, 0xA8D8FF);
        ui_text(c, k.x + k.w / 2.0, k.y + k.h / 2.0, 1.7 * u, 1, 0xFFFFFF, 1.0, s!("НАЗАД"));
    }
    const OSD: u32 = 0xE6FFEA;
    let cx = w_ / 2.0;
    let cy = h_ / 2.0;
    let r = 6.5 * u;
    if (*g).uav_eta > 0.0 {
        for s in 0..4 {
            // уголки рамки
            let sx = if s & 1 != 0 { 1.0 } else { -1.0 };
            let sy = if s & 2 != 0 { 1.0 } else { -1.0 };
            ui_line(c, cx + sx * r, cy + sy * r, cx + sx * (r - 2.6 * u), cy + sy * r, 0.35 * u, OSD, 0.9);
            ui_line(c, cx + sx * r, cy + sy * r, cx + sx * r, cy + sy * (r - 2.6 * u), 0.35 * u, OSD, 0.9);
        }
        ui_circle(c, cx, cy, 0.5 * u, OSD, 0.95);
        ui_text(c, w_ / 2.0, 6.0 * u, 2.6 * u, 1, 0xFF6A4D, if blink { 1.0 } else { 0.55 }, s!("ВИД С БОРТА · ШАХЕД"));
        sp!(t, "ДО ЦЕЛИ  %d м", (*g).uav_range as i32);
        ui_text(c, w_ / 2.0 - 30.0 * u, 90.0 * u, 3.0 * u, 1, OSD, 1.0, t.as_ptr());
        sp!(t, "ВЫСОТА  %d м", (*g).uav_alt as i32);
        ui_text(c, w_ / 2.0 + 30.0 * u, 90.0 * u, 3.0 * u, 1, OSD, 1.0, t.as_ptr());
        sp!(t, "УДАР ЧЕРЕЗ %.1f с", (*g).uav_eta as f64);
        ui_text(c, w_ / 2.0, 82.0 * u, 3.4 * u, 1, 0xFFFFFF, 1.0, t.as_ptr());
    } else {
        ui_text(c, w_ / 2.0, 14.0 * u, 4.2 * u, 1, 0xFF6A4D, if blink { 1.0 } else { 0.5 }, s!("СВЯЗЬ ПОТЕРЯНА"));
    }
    if !(*g).msg.is_null() && (*g).msg_time > 0.0 {
        ui_text(c, w_ / 2.0, 22.0 * u, 2.8 * u, 1, 0xFFFFFF, clampf((*g).msg_time * 2.0, 0.0, 1.0), (*g).msg);
    }
}

/// силуэт машины сбоку: корпус, кабина и колёса зависят от вида; s — половина длины
unsafe fn icon_vehicle(c: Canvas, x: f32, y: f32, s: f32, ty: usize, paint: u32) {
    // кабина: начало и конец по длине (0..1), высота; кузов: высота нижней части
    const CAB: [[f32; 4]; VT_COUNT] = [
        [0.28, 0.72, 0.40, 0.36], [0.36, 0.70, 0.28, 0.28], [0.16, 0.88, 0.50, 0.44], [0.08, 0.44, 0.44, 0.38],
        [0.00, 0.22, 0.40, 0.40], [0.28, 0.72, 0.40, 0.36], [0.28, 0.72, 0.40, 0.36], [0.00, 0.22, 0.40, 0.40],
        [0.00, 0.26, 0.46, 0.40], [0.00, 0.24, 0.46, 0.40], [0.02, 0.98, 0.46, 0.36], [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]];
    let len = 2.0 * s;
    let x0 = x - s;
    let base = y + 0.1 * s;
    if ty == VT_SCOOTER || ty == VT_MOPED {
        // самокат и скутер: два колеса, площадка, стойка с рулём
        let moped = ty == VT_MOPED;
        ui_rect(c, x0 + len * 0.28, base - 0.34 * s, len * 0.46, 0.14 * s, 0.05 * s, paint, paint, 1.0);
        if moped {
            ui_rect(c, x0 + len * 0.5, base - 0.62 * s, len * 0.26, 0.32 * s, 0.1 * s, paint, paint, 1.0);
            ui_rect(c, x0 + len * 0.5, base - 0.72 * s, len * 0.24, 0.1 * s, 0.04 * s, INK, INK, 1.0);
        }
        ui_line(c, x0 + len * 0.27, base - 0.3 * s, x0 + len * 0.3, base - 0.95 * s, 0.07 * s, 0xC9D1DB, 1.0);
        ui_line(c, x0 + len * 0.22, base - 0.97 * s, x0 + len * 0.38, base - 0.97 * s, 0.07 * s, INK, 1.0);
        for i in 0..2 {
            let wx = x0 + len * (if i != 0 { 0.82 } else { 0.2 });
            ui_circle(c, wx, base + 0.02 * s, 0.2 * s, INK, 1.0);
            ui_circle(c, wx, base + 0.02 * s, 0.09 * s, 0xC9D1DB, 1.0);
        }
        return;
    }
    let k = &CAB[ty % VT_COUNT];
    // высокий кузов у фургонов, скорой, грузовика и маршрутки
    let bx = ty == VT_VAN || ty == VT_AMBULANCE || ty == VT_TRUCK;
    ui_rect(c, x0, base - 0.5 * s, len, 0.55 * s, 0.12 * s, paint, paint, 1.0);
    if bx {
        let col = if ty == VT_TRUCK { 0xE8ECF1 } else { paint };
        ui_rect(c, x0 + len * (if ty == VT_TRUCK { 0.26 } else { 0.2 }), base - 1.0 * s, len * (if ty == VT_TRUCK { 0.74 } else { 0.8 }), 0.55 * s, 0.1 * s, col, col, 1.0);
    }
    if ty == VT_PICKUP {
        ui_rect(c, x0 + len * 0.5, base - 0.72 * s, len * 0.5, 0.24 * s, 0.04 * s, paint, paint, 1.0);
    } else if !bx {
        ui_rect(c, x0 + len * k[0], base - 0.5 * s - k[3] * s, len * (k[1] - k[0]), k[3] * s + 0.1 * s, 0.14 * s, paint, paint, 1.0);
    }
    if ty == VT_BUS {
        for i in 0..5 {
            ui_rect(c, x0 + len * (0.1 + i as f32 * 0.17), base - 0.82 * s, len * 0.12, 0.2 * s, 0.03 * s, INK, INK, 0.85);
        }
    } else if ty == VT_FIRE {
        ui_line(c, x0 + len * 0.3, base - 0.62 * s, x0 + len * 0.98, base - 0.62 * s, 0.07 * s, 0xE8ECF1, 1.0);
    } else {
        ui_rect(c, x0 + len * (if bx { 0.05 } else { k[0] + 0.05 }), base - 0.5 * s - k[3] * s * 0.7, len * 0.16, k[3] * s * 0.5, 0.03 * s, INK, INK, 0.8);
    }
    if ty == VT_POLICE {
        ui_rect(c, x0 + len * 0.42, base - 0.58 * s - k[3] * s, len * 0.08, 0.1 * s, 0.0, RED, RED, 1.0);
        ui_rect(c, x0 + len * 0.52, base - 0.58 * s - k[3] * s, len * 0.08, 0.1 * s, 0.0, 0x3366FF, 0x3366FF, 1.0);
    }
    if ty == VT_TAXI {
        ui_rect(c, x0 + len * 0.44, base - 0.6 * s - k[3] * s, len * 0.12, 0.12 * s, 0.02 * s, 0xFFF3A0, 0xFFF3A0, 1.0);
    }
    if ty == VT_AMBULANCE {
        ui_rect(c, x0 + len * 0.55, base - 0.9 * s, len * 0.16, 0.06 * s, 0.0, RED, RED, 1.0);
        ui_rect(c, x0 + len * 0.6, base - 0.97 * s, len * 0.06, 0.2 * s, 0.0, RED, RED, 1.0);
    }
    for i in 0..2 {
        let wx = x0 + len * (if i != 0 { 0.78 } else { 0.22 });
        ui_circle(c, wx, base + 0.02 * s, 0.2 * s, INK, 1.0);
        ui_circle(c, wx, base + 0.02 * s, 0.1 * s, 0xC9D1DB, 1.0);
    }
}
fn paint_rgb(m: u8) -> u32 { car_paint_rgb(m) }
unsafe fn draw_vehicles(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let pw = if 150.0 * u < w_ - 8.0 * u { 150.0 * u } else { w_ - 8.0 * u };
    let px = (w_ - pw) / 2.0;
    ui_rect(c, 0.0, 0.0, w_, c.h as f32, 0.0, 0x05070B, 0x05070B, 0.5);
    ui_rect(c, px, 5.0 * u, pw, 90.0 * u, 4.0 * u, PANEL, INK, 0.9);
    ui_frame(c, px, 5.0 * u, pw, 90.0 * u, 4.0 * u, 0.3 * u, 0xFFFFFF, 0.16);
    ui_title(c, px + 6.0 * u, 12.0 * u, 5.6 * u, 0, 0xFFE08A, ACCENT2, 1.0, s!("ТРАНСПОРТ"));
    ui_text(c, px + 6.0 * u, 17.2 * u, 2.1 * u, 0, SOFT, 1.0, s!("машина появится перед вами"));
    button(c, g, find(b, n, B_VCLOSE), s!("ЗАКРЫТЬ"), false, 0.0, 1.0);
    for i in 0..VT_COUNT {
        let k = match find(b, n, B_VEH + i as i32) { Some(&k) => k, None => continue };
        let down = is_held(g, k.b);
        ui_rect(c, k.x, k.y, k.w, k.h, 3.0 * u, if down { 0x3A475A } else { 0x1C2430 }, if down { 0x2C3646 } else { 0x10151D }, 0.95);
        ui_frame(c, k.x, k.y, k.w, k.h, 3.0 * u, 0.3 * u, 0xFFFFFF, 0.2);
        icon_vehicle(c, k.x + k.w / 2.0, k.y + 8.6 * u, k.w * 0.3, i, paint_rgb(VTYPES.0[i].paint));
        ui_text(c, k.x + k.w / 2.0, k.y + 14.4 * u, 2.5 * u, 1, 0xFFFFFF, 1.0, VTYPES.0[i].name);
        let f = VTYPES.0[i].top / 72.0;
        ui_rect(c, k.x + 3.0 * u, k.y + 18.2 * u, k.w - 6.0 * u, 1.3 * u, 0.6 * u, 0x2B3442, 0x2B3442, 1.0);
        ui_rect(c, k.x + 3.0 * u, k.y + 18.2 * u, (k.w - 6.0 * u) * f, 1.3 * u, 0.6 * u, ACCENT, ACCENT2, 1.0);
    }
    if let Some(&k) = find(b, n, B_HWY) {
        // переезд между городом и трассой
        let down = is_held(g, k.b);
        let back = game_on_highway(g);
        ui_rect(c, k.x, k.y, k.w, k.h, 3.0 * u, if down { 0x2A5E86 } else { 0x1F4E78 }, 0x143550, 0.95);
        ui_frame(c, k.x, k.y, k.w, k.h, 3.0 * u, 0.3 * u, 0xA8D8FF, 0.5);
        ui_rect(c, k.x + k.w * 0.22, k.y + 8.5 * u, k.w * 0.56, 3.6 * u, 0.4 * u, 0x30343B, 0x30343B, 1.0);
        for i in 0..4 {
            ui_rect(c, k.x + k.w * (0.26 + i as f32 * 0.14), k.y + 10.1 * u, k.w * 0.07, 0.5 * u, 0.0, 0xFFFFFF, 0xFFFFFF, 0.9);
        }
        ui_text(c, k.x + k.w / 2.0, k.y + 14.4 * u, 2.5 * u, 1, 0xFFFFFF, 1.0, if back { s!("В ГОРОД") } else { s!("НА ТРАССУ") });
        ui_text(c, k.x + k.w / 2.0, k.y + 18.6 * u, 1.7 * u, 1, 0xA8D8FF, 1.0, s!("быстрый переезд"));
    }
}

unsafe fn draw_play(c: Canvas, g: *const Game, b: &[Btn], n: usize) {
    let u = c.h as f32 / 100.0;
    let w_ = c.w as f32;
    let h_ = c.h as f32;
    if (*g).veh_open { draw_vehicles(c, g, b, n); return; }
    if win_panel(g) { draw_win(c, g, b, n); return; }
    if (*g).uav_view { draw_uav_view(c, g, b, n); return; }
    if (*g).piloting { draw_flight(c, g, b, n); return; }
    if (*g).driving != 0 { draw_drive(c, g, b, n); return; }
    // гранатомёт в руках: выезжает снизу и отскакивает при выстреле
    if (*g).tool == LAUNCHER && !(*g).tps {
        let k = h_ / 720.0;
        let down = (1.0 - ease((*g).raise)) * 30.0 * u;
        let kick = (*g).recoil * (*g).recoil;
        ui_sprite(c, w_ / 2.0 + GUN_X as f32 * k + kick * 3.5 * u, GUN_Y as f32 * k + down + kick * 6.0 * u, k, GUN.as_ptr(), GUN_W, GUN_H);
    }
    // прицел
    ui_circle(c, w_ / 2.0, h_ / 2.0, 0.55 * u, 0xFFFFFF, 0.95);
    ui_ring(c, w_ / 2.0, h_ / 2.0, 2.0 * u, 0.3 * u, 0xFFFFFF, 0.45);
    if (*g).hit_mark > 0.0 {
        for k in 0..4 {
            let sx = if k & 1 != 0 { 1.0 } else { -1.0 };
            let sy = if k & 2 != 0 { 1.0 } else { -1.0 };
            ui_line(c, w_ / 2.0 + sx * 2.4 * u, h_ / 2.0 + sy * 2.4 * u, w_ / 2.0 + sx * 4.2 * u, h_ / 2.0 + sy * 4.2 * u, 0.5 * u, ACCENT, 0.95);
        }
    }
    // сведения слева сверху
    let mut text = [0u8; 64];
    ui_rect(c, 3.0 * u, 3.0 * u, 58.0 * u, if (*g).level != 0 { 20.0 * u } else { 16.5 * u }, 2.6 * u, PANEL, INK, 0.62);
    ui_text(c, 6.0 * u, 7.5 * u, 2.6 * u, 0, 0xFFFFFF, 1.0, LEVEL_NAMES[(*g).level as usize]);
    if (*g).world.stream {
        // большой город: процентов нет, считаем разбитые кубики
        sp!(text, "разбито: %d тыс.", (*g).percent);
        ui_text(c, 6.0 * u, 14.0 * u, 2.4 * u, 0, ACCENT, 1.0, text.as_ptr());
    } else {
        let done = (*g).percent as f32 / 100.0;
        let goal = if (*g).level != 0 { TARGET } else { 1.0 };
        let bw = 40.0 * u;
        ui_rect(c, 6.0 * u, 12.6 * u, bw, 2.2 * u, 1.1 * u, 0x000000, 0x000000, 0.55);
        let fill = clampf(done / goal, 0.0, 1.0) * bw;
        if fill > 1.0 {
            ui_rect(c, 6.0 * u, 12.6 * u, if fill < 2.2 * u { 2.2 * u } else { fill }, 2.2 * u, 1.1 * u, 0xFFC44A, ACCENT2, 1.0);
        }
        sp!(text, "%d%%", (*g).percent);
        ui_text(c, 57.5 * u, 13.7 * u, 2.6 * u, 2, ACCENT, 1.0, text.as_ptr());
    }
    if (*g).level != 0 {
        let mut when = [0u8; 16];
        clock_text(&mut when, (*g).time as i32);
        sp!(text, "цель %d%%  ·  %s", (TARGET * 100.0) as i32, when.as_ptr());
        ui_text(c, 6.0 * u, 19.0 * u, 2.2 * u, 0, SOFT, 1.0, text.as_ptr());
    }
    pause_slow(c, g, b, n);
    {
        let mut sd = [0u8; 48];
        let py = if (*g).level != 0 { 24.5f32 } else { 21.0 };
        sp!(sd, "солдаты ПВО: %d", bots_alive(&(*g).world));
        ui_rect(c, 3.0 * u, py * u, 31.0 * u, 5.0 * u, 2.2 * u, PANEL, INK, 0.5);
        ui_text(c, 5.5 * u, (py + 2.6) * u, 2.2 * u, 0, if (*g).shot_down != 0 { ACCENT } else { SOFT }, 1.0, sd.as_ptr());
        if (*g).shot_down != 0 {
            sp!(sd, "сбито: %d", (*g).shot_down);
            ui_text(c, 33.0 * u, (py + 2.6) * u, 2.2 * u, 2, ACCENT, 1.0, sd.as_ptr());
        }
    }
    draw_uav(c, g);
    // выбор инструмента
    let ammo: [i32; TOOLS] = [0, (*g).grenades, (*g).dynamite, (*g).rockets, (*g).salvos, (*g).shaheds];
    for i in 0..MENU_TOOLS as usize {
        let k = *find(b, n, B_HAMMER + i as i32).unwrap();
        let on = (*g).tool == i as i32;
        ui_rect(c, k.x, k.y, k.w, k.h, 3.0 * u, if on { 0xFFC44A } else { PANEL }, if on { ACCENT2 } else { INK }, if on { 0.95 } else { 0.55 });
        ui_frame(c, k.x, k.y, k.w, k.h, 3.0 * u, 0.35 * u, 0xFFFFFF, if on { 0.75 } else { 0.2 });
        icon_tool(c, i as i32, k.x + k.w / 2.0, k.y + (if i != 0 { 5.8 } else { 7.0 }) * u, 4.6 * u, 0xFFFFFF, 1.0);
        if i != 0 {
            sp!(text, "%d", ammo[i]);
            ui_text(c, k.x + k.w / 2.0, k.y + 11.6 * u, 2.2 * u, 1, 0xFFFFFF, 1.0, text.as_ptr());
        }
    }
    if let Some(&k) = find(b, n, B_SPAWN) {
        // вызов транспорта
        ui_rect(c, k.x, k.y, k.w, k.h, 3.0 * u, 0x1E6FD0, 0x154E94, 0.85);
        ui_frame(c, k.x, k.y, k.w, k.h, 3.0 * u, 0.35 * u, 0xFFFFFF, 0.35);
        icon_car(c, k.x + k.w / 2.0, k.y + 5.4 * u, 4.2 * u, 0xFFFFFF);
        ui_text(c, k.x + k.w / 2.0, k.y + 11.2 * u, 1.7 * u, 1, 0xFFFFFF, 1.0, s!("ТРАНСП."));
    }
    // действие и прыжок
    let mut k = *find(b, n, B_USE).unwrap();
    round_button(c, g, &k, ACCENT2, 0.55, 0xFFE3A8);
    let mut x = k.x + k.w / 2.0;
    let mut y = k.y + k.h / 2.0;
    icon_tool(c, (*g).tool, x, y - 1.8 * u, 5.8 * u, 0xFFFFFF, 1.0);
    let label: *const u8 = match (*g).tool {
        HAMMER => s!("УДАР"),
        GRENADE => s!("БРОСОК"),
        LAUNCHER => s!("ОГОНЬ"),
        SALVO => s!("ЗАЛП"),
        SHAHED => s!("ЗАПУСК"),
        _ => s!("СТАВИТЬ"),
    };
    ui_text(c, x, y + 7.0 * u, 2.3 * u, 1, 0xFFFFFF, 1.0, label);
    k = *find(b, n, B_JUMP).unwrap();
    round_button(c, g, &k, INK, 0.5, 0xFFFFFF);
    x = k.x + k.w / 2.0;
    y = k.y + k.h / 2.0;
    ui_triangle(c, x - 3.6 * u, y + 0.2 * u, x + 3.6 * u, y + 0.2 * u, x, y - 4.0 * u, 0xFFFFFF, 0.95);
    ui_rect(c, x - 3.6 * u, y + 2.2 * u, 7.2 * u, 1.2 * u, 0.6 * u, 0xFFFFFF, 0xFFFFFF, 0.95);
    if let Some(&k) = find(b, n, B_DETONATE) {
        round_button(c, g, &k, RED, 0.8, 0xFFC0B5);
        x = k.x + k.w / 2.0;
        y = k.y + k.h / 2.0;
        ui_text(c, x, y, 2.5 * u, 1, 0xFFFFFF, 1.0, s!("ВЗРЫВ"));
    }
    if let Some(&k) = find(b, n, B_UAVCAM) {
        round_button(c, g, &k, 0xB03020, 0.82, 0xFFB0A0);
        x = k.x + k.w / 2.0;
        y = k.y + k.h / 2.0;
        ui_text(c, x, y, 2.0 * u, 1, 0xFFFFFF, 1.0, s!("ВИД"));
    }
    if let Some(&k) = find(b, n, B_DRONE) {
        round_button(c, g, &k, 0x2A5E86, 0.78, 0xA8D8FF);
        x = k.x + k.w / 2.0;
        y = k.y + k.h / 2.0;
        icon_drone(c, x, y - 1.2 * u, 3.4 * u, 0xFFFFFF);
        ui_text(c, x, y + 4.4 * u, 1.9 * u, 1, 0xFFFFFF, 1.0, if (*g).world.drone.on { s!("ДРОН") } else { s!("ДРОН+") });
    }
    if let Some(&k) = find(b, n, B_VIEW) {
        let tps = (*g).tps;
        round_button(c, g, &k, if tps { 0x2A5E86 } else { INK }, if tps { 0.8 } else { 0.55 }, if tps { 0xA8D8FF } else { 0xFFFFFF });
        x = k.x + k.w / 2.0;
        y = k.y + k.h / 2.0;
        if tps {
            // человечек
            ui_circle(c, x, y - 3.0 * u, 1.5 * u, 0xFFFFFF, 1.0);
            ui_rect(c, x - 1.7 * u, y - 1.1 * u, 3.4 * u, 3.4 * u, 0.7 * u, 0xFFFFFF, 0xFFFFFF, 1.0);
            ui_rect(c, x - 1.7 * u, y + 2.4 * u, 1.4 * u, 2.2 * u, 0.4 * u, 0xFFFFFF, 0xFFFFFF, 1.0);
            ui_rect(c, x + 0.3 * u, y + 2.4 * u, 1.4 * u, 2.2 * u, 0.4 * u, 0xFFFFFF, 0xFFFFFF, 1.0);
        } else {
            // глаз
            ui_ring(c, x, y - 0.4 * u, 3.2 * u, 0.6 * u, 0xFFFFFF, 1.0);
            ui_circle(c, x, y - 0.4 * u, 1.3 * u, 0xFFFFFF, 1.0);
            ui_text(c, x, y + 4.6 * u, 1.7 * u, 1, 0xFFFFFF, 1.0, s!("1 ЛИЦО"));
        }
        if tps {
            ui_text(c, x, y + 5.4 * u, 1.7 * u, 1, 0xFFFFFF, 1.0, s!("3 ЛИЦО"));
        }
    }
    if let Some(&k) = find(b, n, B_CAR) {
        round_button(c, g, &k, 0x1E6FD0, 0.8, 0x9FD0FF);
        x = k.x + k.w / 2.0;
        y = k.y + k.h / 2.0;
        icon_car(c, x, y - 1.6 * u, 4.2 * u, 0xFFFFFF);
        ui_text(c, x, y + 4.8 * u, 2.1 * u, 1, 0xFFFFFF, 1.0, s!("СЕСТЬ"));
    }
    stick_draw(c, g);
    {
        // здоровье
        let f = clampf((*g).hp / PLAYER_HP, 0.0, 1.0);
        let bw = 34.0 * u;
        let bx = w_ / 2.0 - bw / 2.0;
        let by = 91.5 * u;
        let col: u32 = if f > 0.5 { 0x59D36B } else if f > 0.25 { 0xF2B43A } else { RED };
        ui_rect(c, bx - 1.2 * u, by - 1.2 * u, bw + 2.4 * u, 4.6 * u, 2.3 * u, PANEL, INK, 0.72);
        if f > 0.01 {
            ui_rect(c, bx, by, if bw * f > 2.2 * u { bw * f } else { 2.2 * u }, 2.2 * u, 1.1 * u, col, col, 1.0);
        }
        sp!(text, "%d", ceilf((*g).hp) as i32);
        ui_text(c, bx + bw + 3.0 * u, by + 1.1 * u, 2.6 * u, 0, 0xFFFFFF, 1.0, text.as_ptr());
        ui_text(c, bx - 3.0 * u, by + 1.1 * u, 2.2 * u, 2, SOFT, 1.0, s!("HP"));
    }
    if (*g).hurt > 0.0 {
        ui_rect(c, 0.0, 0.0, w_, h_, 0.0, RED, RED, 0.3 * (*g).hurt);
    }
    if (*g).hp <= 0.0 {
        ui_rect(c, 0.0, 0.0, w_, h_, 0.0, 0x300000, 0x300000, 0.6 * clampf((*g).dead_time * 2.0, 0.0, 1.0));
        ui_text(c, w_ / 2.0, h_ / 2.0, 6.0 * u, 1, 0xFFFFFF, clampf((*g).dead_time * 2.0, 0.0, 1.0), s!("ВЫ ПОТЕРЯЛИ СОЗНАНИЕ"));
    }
    if (*g).time_in < 6.0 {
        ui_text(c, w_ / 2.0, 30.0 * u, 2.6 * u, 1, 0xFFFFFF, clampf((6.0 - (*g).time_in) * 1.5, 0.0, 1.0), s!("Слева — ходить, справа — смотреть"));
    }
}

#[no_mangle]
pub unsafe extern "C" fn screens_draw(g: *mut Game, buf: *mut u32, w: i32, h: i32) {
    let c = Canvas { px: buf, w, h };
    let mut b = [BTN0; 24];
    let n = screens_layout(g, b.as_mut_ptr()) as usize;
    match (*g).screen {
        SCR_MENU => draw_menu(c, g, &b, n),
        SCR_MAPS => draw_maps(c, g, &b, n),
        SCR_SETTINGS => draw_settings(c, g, &b, n),
        SCR_PAUSE => draw_pause(c, g, &b, n),
        SCR_PLAY => draw_play(c, g, &b, n),
        _ => {}
    }
    pad_focus_draw(c, g, &b, n);
}

/// по этому числу видно, изменилась ли картинка интерфейса
#[no_mangle]
pub unsafe extern "C" fn game_hud_stamp(g: *mut Game, w: i32, h: i32) -> u32 {
    (*g).w = w;
    (*g).h = h;
    let mut s: u32 = 2166136261;
    macro_rules! mix { ($v:expr) => { s = (s ^ ($v as u32)).wrapping_mul(16777619); }; }
    let gg = &*g;
    mix!(w); mix!(h); mix!(gg.screen); mix!(gg.level); mix!(gg.tool); mix!(gg.grenades); mix!(gg.dynamite); mix!(gg.nplaced);
    mix!(gg.won); mix!(win_panel(g)); mix!(gg.driving); mix!(gg.near_car > 0); mix!(gg.piloting); mix!(gg.world.drone.on);
    if gg.piloting {
        // картинка живая: горизонт, цифры и прицел обновляем двадцать раз в секунду
        let d = &gg.world.drone;
        mix!((gg.clock * 30.0) as i32); mix!(d.mode); mix!(d.tilt); mix!(d.rth); mix!(gg.charges); mix!(gg.msg_time > 0.0);
        mix!(drone_rates(d)); mix!(gg.race_on); mix!(gg.race_next); mix!(drone_upside_down(&gg.world));
        mix!((d.battery * 100.0) as i32); mix!(d.hp as i32); mix!((d.signal * 20.0) as i32);
    }
    if gg.driving != 0 {
        let car = &gg.world.car[(gg.driving - 1) as usize];
        mix!((fabsf(car.speed) * 1.3) as i32); mix!(car.hp as i32); mix!(car.flooded > 0.7);
    }
    mix!(gg.rockets); mix!(gg.salvos); mix!(gg.uav_view); mix!(gg.uav_range as i32); mix!(gg.shaheds); mix!(bots_alive(&gg.world)); mix!(gg.shot_down);
    mix!(gg.uav_alert > 0.0); mix!((gg.clock * 4.0) as i32); mix!((gg.uav_eta * 10.0) as i32); mix!(gg.world.drone.on && gg.world.drone.armed);
    mix!((gg.recoil * 40.0) as i32); mix!((gg.raise * 40.0) as i32); mix!(gg.slow); mix!(ceilf(gg.hp) as i32); mix!((gg.hurt * 20.0) as i32);
    mix!(gg.hp <= 0.0); mix!((gg.dead_time * 20.0) as i32); mix!(gg.tps); mix!(gg.veh_open); mix!(gg.percent); mix!(gg.time as i32); mix!(gg.hit_mark > 0.0);
    mix!(gg.set.sound); mix!(gg.set.music); mix!(gg.set.quality); mix!(gg.set.rays); mix!(gg.set.sense); mix!(gg.set.level);
    for i in 0..gg.nheld as usize {
        mix!(gg.held[i].b);
    }
    mix!(gg.moving); mix!(game_pad_active(g)); mix!(gg.focus);
    {
        let mut tg = [0u8; 24];
        mix!(update_state(tg.as_mut_ptr()));
    }
    if gg.moving {
        mix!(gg.move_start[0] as i32); mix!(gg.move_start[1] as i32); mix!(gg.move_now[0] as i32); mix!(gg.move_now[1] as i32);
    }
    // пока идёт появление, перерисовываем каждый кадр
    if gg.screen_time < 1.0 {
        mix!((gg.screen_time * 1000.0) as i32);
    }
    if win_panel(g) && gg.win_time < 4.5 && gg.win_time > 3.5 {
        mix!((gg.win_time * 1000.0) as i32);
    }
    if gg.screen == SCR_PLAY && gg.time_in < 6.2 {
        mix!((gg.time_in * 8.0) as i32);
    }
    if s != 0 { s } else { 1 }
}
