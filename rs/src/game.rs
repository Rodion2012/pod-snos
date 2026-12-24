//! Правила, уровни, игрок, инструменты, физика и звуки происходящего (бывший game.c).
#![allow(non_upper_case_globals, unused_mut, unused_assignments)]
use crate::audio::*;
use crate::car::traffic_update;
use crate::car::{car_place, car_register, car_wake};
use crate::drone::*;
use crate::ffi::*;
use crate::render::{camera_basis, frame_new};
use crate::screens::screens_go;
use crate::stream::stream_begin;
use crate::town::build_town;
use crate::types::*;
use crate::water::water_box;
use crate::world::*;

extern "C" {
    fn calloc(n: usize, size: usize) -> *mut u8;
    fn fopen(path: *const u8, mode: *const u8) -> *mut u8;
    fn fclose(f: *mut u8) -> i32;
    fn fwrite(p: *const u8, size: usize, n: usize, f: *mut u8) -> usize;
    fn fread(p: *mut u8, size: usize, n: usize, f: *mut u8) -> usize;
    fn snprintf(buf: *mut u8, n: usize, fmt: *const u8, ...) -> i32;
}

macro_rules! s { ($s:expr) => { concat!($s, "\0").as_ptr() }; }

pub const TARGET: f32 = 0.80;
pub const PLAYER_HP: f32 = 100.0;
pub const EYE: f32 = 5.0;
pub const TPS_DIST: f32 = 15.0;
pub const HAMMER: i32 = 0; pub const GRENADE: i32 = 1; pub const DYNAMITE: i32 = 2; pub const LAUNCHER: i32 = 3; pub const SALVO: i32 = 4; pub const SHAHED: i32 = 5;
pub const SALVO_SIZE: i32 = 12;
pub const SCR_MENU: i32 = 0; pub const SCR_MAPS: i32 = 1; pub const SCR_SETTINGS: i32 = 2; pub const SCR_PLAY: i32 = 3; pub const SCR_PAUSE: i32 = 4;
const Q_AUTO: i32 = 0;
const FOV: f32 = 0.72;

#[repr(transparent)]
pub struct Names([*const u8; LEVELS]);
unsafe impl Sync for Names {}
#[no_mangle]
pub static LEVEL_NAMES: Names = Names([s!("ГОРОДОК"), s!("ВОДОНАПОРНАЯ БАШНЯ"), s!("СТАРЫЙ СКЛАД"), s!("ПЯТИЭТАЖКА")]);

#[inline(always)] fn maxf(a: f32, b: f32) -> f32 { if a > b { a } else { b } }
#[inline(always)] fn minf(a: f32, b: f32) -> f32 { if a < b { a } else { b } }
#[inline(always)] fn fabsf(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7fff_ffff) }
#[inline(always)] unsafe fn get_voxel(w: *const World, x: i32, y: i32, z: i32) -> u8 {
    if inside(x, y, z) { (*w).v[idx(x, y, z)] } else { AIR }
}

/// бочка с топливом 3x4x3
unsafe fn barrel(w: *mut World, x: i32, z: i32) {
    fill(w, x, GROUND, z, x + 2, GROUND + 3, z + 2, BARREL);
    for y in GROUND..GROUND + 4 {
        for k in 0..4 {
            set_voxel(w, x + 2 * (k & 1), y, z + 2 * (k >> 1), AIR);
        }
    }
}

unsafe fn build(w: *mut World, level: i32) {
    world_reset(w);
    let g = GROUND;
    if level == 0 {
        build_town(w);
        prune(w);
        seal(w);
        stream_begin(w);
        return;
    }
    if level == 1 {
        let legs = [[56, 56], [70, 56], [56, 70], [70, 70]];
        for i in 0..4 {
            fill(w, legs[i][0], g, legs[i][1], legs[i][0] + 1, g + 23, legs[i][1] + 1, CONCRETE);
        }
        for i in 0..2 {
            let y = if i != 0 { g + 23 } else { g + 11 };
            fill(w, 58, y, 56, 69, y, 57, METAL);
            fill(w, 58, y, 70, 69, y, 71, METAL);
            fill(w, 56, y, 58, 57, y, 69, METAL);
            fill(w, 70, y, 58, 71, y, 69, METAL);
        }
        for y in g + 24..g + 38 {
            for z in 50..78 {
                for x in 50..78 {
                    let r = sqrtf((x as f32 - 63.5) * (x as f32 - 63.5) + (z as f32 - 63.5) * (z as f32 - 63.5));
                    if r < 11.5 && (r > 9.5 || y == g + 24 || y == g + 37) {
                        set_voxel(w, x, y, z, if (y - g) % 6 == 0 { METAL } else { BRICK });
                    }
                }
            }
        }
        for z in 52..76 {
            for x in 52..76 {
                let r = sqrtf((x as f32 - 63.5) * (x as f32 - 63.5) + (z as f32 - 63.5) * (z as f32 - 63.5));
                if r <= 9.5 {
                    water_box(w, x, g + 25, z, x, g + 34, z);
                }
            }
        }
        for k in 0..6 {
            fill(w, 54 + k * 2, g + 38 + k, 54 + k * 2, 73 - k * 2, g + 38 + k, 73 - k * 2, ROOF);
        }
        for z in 48..80 {
            for x in 48..80 {
                let r = sqrtf((x as f32 - 63.5) * (x as f32 - 63.5) + (z as f32 - 63.5) * (z as f32 - 63.5));
                if r >= 11.0 && r < 14.5 {
                    set_voxel(w, x, g + 24, z, WOOD);
                }
                if r >= 13.5 && r < 14.5 {
                    set_voxel(w, x, g + 27, z, METAL);
                    if (x + z) % 4 == 0 {
                        fill(w, x, g + 25, z, x, g + 26, z, METAL);
                    }
                }
            }
        }
        for y in g..g + 24 {
            set_voxel(w, 55, y, 56, METAL);
            if y % 2 == 0 {
                fill(w, 55, y, 57, 55, y, 58, METAL);
            }
            set_voxel(w, 55, y, 59, METAL);
        }
    } else if level == 2 {
        let (x0, x1, z0, z1, h) = (42, 85, 50, 77, g + 16);
        fill(w, x0, g, z0, x1, h, z1, BRICK);
        fill(w, x0 + 2, g, z0 + 2, x1 - 2, h, z1 - 2, AIR);
        let mut x = x0 + 5;
        while x < x1 - 6 {
            fill(w, x, g + 6, z0, x + 3, g + 11, z0 + 1, GLASS);
            fill(w, x, g + 6, z1 - 1, x + 3, g + 11, z1, GLASS);
            x += 9;
        }
        let mut x = x0;
        while x <= x1 {
            fill(w, x, g, z0 - 1, x + 1, h, z0 - 1, BRICK);
            fill(w, x, g, z1 + 1, x + 1, h, z1 + 1, BRICK);
            x += 9;
        }
        let mut x = x0 + 5;
        while x < x1 - 6 {
            fill(w, x, g + 5, z0 - 1, x + 3, g + 5, z0 - 1, CONCRETE);
            x += 9;
        }
        fill(w, x0 - 1, h, z0 - 2, x1 + 1, h, z0 - 2, CONCRETE);
        fill(w, x0 - 1, h, z0 - 1, x1 + 1, h, z0 - 1, CONCRETE);
        fill(w, x1 - 8, h, z1 - 6, x1 - 6, h + 16, z1 - 4, BRICK);
        fill(w, x1 - 9, h + 17, z1 - 7, x1 - 5, h + 17, z1 - 3, CONCRETE);
        fill(w, x0, g, 59, x0 + 1, g + 10, 68, AIR);
        for i in 0..2 {
            let x = if i != 0 { x0 + 28 } else { x0 + 14 };
            fill(w, x, g, 63, x + 1, h, 64, WOOD);
            fill(w, x, h, z0 + 2, x + 1, h, z1 - 2, METAL);
        }
        for k in 0..14 {
            // ступени крыши касаются друг друга гранью (раньше только углом, и крыша висела на честном слове)
            let low = if k > 0 && k % 2 == 0 { h + k / 2 } else { h + 1 + k / 2 };
            fill(w, x0, low, z0 + k, x1, h + 1 + k / 2, z0 + k, ROOF);
            fill(w, x0, low, z1 - k, x1, h + 1 + k / 2, z1 - k, ROOF);
        }
    } else {
        let (x0, x1, z0, z1) = (38, 89, 52, 75);
        for fl in 0..5 {
            let y = g + fl * 8;
            fill(w, x0, y, z0, x1, y + 6, z1, BRICK);
            fill(w, x0 + 1, y, z0 + 1, x1 - 1, y + 6, z1 - 1, AIR);
            let mut x = x0 + 3;
            while x < x1 - 3 {
                fill(w, x, y + 2, z0, x + 2, y + 4, z0, GLASS);
                fill(w, x, y + 2, z1, x + 2, y + 4, z1, GLASS);
                x += 7;
            }
            for i in 0..2 {
                let z = if i != 0 { z0 + 15 } else { z0 + 5 };
                fill(w, x0, y + 2, z, x0, y + 4, z + 2, GLASS);
                fill(w, x1, y + 2, z, x1, y + 4, z + 2, GLASS);
            }
            let cols = [12, 25, 38];
            for i in 0..3 {
                let x = x0 + cols[i];
                fill(w, x, y, z0 + 11, x + 1, y + 6, z0 + 12, CONCRETE);
                fill(w, x, y, z0 + 1, x, y + 6, z0 + 9, BRICK);
            }
            fill(w, x0, y + 7, z0, x1, y + 7, z1, CONCRETE);
        }
        fill(w, x0 + 24, g, z0, x0 + 27, g + 5, z0, AIR);
        for fl in 1..5 {
            let y = g + fl * 8;
            for i in 0..2 {
                let x = if i != 0 { x0 + 37 } else { x0 + 9 };
                fill(w, x, y, z0 - 3, x + 6, y, z0 - 1, CONCRETE);
                fill(w, x, y + 1, z0 - 3, x + 6, y + 2, z0 - 3, METAL);
                fill(w, x, y + 1, z0 - 2, x, y + 2, z0 - 1, METAL);
                fill(w, x + 6, y + 1, z0 - 2, x + 6, y + 2, z0 - 1, METAL);
            }
        }
        fill(w, x0 + 22, g + 6, z0 - 4, x0 + 29, g + 6, z0 - 1, ROOF);
        let top = g + 40;
        fill(w, x0 - 1, top - 1, z0 - 1, x1 + 1, top - 1, z1 + 1, CONCRETE);
        fill(w, x0, top, z0, x1, top + 1, z1, BRICK);
        fill(w, x0 + 1, top, z0 + 1, x1 - 1, top + 1, z1 - 1, AIR);
        let pipes = [8, 24, 42];
        for i in 0..3 {
            fill(w, x0 + pipes[i], top, z0 + 9, x0 + pipes[i] + 2, top + 4, z0 + 11, BRICK);
        }
    }
    let crates = [[32, 40], [94, 46], [30, 76]];
    for i in 0..3 {
        let x = crates[i][0];
        let z = crates[i][1];
        fill(w, x, g, z, x + 3, g + 2, z + 3, WOOD);
        fill(w, x + 1, g + 3, z + 1, x + 2, g + 4, z + 2, WOOD);
    }
    for k in 0..3 {
        fill(w, 92, g, 66 + k * 3, 101, g + 1, 67 + k * 3, METAL);
    }
    let barrels = [
        [[52, 63], [73, 62], [74, 66], [40, 60]], [[45, 45], [86, 62], [64, 80], [68, 80]], [[33, 50], [92, 58], [60, 42], [64, 42]]];
    for i in 0..4 {
        barrel(w, barrels[(level - 1) as usize][i][0], barrels[(level - 1) as usize][i][1]);
    }
    prune(w); // ничего не должно висеть в воздухе: иначе оно упадёт при первой же проверке
    seal(w);
    // машина для тарана — живая сразу, чтобы не входила в подсчёт постройки
    let park = [[67, 17], [72, 14], [73, 12]];
    let i = car_register(w, park[(level - 1) as usize][0], park[(level - 1) as usize][1], if level == 2 { YELLOW } else { BLUE }, 2);
    if i >= 0 {
        car_place(w, i);
        car_wake(w, i);
        (*w).dirty = false;
    }
}

#[no_mangle]
pub unsafe extern "C" fn game_load(g: *mut Game, level: i32) {
    const GRENADES: [i32; LEVELS] = [99, 4, 6, 8];
    const ROCKETS: [i32; LEVELS] = [99, 3, 4, 5];
    const SALVOS: [i32; LEVELS] = [99, 2, 3, 3];
    const SHAHEDS: [i32; LEVELS] = [99, 1, 2, 2];
    const START_Z: [f32; LEVELS] = [16.0, 14.0, 12.0, 8.0];
    let level = level % LEVELS as i32;
    let lv = level as usize;
    (*g).level = level;
    build(&mut (*g).world, level);
    {
        // солдаты ПВО: на тротуарах главных улиц, на малых картах — трое по краям
        static TOWN: [[i32; 2]; 10] = [[82, 50], [103, 150], [88, 236], [150, 103], [230, 87], [279, 60], [296, 150], [350, 198], [330, 87], [103, 290]];
        static ARENA: [[i32; 2]; 3] = [[24, 100], [104, 100], [64, 116]];
        if level != 0 {
            bots_spawn(&mut (*g).world, ARENA.as_ptr(), 3);
        } else {
            bots_spawn(&mut (*g).world, TOWN.as_ptr(), 10);
        }
        (*g).shot_down = 0;
        (*g).soldiers_lost = 0;
    }
    let mut cam: Camera = core::mem::zeroed();
    cam.pos = [if level != 0 { 64.0 } else { 96.0 }, GROUND as f32 + 5.0, START_Z[lv]];
    cam.yaw = 0.0;
    cam.pitch = if level != 0 { 0.2 } else { 0.04 };
    (*g).cam = cam;
    (*g).vy = 0.0; (*g).cooldown = 0.0; (*g).shake = 0.0; (*g).time = 0.0;
    (*g).veh_open = false;
    (*g).spawned = 0;
    (*g).hp = PLAYER_HP;
    (*g).hurt = 0.0; (*g).invuln = 0.0; (*g).calm = 0.0; (*g).dead_time = 0.0; (*g).coyote = 0.0; (*g).walk_amp = 0.0;
    (*g).safe_ok = false;
    (*g).tp_dist = 2.0;
    (*g).step_walk = 0.0; (*g).win_time = 0.0; (*g).hit_mark = 0.0; (*g).time_in = 0.0; (*g).percent_wait = 0.0;
    (*g).percent = 0;
    (*g).destroyed = 0;
    fog_snap(&mut (*g).world);
    (*g).rebase = true;
    (*g).on_ground = true;
    (*g).won = false;
    (*g).slow = false;
    (*g).tool = HAMMER;
    (*g).grenades = GRENADES[lv];
    (*g).dynamite = GRENADES[lv];
    (*g).rockets = ROCKETS[lv];
    (*g).salvos = SALVOS[lv];
    (*g).shaheds = SHAHEDS[lv];
    (*g).uav_eta = 0.0; (*g).uav_dist = 0.0;
    (*g).uav_view = false;
    (*g).uav_view_hold = 0.0;
    (*g).salvo_left = 0;
    (*g).recoil = 0.0; (*g).raise = 0.0;
    (*g).nplaced = 0; (*g).nflying = 0; (*g).nheld = 0;
    (*g).driving = 0; (*g).near_car = 0;
    (*g).piloting = false;
    (*g).uav_alert = 0.0;
    (*g).race_on = false; (*g).race_done = false;
    (*g).fov_now = 0.0; (*g).noise_now = 0.0; (*g).burst = 0.0; (*g).flight_time = 0.0; (*g).top_speed = 0.0;
    (*g).charges = 0;
    (*g).msg = core::ptr::null();
    (*g).msg_time = 0.0; (*g).drop_wait = 0.0;
    (*g).sight_ok = false;
    (*g).swimming = false;
    (*g).moving = false; (*g).looking = false;
}

/// настройки переживают перезапуск
#[no_mangle]
pub unsafe extern "C" fn game_save(g: *const Game) {
    if (*g).save_path[0] == 0 {
        return;
    }
    let f = fopen((*g).save_path.as_ptr(), s!("wb"));
    if f.is_null() {
        return;
    }
    let magic: i32 = 0x32444F50;
    fwrite(&magic as *const i32 as *const u8, 4, 1, f);
    fwrite(&(*g).set as *const Settings as *const u8, core::mem::size_of::<Settings>(), 1, f);
    fclose(f);
}
unsafe fn restore(g: *mut Game) {
    (*g).set = Settings { sound: 1, music: 1, quality: Q_AUTO, rays: 1, sense: 1, level: 0, best: [0; LEVELS] };
    if (*g).save_path[0] == 0 {
        return;
    }
    let f = fopen((*g).save_path.as_ptr(), s!("rb"));
    if f.is_null() {
        return;
    }
    let mut magic: i32 = 0;
    let mut st: Settings = core::mem::zeroed();
    if fread(&mut magic as *mut i32 as *mut u8, 4, 1, f) == 1 && magic == 0x32444F50
        && fread(&mut st as *mut Settings as *mut u8, core::mem::size_of::<Settings>(), 1, f) == 1
        && (st.quality as u32) < 3 && (st.sense as u32) < 3 && (st.level as u32) < LEVELS as u32
    {
        (*g).set = st;
    }
    fclose(f);
}
#[no_mangle]
pub unsafe extern "C" fn game_new(folder: *const u8) -> *mut Game {
    let g = calloc(1, core::mem::size_of::<Game>()) as *mut Game;
    (*g).w = 960;
    (*g).h = 540;
    (*g).frame = frame_new() as *mut u8;
    if !folder.is_null() {
        snprintf((*g).save_path.as_mut_ptr(), 256, s!("%s/settings.bin"), folder);
    }
    restore(g);
    game_load(g, 0);
    screens_go(g, SCR_MENU);
    g
}

const S_HIT: i32 = 0; const S_GLASS: i32 = 3; const S_METAL: i32 = 4; const S_WOOD: i32 = 5; const S_SWING: i32 = 6; const S_THROW: i32 = 7;
const S_PLACE: i32 = 8; const S_STEP: i32 = 9; const S_JUMP: i32 = 10; const S_LAND: i32 = 11; const S_CLICK: i32 = 12; const S_SLOW: i32 = 15;
const S_LAUNCH: i32 = 16; const S_SPLASH: i32 = 17; const S_SIREN: i32 = 18;
const CHARGE: u8 = 8;

/// громкость, стерео и приглушение звука, пришедшего из точки pos
unsafe fn sound_at(g: *const Game, kind: i32, pos: &[f32; 3], volume: f32) {
    let mut d = [0.0f32; 3];
    let mut dist = 0.0f32;
    for k in 0..3 {
        d[k] = pos[k] - (*g).cam.pos[k];
        dist += d[k] * d[k];
    }
    dist = sqrtf(dist);
    let pan = if dist > 1.0 { (d[0] * cosf((*g).cam.yaw) - d[2] * sinf((*g).cam.yaw)) / dist } else { 0.0 };
    let loud = volume / (1.0 + dist * 0.025);
    // за стеной глуше
    let mut muffle = clampf((dist - 20.0) / 140.0, 0.0, 0.7);
    if dist > 4.0 {
        let dir = [d[0] / dist, d[1] / dist, d[2] / dist];
        let h = crate::render::cast_ray(&(*g).world, core::ptr::null(), (*g).cam.pos.as_ptr(), dir.as_ptr(), dist - 3.0, true);
        if h.ok {
            muffle = clampf(muffle + 0.35, 0.0, 0.85);
        }
    }
    audio_play(kind, loud, pan * 0.8, muffle, dist / 420.0);
}
fn strike_sound(m: u8) -> i32 {
    if m == GLASS || m == LAMP || m == LAMPGLASS { return S_GLASS; }
    if m == METAL || m == BARREL { return S_METAL; }
    if m == WOOD || m == DARKWOOD || m == PARQUET || m == BOOKS || m == TRUNK { return S_WOOD; }
    S_HIT
}

#[no_mangle]
pub unsafe extern "C" fn game_detonate(g: *mut Game) {
    if (*g).nplaced == 0 {
        return;
    }
    audio_play(S_CLICK, 0.8, 0.0, 0.0, 0.0);
    for i in 0..(*g).nplaced as usize {
        let c = (*g).placed[i];
        let mut y = c[1];
        let mut k = c[1];
        while k >= GROUND {
            if get_voxel(&(*g).world, c[0], k, c[2]) == CHARGE {
                y = k;
                break;
            }
            k -= 1;
        }
        let at = [c[0] as f32 + 0.5, y as f32 + 0.5, c[2] as f32 + 0.5];
        blast(&mut (*g).world, at.as_ptr(), 7.0);
    }
    (*g).nplaced = 0;
    after_damage(&mut (*g).world);
}

unsafe fn solid_at(g: *const Game, p: &[f32; 3]) -> bool {
    if p[1] < GROUND as f32 {
        return true;
    }
    get_voxel(&(*g).world, p[0] as i32, p[1] as i32, p[2] as i32) != AIR || crate::phys::body_solid(&(*g).world, p.as_ptr())
}

unsafe fn reach_of(g: *const Game, o: &[f32; 3], d: &[f32; 3], far: f32) -> f32 {
    let h = crate::render::cast_ray(&(*g).world, core::ptr::null(), o.as_ptr(), d.as_ptr(), 220.0, false);
    let bh = crate::phys::body_ray(&(*g).world, o.as_ptr(), d.as_ptr(), if h.ok { h.t } else { 220.0 }, false);
    if bh.ok { bh.t } else if h.ok { h.t } else { far }
}

/// граната из ствола летит туда, куда смотрит прицел
unsafe fn fire_launcher(g: *mut Game, d: &[f32; 3], r: &[f32; 3], u: &[f32; 3]) {
    let o = (*g).cam.pos;
    (*g).cooldown = 0.75;
    (*g).rockets -= 1;
    let reach = reach_of(g, &o, d, 120.0);
    let mut muzzle = [0.0f32; 3];
    let mut dir = [0.0f32; 3];
    let mut len = 0.0f32;
    for k in 0..3 {
        muzzle[k] = o[k] + d[k] * 2.6 + r[k] * 0.9 - u[k] * 0.8;
    }
    let tight = reach < 5.0 || solid_at(g, &muzzle); // стоим вплотную к стене
    if tight {
        muzzle = o;
    }
    for k in 0..3 {
        dir[k] = o[k] + d[k] * reach - muzzle[k];
        len += dir[k] * dir[k];
    }
    len = sqrtf(len) + 1e-4;
    let mut n = Grenade { pos: muzzle, vel: [0.0; 3], fuse: 4.0, rocket: true, trail: 0.0, small: false };
    for k in 0..3 {
        n.vel[k] = dir[k] / len * 95.0;
    }
    n.vel[1] += 3.0 * len / 95.0; // упреждение на падение
    let k = (*g).nflying as usize;
    (*g).flying[k] = n;
    (*g).nflying += 1;
    if !tight {
        for i in 0..4 {
            puff(&mut (*g).world, muzzle.as_ptr(), 1.2, 0.45, i < 2);
        }
    }
    (*g).recoil = 1.0;
    (*g).cam.pitch = clampf((*g).cam.pitch + 0.035, -1.35, 1.35);
    (*g).shake = if (*g).shake > 0.4 { (*g).shake } else { 0.4 };
    audio_play(S_LAUNCH, 1.0, 0.25, 0.0, 0.0);
}

/// СЗО: залп из двенадцати ракет. Точку, куда смотрит прицел, запоминаем при нажатии; ракеты уходят друг за другом
/// из двух пакетов по бокам и ложатся по кругу вокруг этой точки.
unsafe fn start_salvo(g: *mut Game, d: &[f32; 3], r: &[f32; 3]) {
    let o = (*g).cam.pos;
    let mut reach = reach_of(g, &o, d, 140.0);
    if reach < 16.0 {
        reach = 16.0; // вплотную к стене залп накрыл бы нас самих
    }
    for k in 0..3 {
        (*g).salvo_aim[k] = o[k] + d[k] * reach;
        (*g).salvo_from[k] = o[k];
        (*g).salvo_right[k] = r[k];
    }
    (*g).salvos -= 1;
    (*g).salvo_left = SALVO_SIZE;
    (*g).salvo_wait = 0.0;
    (*g).cooldown = 0.5 + SALVO_SIZE as f32 * 0.12;
}
unsafe fn uav_cam_update(g: *mut Game, ui: i32) {
    let u = &(*g).world.uav[ui as usize];
    let c = &mut (*g).uav_cam;
    for k in 0..3 {
        c.pos[k] = u.pos[k] + u.dir[k] * 9.5; // вне объёма самого аппарата
    }
    c.yaw = atan2f(u.dir[0], u.dir[2]);
    c.pitch = atan2f(u.dir[1], sqrtf(u.dir[0] * u.dir[0] + u.dir[2] * u.dir[2]));
    c.roll = 0.03 * sinf((*g).clock * 7.0);
    c.full = false;
    c.fov = 1.25;
    let mut rg = 0.0f32;
    for k in 0..3 {
        rg += (u.target[k] - u.pos[k]) * (u.target[k] - u.pos[k]);
    }
    (*g).uav_range = sqrtf(rg) * 0.3;
    (*g).uav_alt = (u.pos[1] - GROUND as f32) * 0.3;
    (*g).uav_view_hold = 1.8;
}
#[no_mangle]
pub unsafe extern "C" fn game_uav_view(g: *mut Game) {
    if (*g).uav_view {
        (*g).uav_view = false;
    } else if (*g).uav_eta > 0.0 {
        (*g).uav_view = true;
        (*g).uav_view_hold = 0.0;
    }
    audio_play(S_CLICK, 0.8, 0.0, 0.0, 0.0);
}
/// «Шахед»: прицел задаёт точку удара, аппарат заходит издалека со стороны игрока и взрывается в цели
unsafe fn start_shahed(g: *mut Game, d: &[f32; 3]) {
    let o = (*g).cam.pos;
    let mut reach = reach_of(g, &o, d, 140.0);
    if reach < 30.0 {
        reach = 30.0; // ближе — накроет и нас
    }
    let aim = [o[0] + d[0] * reach, o[1] + d[1] * reach, o[2] + d[2] * reach];
    let mut away = [o[0] - aim[0], o[2] - aim[2]];
    if away[0] * away[0] + away[1] * away[1] < 4.0 {
        away[0] = -d[0];
        away[1] = -d[2];
    }
    if !uav_launch(&mut (*g).world, aim.as_ptr(), away.as_ptr()) {
        say(g, s!("НЕ УДАЛОСЬ ЗАПУСТИТЬ"));
        return;
    }
    (*g).shaheds -= 1;
    (*g).uav_view = !(*g).piloting; // сразу смотрим с борта: кнопка «НАЗАД» возвращает к себе
    (*g).uav_view_hold = 0.0;
    {
        let mut eta = 0.0f32;
        let mut dist = 0.0f32;
        let ui = uav_nearest(&(*g).world, (*g).cam.pos.as_ptr(), &mut dist, &mut eta);
        if ui >= 0 {
            (*g).uav_eta = eta + 0.01;
            (*g).uav_dist = dist;
            uav_cam_update(g, ui);
        }
    }
    (*g).cooldown = 1.0;
    (*g).uav_alert = 5.0;
    audio_play(S_SIREN, 0.8, 0.0, 0.0, 0.0);
    say(g, s!("ШАХЕД ЗАПУЩЕН"));
}
unsafe fn salvo_step(g: *mut Game, dt: f32) {
    if (*g).salvo_left <= 0 {
        return;
    }
    (*g).salvo_wait -= dt;
    while (*g).salvo_wait <= 0.0 && (*g).salvo_left > 0 && (*g).nflying < 8 {
        let i = SALVO_SIZE - (*g).salvo_left;
        (*g).salvo_left -= 1;
        // точка попадания: спираль вокруг цели, чтобы накрыть площадь, а не одно место
        let ang = i as f32 * 2.39996;
        let rad = sqrtf((i as f32 + 0.5) / SALVO_SIZE as f32) * 8.5;
        let aim = [(*g).salvo_aim[0] + cosf(ang) * rad, (*g).salvo_aim[1], (*g).salvo_aim[2] + sinf(ang) * rad];
        let side = if (i & 1) != 0 { 1.4f32 } else { -1.4 };
        let mut muzzle = [0.0f32; 3];
        let mut dir = [0.0f32; 3];
        let mut len = 0.0f32;
        for k in 0..3 {
            muzzle[k] = (*g).cam.pos[k] + (*g).salvo_right[k] * side;
        }
        muzzle[1] -= 0.6;
        for k in 0..3 {
            dir[k] = aim[k] - muzzle[k];
            len += dir[k] * dir[k];
        }
        len = sqrtf(len) + 1e-4;
        let mut n = Grenade { pos: muzzle, vel: [0.0; 3], fuse: 2.6, rocket: true, trail: 0.0, small: true };
        for k in 0..3 {
            n.vel[k] = dir[k] / len * 80.0;
        }
        n.vel[1] += 3.0 * len / 80.0;
        let k = (*g).nflying as usize;
        (*g).flying[k] = n;
        (*g).nflying += 1;
        puff(&mut (*g).world, muzzle.as_ptr(), 0.9, 0.4, i < 3);
        audio_play(S_LAUNCH, 0.55, 0.35, 0.0, 0.0);
        (*g).salvo_wait += 0.12;
        (*g).shake = if (*g).shake > 0.22 { (*g).shake } else { 0.22 };
    }
    if (*g).salvo_wait < 0.0 {
        (*g).salvo_wait = 0.0;
    }
}

/// камера за спиной: сзади и чуть выше головы
unsafe fn tps_cam_pos(g: *const Game, out: &mut [f32; 3]) {
    let mut d = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    camera_basis(&(*g).cam, d.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    out[0] = (*g).cam.pos[0] - d[0] * (*g).tp_dist;
    out[1] = (*g).cam.pos[1] + 1.0 - d[1] * (*g).tp_dist;
    out[2] = (*g).cam.pos[2] - d[2] * (*g).tp_dist;
}
/// откуда и куда бьём: от первого лица — из глаз вдоль взгляда; от третьего — в точку, на которую смотрит прицел камеры
unsafe fn aim(g: *const Game, o: &mut [f32; 3], d: &mut [f32; 3]) {
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    camera_basis(&(*g).cam, d.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    *o = (*g).cam.pos;
    if !(*g).tps {
        return;
    }
    let mut c = [0.0f32; 3];
    let mut v = [0.0f32; 3];
    let mut len = 0.0f32;
    tps_cam_pos(g, &mut c);
    let h = crate::render::cast_ray(&(*g).world, core::ptr::null(), c.as_ptr(), d.as_ptr(), 250.0, false);
    let mut t = if h.ok { h.t } else { 250.0 };
    if t < (*g).tp_dist + 2.0 {
        t = (*g).tp_dist + 2.0;
    }
    for k in 0..3 {
        v[k] = c[k] + d[k] * t - o[k];
        len += v[k] * v[k];
    }
    len = sqrtf(len) + 1e-4;
    for k in 0..3 {
        d[k] = v[k] / len;
    }
}

#[no_mangle]
pub unsafe extern "C" fn game_use_tool(g: *mut Game) {
    if (*g).cooldown > 0.0 || (*g).driving != 0 || (*g).piloting || (*g).hp <= 0.0 {
        return;
    }
    let mut d = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    let mut o = [0.0f32; 3];
    camera_basis(&(*g).cam, d.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    aim(g, &mut o, &mut d);
    let tool = (*g).tool;
    if tool == HAMMER {
        (*g).cooldown = 0.3;
        audio_play(S_SWING, 0.7, 0.2, 0.0, 0.0);
        // бьём то, что ближе: постройку или упавший кусок
        let h = crate::render::cast_ray(&(*g).world, core::ptr::null(), o.as_ptr(), d.as_ptr(), 12.0, false);
        let bh = crate::phys::body_ray(&(*g).world, o.as_ptr(), d.as_ptr(), if h.ok { h.t } else { 12.0 }, false);
        if bh.ok {
            let mut p = [0.0f32; 3];
            for k in 0..3 {
                p[k] = o[k] + d[k] * (bh.t + 0.4);
            }
            crate::phys::body_carve(&mut (*g).world, bh.body, p.as_ptr(), 2.1, d.as_ptr());
            sound_at(g, strike_sound(bh.mat), &p, 1.0);
            (*g).shake = 0.2;
            (*g).hit_mark = 0.18;
        } else if h.ok {
            let mut p = [0.0f32; 3];
            for k in 0..3 {
                p[k] = o[k] + d[k] * (h.t + 0.6);
            }
            sound_at(g, strike_sound(h.mat), &p, 1.0);
            (*g).hit_mark = 0.18;
            if blast(&mut (*g).world, p.as_ptr(), 2.3) > 0 {
                after_damage(&mut (*g).world);
                (*g).shake = 0.25;
            }
        }
    } else if tool == GRENADE && (*g).grenades > 0 && (*g).nflying < 8 {
        (*g).cooldown = 0.6;
        (*g).grenades -= 1;
        let k = (*g).nflying as usize;
        (*g).flying[k] = Grenade { pos: o, vel: [d[0] * 45.0, d[1] * 45.0 + 6.0, d[2] * 45.0], fuse: 2.0, rocket: false, trail: 0.0, small: false };
        (*g).nflying += 1;
        audio_play(S_THROW, 0.9, 0.2, 0.0, 0.0);
    } else if tool == LAUNCHER && (*g).rockets > 0 && (*g).nflying < 8 {
        fire_launcher(g, &d, &r, &u);
    } else if tool == SALVO && (*g).salvos > 0 && (*g).salvo_left <= 0 {
        start_salvo(g, &d, &r);
    } else if tool == SHAHED && (*g).shaheds > 0 {
        start_shahed(g, &d);
    } else if tool == DYNAMITE && (*g).dynamite > 0 && (*g).nplaced < 8 {
        let h = crate::render::cast_ray(&(*g).world, core::ptr::null(), o.as_ptr(), d.as_ptr(), 18.0, false);
        if h.ok && h.cell[1] >= GROUND && h.mat != CHARGE {
            (*g).cooldown = 0.4;
            (*g).dynamite -= 1;
            set_voxel(&mut (*g).world, h.cell[0], h.cell[1], h.cell[2], CHARGE);
            let k = (*g).nplaced as usize;
            (*g).placed[k] = h.cell;
            (*g).nplaced += 1;
            audio_play(S_PLACE, 0.8, 0.0, 0.0, 0.0);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn game_jump(g: *mut Game) {
    if (*g).driving != 0 || (*g).piloting {
        return; // в машине эта кнопка — ручник, её держат
    }
    if (*g).swimming {
        (*g).vy = 11.0;
        return;
    }
    if !(*g).on_ground && (*g).coyote <= 0.0 {
        return;
    }
    if (*g).hp <= 0.0 {
        return;
    }
    (*g).vy = 17.0;
    (*g).coyote = 0.0;
    (*g).on_ground = false;
    audio_play(S_JUMP, 0.8, 0.0, 0.0, 0.0);
}
#[no_mangle]
pub unsafe extern "C" fn game_toggle_slow(g: *mut Game) {
    (*g).slow = !(*g).slow;
    audio_play(S_SLOW, if (*g).slow { 0.9 } else { 0.5 }, 0.0, 0.0, 0.0);
}

unsafe fn blocked_world(g: *const Game, p: &[f32; 3]) -> bool {
    let r = 0.9f32;
    let mut y = floorf(p[1] - 5.0 + 0.01) as i32;
    while y <= floorf(p[1] + 0.8) as i32 {
        let mut z = floorf(p[2] - r) as i32;
        while z <= floorf(p[2] + r) as i32 {
            let mut x = floorf(p[0] - r) as i32;
            while x <= floorf(p[0] + r) as i32 {
                if get_voxel(&(*g).world, x, y, z) != AIR {
                    return true;
                }
                x += 1;
            }
            z += 1;
        }
        y += 1;
    }
    false
}
/// то же плюс лежащие куски: по ним можно лазить
unsafe fn blocked(g: *const Game, p: &[f32; 3]) -> bool {
    if blocked_world(g, p) {
        return true;
    }
    for i in 0..MAX_BODIES {
        let b = &(*g).world.body[i];
        if !b.used || p[0] + 1.0 < b.lo[0] || p[0] - 1.0 > b.hi[0] || p[2] + 1.0 < b.lo[2] || p[2] - 1.0 > b.hi[2] || p[1] + 1.0 < b.lo[1] || p[1] - 5.0 > b.hi[1] {
            continue;
        }
        let mut y = -4.6f32;
        while y < 0.9 {
            for k in 0..9 {
                let q = [p[0] + ((k % 3) as f32 - 1.0) * 0.8, p[1] + y, p[2] + ((k / 3) as f32 - 1.0) * 0.8];
                if crate::phys::body_solid(&(*g).world, q.as_ptr()) {
                    return true;
                }
            }
            y += 0.9;
        }
        return false;
    }
    false
}

unsafe fn stick(g: *const Game, dir: &mut [f32; 2]) {
    dir[0] = 0.0;
    dir[1] = 0.0;
    if (*g).moving {
        let max = (*g).h as f32 * 0.14;
        for k in 0..2 {
            dir[k] = clampf(((*g).move_now[k] - (*g).move_start[k]) / max, -1.0, 1.0);
        }
    }
}
unsafe fn holding(g: *const Game, button: i32) -> bool {
    for i in 0..(*g).nheld as usize {
        if (*g).held[i].b == button {
            return true;
        }
    }
    false
}

// ---------- здоровье ----------
#[no_mangle]
pub unsafe extern "C" fn game_hurt(g: *mut Game, dmg: f32) {
    if (*g).hp <= 0.0 || dmg < 0.5 || (*g).invuln > 0.0 || (*g).driving != 0 || (*g).piloting {
        return;
    }
    (*g).hp -= dmg;
    (*g).calm = 0.0;
    (*g).invuln = 0.22;
    (*g).hurt = clampf(0.4 + dmg / 50.0, 0.4, 1.0);
    if (*g).shake < 0.35 {
        (*g).shake = 0.35;
    }
    audio_play(S_HIT, 0.8, 0.0, 0.0, 0.0);
    if (*g).hp <= 0.0 {
        (*g).hp = 0.0;
        (*g).dead_time = 0.001;
        (*g).vy = 0.0;
        audio_play(S_LAND, 1.0, 0.0, 0.0, 0.0);
    }
}
unsafe fn respawn(g: *mut Game) {
    (*g).hp = PLAYER_HP;
    (*g).dead_time = 0.0;
    (*g).invuln = 2.0;
    (*g).hurt = 0.0;
    (*g).calm = 0.0;
    if (*g).safe_ok {
        (*g).cam.pos = (*g).safe;
    }
    (*g).cam.pos[1] += 0.6;
    (*g).vy = 0.0;
    (*g).on_ground = false;
    (*g).cam.pitch = 0.0;
    say(g, s!("ВЫ ОЧНУЛИСЬ"));
}
/// касается ли быстрый кусок игрока
unsafe fn body_touches(g: *const Game, b: &Body) -> bool {
    let p = (*g).cam.pos;
    if p[0] + 1.4 < b.lo[0] || p[0] - 1.4 > b.hi[0] || p[2] + 1.4 < b.lo[2] || p[2] - 1.4 > b.hi[2] || p[1] + 1.0 < b.lo[1] || p[1] - EYE - 0.2 > b.hi[1] {
        return false;
    }
    let mut y = -EYE + 0.2;
    while y < 1.0 {
        for k in 0..9 {
            let q = [p[0] + ((k % 3) as f32 - 1.0) * 1.1, p[1] + y, p[2] + ((k / 3) as f32 - 1.0) * 1.1];
            if crate::phys::body_solid(&(*g).world, q.as_ptr()) {
                return true;
            }
        }
        y += 0.9;
    }
    false
}
/// неуязвимость, красная вспышка, лечение со временем, удар быстрым обломком, последнее безопасное место
unsafe fn hazards(g: *mut Game, dt: f32) {
    (*g).invuln = if (*g).invuln > dt { (*g).invuln - dt } else { 0.0 };
    (*g).hurt = if (*g).hurt > dt * 1.6 { (*g).hurt - dt * 1.6 } else { 0.0 };
    if (*g).hp <= 0.0 {
        (*g).dead_time += dt;
        if (*g).dead_time > 2.6 {
            respawn(g);
        }
        return;
    }
    (*g).calm += dt;
    if (*g).calm > 5.0 && (*g).hp < PLAYER_HP {
        (*g).hp = if (*g).hp + 6.0 * dt > PLAYER_HP { PLAYER_HP } else { (*g).hp + 6.0 * dt };
    }
    if (*g).driving != 0 || (*g).piloting {
        return;
    }
    if (*g).on_ground && !(*g).swimming {
        (*g).safe_wait -= dt;
        if (*g).safe_wait <= 0.0 {
            (*g).safe_wait = 0.5;
            (*g).safe = (*g).cam.pos;
            (*g).safe_ok = true;
        }
    }
    if (*g).invuln > 0.0 {
        return;
    }
    for i in 0..MAX_BODIES {
        let b = &(*g).world.body[i];
        if !b.used || b.asleep || b.mass < 150.0 {
            continue;
        }
        let speed = sqrtf(b.vel[0] * b.vel[0] + b.vel[1] * b.vel[1] + b.vel[2] * b.vel[2]);
        if speed < 14.0 || !body_touches(g, b) {
            continue;
        }
        game_hurt(g, clampf(speed * 1.1, 12.0, 40.0));
        break;
    }
}

// ---------- ходьба ----------
/// если игрока зажало в стене, выталкиваем в сторону, и только потом вверх
unsafe fn unstick(g: *mut Game) {
    if !blocked_world(g, &(*g).cam.pos) {
        return;
    }
    let mut rad = 0.5f32;
    while rad <= 2.5 {
        for k in 0..8 {
            let a = k as f32 * 0.785398;
            let q = [(*g).cam.pos[0] + cosf(a) * rad, (*g).cam.pos[1], (*g).cam.pos[2] + sinf(a) * rad];
            if q[0] < 2.0 || q[2] < 2.0 || q[0] > SX as f32 - 2.0 || q[2] > SZ as f32 - 2.0 || blocked_world(g, &q) {
                continue;
            }
            (*g).cam.pos = q;
            return;
        }
        rad += 0.5;
    }
    while blocked_world(g, &(*g).cam.pos) && (*g).cam.pos[1] < SY as f32 + 6.0 {
        (*g).cam.pos[1] += 1.0;
        (*g).vy = 0.0;
    }
}
/// шаг по одной оси мелкими долями: быстрый ход не проскакивает тонкую стену; невысокие ступени берём сами
unsafe fn move_axis(g: *mut Game, axis: usize, amount: f32) {
    let mut n = ceilf(fabsf(amount) / 0.45) as i32;
    if n < 1 {
        n = 1;
    }
    let st = amount / n as f32;
    for _ in 0..n {
        let mut p = (*g).cam.pos;
        p[axis] = clampf(p[axis] + st, 2.0, (if axis != 0 { SZ } else { SX }) as f32 - 2.0);
        if !blocked(g, &p) {
            (*g).cam.pos = p;
            continue;
        }
        let mut stepped = false;
        if (*g).on_ground {
            let mut up = 0.5f32;
            while up <= 2.01 {
                let q = [p[0], p[1] + up, p[2]];
                if !blocked(g, &q) {
                    (*g).cam.pos = q;
                    stepped = true;
                    break;
                }
                up += 0.5;
            }
        }
        if !stepped {
            break;
        }
    }
}
/// спускаемся по ступеням, не отрываясь от земли
unsafe fn snap_down(g: *mut Game) {
    let mut p = (*g).cam.pos;
    let mut drop = 0.25f32;
    while drop <= 1.51 {
        p[1] = (*g).cam.pos[1] - drop;
        if blocked(g, &p) {
            if drop > 0.26 {
                (*g).cam.pos[1] -= drop - 0.25;
            }
            return;
        }
        drop += 0.25;
    }
}

unsafe fn walk(g: *mut Game, dt: f32) {
    let mut dir = [0.0f32; 2];
    stick(g, &mut dir);
    // вода: по пояс — вязко, с головой — плывём
    let waist = [(*g).cam.pos[0], (*g).cam.pos[1] - 3.6, (*g).cam.pos[2]];
    let chest = [(*g).cam.pos[0], (*g).cam.pos[1] - 1.4, (*g).cam.pos[2]];
    let wet = crate::water::water_at(&(*g).world, waist.as_ptr());
    let deep = crate::water::water_at(&(*g).world, chest.as_ptr());
    if wet && !(*g).swimming && (*g).vy < -8.0 {
        audio_play(S_SPLASH, 0.9, 0.0, 0.0, 0.0);
        for _ in 0..4 {
            puff(&mut (*g).world, waist.as_ptr(), 3.0, 0.8, false);
        }
    }
    (*g).swimming = wet;
    let s = sinf((*g).cam.yaw);
    let c = cosf((*g).cam.yaw);
    let speed = (if deep { 9.0 } else if wet { 12.0 } else { 17.0 }) * dt;
    let delta = [(s * -dir[1] + c * dir[0]) * speed, (c * -dir[1] - s * dir[0]) * speed];
    unstick(g);
    // кусок наехал на игрока: мягко поднимаемся поверх него
    if blocked(g, &(*g).cam.pos) {
        (*g).cam.pos[1] += 9.0 * dt;
        if (*g).vy < 0.0 {
            (*g).vy = 0.0;
        }
    }
    let before = [(*g).cam.pos[0], (*g).cam.pos[2]];
    let was_ground = (*g).on_ground;
    move_axis(g, 0, delta[0]);
    move_axis(g, 2, delta[1]);
    if was_ground && (*g).vy <= 0.0 && !wet {
        snap_down(g);
    }
    (*g).vy -= 45.0 * dt;
    if wet {
        (*g).vy += (if deep { 44.0 } else { 14.0 }) * dt;
        (*g).vy *= 1.0 - clampf(3.5 * dt, 0.0, 0.5);
        if holding(g, 2) {
            (*g).vy = if (*g).vy + 60.0 * dt > 10.0 { 10.0 } else { (*g).vy + 60.0 * dt };
        }
        let mut flow = [0.0f32; 2];
        crate::water::water_flow(&(*g).world, waist.as_ptr(), flow.as_mut_ptr());
        for i in 0..2usize {
            let mut q = [(*g).cam.pos[0], (*g).cam.pos[1], (*g).cam.pos[2]];
            q[i * 2] = clampf(q[i * 2] + flow[i] * 9.0 * dt, 2.0, (if i != 0 { SZ } else { SX }) as f32 - 2.0);
            if !blocked(g, &q) {
                (*g).cam.pos = q;
            }
        }
    }
    // по вертикали тоже мелкими долями: падение не пробивает пол, прыжок упирается в потолок
    let dy = (*g).vy * dt;
    let fall = -(*g).vy;
    let mut n = ceilf(fabsf(dy) / 0.45) as i32;
    if n < 1 {
        n = 1;
    }
    let st = dy / n as f32;
    let mut landed = false;
    for _ in 0..n {
        let p = [(*g).cam.pos[0], (*g).cam.pos[1] + st, (*g).cam.pos[2]];
        if !blocked(g, &p) {
            (*g).cam.pos = p;
            continue;
        }
        if (*g).vy < 0.0 {
            let snapped = [(*g).cam.pos[0], floorf((*g).cam.pos[1] - EYE + 0.002) + EYE, (*g).cam.pos[2]];
            if !blocked(g, &snapped) {
                (*g).cam.pos[1] = snapped[1];
            }
            landed = true;
        }
        (*g).vy = 0.0;
        break;
    }
    if landed {
        if fall > 16.0 {
            audio_play(S_LAND, clampf(fall / 35.0, 0.0, 1.0), 0.0, 0.0, 0.0);
            (*g).shake = if (*g).shake > 0.15 { (*g).shake } else { 0.15 };
        }
        if fall > 30.0 && !wet {
            game_hurt(g, (fall - 30.0) * 2.2); // высокое падение больно
        }
        (*g).on_ground = true;
    } else if (*g).vy != 0.0 || !blocked(g, &[(*g).cam.pos[0], (*g).cam.pos[1] - 0.08, (*g).cam.pos[2]]) {
        (*g).on_ground = false;
    }
    (*g).coyote = if (*g).on_ground { 0.1 } else if (*g).coyote > dt { (*g).coyote - dt } else { 0.0 };
    let dx = (*g).cam.pos[0] - before[0];
    let dz = (*g).cam.pos[2] - before[1];
    let moved = sqrtf(dx * dx + dz * dz);
    if (*g).on_ground {
        (*g).step_walk += moved;
    }
    if (*g).step_walk > 5.5 {
        (*g).step_walk = 0.0;
        audio_play(S_STEP, 0.55, 0.0, 0.0, 0.0);
    }
    // походка фигурки
    (*g).walk_phase += moved * 0.5;
    let amp = if (*g).on_ground { clampf(moved / (17.0 * dt + 1e-4), 0.0, 1.0) } else { 0.6 };
    (*g).walk_amp += (amp - (*g).walk_amp) * clampf(dt * 10.0, 0.0, 1.0);
}

/// камера за спиной тянется на нужное расстояние: к стене подъезжаем сразу, отъезжаем плавно
unsafe fn tps_update(g: *mut Game, dt: f32) {
    if !(*g).tps || (*g).driving != 0 || (*g).piloting {
        (*g).tp_dist = 2.0;
        return;
    }
    let look = [(*g).cam.pos[0], (*g).cam.pos[1] + 1.0, (*g).cam.pos[2]];
    let mut d = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    camera_basis(&(*g).cam, d.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    let back = [-d[0], -d[1], -d[2]];
    let mut want = TPS_DIST;
    let h = crate::render::cast_ray(&(*g).world, core::ptr::null(), look.as_ptr(), back.as_ptr(), want + 1.5, true);
    if h.ok && h.t - 1.0 < want {
        want = if h.t - 1.0 > 1.5 { h.t - 1.0 } else { 1.5 };
    }
    (*g).tp_dist = if want < (*g).tp_dist { want } else { (*g).tp_dist + (want - (*g).tp_dist) * clampf(dt * 3.0, 0.0, 1.0) };
}
#[no_mangle]
pub unsafe extern "C" fn game_view_toggle(g: *mut Game) {
    (*g).tps = !(*g).tps;
    (*g).tp_dist = 2.0;
    audio_play(S_CLICK, 0.8, 0.0, 0.0, 0.0);
}

// ---------- машина ----------
const CAR_W: i32 = 7; const CAR_H: i32 = 7; const CAR_D: i32 = 15;
const HWY_CZ: i32 = 3;
const S_CONFIRM: i32 = 13;
const VT_COUNT: i32 = 13;
use crate::car::{car_center, car_register_type, VTYPES};
use crate::stream::stream_shift;

/// расстояние меряем до борта машины, а не до её середины
unsafe fn find_car(g: *const Game) -> i32 {
    let w = &(*g).world;
    let mut best = 0;
    let mut near = 12.0f32;
    for i in 0..w.ncar {
        let car = &w.car[i as usize];
        let mut c = [0.0f32; 3];
        let mut half = [CAR_W as f32 * 0.5, CAR_D as f32 * 0.5];
        if car.dead || car.flooded > 0.7 || !car_center(w, i, c.as_mut_ptr()) {
            continue;
        }
        if car.state == CAR_PARKED && (car.heading & 1) != 0 {
            half[0] = CAR_D as f32 * 0.5;
            half[1] = CAR_W as f32 * 0.5;
        }
        if car.state == CAR_LIVE {
            let b = &w.body[car.body as usize];
            half[0] = (b.hi[0] - b.lo[0]) * 0.5;
            half[1] = (b.hi[2] - b.lo[2]) * 0.5;
        }
        let mut dx = fabsf(c[0] - (*g).cam.pos[0]) - half[0];
        let mut dz = fabsf(c[2] - (*g).cam.pos[2]) - half[1];
        if dx < 0.0 { dx = 0.0; }
        if dz < 0.0 { dz = 0.0; }
        let d = sqrtf(dx * dx + dz * dz);
        if d < near && fabsf(c[1] - (*g).cam.pos[1]) < 9.0 {
            near = d;
            best = i + 1;
        }
    }
    best
}
unsafe fn leave_car(g: *mut Game) {
    let w = &mut (*g).world as *mut World;
    let i = (*g).driving - 1;
    (*g).driving = 0;
    (*g).cam.pitch = 0.0;
    let car = &mut (*w).car[i as usize];
    car.driven = false;
    car.gas = 0.0;
    car.steer = 0.0;
    car.handbrake = false;
    let mut c = [0.0f32; 3];
    if !car_center(w, i, c.as_mut_ptr()) {
        return;
    }
    let b = &(*w).body[car.body as usize];
    let side = [b.rot[0], 0.0, b.rot[6]];
    let fwd = [-b.rot[2], 0.0, -b.rot[8]];
    // водительская дверь слева, потом справа, спереди, сзади и крыша
    let spot: [[f32; 2]; 5] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.9], [0.0, -1.9], [0.0, 0.0]];
    for k in 0..5 {
        let mut up = 2;
        while up <= 8 {
            let p = [c[0] + side[0] * spot[k][0] * 6.0 + fwd[0] * spot[k][1] * 6.0, c[1] + up as f32 + (if k == 4 { 6.0 } else { 0.0 }),
                     c[2] + side[2] * spot[k][0] * 6.0 + fwd[2] * spot[k][1] * 6.0];
            if p[0] < 2.0 || p[2] < 2.0 || p[0] > SX as f32 - 2.0 || p[2] > SZ as f32 - 2.0 || blocked(g, &p) {
                up += 2;
                continue;
            }
            (*g).cam.pos = p;
            (*g).vy = 0.0;
            (*g).on_ground = false;
            return;
        }
    }
    (*g).cam.pos[0] = c[0];
    (*g).cam.pos[1] = c[1] + 12.0;
    (*g).cam.pos[2] = c[2];
}
unsafe fn enter_car(g: *mut Game, i: i32) {
    let car = &mut (*g).world.car[i as usize];
    car.driven = true;
    car.ai = false;
    car.still = 0.0;
    let bi = car.body as usize;
    (*g).world.body[bi].asleep = false;
    (*g).driving = i + 1;
    (*g).near_car = 0;
    (*g).cam_dist = 24.0;
    (*g).look_idle = 10.0;
    (*g).seen_yaw = (*g).cam.yaw;
    (*g).cam.pitch = -0.22;
    (*g).seen_pitch = -0.22;
    audio_play(S_PLACE, 1.0, 0.0, 0.0, 0.0);
}
#[no_mangle]
pub unsafe extern "C" fn game_car(g: *mut Game) {
    if (*g).driving != 0 {
        leave_car(g);
        audio_play(S_PLACE, 0.8, 0.0, 0.0, 0.0);
        return;
    }
    let i = find_car(g) - 1;
    if i < 0 || !car_wake(&mut (*g).world, i) {
        return;
    }
    enter_car(g, i);
}

/// перенос игрока в точку большого мира (для проверок и быстрых переездов)
#[no_mangle]
pub unsafe extern "C" fn game_teleport(g: *mut Game, gx: f32, gz: f32, yaw: f32) {
    let w = &mut (*g).world as *mut World;
    if !(*w).stream {
        return;
    }
    let mut tcx = floorf((gx - 256.0) / CH as f32 + 0.5) as i32;
    let mut tcz = floorf((gz - 192.0) / CH as f32 + 0.5) as i32;
    if tcx < CHUNK_X0 { tcx = CHUNK_X0; }
    if tcx > CHUNK_X1 - SX as i32 / CH { tcx = CHUNK_X1 - SX as i32 / CH; }
    if tcz < CHUNK_Z0 { tcz = CHUNK_Z0; }
    if tcz > CHUNK_Z1 - SZ as i32 / CH { tcz = CHUNK_Z1 - SZ as i32 / CH; }
    let dcx = tcx - (*w).ox / CH;
    let dcz = tcz - (*w).oz / CH;
    if (dcx != 0 || dcz != 0) && stream_shift(w, dcx, dcz) {
        game_shift(g, dcx * CH, dcz * CH);
    }
    (*g).cam.pos[0] = gx - (*w).ox as f32;
    (*g).cam.pos[1] = GROUND as f32 + EYE + 0.3;
    (*g).cam.pos[2] = gz - (*w).oz as f32;
    (*g).cam.yaw = yaw;
    (*g).cam.pitch = 0.0;
    (*g).vy = 0.0;
    fog_snap(w);
}
#[no_mangle]
pub unsafe extern "C" fn game_on_highway(g: *const Game) -> bool {
    let w = &(*g).world;
    if !w.stream {
        return false;
    }
    let gz = w.oz as f32 + (*g).cam.pos[2];
    gz > (HWY_CZ * CH) as f32 - 70.0 && gz < ((HWY_CZ + 1) * CH) as f32 + 40.0
}
/// перенос между городом и трассой: окно подгружаемого мира переезжает целиком
#[no_mangle]
pub unsafe extern "C" fn game_travel(g: *mut Game) {
    let w = &mut (*g).world as *mut World;
    (*g).veh_open = false;
    if !(*w).stream {
        say(g, s!("ТРАССА — ТОЛЬКО В БОЛЬШОМ ГОРОДЕ"));
        return;
    }
    if (*g).driving != 0 || (*g).piloting || (*g).hp <= 0.0 {
        return;
    }
    let to_hwy = !game_on_highway(g);
    let mut gx = (*w).ox as f32 + (*g).cam.pos[0];
    let gz = if to_hwy { (HWY_CZ * CH + 36) as f32 } else { 18.0 };
    if !to_hwy {
        gx = 96.0;
    }
    let mut tcx = floorf((gx - 256.0) / CH as f32 + 0.5) as i32;
    let tcz = if to_hwy { HWY_CZ - 1 } else { 0 };
    if tcx < CHUNK_X0 { tcx = CHUNK_X0; }
    if tcx > CHUNK_X1 - SX as i32 / CH { tcx = CHUNK_X1 - SX as i32 / CH; }
    let dcx = tcx - (*w).ox / CH;
    let dcz = tcz - (*w).oz / CH;
    if (dcx != 0 || dcz != 0) && stream_shift(w, dcx, dcz) {
        game_shift(g, dcx * CH, dcz * CH);
    }
    (*g).cam.pos[0] = gx - (*w).ox as f32;
    (*g).cam.pos[1] = GROUND as f32 + EYE + 0.3;
    (*g).cam.pos[2] = gz - (*w).oz as f32;
    (*g).cam.yaw = if to_hwy { 1.5708 } else { 0.0 };
    (*g).cam.pitch = 0.0;
    (*g).vy = 0.0;
    (*g).safe_ok = false;
    fog_snap(w);
    audio_play(S_CONFIRM, 0.9, 0.0, 0.0, 0.0);
    say(g, if to_hwy { s!("СКОРОСТНАЯ ТРАССА") } else { s!("ГОРОДОК") });
}
/// вызвать машину: ищем свободную площадку впереди, ставим и садимся за руль
#[no_mangle]
pub unsafe extern "C" fn game_spawn_vehicle(g: *mut Game, ty: i32) {
    let w = &mut (*g).world as *mut World;
    (*g).veh_open = false;
    if (*g).driving != 0 || (*g).piloting || (*g).hp <= 0.0 {
        return;
    }
    let ty = (ty % VT_COUNT + VT_COUNT) % VT_COUNT;
    let fx = sinf((*g).cam.yaw);
    let fz = cosf((*g).cam.yaw);
    let heading = if fabsf(fz) >= fabsf(fx) { if fz > 0.0 { 2 } else { 0 } } else if fx > 0.0 { 3 } else { 1 }; // нос по взгляду
    let bx = if heading & 1 != 0 { CAR_D } else { CAR_W };
    let bz = if heading & 1 != 0 { CAR_W } else { CAR_D };
    for pass in 0..2 {
        let mut d = 14.0f32;
        while d <= 46.0 {
            let ang = if pass != 0 { 1.5708f32 } else { 0.0 };
            let ca = cosf(ang);
            let sa = sinf(ang);
            let dx = fx * ca - fz * sa;
            let dz = fx * sa + fz * ca;
            let x0 = ((*g).cam.pos[0] + dx * d) as i32 - bx / 2;
            let z0 = ((*g).cam.pos[2] + dz * d) as i32 - bz / 2;
            d += 2.0;
            if x0 < 4 || z0 < 4 || x0 + bx > SX as i32 - 4 || z0 + bz > SZ as i32 - 4 {
                continue;
            }
            let mut ok = true;
            let mut z = z0;
            while z < z0 + bz && ok {
                let mut x = x0;
                while x < x0 + bx && ok {
                    if get_voxel(w, x, GROUND - 1, z) == AIR || (*w).water[idx(x, GROUND, z)] != 0 {
                        ok = false;
                    }
                    let mut y = GROUND;
                    while y < GROUND + CAR_H && ok {
                        if get_voxel(w, x, y, z) != AIR {
                            ok = false;
                        }
                        y += 1;
                    }
                    x += 1;
                }
                z += 1;
            }
            if !ok {
                continue;
            }
            const PAINTS: [u8; 5] = [RED, BLUE, GREEN, WHITE, YELLOW];
            let civil = ty == 0 || ty == 1 || ty == 2 || ty == 3 || ty == 4 || ty == 9 || ty == 10;
            let paint = if civil { PAINTS[(((*g).spawned + ty) % 5) as usize] } else { VTYPES.0[ty as usize].paint };
            let slot = car_register_type(w, x0, z0, paint, heading, ty);
            if slot < 0 {
                say(g, s!("СЛИШКОМ МНОГО МАШИН"));
                return;
            }
            car_place(w, slot);
            (*g).spawned += 1;
            (*w).dirty = true;
            if !car_wake(w, slot) {
                say(g, s!("НЕ УДАЛОСЬ ПОСТАВИТЬ МАШИНУ"));
                return;
            }
            enter_car(g, slot);
            say(g, VTYPES.0[ty as usize].name);
            return;
        }
    }
    say(g, s!("НЕТ МЕСТА ДЛЯ МАШИНЫ"));
}
unsafe fn drive_input(g: *mut Game) {
    let car = &mut (*g).world.car[((*g).driving - 1) as usize] as *mut Car;
    let mut dir = [0.0f32; 2];
    stick(g, &mut dir);
    (*car).gas = -dir[1];
    (*car).steer = dir[0];
    (*car).handbrake = holding(g, 2);
}
/// камера тянется за машиной; пальцем справа можно осмотреться
unsafe fn chase(g: *mut Game, dt: f32) {
    let w = &mut (*g).world as *mut World;
    let i = (*g).driving - 1;
    let car = &mut (*w).car[i as usize] as *mut Car;
    let mut c = [0.0f32; 3];
    if !car_center(w, i, c.as_mut_ptr()) || (*car).dead {
        let boom = (*car).dead;
        leave_car(g);
        if boom {
            (*g).vy = 12.0; // выбросило взрывом
        }
        return;
    }
    let b = &(*w).body[(*car).body as usize];
    if (*g).looking || fabsf((*g).cam.yaw - (*g).seen_yaw) > 1e-4 {
        (*g).look_idle = 0.0;
    } else {
        (*g).look_idle += dt;
    }
    if (*g).look_idle > 1.2 {
        let heading = atan2f(-b.rot[2], -b.rot[8]);
        let mut turn = heading - (*g).cam.yaw;
        turn -= 6.2831853 * floorf(turn / 6.2831853 + 0.5); // кратчайшей стороной
        (*g).cam.yaw += turn * clampf(dt * 3.2, 0.0, 1.0);
        (*g).cam.pitch += (-0.22 - (*g).cam.pitch) * clampf(dt * 2.0, 0.0, 1.0);
    }
    (*g).cam.pitch = clampf((*g).cam.pitch, -1.0, 0.25);
    (*g).seen_yaw = (*g).cam.yaw;
    let look = [c[0], c[1] + 4.0, c[2]];
    let mut d = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    camera_basis(&(*g).cam, d.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    let back = [-d[0], -d[1], -d[2]];
    let mut want = 25.0f32;
    let h = crate::render::cast_ray(w, core::ptr::null(), look.as_ptr(), back.as_ptr(), 27.0, true);
    if h.ok && h.t - 1.2 < want {
        want = if h.t - 1.2 > 3.0 { h.t - 1.2 } else { 3.0 };
    }
    // к стене подъезжаем сразу, отъезжаем плавно
    (*g).cam_dist = if want < (*g).cam_dist { want } else { (*g).cam_dist + (want - (*g).cam_dist) * clampf(dt * 3.0, 0.0, 1.0) };
    for k in 0..3 {
        (*g).cam.pos[k] = look[k] + back[k] * (*g).cam_dist;
    }
    if (*g).cam.pos[1] < GROUND as f32 + 1.5 {
        (*g).cam.pos[1] = GROUND as f32 + 1.5;
    }
    (*g).vy = 0.0;
    if fabsf((*car).speed) > 1.0 {
        (*g).step_walk = 0.0;
    }
}

// ---------- дрон ----------
unsafe fn expo(s: f32, e: f32) -> f32 {
    let mut a = fabsf(s);
    if a < 0.07 {
        return 0.0;
    }
    a = (a - 0.07) / 0.93;
    a = (1.0 - e) * a + e * a * a * a;
    if s < 0.0 { -a } else { a }
}
unsafe fn say(g: *mut Game, text: *const u8) {
    snprintf((*g).msg_buf.as_mut_ptr(), 64, s!("%s"), text);
    (*g).msg = (*g).msg_buf.as_ptr();
    (*g).msg_time = 3.2;
}
/// куда поставить дрон: впереди на земле, а в тесноте — над головой
unsafe fn drone_spot(g: *const Game, pos: &mut [f32; 3]) {
    let w = &(*g).world;
    let dist = [5.0f32, 7.0, 9.0, 3.5, 11.0];
    let s = sinf((*g).cam.yaw);
    let c = cosf((*g).cam.yaw);
    for i in 0..5 {
        let x = (*g).cam.pos[0] + s * dist[i];
        let z = (*g).cam.pos[2] + c * dist[i];
        let top = (*g).cam.pos[1] as i32 + 2;
        if !inside(x as i32, top, z as i32) || w.v[idx(x as i32, top, z as i32)] != AIR {
            continue;
        }
        let mut y = top;
        while y > GROUND && w.v[idx(x as i32, y - 1, z as i32)] == AIR {
            y -= 1;
        }
        let p = [x, y as f32 + 1.15, z];
        if !drone_free(w, p.as_ptr()) {
            continue;
        }
        *pos = p;
        return;
    }
    *pos = [(*g).cam.pos[0], (*g).cam.pos[1] + 3.0, (*g).cam.pos[2]];
}
const DM_STAB: u8 = 1;
const DM_ACRO: u8 = 2;
const DM_MODES: i32 = 3;
const DR_WATER: i32 = 2; const DR_BLAST: i32 = 3; const DR_SHOT: i32 = 4; const DR_SELF: i32 = 5;
const S_BOOM: i32 = 1;
const RING_R: f32 = 7.0;

#[no_mangle]
pub unsafe extern "C" fn game_drone(g: *mut Game) {
    let w = &mut (*g).world as *mut World;
    let d = &mut (*w).drone as *mut Drone;
    if (*g).driving != 0 {
        return;
    }
    (*g).uav_view = false;
    if (*g).piloting {
        // вернуться к себе: дрон повисает на месте
        (*g).piloting = false;
        (*d).controlled = false;
        (*d).pitch = 0.0; (*d).roll = 0.0; (*d).yaw = 0.0; (*d).thr = 0.0;
        (*d).holding = false; (*d).holding_y = false;
        (*g).cam = (*g).pilot_cam;
        (*g).cooldown = 0.3;
        audio_play(S_CLICK, 0.8, 0.0, 0.0, 0.0);
        return;
    }
    if !(*d).on {
        let mut pos = [0.0f32; 3];
        drone_spot(g, &mut pos);
        drone_spawn(w, pos.as_ptr(), (*g).cam.yaw);
        (*g).charges = 4;
        say(g, s!("ДРОН ГОТОВ"));
    }
    (*g).pilot_cam = (*g).cam;
    (*g).pilot_cam.full = false;
    (*g).pilot_cam.roll = 0.0;
    (*g).pilot_cam.fov = 0.0;
    (*g).fov_now = 0.0;
    (*g).noise_now = 0.0;
    (*g).burst = 0.0;
    (*g).last_hp = (*d).hp;
    if !(*d).armed {
        (*g).flight_time = 0.0;
        (*g).top_speed = 0.0;
    }
    (*d).pilot = (*g).cam.pos;
    if !(*d).armed {
        // взлёт: объявляем тревогу
        (*g).uav_alert = 5.0;
        audio_play(S_SIREN, 0.8, 0.0, 0.0, 0.0);
    }
    if !(*d).armed {
        // севший дрон: новый аккумулятор, дом там, где стоит пилот
        (*d).home = (*g).cam.pos;
        (*d).battery = 1.0;
        (*d).low_signal = 0.0;
    }
    drone_arm(w, true);
    (*d).controlled = true;
    (*d).idle = 0.0;
    (*g).piloting = true;
    (*g).moving = false;
    (*g).looking = false;
    audio_play(S_PLACE, 1.0, 0.0, 0.0, 0.0);
}
#[no_mangle]
pub unsafe extern "C" fn game_drone_mode(g: *mut Game) {
    let d = &mut (*g).world.drone;
    if !(*g).piloting {
        return;
    }
    d.mode = ((d.mode as i32 + 1) % DM_MODES) as u8;
    d.tilt = if d.mode == DM_ACRO { 4 } else if d.mode == DM_STAB { 2 } else { 1 }; // привычный угол камеры для режима
    d.holding = false;
    d.holding_y = false;
    let text = [s!("АВТО: сам держит позицию"), s!("СТАБ: сам выравнивается"), s!("FPV: вся власть у тебя")];
    let m = d.mode as usize;
    say(g, text[m]);
    audio_play(S_CLICK, 0.8, 0.0, 0.0, 0.0);
}
#[no_mangle]
pub unsafe extern "C" fn game_drone_tilt(g: *mut Game) {
    let d = &mut (*g).world.drone;
    if !(*g).piloting {
        return;
    }
    d.tilt = ((d.tilt as i32 + 1) % 6) as u8;
    audio_play(S_CLICK, 0.7, 0.0, 0.0, 0.0);
}
#[no_mangle]
pub unsafe extern "C" fn game_drone_rates(g: *mut Game) {
    let d = &mut (*g).world.drone as *mut Drone;
    if !(*g).piloting {
        return;
    }
    (*d).rates = (drone_rates(d) + 1) % 3 + 1;
    let mut text = [0u8; 48];
    snprintf(text.as_mut_ptr(), 48, s!("ЧУВСТВИТЕЛЬНОСТЬ: %s"), drone_rates_name(d));
    say(g, text.as_ptr());
    audio_play(S_CLICK, 0.7, 0.0, 0.0, 0.0);
}
#[no_mangle]
pub unsafe extern "C" fn game_drone_flip(g: *mut Game) {
    if !(*g).piloting || !drone_upside_down(&(*g).world) {
        return;
    }
    drone_flip(&mut (*g).world);
    say(g, s!("ПЕРЕВОРАЧИВАЮСЬ"));
    audio_play(S_CLICK, 0.9, 0.0, 0.0, 0.0);
}
#[no_mangle]
pub unsafe extern "C" fn game_drone_return(g: *mut Game) {
    let d = &(*g).world.drone;
    if !(*g).piloting || !d.armed {
        return;
    }
    if d.rth {
        if d.forced {
            say(g, s!("ВОЗВРАТ НЕЛЬЗЯ ОТМЕНИТЬ"));
            return;
        }
        drone_return(&mut (*g).world, false, false);
        say(g, s!("ВОЗВРАТ ОТМЕНЁН"));
    } else {
        drone_return(&mut (*g).world, true, false);
        say(g, s!("ЛЕЧУ ДОМОЙ"));
    }
    audio_play(S_CLICK, 0.8, 0.0, 0.0, 0.0);
}
unsafe fn drop_start(g: *const Game, pos: &mut [f32; 3], vel: &mut [f32; 3]) {
    let b = &(*g).world.body[(*g).world.drone.body as usize];
    for k in 0..3 {
        pos[k] = b.pos[k] - b.rot[k * 3 + 1] * 1.8;
        vel[k] = b.vel[k];
    }
}
#[no_mangle]
pub unsafe extern "C" fn game_drone_drop(g: *mut Game) {
    let d = &(*g).world.drone;
    if !(*g).piloting || !d.on || (*g).drop_wait > 0.0 {
        return;
    }
    if (*g).charges <= 0 {
        say(g, s!("ЗАРЯДЫ КОНЧИЛИСЬ"));
        return;
    }
    if (*g).nflying >= 8 {
        return;
    }
    let mut pos = [0.0f32; 3];
    let mut vel = [0.0f32; 3];
    drop_start(g, &mut pos, &mut vel);
    (*g).charges -= 1;
    (*g).drop_wait = 0.6;
    let k = (*g).nflying as usize;
    (*g).flying[k] = Grenade { pos, vel, fuse: 6.0, rocket: false, trail: 0.0, small: false };
    (*g).nflying += 1;
    audio_play(S_THROW, 0.9, 0.0, 0.0, 0.0);
}
/// подрыв своего дрона: взрыв там, где он сейчас, дрон пропадает, пилот остаётся у себя
#[no_mangle]
pub unsafe extern "C" fn game_drone_detonate(g: *mut Game) {
    let d = &(*g).world.drone;
    if !(*g).piloting || !d.on || !d.armed || d.hp <= 0.0 {
        return;
    }
    if (*g).nflying >= 8 {
        return;
    }
    if (*g).boom_arm <= 0.0 {
        (*g).boom_arm = 1.6;
        say(g, s!("НАЖМИ ЕЩЁ РАЗ — ПОДРЫВ")); // защита от случайного касания
        return;
    }
    (*g).boom_arm = 0.0;
    let mut at = [0.0f32; 3];
    if !drone_center(&(*g).world, at.as_mut_ptr()) {
        return;
    }
    if !drone_self_destruct(&mut (*g).world) {
        return;
    }
    let k = (*g).nflying as usize;
    (*g).flying[k] = Grenade { pos: at, vel: [0.0; 3], fuse: 0.0, rocket: true, trail: 0.0, small: false };
    (*g).nflying += 1;
    (*g).drop_wait = 0.6;
    audio_play(S_BOOM, 0.7, 0.0, 0.0, 0.0);
}
/// где упадёт заряд: тот же полёт, что и у гранаты, только заранее
#[no_mangle]
pub unsafe extern "C" fn game_sight(g: *const Game, out: *mut f32) -> bool {
    if !(*g).piloting || !(*g).world.drone.on {
        return false;
    }
    let mut p = [0.0f32; 3];
    let mut v = [0.0f32; 3];
    drop_start(g, &mut p, &mut v);
    let dt = 1.0f32 / 30.0;
    for _ in 0..240 {
        v[1] -= 30.0 * dt;
        let speed = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
        let steps = 1 + (speed * dt * 2.0) as i32;
        for _ in 0..steps {
            let mut q = [0.0f32; 3];
            for k in 0..3 {
                q[k] = p[k] + v[k] * dt / steps as f32;
            }
            if solid_at(g, &q) {
                for k in 0..3 {
                    *out.add(k) = p[k];
                }
                return true;
            }
            p = q;
        }
        if p[1] < -5.0 {
            break;
        }
    }
    false
}
unsafe fn drone_input(g: *mut Game) {
    let d = &mut (*g).world.drone as *mut Drone;
    let mut left = [0.0f32; 2];
    let mut right = [0.0f32; 2];
    stick(g, &mut left);
    if (*g).looking {
        let max = (*g).h as f32 * 0.14;
        for k in 0..2 {
            right[k] = clampf(((*g).look_now[k] - (*g).look_start[k]) / max, -1.0, 1.0);
        }
    }
    const EXPO: [f32; 3] = [0.55, 0.65, 0.75];
    let e = EXPO[drone_rates(d) as usize];
    (*d).thr = expo(-left[1], 0.65);
    (*d).yaw = expo(left[0], e);
    (*d).pitch = expo(-right[1], e);
    (*d).roll = expo(right[0], e);
}

// ---------- гонка по кольцам ----------
unsafe fn column_top(w: *const World, x: i32, z: i32) -> f32 {
    if x < 0 || z < 0 || x >= SX as i32 || z >= SZ as i32 {
        return 0.0;
    }
    let mut y = SY as i32 - 1;
    while y >= 0 {
        if get_voxel(w, x, y, z) != AIR {
            return y as f32 + 1.0;
        }
        y -= 1;
    }
    0.0
}
/// кольцо радиуса RING_R с запасом не задевает кубики
unsafe fn ring_free(w: *const World, c: &[f32; 3], n: &[f32; 3]) -> bool {
    let b = [-n[2], 0.0, n[0]];
    for k in 0..20 {
        let a = k as f32 * 0.31416;
        let ca = cosf(a);
        let sa = sinf(a);
        for s in 0..2 {
            let rad = if s != 0 { RING_R + 1.5 } else { RING_R * 0.5 };
            let p = [c[0] + b[0] * ca * rad, c[1] + sa * rad, c[2] + b[2] * ca * rad];
            if get_voxel(w, p[0] as i32, p[1] as i32, p[2] as i32) != AIR {
                return false;
            }
        }
    }
    get_voxel(w, c[0] as i32, c[1] as i32, c[2] as i32) == AIR
}
unsafe fn race_build(g: *mut Game, start: &[f32; 3], yaw: f32) {
    let w = &(*g).world as *const World;
    let fx = sinf(yaw);
    let fz = cosf(yaw);
    let rx = cosf(yaw);
    let rz = -sinf(yaw);
    let lp = 40.0f32;
    let cx = start[0] + fx * lp;
    let cz = start[2] + fz * lp;
    for i in 0..RINGS {
        let phi = 6.2831853 * (i + 1) as f32 / RINGS as f32;
        let s = sinf(phi);
        let c = cosf(phi);
        let mut x = cx + lp * (-fx * c + rx * s);
        let mut z = cz + lp * (-fz * c + rz * s);
        x = clampf(x, 14.0, SX as f32 - 14.0);
        z = clampf(z, 14.0, SZ as f32 - 14.0);
        let tx = fx * s + rx * c;
        let tz = fz * s + rz * c;
        let tl = sqrtf(tx * tx + tz * tz);
        (*g).ring_n[i][0] = tx / tl;
        (*g).ring_n[i][1] = 0.0;
        (*g).ring_n[i][2] = tz / tl;
        // высота: над самой высокой крышей рядом, дальше поднимаем, пока кольцо не станет свободным
        let mut top = 0.0f32;
        let mut dz = -8;
        while dz <= 8 {
            let mut dx = -8;
            while dx <= 8 {
                top = maxf(top, column_top(w, x as i32 + dx, z as i32 + dz));
                dx += 4;
            }
            dz += 4;
        }
        let mut y = clampf(maxf(top + RING_R + 1.0, GROUND as f32 + 9.0) + (i % 2) as f32 * 3.0, GROUND as f32 + 9.0, SY as f32 - 10.0);
        (*g).ring[i] = [x, y, z];
        let mut t = 0;
        while t < 14 && !ring_free(w, &(*g).ring[i], &(*g).ring_n[i]) && y < SY as f32 - 10.0 {
            y += 2.0;
            (*g).ring[i][1] = y;
            t += 1;
        }
    }
}
unsafe fn ring_side(g: *const Game, p: &[f32; 3], i: usize) -> f32 {
    (p[0] - (*g).ring[i][0]) * (*g).ring_n[i][0] + (p[2] - (*g).ring[i][2]) * (*g).ring_n[i][2]
}
#[no_mangle]
pub unsafe extern "C" fn game_race(g: *mut Game) {
    let w = &(*g).world;
    let d = &w.drone;
    if !(*g).piloting || !d.armed {
        return;
    }
    if (*g).race_on {
        (*g).race_on = false;
        say(g, s!("ГОНКА ОТМЕНЕНА"));
        return;
    }
    let bpos = w.body[d.body as usize].pos;
    let heading = d.heading;
    race_build(g, &bpos, heading);
    (*g).race_on = true;
    (*g).race_done = false;
    (*g).race_next = 0;
    (*g).race_time = 0.0;
    (*g).race_flash = 0.0;
    (*g).race_side = ring_side(g, &bpos, 0);
    say(g, s!("ГОНКА: ПРОЛЕТИ ВСЕ КОЛЬЦА"));
    audio_play(S_CLICK, 0.9, 0.0, 0.0, 0.0);
}
unsafe fn race_watch(g: *mut Game, dt: f32) {
    let w = &(*g).world as *const World;
    let d = &(*w).drone;
    (*g).race_flash = clampf((*g).race_flash - dt * 1.6, 0.0, 1.0);
    if !(*g).race_on {
        return;
    }
    if !d.on || !d.armed || !(*g).piloting {
        // дрон разбит, сел или пилот вышел: гонка прервана
        (*g).race_on = false;
        return;
    }
    let b = &(*w).body[d.body as usize];
    (*g).race_time += dt;
    let i = (*g).race_next as usize;
    let mut side = ring_side(g, &b.pos, i);
    if (*g).race_side < 0.0 && side >= 0.0 {
        let dy = b.pos[1] - (*g).ring[i][1];
        let lat2 = (b.pos[0] - (*g).ring[i][0]) * (b.pos[0] - (*g).ring[i][0]) + (b.pos[2] - (*g).ring[i][2]) * (b.pos[2] - (*g).ring[i][2]) - side * side;
        let miss = sqrtf(dy * dy + (if lat2 > 0.0 { lat2 } else { 0.0 }));
        if miss < RING_R * 0.95 {
            (*g).race_flash = 1.0;
            (*g).race_next += 1;
            audio_play(S_PLACE, 1.0, 0.0, 0.0, 0.0);
            if (*g).race_next >= RINGS as i32 {
                (*g).race_on = false;
                (*g).race_done = true;
                let record = (*g).race_best <= 0.0 || (*g).race_time < (*g).race_best;
                if record {
                    (*g).race_best = (*g).race_time;
                }
                let mut text = [0u8; 64];
                snprintf(text.as_mut_ptr(), 64, if record { s!("ФИНИШ %d.%d с · РЕКОРД!") } else { s!("ФИНИШ %d.%d с") }, (*g).race_time as i32, ((*g).race_time * 10.0) as i32 % 10);
                say(g, text.as_ptr());
                return;
            }
            side = ring_side(g, &b.pos, (*g).race_next as usize);
        }
    }
    (*g).race_side = side;
}

unsafe fn drone_watch(g: *mut Game, dt: f32) {
    let w = &mut (*g).world as *mut World;
    let d = &mut (*w).drone as *mut Drone;
    (*g).msg_time -= dt;
    (*g).drop_wait -= dt;
    if (*g).boom_arm > 0.0 {
        (*g).boom_arm -= dt;
    }
    if (*g).uav_alert > 0.0 {
        (*g).uav_alert -= dt;
    }
    race_watch(g, dt);
    if !(*g).piloting && (*d).on {
        (*d).pilot = (*g).cam.pos;
    }
    if (*d).broke {
        (*d).broke = false;
        let r = (*d).reason;
        say(g, if r == DR_WATER { s!("ДРОН УТОНУЛ") } else if r == DR_SELF { s!("ДРОН ПОДОРВАН") } else if r == DR_BLAST { s!("ДРОН СБИТ ВЗРЫВОМ") } else if r == DR_SHOT { s!("ДРОН СБИТ СОЛДАТАМИ") } else { s!("ДРОН РАЗБИТ") });
        if (*g).piloting {
            (*g).piloting = false;
            (*g).cam = (*g).pilot_cam;
            (*g).shake = 0.35;
        }
    }
    if (*d).jam {
        (*d).jam = false;
        say(g, s!("ДРОН ЗАСТРЯЛ: ВОЗЬМИ УПРАВЛЕНИЕ"));
    }
    if (*d).landed {
        (*d).landed = false;
        say(g, s!("ДРОН ПРИЗЕМЛИЛСЯ"));
        if (*g).piloting {
            (*g).piloting = false;
            (*d).controlled = false;
            (*g).cam = (*g).pilot_cam;
        }
    }
    if (*g).piloting {
        let mut c = (*g).cam;
        drone_camera(w, &mut c);
        // обзор: в FPV шире, на скорости растёт; помехи от слабого сигнала, севшей батареи и ударов
        let mut speed = 0.0f32;
        let base = if (*d).mode == DM_ACRO { 1.12f32 } else { 0.9 };
        if (*d).on {
            let b = &(*w).body[(*d).body as usize];
            speed = sqrtf(b.vel[0] * b.vel[0] + b.vel[1] * b.vel[1] + b.vel[2] * b.vel[2]) * 0.3;
        }
        let want_fov = base + clampf(speed / 40.0, 0.0, 1.0) * 0.14;
        (*g).fov_now = if (*g).fov_now > 0.0 { (*g).fov_now + (want_fov - (*g).fov_now) * clampf(dt * 5.0, 0.0, 1.0) } else { want_fov };
        c.fov = (*g).fov_now;
        if (*d).hp < (*g).last_hp - 1.0 {
            (*g).burst = 1.0;
        }
        (*g).last_hp = (*d).hp;
        (*g).burst = clampf((*g).burst - dt * 2.2, 0.0, 1.0);
        let mut want_noise = clampf((0.42 - (*d).signal) / 0.42, 0.0, 1.0);
        if (*d).hp < 30.0 {
            want_noise = maxf(want_noise, 0.18);
        }
        if (*d).battery < 0.1 {
            want_noise = maxf(want_noise, 0.22 + 0.1 * sinf((*g).clock * 23.0));
        }
        want_noise = maxf(want_noise, (*g).burst * 0.7);
        (*g).noise_now += (want_noise - (*g).noise_now) * clampf(dt * 9.0, 0.0, 1.0);
        if (*d).armed {
            (*g).flight_time += dt;
            if speed > (*g).top_speed {
                (*g).top_speed = speed;
            }
        }
        (*g).cam = c;
        (*g).vy = 0.0;
        (*g).sight_ok = game_sight(g, (*g).sight.as_mut_ptr());
    } else {
        (*g).sight_ok = false;
    }
}

// ---------- события и фон ----------
/// события физики превращаем в звуки и тряску
unsafe fn events(g: *mut Game) {
    let w = &mut (*g).world as *mut World;
    let (mut crashes, mut breaks, mut blasts, mut shots, mut steps) = (0, 0, 0, 0, 0);
    for i in 0..(*w).nevent as usize {
        let e = (*w).event[i];
        let mut dist = 0.0f32;
        for k in 0..3 {
            dist += (e.pos[k] - (*g).cam.pos[k]) * (e.pos[k] - (*g).cam.pos[k]);
        }
        if e.kind == EV_BLAST && (*g).driving == 0 && !(*g).piloting && (*g).hp > 0.0 {
            // ударная волна: радиус вдвое больше воронки, стены гасят её
            let reach = e.power * 7.0 * 1.9;
            let chest = [(*g).cam.pos[0], (*g).cam.pos[1] - 2.2, (*g).cam.pos[2]];
            let mut to = [0.0f32; 3];
            let mut d = 0.0f32;
            for k in 0..3 {
                to[k] = chest[k] - e.pos[k];
                d += to[k] * to[k];
            }
            d = sqrtf(d);
            if d < reach {
                let x = d / reach;
                let mut dmg = 140.0 * (1.0 - x) * (1.0 - x);
                if d > 1.0 {
                    let dir = [to[0] / d, to[1] / d, to[2] / d];
                    let wall = crate::render::cast_ray(&(*g).world, core::ptr::null(), e.pos.as_ptr(), dir.as_ptr(), d, false);
                    if wall.ok && wall.t < d - 1.5 {
                        dmg *= 0.3;
                    }
                }
                game_hurt(g, dmg);
            }
        }
        if e.kind == EV_BLAST && e.power > 0.6 && blasts < 3 {
            blasts += 1;
            sound_at(g, S_BOOM, &e.pos, e.power * 1.3);
            let near = clampf(1.0 - sqrtf(dist) / 90.0, 0.0, 1.0);
            if near > (*g).shake {
                (*g).shake = near;
            }
        } else if e.kind == EV_IMPACT && crashes < 3 {
            crashes += 1;
            sound_at(g, if e.mat == GLASS { S_GLASS } else if e.mat == METAL { S_METAL } else { S_CRASH }, &e.pos, e.power * 1.2);
        } else if e.kind == EV_SHOT && shots < 2 {
            shots += 1;
            sound_at(g, S_RIFLE, &e.pos, e.power);
        } else if e.kind == EV_FOOT && steps < 1 && dist < 70.0 * 70.0 {
            steps += 1;
            sound_at(g, S_STEP, &e.pos, e.power);
        } else if e.kind == EV_SPLASH && crashes < 3 {
            crashes += 1;
            sound_at(g, S_SPLASH, &e.pos, e.power * 1.2);
        } else if e.kind == EV_BREAK && breaks < 2 && e.mat != AIR {
            breaks += 1;
            sound_at(g, strike_sound(e.mat), &e.pos, e.power * 0.9);
        }
    }
    (*w).nevent = 0;
}
const S_CRASH: i32 = 2; const S_RIFLE: i32 = 19;

/// фон: грохот обвала, треск пожара, эхо в помещении
unsafe fn mood(g: *mut Game) {
    let w = &(*g).world;
    audio_options((*g).set.sound != 0, (*g).set.music != 0);
    let mut rumble = 0.0f32;
    for i in 0..MAX_BODIES {
        let b = &w.body[i];
        if !b.used || b.asleep {
            continue;
        }
        let v = sqrtf(b.vel[0] * b.vel[0] + b.vel[1] * b.vel[1] + b.vel[2] * b.vel[2]);
        let mut dist = 0.0f32;
        for k in 0..3 {
            dist += (b.pos[k] - (*g).cam.pos[k]) * (b.pos[k] - (*g).cam.pos[k]);
        }
        rumble += clampf(v / 12.0, 0.0, 1.0) * clampf(b.mass / 500.0, 0.0, 1.0) / (1.0 + sqrtf(dist) * 0.03);
    }
    let mut fire = 0.0f32;
    let mut i = 0;
    while i < w.nburn {
        let c = w.burn[i as usize].i;
        let dx = (c % SX as i32) as f32 - (*g).cam.pos[0];
        let dy = (c / (SX as i32 * SZ as i32)) as f32 - (*g).cam.pos[1];
        let dz = (c / SX as i32 % SZ as i32) as f32 - (*g).cam.pos[2];
        fire += 1.0 / (1.0 + (dx * dx + dy * dy + dz * dz) * 0.004);
        i += 4;
    }
    let cx = (*g).cam.pos[0] as i32;
    let cy = (*g).cam.pos[1] as i32;
    let cz = (*g).cam.pos[2] as i32;
    let mut indoor = 0.0f32;
    for k in 2..24 {
        if get_voxel(w, cx, cy + k, cz) != AIR {
            indoor = 1.0;
            break;
        }
    }
    let scr = (*g).screen;
    let menu = scr == SCR_MENU || scr == SCR_MAPS || (scr == SCR_SETTINGS && (*g).back_to == SCR_MENU);
    let still = scr == SCR_PAUSE || (scr == SCR_SETTINGS && (*g).back_to == SCR_PAUSE);
    let mut engine = 0.0f32;
    let mut revs = 0.0f32;
    if (*g).driving != 0 && scr == SCR_PLAY {
        let car = &w.car[((*g).driving - 1) as usize];
        if !car.dead && car.flooded < 0.7 {
            engine = 0.55 + 0.45 * fabsf(car.gas);
            revs = clampf(fabsf(car.speed) / 46.0 + 0.12 * fabsf(car.gas), 0.0, 1.0);
        }
    }
    audio_engine(engine, revs);
    let mut buzz = 0.0f32;
    let mut pitch = 0.0f32;
    let dr = &w.drone;
    if dr.on && dr.armed && dr.hp > 0.0 && dr.battery > 0.0 && scr == SCR_PLAY {
        let mut at = [0.0f32; 3];
        let mut dist = 0.0f32;
        if drone_center(w, at.as_mut_ptr()) {
            for k in 0..3 {
                dist += (at[k] - (*g).cam.pos[k]) * (at[k] - (*g).cam.pos[k]);
            }
            buzz = if (*g).piloting { 0.7 } else { clampf(0.9 / (1.0 + sqrtf(dist) * 0.09), 0.0, 0.9) };
            pitch = clampf(0.25 + dr.thrust * 1.5, 0.0, 1.0);
        }
    }
    audio_drone(buzz, pitch);
    {
        let mut ul = 0.0f32;
        let mut up = 0.0f32;
        if (*g).uav_eta > 0.0 && scr == SCR_PLAY {
            ul = clampf(1.3 / (1.0 + (*g).uav_dist * 0.03), 0.1, 1.0);
            up = clampf(1.0 - (*g).uav_dist / 160.0, 0.0, 1.0);
        }
        if (*g).uav_view && (*g).uav_eta > 0.0 && scr == SCR_PLAY {
            ul = 1.0;
            up = 0.75;
        }
        audio_uav(ul, up);
    }
    audio_mood(if still { 0.0 } else { clampf(rumble * 0.7, 0.0, 1.0) }, if still { 0.0 } else { clampf(fire * 0.35, 0.0, 1.0) },
               if menu { 0.0 } else { indoor }, menu, if (*g).slow { 0.45 } else { 1.0 });
}

unsafe fn grenades(g: *mut Game, dt: f32) {
    salvo_step(g, dt);
    let mut boom = [[0.0f32; 3]; 8];
    let mut radius = [0.0f32; 8];
    let mut nb = 0usize;
    let mut keep = 0usize;
    for i in 0..(*g).nflying as usize {
        let mut n = (*g).flying[i];
        n.fuse -= dt;
        n.vel[1] -= (if n.rocket { 6.0 } else { 30.0 }) * dt;
        let speed = sqrtf(n.vel[0] * n.vel[0] + n.vel[1] * n.vel[1] + n.vel[2] * n.vel[2]);
        // шаг не длиннее полклетки, чтобы не пролетать сквозь стены
        let steps = 1 + (speed * dt * 2.0) as i32;
        let mut hit = false;
        let mut s = 0;
        while s < steps && !hit {
            let mut p = [0.0f32; 3];
            for k in 0..3 {
                p[k] = n.pos[k] + n.vel[k] * dt / steps as f32;
            }
            if solid_at(g, &p) {
                hit = true;
            } else {
                n.pos = p;
                n.trail += speed * dt / steps as f32;
                if n.rocket && n.trail > 2.2 {
                    // дымный след
                    n.trail = 0.0;
                    let before = (*g).world.nsmoke;
                    puff(&mut (*g).world, p.as_ptr(), 0.3, 0.45, false);
                    if (*g).world.nsmoke > before {
                        (*g).world.smoke[before as usize].life = 0.8;
                        (*g).world.smoke[before as usize].max = 0.8;
                    }
                }
            }
            s += 1;
        }
        let gone = n.pos[0] < -40.0 || n.pos[2] < -40.0 || n.pos[0] > SX as f32 + 40.0 || n.pos[2] > SZ as f32 + 40.0 || n.pos[1] > 200.0;
        if hit || n.fuse <= 0.0 {
            boom[nb] = n.pos;
            radius[nb] = if n.small { 4.2 } else if n.rocket { 7.5 } else { 5.0 };
            nb += 1;
        } else if !gone {
            (*g).flying[keep] = n;
            keep += 1;
        }
    }
    (*g).nflying = keep as i32;
    if nb > 0 {
        for i in 0..nb {
            blast(&mut (*g).world, boom[i].as_ptr(), radius[i]);
        }
        after_damage(&mut (*g).world);
    }
}

/// окно сдвинулось: всё, что игра хранит в координатах окна, переезжает вместе с ним
fn move3(p: &mut [f32; 3], dx: f32, dz: f32) {
    p[0] -= dx;
    p[2] -= dz;
}
unsafe fn game_shift(g: *mut Game, dx: i32, dz: i32) {
    let (fx, fz) = (dx as f32, dz as f32);
    move3(&mut (*g).cam.pos, fx, fz);
    move3(&mut (*g).pilot_cam.pos, fx, fz);
    move3(&mut (*g).uav_cam.pos, fx, fz);
    for i in 0..(*g).nflying as usize {
        move3(&mut (*g).flying[i].pos, fx, fz);
    }
    let mut keep = 0usize;
    for i in 0..(*g).nplaced as usize {
        let mut p = (*g).placed[i];
        p[0] -= dx;
        p[2] -= dz;
        if p[0] < 0 || p[0] >= SX as i32 || p[2] < 0 || p[2] >= SZ as i32 {
            continue;
        }
        (*g).placed[keep] = p;
        keep += 1;
    }
    (*g).nplaced = keep as i32;
    move3(&mut (*g).salvo_aim, fx, fz);
    move3(&mut (*g).salvo_from, fx, fz);
    move3(&mut (*g).sight, fx, fz);
    move3(&mut (*g).safe, fx, fz);
    for i in 0..RINGS {
        move3(&mut (*g).ring[i], fx, fz);
    }
    (*g).world.fog[0] -= fx;
    (*g).world.fog[2] -= fx;
    (*g).world.fog[1] -= fz;
    (*g).world.fog[3] -= fz;
    (*g).rebase = true;
}
// окно подгружаемого города движется за игроком: у края сдвигаем на один кусок
const MARGIN_X: f32 = 184.0; // от края окна до игрока: дальше сдвигаем
const MARGIN_Z: f32 = 184.0;
const FOG_FAR: f32 = 1000.0;
const FOG_SPEED: f32 = 70.0;
/// куда должна отойти дымка: к краю окна, а у края всего мира её нет (там стена)
unsafe fn fog_target(w: *const World, t: &mut [f32; 4]) {
    let cx = (*w).ox / CH;
    let cz = (*w).oz / CH;
    t[0] = if cx <= CHUNK_X0 { -FOG_FAR } else { 0.0 };
    t[1] = if cz <= CHUNK_Z0 { -FOG_FAR } else { 0.0 };
    t[2] = if cx + SX as i32 / CH >= CHUNK_X1 { SX as f32 + FOG_FAR } else { SX as f32 };
    t[3] = if cz + SZ as i32 / CH >= CHUNK_Z1 { SZ as f32 + FOG_FAR } else { SZ as f32 };
}
unsafe fn fog_snap(w: *mut World) {
    (*w).fog_on = (*w).stream;
    if (*w).stream {
        let mut t = [0.0f32; 4];
        fog_target(w, &mut t);
        (*w).fog = t;
    }
}
/// после сдвига дымка стоит на старом краю и медленно отходит к новому: новые кварталы проступают, а не выскакивают
unsafe fn fog_update(w: *mut World, dt: f32) {
    (*w).fog_on = (*w).stream;
    if !(*w).stream {
        return;
    }
    let mut t = [0.0f32; 4];
    fog_target(w, &mut t);
    for i in 0..4 {
        let d = t[i] - (*w).fog[i];
        let step = FOG_SPEED * dt;
        if d > step {
            (*w).fog[i] += step;
        } else if d < -step {
            (*w).fog[i] -= step;
        } else {
            (*w).fog[i] = t[i];
        }
    }
}
/// большинство проверок идут в неподвижном окне; подгрузку проверяет stream_tests (только в тестовой сборке)
#[no_mangle]
pub static mut FIXED_WORLD: bool = false;
unsafe fn stream_follow(g: *mut Game) {
    let w = &mut (*g).world as *mut World;
    if !(*w).stream || FIXED_WORLD {
        return;
    }
    let x = (*g).cam.pos[0];
    let z = (*g).cam.pos[2];
    let mut dcx = if x < MARGIN_X { -1 } else if x > SX as f32 - MARGIN_X { 1 } else { 0 };
    let mut dcz = if z < MARGIN_Z { -1 } else if z > SZ as f32 - MARGIN_Z { 1 } else { 0 };
    let cx = (*w).ox / CH;
    let cz = (*w).oz / CH;
    if cx + dcx < CHUNK_X0 || cx + dcx > CHUNK_X1 - SX as i32 / CH {
        dcx = 0;
    }
    if cz + dcz < CHUNK_Z0 || cz + dcz > CHUNK_Z1 - SZ as i32 / CH {
        dcz = 0;
    }
    if dcx == 0 && dcz == 0 {
        return;
    }
    if stream_shift(w, dcx, dcz) {
        game_shift(g, dcx * CH, dcz * CH);
    }
}

#[no_mangle]
pub unsafe extern "C" fn game_update(g: *mut Game, dt: f32) {
    let mut dt = dt;
    if dt > 0.05 { dt = 0.05; }
    if dt < 0.0 { dt = 0.0; }
    (*g).clock += dt;
    (*g).screen_time += dt;
    let scr = (*g).screen;
    if scr == SCR_MENU || scr == SCR_MAPS || (scr == SCR_SETTINGS && (*g).back_to == SCR_MENU) {
        // облёт городка на заднем плане
        (*g).orbit += dt * 0.055;
        let a = 0.5 + (*g).orbit;
        let tilt = 0.38f32;
        let mut cam: Camera = core::mem::zeroed();
        cam.pos = [192.0 - sinf(a) * 140.0, 62.0, 140.0 - cosf(a) * 140.0];
        cam.yaw = a - 0.2;
        cam.pitch = -tilt;
        (*g).cam = cam;
        world_step(&mut (*g).world, dt);
        (*g).world.nevent = 0;
        mood(g);
        return;
    }
    if scr != SCR_PLAY {
        mood(g);
        return;
    }
    let slow = if (*g).slow { 0.25f32 } else { 1.0 };
    (*g).cooldown -= dt;
    (*g).hit_mark -= dt;
    (*g).recoil = if (*g).recoil - dt * 4.0 > 0.0 { (*g).recoil - dt * 4.0 } else { 0.0 };
    (*g).raise = if (*g).tool == LAUNCHER { clampf((*g).raise + dt * 5.0, 0.0, 1.0) } else { 0.0 };
    (*g).shake = if (*g).shake - dt * 2.0 > 0.0 { (*g).shake - dt * 2.0 } else { 0.0 };
    if (*g).tool == HAMMER || (*g).tool == LAUNCHER {
        for i in 0..(*g).nheld as usize {
            if (*g).held[i].b == 1 {
                game_use_tool(g); // кнопка действия
                break;
            }
        }
    }
    if (*g).driving != 0 {
        drive_input(g);
        (*g).swimming = false;
    } else if (*g).piloting {
        drone_input(g);
    } else if (*g).hp > 0.0 {
        walk(g, dt);
    }
    hazards(g, dt);
    traffic_update(&mut (*g).world, (*g).cam.pos.as_ptr(), dt);
    tps_update(g, dt);
    grenades(g, dt * slow);
    let impact = world_step(&mut (*g).world, dt * slow);
    if impact > (*g).shake {
        (*g).shake = impact;
    }
    if (*g).world.uav_shot != 0 {
        (*g).shot_down += (*g).world.uav_shot;
        (*g).world.uav_shot = 0;
        say(g, s!("СОЛДАТЫ СБИЛИ ШАХЕД"));
        if (*g).shake < 0.5 {
            (*g).shake = 0.5;
        }
    }
    if (*g).world.bots_lost != 0 {
        (*g).soldiers_lost += (*g).world.bots_lost;
        (*g).world.bots_lost = 0;
        let mut buf = [0u8; 48];
        snprintf(buf.as_mut_ptr(), 48, s!("СОЛДАТ ПОГИБ, ОСТАЛОСЬ: %d"), bots_alive(&(*g).world));
        say(g, buf.as_ptr());
    }
    if (*g).world.uav_boom != 0 {
        (*g).world.uav_boom = 0;
        if (*g).shake < 0.9 {
            (*g).shake = 0.9;
        }
    }
    (*g).uav_eta = 0.0;
    (*g).uav_dist = 0.0;
    {
        let mut eta = 0.0f32;
        let mut dist = 0.0f32;
        let ui = uav_nearest(&(*g).world, (*g).cam.pos.as_ptr(), &mut dist, &mut eta);
        if ui >= 0 && (*g).uav_view {
            uav_cam_update(g, ui);
        } else if (*g).uav_view && ui < 0 {
            // связь потеряна: держим последний кадр с огнём и дымом
            (*g).uav_view_hold -= dt;
            if (*g).uav_view_hold <= 0.0 {
                (*g).uav_view = false;
            }
        }
        if ui >= 0 {
            (*g).uav_eta = eta + 0.01;
            (*g).uav_dist = dist;
            if (*g).uav_alert < 0.5 {
                (*g).uav_alert = 0.5; // тревога держится, пока он летит
            }
        }
    }
    stream_follow(g);
    fog_update(&mut (*g).world, dt);
    if (*g).driving != 0 {
        chase(g, dt);
    }
    drone_watch(g, dt);
    (*g).near_car = if (*g).driving != 0 { 0 } else { find_car(g) };
    events(g);
    mood(g);
    (*g).time_in += dt;
    (*g).percent_wait -= dt;
    if (*g).percent_wait <= 0.0 {
        // подсчёт идёт по всей карте, не каждый кадр
        (*g).percent_wait = 0.25;
        if (*g).world.stream {
            let high = count_high(&(*g).world);
            if !(*g).rebase && high < (*g).last_high {
                (*g).destroyed += ((*g).last_high - high) as i64;
            }
            (*g).rebase = false;
            (*g).last_high = high;
            (*g).percent = ((*g).destroyed / 1000) as i32;
        } else {
            (*g).percent = (demolished(&(*g).world) * 100.0) as i32;
        }
    }
    if (*g).level != 0 {
        if !(*g).won {
            (*g).time += dt;
            if (*g).percent >= (TARGET * 100.0) as i32 {
                (*g).won = true;
                (*g).win_time = 0.0;
                let sec = if (*g).time as i32 > 0 { (*g).time as i32 } else { 1 };
                let l = (*g).level as usize;
                if (*g).set.best[l] == 0 || sec < (*g).set.best[l] {
                    (*g).set.best[l] = sec;
                    game_save(g);
                }
                audio_play(S_WIN, 1.0, 0.0, 0.0, 0.4);
            }
        } else {
            (*g).win_time += dt;
        }
    }
}
const S_WIN: i32 = 14;

#[no_mangle]
pub unsafe extern "C" fn game_view(g: *mut Game, v: *mut View) {
    (*v).world = &(*g).world;
    (*v).cam = if (*g).uav_view { (*g).uav_cam } else { (*g).cam };
    (*v).figure = false;
    if (*g).tps && (*g).driving == 0 && !(*g).piloting && !(*g).uav_view {
        let mut p = [0.0f32; 3];
        tps_cam_pos(g, &mut p);
        (*v).cam.pos = p;
        if (*g).tp_dist > 3.5 {
            let s = sinf((*g).cam.yaw);
            let c = cosf((*g).cam.yaw);
            (*v).figure = true;
            (*v).fig_pos = [(*g).cam.pos[0], (*g).cam.pos[1] - EYE, (*g).cam.pos[2]];
            (*v).fig_side = [c, 0.0, -s];
            (*v).fig_ahead = [s, 0.0, c];
            (*v).fig_swing = if (*g).on_ground { sinf((*g).walk_phase) * (*g).walk_amp * 0.85 } else { 0.55 };
        }
    }
    (*v).under = crate::water::water_at(&(*g).world, (*v).cam.pos.as_ptr());
    if !(*v).cam.full && !(*g).uav_view {
        // в кувырках камера задана целиком, трясти нечем
        (*v).cam.yaw += (*g).shake * 0.02 * sinf((*g).clock * 71.0);
        (*v).cam.pitch += (*g).shake * 0.02 * cosf((*g).clock * 93.0);
    }
    (*v).analog = if (*g).uav_view { 1.0 } else if (*g).piloting { if (*g).world.drone.mode == DM_ACRO { 1.0 } else { 0.45 } } else { 0.0 };
    (*v).noise = if (*g).uav_view {
        if (*g).uav_eta > 0.0 { 0.12 + 0.25 * clampf(1.0 - (*g).uav_eta / 2.5, 0.0, 1.0) } else { 0.95 }
    } else if (*g).piloting { (*g).noise_now } else { 0.0 };
    (*v).rays = (*g).set.rays != 0;
    (*v).quality = (*g).set.quality;
    let scr = (*g).screen;
    (*v).blur = scr == SCR_PAUSE || (scr == SCR_SETTINGS && (*g).back_to == SCR_PAUSE) || scr == SCR_MAPS || (scr == SCR_SETTINGS && (*g).back_to == SCR_MENU);
    (*v).ngrenades = (*g).nflying;
    for i in 0..(*g).nflying as usize {
        (*v).grenade[i] = (*g).flying[i].pos;
        (*v).rocket[i] = (*g).flying[i].rocket;
    }
}
#[no_mangle]
pub unsafe extern "C" fn game_touch(g: *mut Game, t: Touch) {
    crate::screens::screens_touch(g, t);
}
#[no_mangle]
pub unsafe extern "C" fn game_hud(g: *mut Game, buf: *mut u32, w: i32, h: i32) {
    (*g).w = w;
    (*g).h = h;
    crate::screens::screens_draw(g, buf, w, h);
}
#[no_mangle]
pub unsafe extern "C" fn game_draw(g: *mut Game, buf: *mut u32, w: i32, h: i32, threads: i32) {
    let mut v: View = core::mem::zeroed();
    game_view(g, &mut v);
    let cam = v.cam;
    crate::render::render(&(*g).world, &cam, w, h, buf, (*g).frame as *mut _, threads, v.rays);
    for i in 0..(*g).nflying as usize {
        let mut c = [50.0f32, 70.0, 40.0];
        if (*g).flying[i].rocket {
            c = [255.0, 170.0, 60.0];
        }
        crate::render::render_point(&cam, w, h, buf, (*g).frame as *const _, (*g).flying[i].pos.as_ptr(), 1.2, c.as_ptr());
    }
}
#[no_mangle]
pub unsafe extern "C" fn game_takes_back(g: *const Game) -> bool {
    (*g).screen != SCR_MENU
}

// проверки на компьютере пользуются этими двумя
#[no_mangle]
pub unsafe extern "C" fn game_blocked(g: *const Game, p: *const f32) -> bool {
    blocked(g, &*(p as *const [f32; 3]))
}
#[no_mangle]
pub unsafe extern "C" fn game_ring_free(w: *const World, c: *const f32, n: *const f32) -> bool {
    ring_free(w, &*(c as *const [f32; 3]), &*(n as *const [f32; 3]))
}
