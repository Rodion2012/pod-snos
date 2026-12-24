//! Дрон: квадрокоптер из кубиков с тремя режимами полёта, возвратом домой, батареей и связью.
//! Здесь же дроны-камикадзе (UAV) и солдаты ПВО (бывший drone.c).
use crate::ffi::*;
use crate::render::cast_ray;
use crate::phys::{body_free, body_move, body_set_voxels, body_spawn, emit};
use crate::types::*;
use crate::world::{after_damage, blast, break_voxel, puff, rng_f, rng_next, spawn_debris};
use core::ptr::null_mut;

#[inline(always)] fn fabs(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7fff_ffff) }
#[inline(always)] fn d_min(a: f32, b: f32) -> f32 { if a < b { a } else { b } }
#[inline(always)] fn d_max(a: f32, b: f32) -> f32 { if a > b { a } else { b } }
#[inline(always)] unsafe fn d_tan(x: f32) -> f32 { sinf(x) / cosf(x) }
#[inline(always)] unsafe fn d_acos(c: f32) -> f32 { atan2f(sqrtf(d_max(0.0, 1.0 - c * c)), c) }
#[inline(always)] unsafe fn d_asin(x: f32) -> f32 { atan2f(x, sqrtf(d_max(0.0, 1.0 - x * x))) }

const GRAV: f32 = 32.0; // как в phys
const TMAX_G: f32 = 2.8; // тяга в «же» при полном заряде
const DRONE_W: usize = 5;
const DRONE_H: usize = 2;
const DRONE_D: usize = 5;
const DRONE_RANGE: f32 = 260.0;
const DM_STAB: u8 = 1;
const DM_ACRO: u8 = 2;
const DM_MODES: usize = 3;
const DR_CRASH: i32 = 1;
const DR_WATER: i32 = 2;
const DR_BLAST: i32 = 3;
const DR_SHOT: i32 = 4;
const DR_SELF: i32 = 5;
const BS_PATROL: u8 = 0;
const BS_POST: u8 = 1;
const BS_ENGAGE: u8 = 2;
const BS_COVER: u8 = 3;
const UAV_SPEED: f32 = 62.0;

#[inline(always)] fn dot(a: &[f32], b: &[f32]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
#[inline(always)]
fn cross(a: &[f32], b: &[f32], o: &mut [f32; 3]) {
    o[0] = a[1] * b[2] - a[2] * b[1];
    o[1] = a[2] * b[0] - a[0] * b[2];
    o[2] = a[0] * b[1] - a[1] * b[0];
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = clampf((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline(always)]
unsafe fn get_voxel(w: *const World, x: i32, y: i32, z: i32) -> u8 {
    if inside(x, y, z) { (*w).v[idx(x, y, z)] } else { AIR }
}

/// Профиль чувствительности: 0 мягко, 1 средне (по умолчанию), 2 резко; в Drone хранится со сдвигом, чтобы нулевая память давала «средне».
#[no_mangle]
pub unsafe extern "C" fn drone_rates(d: *const Drone) -> i32 {
    let r = (*d).rates;
    if r != 0 { (r - 1) % 3 } else { 1 }
}
#[no_mangle]
pub unsafe extern "C" fn drone_rates_name(d: *const Drone) -> *const u8 {
    const N: [&str; 3] = ["МЯГКО\0", "СРЕДНЕ\0", "РЕЗКО\0"];
    N[drone_rates(d) as usize].as_ptr()
}
#[no_mangle]
pub extern "C" fn drone_mode_name(mode: i32) -> *const u8 {
    const N: [&str; DM_MODES] = ["АВТО\0", "СТАБ\0", "FPV\0"];
    N[mode as usize % DM_MODES].as_ptr()
}
const TILT_DEG: [i32; 6] = [-45, -20, 0, 15, 30, 45];
#[no_mangle]
pub extern "C" fn drone_tilt_deg(index: i32) -> i32 { TILT_DEG[index as usize % 6] }

/// Крестовина 5×5: лучи по осям, лопасти на концах, нос — красный (вперёд это -z).
fn model(out: &mut [u8; DRONE_D * DRONE_H * DRONE_W]) {
    *out = [AIR; DRONE_D * DRONE_H * DRONE_W];
    let mut m = |x: usize, y: usize, z: usize, v: u8| out[x + y * DRONE_W + z * DRONE_W * DRONE_H] = v;
    for i in 0..5 {
        m(i, 0, 2, BLACK);
        m(2, 0, i, BLACK);
    }
    m(2, 0, 2, METAL);
    m(2, 1, 2, YELLOW);
    m(0, 1, 2, WHITE);
    m(4, 1, 2, WHITE);
    m(2, 1, 4, WHITE);
    m(2, 1, 0, RED);
}

unsafe fn body_of(w: *mut World) -> *mut Body {
    let d = &mut (*w).drone;
    if !d.on {
        return null_mut();
    }
    let b = &mut (*w).body[d.body as usize] as *mut Body;
    if !(*b).used || !(*b).drone {
        d.on = false;
        d.armed = false;
        d.controlled = false;
        return null_mut();
    }
    b
}

#[no_mangle]
pub unsafe extern "C" fn drone_center(w: *const World, out: *mut f32) -> bool {
    let b = body_of(w as *mut World);
    if b.is_null() {
        return false;
    }
    for k in 0..3 {
        *out.add(k) = (*b).pos[k];
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn drone_free(w: *const World, pos: *const f32) -> bool {
    let p = core::slice::from_raw_parts(pos, 3);
    for z in floorf(p[2] - 3.0) as i32..=floorf(p[2] + 3.0) as i32 {
        for y in floorf(p[1] - 0.9) as i32..=floorf(p[1] + 1.4) as i32 {
            for x in floorf(p[0] - 3.0) as i32..=floorf(p[0] + 3.0) as i32 {
                if !inside(x, y, z) || (*w).v[idx(x, y, z)] != AIR {
                    return false;
                }
            }
        }
    }
    true
}

static mut DRONE_VOX: [u8; DRONE_W * DRONE_H * DRONE_D] = [0; DRONE_W * DRONE_H * DRONE_D];

#[no_mangle]
pub unsafe extern "C" fn drone_spawn(w: *mut World, pos: *const f32, yaw: f32) -> bool {
    let pos = [*pos, *pos.add(1), *pos.add(2)];
    let d = &mut (*w).drone as *mut Drone;
    if (*d).on && (*d).body >= 0 && ((*d).body as usize) < MAX_BODIES && (*w).body[(*d).body as usize].used && (*w).body[(*d).body as usize].drone {
        body_free(w, (*d).body);
    }
    model(&mut DRONE_VOX);
    let a = yaw + 3.14159265;
    let q = [0.0, sinf(a * 0.5), 0.0, cosf(a * 0.5)];
    let origin = [pos[0] - 2.5, pos[1] - 1.0, pos[2] - 2.5];
    let i = body_spawn(w, DRONE_VOX.as_ptr(), DRONE_W as i32, DRONE_H as i32, DRONE_D as i32, origin.as_ptr(), q.as_ptr(), 0);
    (*w).body[i as usize].drone = true;
    body_move(w, i, pos.as_ptr(), q.as_ptr());
    let mode = (*d).mode;
    let tilt = (*d).tilt;
    let rates = (*d).rates;
    core::ptr::write_bytes(d as *mut u8, 0, core::mem::size_of::<Drone>());
    (*d).rates = rates;
    (*d).on = true;
    (*d).body = i;
    (*d).hp = 100.0;
    (*d).battery = 1.0;
    (*d).signal = 1.0;
    (*d).mode = mode;
    (*d).tilt = if tilt != 0 { tilt } else { 2 };
    (*d).heading = yaw;
    (*d).home = pos;
    true
}

#[no_mangle]
pub unsafe extern "C" fn drone_arm(w: *mut World, on: bool) {
    let d = &mut (*w).drone as *mut Drone;
    let b = body_of(w);
    if b.is_null() {
        return;
    }
    (*d).armed = on;
    (*d).holding = false;
    (*d).holding_y = false;
    (*d).idle = 0.0;
    (*d).landed = false;
    (*d).thrust = 0.0;
    if on {
        (*b).asleep = false;
        (*b).still = 0.0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn drone_self_destruct(w: *mut World) -> bool {
    let d = &(*w).drone;
    if !d.on || !d.armed || body_of(w).is_null() {
        return false;
    }
    destroy(w, DR_SELF);
    true
}

#[no_mangle]
pub unsafe extern "C" fn drone_return(w: *mut World, on: bool, forced: bool) {
    let d = &mut (*w).drone;
    let b = body_of(w);
    if b.is_null() || !d.armed {
        return;
    }
    if !on {
        if d.forced {
            return;
        }
        d.rth = false;
        d.holding = false;
        d.holding_y = false;
        return;
    }
    if d.rth {
        d.forced |= forced;
        return;
    }
    d.rth = true;
    d.forced = forced;
    d.phase = 0;
    d.rth_alt = 0.0; // пересчитается в update
}

#[no_mangle]
pub unsafe extern "C" fn drone_attitude(w: *const World, roll: *mut f32, pitch: *mut f32) {
    *roll = 0.0;
    *pitch = 0.0;
    let b = body_of(w as *mut World);
    if b.is_null() {
        return;
    }
    *pitch = d_asin(clampf(-(*b).rot[5], -1.0, 1.0));
    *roll = d_asin(clampf(-(*b).rot[3], -1.0, 1.0));
}

/// Камера на носу: в акро жёстко привязана к корпусу, в остальных режимах стабилизирована по горизонту.
#[no_mangle]
pub unsafe extern "C" fn drone_camera(w: *const World, cam: *mut Camera) {
    let d = &(*w).drone;
    let b = body_of(w as *mut World);
    if b.is_null() {
        return;
    }
    let b = &*b;
    let cam = &mut *cam;
    let a = TILT_DEG[d.tilt as usize % 6] as f32 * 0.0174533;
    let up = [b.rot[1], b.rot[4], b.rot[7]];
    let fwd = [-b.rot[2], -b.rot[5], -b.rot[8]];
    let right = [b.rot[0], b.rot[3], b.rot[6]];
    if d.mode == DM_ACRO && d.controlled {
        cam.full = true;
        for k in 0..3 {
            cam.f[k] = fwd[k] * cosf(a) + up[k] * sinf(a);
            cam.u[k] = up[k] * cosf(a) - fwd[k] * sinf(a);
            cam.r[k] = right[k];
            cam.pos[k] = b.pos[k] + fwd[k] * 3.2 + up[k] * 0.9;
        }
        return;
    }
    cam.full = false;
    let pitch = d_asin(clampf(fwd[1], -1.0, 1.0));
    let roll = d_asin(clampf(right[1], -1.0, 1.0));
    cam.yaw = d.heading;
    cam.pitch = clampf(a + pitch * 0.3, -1.4, 1.4);
    cam.roll = roll * 0.3;
    let h = [sinf(d.heading), 0.0, cosf(d.heading)];
    for k in 0..3 {
        cam.pos[k] = b.pos[k] + h[k] * 3.2;
    }
    cam.pos[1] = b.pos[1] + 0.9;
}

// ---------- полёт ----------
unsafe fn top_at(w: *const World, x: i32, z: i32) -> i32 {
    if x < 0 || z < 0 || x >= SX as i32 || z >= SZ as i32 {
        return GROUND;
    }
    let mut y = if ((*w).top as usize) < SY { (*w).top } else { SY as i32 - 1 };
    while y >= GROUND {
        if (*w).v[idx(x, y, z)] != AIR {
            return y + 1;
        }
        y -= 1;
    }
    GROUND
}
/// Какой высоты стоит самое высокое по пути домой.
unsafe fn safe_altitude(w: *const World, from: &[f32; 3], to: &[f32; 3]) -> f32 {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    let len = sqrtf(dx * dx + dz * dz);
    let n = 2 + (len / 3.0) as i32;
    let mut best = GROUND;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let mut ox = -2;
        while ox <= 2 {
            let mut oz = -2;
            while oz <= 2 {
                let h = top_at(w, (from[0] + dx * t) as i32 + ox, (from[2] + dz * t) as i32 + oz);
                if h > best {
                    best = h;
                }
                oz += 2;
            }
            ox += 2;
        }
    }
    clampf(best as f32 + 7.0, 12.0, 58.0)
}

/// Автопилот: скорость по горизонтали, вертикальная скорость, скорость рыскания.
unsafe fn autopilot(w: *const World, d: &mut Drone, b: &Body, vdes: &mut [f32; 2], vz: &mut f32, yaw_rate: &mut f32) {
    let dx = d.home[0] - b.pos[0];
    let dz = d.home[2] - b.pos[2];
    let dist = sqrtf(dx * dx + dz * dz);
    vdes[0] = 0.0;
    vdes[1] = 0.0;
    *vz = 0.0;
    *yaw_rate = 0.0;
    if d.unstick > 0.0 {
        // отходим от препятствия, продолжая лезть вверх
        vdes[0] = d.esc[0] * 8.0;
        vdes[1] = d.esc[1] * 8.0;
        *vz = if d.unstick > 1.0 { -4.0 } else if d.phase == 2 { 3.0 } else { 6.0 }; // сначала вниз и в сторону, потом вверх
        return;
    }
    if d.phase == 0 {
        *vz = clampf(1.5 * (d.rth_alt - b.pos[1]), 1.0, 11.0);
    } else if d.phase == 1 {
        let speed = clampf(3.0 + dist * 0.9, 0.0, 24.0);
        if dist > 0.01 {
            vdes[0] = dx / dist * speed;
            vdes[1] = dz / dist * speed;
        }
        *vz = clampf(2.5 * (d.rth_alt - b.pos[1]), -6.0, 9.0);
        // впереди стена — сначала вверх
        let mut dir = [vdes[0], 0.0, vdes[1]];
        let len = sqrtf(dir[0] * dir[0] + dir[2] * dir[2]);
        if len > 1.0 {
            for k in 0..3 {
                dir[k] /= len;
            }
            let h = cast_ray(w, core::ptr::null(), b.pos.as_ptr(), dir.as_ptr(), 16.0, true);
            if h.ok {
                *vz = 10.0;
                vdes[0] *= 0.25;
                vdes[1] *= 0.25;
            }
        }
        let want = atan2f(dx, dz);
        let mut turn = want - d.heading;
        turn -= 6.2831853 * floorf(turn / 6.2831853 + 0.5);
        *yaw_rate = clampf(turn * 2.0, -2.2, 2.2);
    } else {
        let k = 1.6;
        vdes[0] = clampf(dx * k, -7.0, 7.0);
        vdes[1] = clampf(dz * k, -7.0, 7.0);
        let ground = top_at(w, b.pos[0] as i32, b.pos[2] as i32) as f32;
        let high = b.pos[1] - 1.0 - ground;
        *vz = -clampf(1.8 + high * 0.7, 1.8, 9.0) * (if dist < 6.0 { 1.0 } else { 0.3 });
    }
}

#[no_mangle]
pub unsafe extern "C" fn drone_forces(wp: *mut World, dt: f32) {
    let d = &mut (*wp).drone as *mut Drone;
    let b = body_of(wp);
    if b.is_null() || !(*d).armed {
        return;
    }
    let d = &mut *d;
    let b = &mut *b;
    b.asleep = false;
    b.still = 0.0;
    let up = [b.rot[1], b.rot[4], b.rot[7]];
    let fwd = [-b.rot[2], -b.rot[5], -b.rot[8]];
    let right = [b.rot[0], b.rot[3], b.rot[6]];
    let horizontal = sqrtf(fwd[0] * fwd[0] + fwd[2] * fwd[2]);
    if horizontal > 0.4 {
        d.heading = atan2f(fwd[0], fwd[2]);
    }
    let speed = sqrtf(dot(&b.vel, &b.vel));
    let drag = 0.55 + 0.011 * speed;
    if d.hp <= 0.0 || d.battery <= 0.0 {
        return; // моторы молчат
    }
    let sag = if d.battery > 0.08 { 1.0 } else { d.battery / 0.08 };
    let tmax = GRAV * TMAX_G * sag;
    let acro = d.mode == DM_ACRO && d.controlled && !d.rth;
    let manual = d.controlled && !d.rth;
    let pitch = if manual { d.pitch } else { 0.0 };
    let roll = if manual { d.roll } else { 0.0 };
    let yaw = if manual { d.yaw } else { 0.0 };
    let thr = if manual { d.thr } else { 0.0 };
    let mut wdes = [0.0f32; 3];
    let mut t: f32;
    if acro {
        const RATE: [f32; 3] = [6.0, 8.5, 12.0];
        const YAWR: [f32; 3] = [3.6, 5.0, 7.0];
        let ri = drone_rates(d) as usize;
        let (rr, ry) = (RATE[ri], YAWR[ri]);
        for k in 0..3 {
            wdes[k] = right[k] * pitch * rr - fwd[k] * roll * rr + up[k] * yaw * ry;
        }
        t = if thr >= 0.0 { GRAV * (1.0 + 1.7 * thr) } else { GRAV * (1.0 + thr) };
    } else {
        let hf = [sinf(d.heading), cosf(d.heading)];
        let hr = [cosf(d.heading), -sinf(d.heading)];
        let mut vdes = [0.0f32; 2];
        let mut vz = 0.0f32;
        let mut rate = yaw * (if d.mode == DM_STAB { 2.8 } else { 2.4 });
        let mut want = [0.0f32; 3];
        let stab = d.mode == DM_STAB && manual;
        let sticks_h = fabs(pitch) + fabs(roll) > 0.04;
        let sticks_v = fabs(thr) > 0.04;
        if d.rth {
            autopilot(wp, d, b, &mut vdes, &mut vz, &mut rate);
        } else {
            if !sticks_v {
                // высота держится сама
                if !d.holding_y && fabs(b.vel[1]) < 1.5 {
                    d.holding_y = true;
                    d.hold[1] = b.pos[1];
                }
                vz = if d.holding_y { clampf(3.0 * (d.hold[1] - b.pos[1]), -6.0, 6.0) } else { 0.0 };
            } else {
                d.holding_y = false;
                vz = if thr > 0.0 { thr * (if stab { 14.0 } else { 12.0 }) } else { thr * (if stab { 12.0 } else { 10.0 }) };
            }
            if !stab {
                if sticks_h {
                    d.holding = false;
                    vdes[0] = 26.0 * (pitch * hf[0] + roll * hr[0]);
                    vdes[1] = 26.0 * (pitch * hf[1] + roll * hr[1]);
                } else {
                    let hs = sqrtf(b.vel[0] * b.vel[0] + b.vel[2] * b.vel[2]);
                    if !d.holding && hs < 2.0 {
                        d.holding = true;
                        d.hold[0] = b.pos[0];
                        d.hold[2] = b.pos[2];
                    }
                    if d.holding {
                        vdes[0] = clampf(1.8 * (d.hold[0] - b.pos[0]), -8.0, 8.0);
                        vdes[1] = clampf(1.8 * (d.hold[2] - b.pos[2]), -8.0, 8.0);
                    }
                }
            }
        }
        let av = clampf(4.5 * (vz - b.vel[1]), -GRAV * 0.9, GRAV * 1.6);
        if stab {
            let tm = 0.87;
            want[0] = hf[0] * d_tan(pitch * tm) + hr[0] * d_tan(roll * tm);
            want[1] = 1.0;
            want[2] = hf[1] * d_tan(pitch * tm) + hr[1] * d_tan(roll * tm);
            t = (GRAV + av + drag * b.vel[1]) / d_max(up[1], 0.35);
        } else {
            let mut ah = [2.2 * (vdes[0] - b.vel[0]) + drag * b.vel[0], 2.2 * (vdes[1] - b.vel[2]) + drag * b.vel[2]];
            let len = sqrtf(ah[0] * ah[0] + ah[1] * ah[1]);
            let cap = GRAV * 0.84;
            if len > cap {
                ah[0] *= cap / len;
                ah[1] *= cap / len;
            }
            want[0] = ah[0];
            want[1] = GRAV + av + drag * b.vel[1];
            want[2] = ah[1];
            if want[1] < 4.0 {
                want[1] = 4.0;
            }
            t = want[1] / d_max(up[1], 0.35);
        }
        let wl = sqrtf(dot(&want, &want));
        for k in 0..3 {
            want[k] /= wl;
        }
        let mut axis = [0.0f32; 3];
        let c = clampf(dot(&up, &want), -1.0, 1.0);
        let angle = d_acos(c);
        cross(&up, &want, &mut axis);
        let al = sqrtf(dot(&axis, &axis));
        if al > 1e-4 {
            let rate_tilt = d_min(angle * 11.0, 9.0);
            for k in 0..3 {
                wdes[k] = axis[k] / al * rate_tilt;
            }
        } else if c < 0.0 {
            // вверх ногами: переворачиваем вокруг продольной оси
            for k in 0..3 {
                wdes[k] = fwd[k] * 6.0;
            }
        }
        wdes[1] += rate;
    }
    if d.flip > 0.0 {
        // «черепаха»: моторы тянут крыло вверх, дрон перекатывается через него на колёса
        d.flip -= dt;
        if up[1] > 0.55 {
            d.flip = 0.0;
        }
        for k in 0..3 {
            wdes[k] = fwd[k] * 8.5 * d.flip_dir;
        }
        t = if up[1] > 0.0 { GRAV * 1.15 } else { 0.0 };
    }
    t = clampf(t, 0.0, tmax);
    let mut dw = [0.0f32; 3];
    for k in 0..3 {
        dw[k] = wdes[k] - b.ang[k];
    }
    let mag = sqrtf(dot(&dw, &dw));
    let amax = (if acro { 150.0 } else { 90.0 }) * dt;
    if mag > amax {
        for k in 0..3 {
            dw[k] *= amax / mag;
        }
    }
    for k in 0..3 {
        b.ang[k] += dw[k];
        b.vel[k] += up[k] * t * dt;
    }
    let keep = expf(-drag * dt);
    for k in 0..3 {
        b.vel[k] *= keep;
    }
    // границы карты и потолок
    if b.pos[0] < 4.0 { b.vel[0] = d_max(b.vel[0], 0.0); }
    if b.pos[0] > SX as f32 - 4.0 { b.vel[0] = d_min(b.vel[0], 0.0); }
    if b.pos[2] < 4.0 { b.vel[2] = d_max(b.vel[2], 0.0); }
    if b.pos[2] > SZ as f32 - 4.0 { b.vel[2] = d_min(b.vel[2], 0.0); }
    if b.pos[1] > SY as f32 - 4.0 { b.vel[1] = d_min(b.vel[1], 0.0); }
    d.thrust += (t / (GRAV * TMAX_G) - d.thrust) * clampf(dt * 12.0, 0.0, 1.0);
}

// ---------- повреждения ----------
#[no_mangle]
pub unsafe extern "C" fn drone_hit(w: *mut World, atp: *const f32, speed: f32) {
    let at = [*atp, *atp.add(1), *atp.add(2)];
    let d = &mut (*w).drone as *mut Drone;
    if !(*d).on || (*d).age < 0.3 || speed < 8.0 {
        return;
    }
    let before = (*d).hp;
    (*d).hp -= (speed - 8.0) * 3.4;
    if speed > 11.0 {
        // окно пробивается
        let (cx, cy, cz) = (floorf(at[0]) as i32, floorf(at[1]) as i32, floorf(at[2]) as i32);
        for z in cz - 1..=cz + 1 {
            for y in cy - 1..=cy + 1 {
                for x in cx - 1..=cx + 1 {
                    if !inside(x, y, z) {
                        continue;
                    }
                    let m = (*w).v[idx(x, y, z)];
                    if m == GLASS || m == LAMPGLASS {
                        break_voxel(w, idx(x, y, z) as i32);
                        (*w).dirty = true;
                        (*d).hp += 2.0;
                    }
                }
            }
        }
    }
    if before - (*d).hp > 1.0 {
        let from = [at[0], at[1] - 1.0, at[2]];
        spawn_debris(w, at.as_ptr(), METAL, from.as_ptr(), 1.2);
        if (*d).hp <= 0.0 {
            (*d).reason = DR_CRASH;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn drone_blast(w: *mut World, c: *const f32, r: f32) {
    let d = &mut (*w).drone as *mut Drone;
    let b = body_of(w);
    if b.is_null() {
        return;
    }
    let mut dist = 0.0f32;
    for k in 0..3 {
        dist += ((*b).pos[k] - *c.add(k)) * ((*b).pos[k] - *c.add(k));
    }
    dist = sqrtf(dist);
    let reach = r * 1.5 + 2.0;
    if dist > reach {
        return;
    }
    (*d).hp -= 140.0 * (1.0 - dist / reach);
    if (*d).hp <= 0.0 {
        (*d).reason = DR_BLAST;
    }
}

unsafe fn destroy(w: *mut World, reason: i32) {
    let d = &mut (*w).drone as *mut Drone;
    let b = body_of(w);
    if b.is_null() {
        return;
    }
    let bb = &*b;
    for z in 0..bb.d {
        for y in 0..bb.h {
            for x in 0..bb.w {
                let m = *bb.vox.add((x + y * bb.w + z * bb.w * bb.h) as usize);
                if m == AIR {
                    continue;
                }
                let l = [x as f32 + 0.5 - bb.com[0], y as f32 + 0.5 - bb.com[1], z as f32 + 0.5 - bb.com[2]];
                let mut p = [0.0f32; 3];
                let mut at = [0.0f32; 3];
                for r in 0..3 {
                    p[r] = bb.rot[r * 3] * l[0] + bb.rot[r * 3 + 1] * l[1] + bb.rot[r * 3 + 2] * l[2];
                }
                for k in 0..3 {
                    at[k] = bb.pos[k] + p[k];
                }
                let from = [bb.pos[0] - bb.vel[0] * 0.1, bb.pos[1] - 0.5, bb.pos[2] - bb.vel[2] * 0.1];
                let pw = 1.6 + (rng_next(w) % 100) as f32 * 0.02;
                spawn_debris(w, at.as_ptr(), m, from.as_ptr(), pw);
            }
        }
    }
    let pos = bb.pos;
    emit(w, EV_IMPACT as i32, pos.as_ptr(), 0.9, METAL);
    puff(w, pos.as_ptr(), 2.0, 0.9, true);
    puff(w, pos.as_ptr(), 3.0, 1.2, false);
    body_free(w, (*d).body);
    (*d).on = false;
    (*d).armed = false;
    (*d).controlled = false;
    (*d).rth = false;
    (*d).broke = true;
    (*d).reason = reason;
}

// ---------- раз в кадр ----------
#[no_mangle]
pub unsafe extern "C" fn drone_update(w: *mut World, dt: f32) {
    let d = &mut (*w).drone as *mut Drone;
    let b = body_of(w);
    if b.is_null() {
        return;
    }
    let d = &mut *d;
    d.age += dt;
    if d.hp <= 0.0 {
        destroy(w, if d.reason != 0 { d.reason } else { DR_CRASH });
        return;
    }
    if (*b).wet > 0.3 && d.armed {
        destroy(w, DR_WATER);
        return;
    }
    if (*b).wet > 0.6 {
        destroy(w, DR_WATER);
        return;
    }
    if !d.armed {
        return;
    }
    let speed = sqrtf(dot(&(*b).vel, &(*b).vel));
    // батарея: висение тянет меньше, чем рывки
    let resting = (*b).contacts != 0 && speed < 1.0 && d.thrust < 0.25;
    d.battery -= dt * (if resting { 0.0012 } else { 0.0035 + 0.0035 * clampf(d.thrust, 0.0, 1.0) });
    if d.battery < 0.0 {
        d.battery = 0.0;
    }
    // связь: расстояние и стены между пилотом и дроном
    d.check -= dt;
    if d.check <= 0.0 {
        d.check = 0.15;
        let mut dir = [(*b).pos[0] - d.pilot[0], (*b).pos[1] - d.pilot[1], (*b).pos[2] - d.pilot[2]];
        let dist = sqrtf(dot(&dir, &dir));
        let mut target = 1.0 - smooth(DRONE_RANGE * 0.5, DRONE_RANGE, dist);
        if dist > 3.0 {
            for k in 0..3 {
                dir[k] /= dist;
            }
            let h = cast_ray(w, core::ptr::null(), d.pilot.as_ptr(), dir.as_ptr(), dist - 2.0, true);
            if h.ok {
                target *= 0.55;
            }
        }
        d.signal += (target - d.signal) * 0.4;
    }
    if d.signal < 0.08 {
        d.low_signal += dt;
    } else {
        d.low_signal = 0.0;
    }
    if d.controlled && !d.rth {
        if d.battery < 0.17 && d.battery > 0.0 {
            d.failsafe = 1;
            drone_return(w, true, true);
        } else if d.low_signal > 1.5 {
            d.failsafe = 2;
            drone_return(w, true, true);
        }
    }
    if !d.controlled && !d.rth && d.battery < 0.17 && d.battery > 0.0 {
        d.failsafe = 1;
        drone_return(w, true, true);
    }
    // ручное управление отменяет добровольный возврат
    if d.rth && !d.forced && d.controlled && (fabs(d.pitch) > 0.5 || fabs(d.roll) > 0.5) {
        drone_return(w, false, false);
    }
    if d.rth {
        d.check = if d.check < 0.15 { d.check } else { 0.15 };
        d.unstick -= dt;
        if d.phase < 2 && speed < 1.0 && d.thrust > 0.5 {
            d.idle += dt;
        } else if d.phase == 2 && speed < 0.6 && d.thrust > 0.55 && (*b).contacts == 0 {
            d.idle += dt;
        } else {
            d.idle = 0.0;
        }
        if speed > 3.0 {
            d.esc_n = 0;
        }
        if d.idle > 0.7 && d.unstick <= 0.0 {
            // упёрлись: выбираем самую свободную сторону, лучше в сторону дома
            d.idle = 0.0;
            d.unstick = 1.6;
            let tx = d.home[0] - (*b).pos[0];
            let tz = d.home[2] - (*b).pos[2];
            let tl = sqrtf(tx * tx + tz * tz) + 0.01;
            let mut best = -1.0f32;
            for a in 0..8 {
                let dir = [sinf(a as f32 * 0.7854), 0.0, cosf(a as f32 * 0.7854)];
                let h = cast_ray(w, core::ptr::null(), (*b).pos.as_ptr(), dir.as_ptr(), 7.0, true);
                let room = (if h.ok { h.t } else { 7.0 }) + 1.2 * (dir[0] * tx + dir[2] * tz) / tl;
                if room > best {
                    best = room;
                    d.esc_i = a;
                }
            }
            // зацепились крылом за что-то, чего луч из центра не видит: каждую следующую попытку меняем сторону
            if d.esc_n >= 5 {
                d.forced = false;
                d.jam = true;
                d.esc_n = 0; // не выбраться самому: отдаём управление
            }
            let was = d.esc_n;
            d.esc_n += 1;
            if was > 0 {
                d.esc_i = (d.esc_i + 3 * d.esc_n) & 7;
            }
            d.esc[0] = sinf(d.esc_i as f32 * 0.7854);
            d.esc[1] = cosf(d.esc_i as f32 * 0.7854);
        }
        let dx = d.home[0] - (*b).pos[0];
        let dz = d.home[2] - (*b).pos[2];
        let dist = sqrtf(dx * dx + dz * dz);
        if d.phase < 2 {
            let alt = safe_altitude(w, &(*b).pos, &d.home);
            d.rth_alt = if d.phase == 0 && d.rth_alt > alt { d.rth_alt } else { alt };
            if (*b).pos[1] < (GROUND + 6) as f32 && dist < 6.0 {
                d.rth_alt = (*b).pos[1] + 1.0; // уже дома, просто садимся
            }
        }
        if d.phase == 0 && ((*b).pos[1] > d.rth_alt - 1.5 || dist < 6.0) {
            d.phase = if dist < 6.0 { 2 } else { 1 };
        }
        if d.phase == 1 && dist < 2.5 {
            d.phase = 2;
        }
        if d.phase == 2 && (*b).contacts != 0 && speed < 2.5 {
            d.still += dt;
        } else {
            d.still = 0.0;
        }
        if d.phase == 2 && d.still > 0.4 {
            d.rth = false;
            d.forced = false;
            d.landed = true;
            drone_arm(w, false);
            d.landed = true;
            return;
        }
    }
    // лопасти поднимают пыль у земли
    d.dust -= dt;
    if d.dust <= 0.0 && d.thrust > 0.2 && ((*w).nsmoke as usize) < MAX_SMOKE - 30 {
        let gx = (*b).pos[0] as i32;
        let gz = (*b).pos[2] as i32;
        let ground = top_at(w, gx, gz);
        if (*b).pos[1] - (ground as f32) < 5.0 && (*b).pos[1] > ground as f32 {
            d.dust = 0.16;
            let at = [(*b).pos[0], ground as f32 + 0.3, (*b).pos[2]];
            puff(w, at.as_ptr(), 2.4, 0.55, false);
        }
    }
}

/// Лежит вверх ногами на земле и не может взлететь сам.
#[no_mangle]
pub unsafe extern "C" fn drone_upside_down(w: *const World) -> bool {
    let d = &(*w).drone;
    let b = body_of(w as *mut World);
    if !d.on || !d.armed || b.is_null() || d.hp <= 0.0 || d.battery <= 0.0 {
        return false;
    }
    let speed = sqrtf(dot(&(*b).vel, &(*b).vel));
    (*b).rot[4] < 0.2 && (*b).contacts != 0 && speed < 2.5
}

/// Режим «черепаха»: моторы на миг крутятся в обратную сторону и дрон переворачивается через крыло.
#[no_mangle]
pub unsafe extern "C" fn drone_flip(w: *mut World) {
    let b = body_of(w);
    if b.is_null() || !drone_upside_down(w) {
        return;
    }
    // вращаем вокруг продольной оси в сторону, куда он лежит ниже
    let d = &mut (*w).drone;
    d.flip = 0.9;
    d.flip_dir = if (*b).rot[3] >= 0.0 { -1.0 } else { 1.0 };
    (*b).vel[1] += 4.0;
    (*b).asleep = false;
    (*b).still = 0.0;
}

// ---------- дрон-камикадзе ----------
const UAV_W: usize = 11;
const UAV_H: usize = 3;
const UAV_D: usize = 11;
/// Треугольное крыло 11×11, нос вперёд (-z), на концах короткие шайбы, сзади мотор.
fn uav_model(out: &mut [u8; UAV_D * UAV_H * UAV_W]) {
    *out = [AIR; UAV_D * UAV_H * UAV_W];
    let mut u = |x: usize, y: usize, z: usize, v: u8| out[x + y * UAV_W + z * UAV_W * UAV_H] = v;
    for z in 0..UAV_D {
        let half = z / 2;
        for x in (5 - half)..=(5 + half) {
            u(x, 1, z, WHITE);
        }
        if z < UAV_D - 1 {
            u(5, 1, z, METAL);
        }
    }
    for z in 3..10 {
        u(5, 2, z, METAL);
    }
    for z in 8..UAV_D {
        u(0, 0, z, WHITE);
        u(UAV_W - 1, 0, z, WHITE);
    }
    u(5, 1, 0, BLACK);
    u(5, 0, UAV_D - 1, BLACK);
    u(5, 1, UAV_D - 1, BLACK);
    u(5, 2, UAV_D - 1, BLACK);
}

unsafe fn uav_pose(dir: &[f32; 3]) -> [f32; 4] {
    let yaw = atan2f(dir[0], dir[2]) + 3.14159265;
    let pitch = d_asin(clampf(dir[1], -1.0, 1.0));
    let (sy, cy) = (sinf(yaw * 0.5), cosf(yaw * 0.5));
    let (sx, cx) = (sinf(pitch * 0.5), cosf(pitch * 0.5));
    [cy * sx, sy * cx, -sy * sx, cy * cx]
}

static mut UAV_VOX: [u8; UAV_W * UAV_H * UAV_D] = [0; UAV_W * UAV_H * UAV_D];

/// away — куда от цели отложить точку старта по горизонтали (не обязательно единичный вектор).
#[no_mangle]
pub unsafe extern "C" fn uav_launch(w: *mut World, target_p: *const f32, away: *const f32) -> bool {
    let target = [*target_p, *target_p.add(1), *target_p.add(2)];
    let mut ui: i32 = -1;
    for i in 0..MAX_UAV {
        if !(*w).uav[i].on {
            ui = i as i32;
            break;
        }
    }
    if ui < 0 {
        return false;
    }
    let u = &mut (*w).uav[ui as usize] as *mut Uav;
    let mut ax0 = *away;
    let mut az0 = *away.add(1);
    let mut len = sqrtf(ax0 * ax0 + az0 * az0);
    if len < 1e-3 {
        ax0 = 0.0;
        az0 = 1.0;
        len = 1.0;
    }
    ax0 /= len;
    az0 /= len;
    // заход с нужной стороны, но не из-за края карты: если места мало, поворачиваем направление, пока не найдётся длинный разгон
    let mut dist = 0.0f32;
    let mut ax = ax0;
    let mut az = az0;
    let mut k = 0;
    while k < 13 && dist < 110.0 {
        let turn = ((k + 1) / 2) as f32 * 0.5236 * (if k & 1 != 0 { 1.0 } else { -1.0 });
        let (ca, sa) = (cosf(turn), sinf(turn));
        let cx = ax0 * ca - az0 * sa;
        let cz = ax0 * sa + az0 * ca;
        let mut dd = 150.0f32;
        if cx > 0.01 { dd = d_min(dd, (SX as f32 - 6.0 - target[0]) / cx); }
        if cx < -0.01 { dd = d_min(dd, (6.0 - target[0]) / cx); }
        if cz > 0.01 { dd = d_min(dd, (SZ as f32 - 6.0 - target[2]) / cz); }
        if cz < -0.01 { dd = d_min(dd, (6.0 - target[2]) / cz); }
        if dd > dist {
            dist = dd;
            ax = cx;
            az = cz;
        }
        k += 1;
    }
    if dist < 40.0 {
        return false;
    }
    let rise = d_min(dist * 0.22, d_max(SY as f32 - 6.0 - target[1], 0.0));
    let p = [target[0] + ax * dist, target[1] + rise, target[2] + az * dist];
    let mut dir = [target[0] - p[0], target[1] - p[1], target[2] - p[2]];
    let dl = sqrtf(dot(&dir, &dir));
    for k in 0..3 {
        dir[k] /= dl;
    }
    uav_model(&mut UAV_VOX);
    let q = uav_pose(&dir);
    let origin = [p[0] - UAV_W as f32 / 2.0, p[1] - UAV_H as f32 / 2.0, p[2] - UAV_D as f32 / 2.0];
    let i = body_spawn(w, UAV_VOX.as_ptr(), UAV_W as i32, UAV_H as i32, UAV_D as i32, origin.as_ptr(), q.as_ptr(), 0);
    if i < 0 {
        return false;
    }
    (*w).body[i as usize].uav = true;
    body_move(w, i, p.as_ptr(), q.as_ptr());
    core::ptr::write_bytes(u as *mut u8, 0, core::mem::size_of::<Uav>());
    (*u).on = true;
    (*u).hp = 3.0;
    (*u).body = i;
    (*u).pos = p;
    (*u).dir = dir;
    (*u).target = target;
    true
}

unsafe fn uav_explode(w: *mut World, u: *mut Uav, at: &[f32; 3]) {
    blast(w, at.as_ptr(), 9.5);
    let deeper = [at[0] + (*u).dir[0] * 2.5, at[1] + (*u).dir[1] * 2.5, at[2] + (*u).dir[2] * 2.5];
    blast(w, deeper.as_ptr(), 6.5);
    puff(w, at.as_ptr(), 4.0, 1.6, true);
    puff(w, at.as_ptr(), 5.0, 2.2, false);
    after_damage(w);
    (*w).uav_boom += 1;
    if (*w).body[(*u).body as usize].used {
        body_free(w, (*u).body);
    }
    (*u).on = false;
}

#[no_mangle]
pub unsafe extern "C" fn uav_update(w: *mut World, dt: f32) {
    for i in 0..MAX_UAV {
        let u = &mut (*w).uav[i] as *mut Uav;
        if !(*u).on {
            continue;
        }
        if (*u).body < 0 || (*u).body as usize >= MAX_BODIES || !(*w).body[(*u).body as usize].used || !(*w).body[(*u).body as usize].uav {
            (*u).on = false;
            continue;
        }
        (*u).age += dt;
        let steps = 1 + (UAV_SPEED * dt / 0.9) as i32;
        let h = dt / steps as f32;
        let mut s = 0;
        while s < steps && (*u).on {
            let stride = UAV_SPEED * h;
            let hit = cast_ray(w, core::ptr::null(), (*u).pos.as_ptr(), (*u).dir.as_ptr(), stride + 3.4, false);
            if hit.ok {
                let at = [(*u).pos[0] + (*u).dir[0] * hit.t, (*u).pos[1] + (*u).dir[1] * hit.t, (*u).pos[2] + (*u).dir[2] * hit.t];
                uav_explode(w, u, &at);
                break;
            }
            for k in 0..3 {
                (*u).pos[k] += (*u).dir[k] * stride;
            }
            if (*u).pos[1] < GROUND as f32 + 0.8 {
                let at = [(*u).pos[0] + (*u).dir[0] * 2.0, GROUND as f32 + 0.8, (*u).pos[2] + (*u).dir[2] * 2.0];
                uav_explode(w, u, &at);
                break;
            }
            s += 1;
        }
        if !(*u).on {
            continue;
        }
        let outside = (*u).pos[0] < -30.0 || (*u).pos[2] < -30.0 || (*u).pos[0] > SX as f32 + 30.0 || (*u).pos[2] > SZ as f32 + 30.0 || (*u).age > 14.0;
        if outside {
            body_free(w, (*u).body);
            (*u).on = false;
            continue;
        }
        let q = uav_pose(&(*u).dir);
        body_move(w, (*u).body, (*u).pos.as_ptr(), q.as_ptr());
    }
}

#[no_mangle]
pub unsafe extern "C" fn uav_nearest(w: *const World, from: *const f32, dist: *mut f32, eta: *mut f32) -> i32 {
    let mut best: i32 = -1;
    let mut bd = 1e9f32;
    for i in 0..MAX_UAV {
        let u = &(*w).uav[i];
        if !u.on {
            continue;
        }
        let mut d2 = 0.0f32;
        for k in 0..3 {
            d2 += (u.pos[k] - *from.add(k)) * (u.pos[k] - *from.add(k));
        }
        if d2 < bd {
            bd = d2;
            best = i as i32;
        }
    }
    if best >= 0 {
        let u = &(*w).uav[best as usize];
        let mut rem = 0.0f32;
        for k in 0..3 {
            rem += (u.target[k] - u.pos[k]) * (u.target[k] - u.pos[k]);
        }
        if !dist.is_null() {
            *dist = sqrtf(bd);
        }
        if !eta.is_null() {
            *eta = sqrtf(rem) / UAV_SPEED;
        }
    }
    best
}

// ---------- солдаты ПВО ----------
const BOT_W: usize = 5;
const BOT_H: usize = 12;
const BOT_D: usize = 8;
const BOT_RANGE: f32 = 170.0;
const BOT_MAG: i32 = 30;
const BOT_CX: f32 = 2.5; // где у фигурки середина стопы в сетке
const BOT_CZ: f32 = 4.0;
const GAIT_IDLE: i32 = 0;
const GAIT_WALK: i32 = 1;
const GAIT_RUN: i32 = 2;
fn wrap_pi(mut a: f32) -> f32 {
    while a > 3.14159265 { a -= 6.2831853; }
    while a < -3.14159265 { a += 6.2831853; }
    a
}
fn iround(v: f32) -> i32 { (if v >= 0.0 { v + 0.5 } else { v - 0.5 }) as i32 }

/// Поза одним числом: шаг 0..2, фаза шага 0..7, присед 0..2, прицел 0..4 (0 — оружие внизу), отдача, перезарядка, указывает рукой вверх.
fn pose_key(gait: i32, ph: i32, crouch: i32, aim: i32, recoil: i32, reload: i32, point: i32) -> u32 {
    (gait as u32) | (ph as u32) << 2 | (crouch as u32) << 5 | (aim as u32) << 7 | (recoil as u32) << 10 | (reload as u32) << 11 | (point as u32) << 12
}

/// Кадр анимации: фигурка из кубиков, лицом к -z; ноги шагают, руки качаются, винтовка поднимается к цели.
unsafe fn bot_frame(out: &mut [u8; BOT_W * BOT_H * BOT_D], key: u32) {
    let gait = (key & 3) as i32;
    let ph = (key >> 2 & 7) as i32;
    let cr = (key >> 5 & 3) as i32;
    let aim = (key >> 7 & 7) as i32;
    let recoil = (key >> 10 & 1) as i32;
    let reload = (key >> 11 & 1) as i32;
    let point = (key >> 12 & 1) as i32;
    *out = [AIR; BOT_W * BOT_H * BOT_D];
    let mut p = |px: i32, py: i32, pz: i32, m: u8| {
        if px >= 0 && px < BOT_W as i32 && py >= 0 && py < BOT_H as i32 && pz >= 0 && pz < BOT_D as i32 {
            out[px as usize + py as usize * BOT_W + pz as usize * BOT_W * BOT_H] = m;
        }
    };
    let hip = 4 - cr;
    let mut a_amp = if gait == GAIT_RUN { 2 } else if gait == GAIT_WALK { 1 } else { 0 };
    if cr != 0 && a_amp != 0 {
        a_amp = 1;
    }
    let ang = ph as f32 * 0.7853982;
    let (s0, c0) = (sinf(ang), cosf(ang));
    let lean = if gait == GAIT_RUN && aim == 0 && cr == 0 { 1 } else { 0 };
    for leg in 0..2 {
        let x = if leg != 0 { 3 } else { 1 };
        let s = if leg != 0 { -s0 } else { s0 };
        let c = if leg != 0 { -c0 } else { c0 };
        let f = iround(s * a_amp as f32);
        let lift = if a_amp != 0 && c > 0.45 { 1 } else { 0 };
        for z in 3..=4 {
            for y in lift..hip {
                let sh = iround(f as f32 * (hip - y) as f32 / hip as f32);
                p(x, y, z + sh, if y == lift { BLACK } else { GREEN });
            }
            if cr != 0 {
                p(x, hip - 1, 2, GREEN); // колено вперёд
            }
        }
    }
    for x in 1..=3 {
        for z in 3..=4 {
            p(x, hip, z, BLACK); // ремень
            for y in hip + 1..=hip + 3 {
                p(x, y, z - if y >= hip + 2 { lean } else { 0 }, GREEN);
            }
        }
    }
    p(2, hip + 2, 2 - lean, METAL); // бронежилет
    p(2, hip + 3, 2 - lean, METAL);
    for x in 1..=3 {
        // голова: лицо, тёмное стекло, каска с козырьком
        p(x, hip + 4, 3 - lean, PLASTER_Y);
        p(x, hip + 4, 4 - lean, PLASTER_Y);
        p(x, hip + 5, 3 - lean, BLACK);
        p(x, hip + 5, 4 - lean, GREEN);
        p(x, hip + 6, 3 - lean, GREEN);
        p(x, hip + 6, 4 - lean, GREEN);
        p(x, hip + 6, 2 - lean, GREEN);
    }
    // правая рука держит оружие, левая — качается, поддерживает ствол или указывает вверх
    for y in hip + 1..=hip + 3 {
        for z in 3..=4 {
            p(4, y, z - if y >= hip + 2 { lean } else { 0 }, GREEN);
        }
    }
    if point != 0 {
        p(0, hip + 3, 3, GREEN); p(0, hip + 3, 4, GREEN);
        p(0, hip + 4, 3, GREEN); p(0, hip + 5, 3, GREEN); p(0, hip + 6, 2, GREEN); p(0, hip + 7, 2, PLASTER_Y);
    } else {
        let g = if gait != 0 && aim == 0 && reload == 0 { iround(-s0 * (if a_amp >= 2 { 2.0 } else { 1.0 })) } else { 0 };
        for z in 3..=4 {
            p(0, hip + 3, z - lean, GREEN);
            p(0, hip + 2, z - lean + g / 2, GREEN);
            p(0, hip + 1, z - lean + g, GREEN);
        }
        if aim == 0 && reload == 0 {
            p(0, hip, 3 - lean + g, PLASTER_Y);
        }
    }
    if reload != 0 {
        // винтовка внизу перед грудью, рука тянется к магазину
        for z in 0..=2 {
            p(3, hip + 1, z, BLACK);
        }
        let out_mag = ph >= 2 && ph <= 4;
        if !out_mag {
            p(3, hip, 1, BLACK);
        }
        p(4, hip + 1, 2, GREEN);
        p(1, hip + 1, 2, GREEN);
        p(2, if out_mag { hip } else { hip + 1 }, 1, PLASTER_Y);
    } else if aim != 0 {
        // винтовка у плеча, ствол поднят к цели
        const R: [f32; 4] = [0.0, 0.35, 0.8, 1.4];
        let r = R[((aim - 1) & 3) as usize];
        let ry = hip + 3;
        let mut zi = 2;
        while zi >= 0 {
            let rise = iround(r * (3 - zi) as f32);
            p(3, ry + rise, zi, if recoil != 0 && zi == 0 { YELLOW } else { BLACK });
            zi -= 1;
        }
        p(4, ry, 2, GREEN);
        p(1, hip + 2, 2, GREEN);
        p(2, ry - 1, 1, PLASTER_Y);
    } else {
        // оружие внизу: ствол вперёд, приклад сзади
        for z in 0..=6 {
            p(4, hip, z, if z == 0 && recoil != 0 { YELLOW } else { BLACK });
        }
        p(4, hip + 1, 2, GREEN);
        p(4, hip + 1, 1, GREEN);
    }
}

unsafe fn bot_spot_free(w: *const World, x: i32, z: i32) -> bool {
    for dz in -4..=3 {
        for dx in -2..=2 {
            if !inside(x + dx, GROUND, z + dz) || get_voxel(w, x + dx, GROUND - 1, z + dz) == AIR {
                return false;
            }
            let mut y = GROUND;
            while y < GROUND + BOT_H as i32 {
                if get_voxel(w, x + dx, y, z + dz) != AIR {
                    return false;
                }
                y += 2;
            }
        }
    }
    true
}

/// Поставить тело: ноги на земле, центр масс пересчитан в мир с учётом поворота.
unsafe fn bot_pose(w: *mut World, b: *mut Bot, bob: f32) {
    let bd = &(*w).body[(*b).body as usize];
    let a = (*b).yaw + 3.14159265;
    let (c, s) = (cosf(a), sinf(a));
    let q = [0.0, sinf(a * 0.5), 0.0, cosf(a * 0.5)];
    let lx = bd.com[0] - BOT_CX;
    let lz = bd.com[2] - BOT_CZ;
    let p = [(*b).pos[0] + lx * c + lz * s, (*b).pos[1] + bd.com[1] + bob, (*b).pos[2] - lx * s + lz * c];
    body_move(w, (*b).body, p.as_ptr(), q.as_ptr());
}

static mut BOT_VOX: [u8; BOT_W * BOT_H * BOT_D] = [0; BOT_W * BOT_H * BOT_D];
static mut BOT_FRAME: [u8; BOT_W * BOT_H * BOT_D] = [0; BOT_W * BOT_H * BOT_D];

#[no_mangle]
pub unsafe extern "C" fn bots_spawn(w: *mut World, spots: *const [i32; 2], n: i32) {
    bot_frame(&mut BOT_VOX, pose_key(GAIT_IDLE, 0, 0, 0, 0, 0, 0));
    for i in 0..n {
        let mut b: *mut Bot = null_mut();
        for k in 0..MAX_BOTS {
            if !(*w).bot[k].on {
                b = &mut (*w).bot[k];
                break;
            }
        }
        if b.is_null() {
            return;
        }
        let spot = *spots.add(i as usize);
        let mut fx = -1i32;
        let mut fz = -1i32;
        let mut r = 0;
        while r <= 10 && fx < 0 {
            let mut dz = -r;
            while dz <= r && fx < 0 {
                for dx in -r..=r {
                    if (dx == -r || dx == r || dz == -r || dz == r) && bot_spot_free(w, spot[0] + dx, spot[1] + dz) {
                        fx = spot[0] + dx;
                        fz = spot[1] + dz;
                        break;
                    }
                }
                dz += 1;
            }
            r += 1;
        }
        if fx < 0 {
            continue;
        }
        let q = [0.0f32, 0.0, 0.0, 1.0];
        let origin = [fx as f32 - BOT_CX, GROUND as f32, fz as f32 - BOT_CZ];
        let bi = body_spawn(w, BOT_VOX.as_ptr(), BOT_W as i32, BOT_H as i32, BOT_D as i32, origin.as_ptr(), q.as_ptr(), 0);
        if bi < 0 {
            continue;
        }
        (*w).body[bi as usize].bot = true;
        core::ptr::write_bytes(b as *mut u8, 0, core::mem::size_of::<Bot>());
        (*b).on = true;
        (*b).body = bi;
        (*b).hp = 1.0;
        (*b).pos = [fx as f32, GROUND as f32, fz as f32];
        (*b).home = (*b).pos;
        (*b).target = -1;
        (*b).dir[0] = if i & 1 != 0 { 1.0 } else { 0.0 };
        (*b).dir[1] = if i & 1 != 0 { 0.0 } else { 1.0 };
        if i & 2 != 0 {
            (*b).dir[0] = -(*b).dir[0];
            (*b).dir[1] = -(*b).dir[1];
        }
        (*b).yaw = atan2f((*b).dir[0], (*b).dir[1]);
        (*b).skill = 0.7 + 0.3 * rng_f(w);
        (*b).ammo = BOT_MAG;
        (*b).rest = 0.5 + 3.0 * rng_f(w);
        (*b).phase = rng_f(w);
        (*b).leash = 13.0;
        (*b).go[0] = (*b).pos[0];
        (*b).go[1] = (*b).pos[2];
        (*b).pose = 0xFFFF_FFFF;
        bot_pose(w, b, 0.0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn bots_alive(w: *const World) -> i32 {
    let mut n = 0;
    for i in 0..MAX_BOTS {
        n += (*w).bot[i].on as i32;
    }
    n
}

unsafe fn bot_die(w: *mut World, b: *mut Bot, from: &[f32; 3]) {
    let bd = &(*w).body[(*b).body as usize];
    for z in 0..bd.d {
        for y in 0..bd.h {
            for x in 0..bd.w {
                let m = *bd.vox.add((x + y * bd.w + z * bd.w * bd.h) as usize);
                if m == AIR {
                    continue;
                }
                let l = [x as f32 + 0.5 - bd.com[0], y as f32 + 0.5 - bd.com[1], z as f32 + 0.5 - bd.com[2]];
                let mut p = [0.0f32; 3];
                let mut at = [0.0f32; 3];
                for r in 0..3 {
                    p[r] = bd.rot[r * 3] * l[0] + bd.rot[r * 3 + 1] * l[1] + bd.rot[r * 3 + 2] * l[2];
                }
                for k in 0..3 {
                    at[k] = bd.pos[k] + p[k];
                }
                let pw = 1.2 + (rng_next(w) % 100) as f32 * 0.03;
                spawn_debris(w, at.as_ptr(), m, from.as_ptr(), pw);
            }
        }
    }
    let c = bd.pos;
    puff(w, c.as_ptr(), 1.5, 0.8, false);
    body_free(w, (*b).body);
    (*b).on = false;
    (*w).bots_lost += 1;
}

#[no_mangle]
pub unsafe extern "C" fn bot_blast(w: *mut World, cp: *const f32, r: f32) {
    let c = [*cp, *cp.add(1), *cp.add(2)];
    for i in 0..MAX_BOTS {
        let b = &mut (*w).bot[i] as *mut Bot;
        if !(*b).on {
            continue;
        }
        let dx = (*b).pos[0] - c[0];
        let dy = (*b).pos[1] + 5.0 - c[1];
        let dz = (*b).pos[2] - c[2];
        let d = sqrtf(dx * dx + dy * dy + dz * dz);
        if d < r * 1.3 + 2.5 {
            bot_die(w, b, &c);
        } else if d < r * 3.0 + 8.0 {
            // уцелел, но пригнулся: ждёт, пока уляжется
            if (*b).scare < 1.6 {
                (*b).scare = 1.6;
            }
            (*w).alarm = if (*w).alarm > 6.0 { (*w).alarm } else { 6.0 };
        }
    }
}

unsafe fn uav_hit(w: *mut World, i: usize) {
    let u = &mut (*w).uav[i] as *mut Uav;
    if !(*u).on {
        return;
    }
    (*u).hp -= 1.0;
    puff(w, (*u).pos.as_ptr(), 1.0, 0.4, true);
    if (*u).hp > 0.0 {
        return;
    }
    // сбит в воздухе: взрыв боевой части поменьше, обломки летят дальше по ходу
    let at = (*u).pos;
    blast(w, at.as_ptr(), 4.5);
    puff(w, at.as_ptr(), 3.0, 1.3, true);
    puff(w, at.as_ptr(), 3.5, 1.8, false);
    emit(w, EV_BLAST as i32, at.as_ptr(), 0.8, 0);
    after_damage(w);
    if (*w).body[(*u).body as usize].used {
        body_free(w, (*u).body);
    }
    (*u).on = false;
    (*w).uav_shot += 1;
}

/// Трассер: несколько коротких вспышек вдоль линии огня.
unsafe fn tracer(w: *mut World, from: &[f32; 3], to: &[f32; 3]) {
    if (*w).nsmoke as usize > MAX_SMOKE - 24 {
        return;
    }
    for k in 1..=4 {
        let t = k as f32 / 5.0;
        let mut p = [0.0f32; 3];
        for a in 0..3 {
            p[a] = from[a] + (to[a] - from[a]) * t;
        }
        let before = (*w).nsmoke;
        puff(w, p.as_ptr(), 0.1, 0.25, true);
        if (*w).nsmoke > before {
            let s = &mut (*w).smoke[before as usize];
            s.life = 0.1;
            s.max = 0.1;
            s.vel = [0.0; 3];
        }
    }
}

unsafe fn bot_sees(w: *const World, from: &[f32; 3], to: &[f32; 3]) -> bool {
    let mut d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let l = sqrtf(dot(&d, &d));
    if l < 1.0 {
        return true;
    }
    for k in 0..3 {
        d[k] /= l;
    }
    let h = cast_ray(w, core::ptr::null(), from.as_ptr(), d.as_ptr(), l - 1.5, true);
    !h.ok
}

/// Идём к точке, обходя препятствия; true, если сдвинулись. Поворачиваемся по ходу, пока не станем лицом к пути.
unsafe fn bot_go(w: *mut World, b: *mut Bot, gx: f32, gz: f32, speed: f32, dt: f32) -> bool {
    let dx = gx - (*b).pos[0];
    let dz = gz - (*b).pos[2];
    let d = sqrtf(dx * dx + dz * dz);
    if d < 0.7 {
        return false;
    }
    let want = atan2f(dx, dz);
    let step = d_min(speed * dt, d);
    const OFF: [f32; 7] = [0.0, 0.45, -0.45, 0.9, -0.9, 1.4, -1.4];
    for k in 0..7 {
        let a = want + OFF[k];
        let nx = (*b).pos[0] + sinf(a) * step;
        let nz = (*b).pos[2] + cosf(a) * step;
        if !bot_spot_free(w, floorf(nx + sinf(a) * 1.5) as i32, floorf(nz + cosf(a) * 1.5) as i32) {
            continue;
        }
        let turn = wrap_pi(a - (*b).yaw);
        let rate = (if speed > 6.0 { 11.0 } else { 7.0 }) * dt;
        (*b).yaw += if turn > rate { rate } else if turn < -rate { -rate } else { turn };
        if fabs(turn) < 0.9 {
            (*b).pos[0] = nx;
            (*b).pos[2] = nz;
            return true;
        }
        return false;
    }
    false
}
unsafe fn bot_turn(b: *mut Bot, want: f32, rate: f32, dt: f32) {
    let turn = wrap_pi(want - (*b).yaw);
    let step = rate * dt;
    (*b).yaw += if turn > step { step } else if turn < -step { -step } else { turn };
}
/// Укрытие от взрыва: место подальше, лучше с препятствием между нами и точкой удара.
unsafe fn bot_cover_spot(w: *const World, b: *const Bot, from: &[f32; 3], out: &mut [f32; 2]) -> bool {
    let mut best = -1e9f32;
    let mut ok = false;
    for k in 0..12 {
        let a = (*b).yaw + k as f32 * 0.5236;
        let r = 14.0 + (k % 3) as f32 * 6.0;
        let x = (*b).pos[0] + sinf(a) * r;
        let z = (*b).pos[2] + cosf(a) * r;
        if !bot_spot_free(w, x as i32, z as i32) {
            continue;
        }
        let eye = [x, GROUND as f32 + 4.0, z];
        let dx = x - from[0];
        let dz = z - from[2];
        let mut sc = sqrtf(dx * dx + dz * dz) - r * 0.4;
        if !bot_sees(w, &eye, from) {
            sc += 25.0;
        }
        if sc > best {
            best = sc;
            out[0] = x;
            out[1] = z;
            ok = true;
        }
    }
    ok
}
/// Позиция для стрельбы: открытое небо над головой и не рядом с другими.
unsafe fn bot_pick_post(w: *mut World, b: *mut Bot) {
    let mut best = -1e9f32;
    (*b).go[0] = (*b).pos[0];
    (*b).go[1] = (*b).pos[2];
    for k in 0..10 {
        let a = k as f32 * 0.6283 + 0.3 * rng_f(w);
        let r = 4.0 + 12.0 * rng_f(w);
        let x = (*b).home[0] + sinf(a) * r;
        let z = (*b).home[2] + cosf(a) * r;
        if !bot_spot_free(w, x as i32, z as i32) {
            continue;
        }
        let mut sky = 0.0f32;
        for q in 0..6 {
            let ya = q as f32 * 1.0472;
            let dir = [sinf(ya) * 0.5, 0.87, cosf(ya) * 0.5];
            let o = [x, GROUND as f32 + 8.0, z];
            let h = cast_ray(w, core::ptr::null(), o.as_ptr(), dir.as_ptr(), 60.0, true);
            sky += if h.ok { 0.0 } else { 1.0 };
        }
        let mut crowd = 0.0f32;
        for j in 0..MAX_BOTS {
            let o = &(*w).bot[j];
            if !o.on || (o as *const Bot) == b as *const Bot {
                continue;
            }
            let dx = o.go[0] - x;
            let dz = o.go[1] - z;
            let d = sqrtf(dx * dx + dz * dz);
            if d < 9.0 {
                crowd += 9.0 - d;
            }
        }
        // стена рядом с боку даёт укрытие: стоять у стены лучше, чем посреди площади
        let mut walls = 0;
        for q in 0..4 {
            let qa = q as f32 * 1.5708;
            let wx = x + sinf(qa) * 3.0;
            let wz = z + cosf(qa) * 3.0;
            if get_voxel(w, wx as i32, GROUND + 3, wz as i32) != AIR {
                walls += 1;
            }
        }
        if walls > 2 {
            walls = 2;
        }
        let sc = sky * 3.0 - crowd - r * 0.15 + walls as f32 * 1.3;
        if sc > best {
            best = sc;
            (*b).go[0] = x;
            (*b).go[1] = z;
        }
    }
}

#[derive(Clone, Copy)]
struct Threat { on: bool, pos: [f32; 3], vel: [f32; 3], eta: f32 }

#[no_mangle]
pub unsafe extern "C" fn bots_update(w: *mut World, dt: f32) {
    let dr = &mut (*w).drone as *mut Drone;
    let mut th = [Threat { on: false, pos: [0.0; 3], vel: [0.0; 3], eta: 0.0 }; MAX_UAV + 1];
    let mut focus = [0i32; MAX_UAV + 1];
    for k in 0..MAX_UAV {
        let u = &(*w).uav[k];
        if !u.on {
            continue;
        }
        th[k].on = true;
        th[k].pos = u.pos;
        for a in 0..3 {
            th[k].vel[a] = u.dir[a] * UAV_SPEED;
        }
        let mut rem = 0.0f32;
        for a in 0..3 {
            rem += (u.target[a] - u.pos[a]) * (u.target[a] - u.pos[a]);
        }
        th[k].eta = sqrtf(rem) / UAV_SPEED;
        if (*w).alarm < 4.0 {
            (*w).alarm = 4.0;
        }
        (*w).threat = u.pos;
    }
    let dbody = if (*dr).on && (*dr).armed { body_of(w) } else { null_mut() };
    if !dbody.is_null() {
        th[MAX_UAV].on = true;
        th[MAX_UAV].pos = (*dbody).pos;
        th[MAX_UAV].vel = (*dbody).vel;
        th[MAX_UAV].eta = 99.0;
    }
    let mut lead_target: i32 = -1; // командир (первый живой солдат в ENGAGE) называет цель, остальные стараются бить туда же
    for i in 0..MAX_BOTS {
        let bt = &(*w).bot[i];
        if bt.on && bt.state == BS_ENGAGE && bt.target >= 0 && bt.target <= MAX_UAV as i32 {
            focus[bt.target as usize] += 1;
            if lead_target < 0 {
                lead_target = bt.target;
            }
        }
    }
    if (*w).alarm > 0.0 {
        (*w).alarm -= dt;
    }
    for i in 0..MAX_BOTS {
        let b = &mut (*w).bot[i] as *mut Bot;
        if !(*b).on {
            continue;
        }
        if (*b).body < 0 || (*b).body as usize >= MAX_BODIES || !(*w).body[(*b).body as usize].used || !(*w).body[(*b).body as usize].bot {
            (*b).on = false;
            continue;
        }
        let eye = [(*b).pos[0], (*b).pos[1] + 9.0 - if (*b).crouched { 3.0 } else { 0.0 }, (*b).pos[2]];
        // опора: пол пропал под ногами — падаем и пропадаем
        if get_voxel(w, (*b).pos[0] as i32, GROUND - 1, (*b).pos[2] as i32) == AIR {
            (*b).pos[1] -= 30.0 * dt;
            if (*b).pos[1] < 0.0 {
                let from = [(*b).pos[0], (*b).pos[1] + 3.0, (*b).pos[2]];
                bot_die(w, b, &from);
                continue;
            }
            bot_pose(w, b, 0.0);
            continue;
        }
        (*b).scare -= dt;
        (*b).recoil -= dt;
        (*b).point -= dt;
        if (*b).reload > 0.0 {
            (*b).reload -= dt;
            if (*b).reload <= 0.0 {
                (*b).ammo = BOT_MAG;
            }
        }
        // угроза падает рядом: бежим прочь, пока есть время
        if (*b).state != BS_COVER {
            for k in 0..MAX_UAV {
                if !th[k].on || th[k].eta > 3.4 || th[k].eta < 0.25 {
                    continue;
                }
                let u = &(*w).uav[k];
                let dx = u.target[0] - (*b).pos[0];
                let dy = u.target[1] - (*b).pos[1];
                let dz = u.target[2] - (*b).pos[2];
                if sqrtf(dx * dx + dy * dy + dz * dz) < 24.0 && bot_cover_spot(w, b, &u.target, &mut (*b).go) {
                    (*b).state = BS_COVER;
                    (*b).scare = th[k].eta + 2.0;
                    break;
                }
            }
        }
        // глазами: выбор цели не каждый кадр
        (*b).seen -= dt;
        if (*b).seen <= 0.0 && (*b).state != BS_COVER {
            (*b).seen = 0.12;
            let mut best_k: i32 = -1;
            let mut best = -1.0f32;
            for k in 0..=MAX_UAV {
                if !th[k].on {
                    continue;
                }
                let d = sqrtf((th[k].pos[0] - eye[0]) * (th[k].pos[0] - eye[0]) + (th[k].pos[1] - eye[1]) * (th[k].pos[1] - eye[1]) + (th[k].pos[2] - eye[2]) * (th[k].pos[2] - eye[2]));
                let lim = if k == MAX_UAV { 120.0 } else { BOT_RANGE };
                if d > lim || !bot_sees(w, &eye, &th[k].pos) {
                    continue;
                }
                let sc = 1.0 / (1.0 + d / 60.0)
                    + (if k < MAX_UAV { 1.5 / (0.6 + th[k].eta) } else { 0.0 })
                    + 0.35 * (focus[k] - if (*b).target == k as i32 && (*b).state == BS_ENGAGE { 1 } else { 0 }) as f32
                    + (if (*b).target == k as i32 { 0.25 } else { 0.0 })
                    + (if k as i32 == lead_target && (*b).state != BS_ENGAGE { 0.5 } else { 0.0 });
                if sc > best {
                    best = sc;
                    best_k = k as i32;
                }
            }
            if best_k >= 0 {
                if (*b).target != best_k {
                    (*b).track = 0.0;
                }
                if (*b).state != BS_ENGAGE {
                    // первый заметивший кричит: соседи тут же смотрят туда и встают по местам
                    for j in 0..MAX_BOTS {
                        let o = &mut (*w).bot[j] as *mut Bot;
                        if !(*o).on || o == b || (*o).state == BS_ENGAGE || (*o).state == BS_COVER {
                            continue;
                        }
                        let ex = (*o).pos[0] - (*b).pos[0];
                        let ez = (*o).pos[2] - (*b).pos[2];
                        if ex * ex + ez * ez > 60.0 * 60.0 {
                            continue;
                        }
                        (*o).seen = 0.0;
                        if (*o).state == BS_PATROL {
                            (*o).state = BS_POST;
                            bot_pick_post(w, o);
                        }
                    }
                }
                (*b).target = best_k;
                (*b).lost = 0.0;
                (*b).state = BS_ENGAGE;
                if (*w).alarm < 10.0 {
                    (*w).alarm = 10.0;
                }
                (*w).threat = th[best_k as usize].pos;
                if (*b).point <= 0.0 && rng_f(w) < 0.1 {
                    (*b).point = 1.0;
                }
            } else {
                (*b).target = -1;
                (*b).lost += 0.12;
                if (*b).state == BS_ENGAGE && (*b).lost > 2.5 {
                    (*b).state = if (*w).alarm > 0.0 { BS_POST } else { BS_PATROL };
                }
            }
        }
        if (*b).state == BS_COVER && (*b).scare <= 0.0 {
            (*b).state = if (*w).alarm > 0.0 { BS_POST } else { BS_PATROL };
        }
        if (*b).state == BS_PATROL && (*w).alarm > 0.0 {
            (*b).state = BS_POST;
            bot_pick_post(w, b);
        }
        if (*b).state == BS_POST && (*w).alarm <= 0.0 {
            (*b).state = BS_PATROL;
        }
        (*b).leash = if (*b).state == BS_PATROL { 13.0 } else { 38.0 };
        let mut moving = false;
        let mut run = false;
        let mut shoot = false;
        let mut aim = 0i32;
        'done: {
            if (*b).state == BS_COVER {
                // прячемся: бежим, потом приседаем
                run = true;
                moving = bot_go(w, b, (*b).go[0], (*b).go[1], 10.5, dt);
                if !moving {
                    run = false;
                }
                (*b).crouched = !moving;
            } else if (*b).state == BS_ENGAGE && (*b).target >= 0 {
                let tgt = (*b).target as usize;
                let tp = th[tgt].pos;
                if !th[tgt].on {
                    (*b).target = -1;
                    break 'done;
                }
                let dx = tp[0] - eye[0];
                let dy = tp[1] - eye[1];
                let dz = tp[2] - eye[2];
                let dist = sqrtf(dx * dx + dy * dy + dz * dz);
                let hd = sqrtf(dx * dx + dz * dz);
                let uav = tgt < MAX_UAV;
                let lim = if uav { BOT_RANGE } else { 120.0 };
                // далеко — подтягиваемся, близко и стоим — садимся на колено для устойчивости
                if dist > lim * 0.8 && fabs((*b).pos[0] - (*b).home[0]) < (*b).leash && fabs((*b).pos[2] - (*b).home[2]) < (*b).leash {
                    run = true;
                    moving = bot_go(w, b, tp[0], tp[2], 9.0, dt);
                }
                (*b).crouched = !moving && (dist > 60.0 || (*b).reload > 0.0) && (*b).scare <= 0.0; // перезаряжаемся пригнувшись
                let want = atan2f(dx, dz);
                if !moving {
                    bot_turn(b, want, 7.0 * (*b).skill + 1.5, dt);
                }
                let el = atan2f(dy, hd + 0.01);
                aim = if el < 0.18 { 1 } else if el < 0.55 { 2 } else if el < 0.95 { 3 } else { 4 };
                let turn = fabs(wrap_pi(want - (*b).yaw));
                if (*b).reload <= 0.0 && (*b).ammo <= 0 {
                    (*b).reload = 1.9 / (*b).skill; // магазин пуст: перезаряжаем под огнём
                }
                (*b).track += dt / 1.6;
                if (*b).track > 1.0 {
                    (*b).track = 1.0;
                }
                (*b).fire_wait -= dt;
                if (*b).reload <= 0.0 && (*b).fire_wait <= 0.0 && turn < 0.4 && !moving {
                    shoot = true;
                    if (*b).burst <= 0.0 {
                        // новая очередь: слышно издалека
                        (*b).burst = if (*b).skill > 0.9 { 4.0 } else { 3.0 };
                        let mz = [eye[0], eye[1] - 2.0, eye[2]];
                        emit(w, EV_SHOT as i32, mz.as_ptr(), 0.9, 0);
                        (*w).bots_shots += 1;
                    }
                    (*b).burst -= 1.0;
                    (*b).ammo -= 1;
                    (*b).recoil = 0.07;
                    (*b).fire_wait = if (*b).burst > 0.0 { 0.11 } else { 0.45 + 0.3 * (1.0 - (*b).skill) };
                    let muzzle = [eye[0] + dx / dist * 3.0, eye[1] - 3.0 + dy / dist * 3.0, eye[2] + dz / dist * 3.0];
                    // упреждение: пуля летит dist/450 секунд, плюс время реакции
                    let lead = if uav { dist / 450.0 + 0.1 } else { 0.1 };
                    let sp = 1.0;
                    let mut aimp = [0.0f32; 3];
                    for k in 0..3 {
                        aimp[k] = tp[k] + th[tgt].vel[k] * sp * lead;
                    }
                    tracer(w, &muzzle, &aimp);
                    // поперечная скорость цели трудно вести; опыт слежения и устойчивая стойка помогают
                    let stance = if (*b).crouched { 1.25 } else { 1.0 };
                    let p;
                    if uav {
                        // цель, идущая прямо на стрелка, почти не смещается в прицеле; та, что летит поперёк, уходит из него быстро
                        let (vx, vy, vz) = (th[tgt].vel[0], th[tgt].vel[1], th[tgt].vel[2]);
                        let along = (vx * dx + vy * dy + vz * dz) / dist;
                        let (tx, ty, tz) = (vx - along * dx / dist, vy - along * dy / dist, vz - along * dz / dist);
                        let ang = sqrtf(tx * tx + ty * ty + tz * tz) / (dist + 8.0); // рад/с в прицеле
                        // залп по общей цели: соседи корректируют по трассерам друг друга
                        let volley = 1.0 + 0.12 * d_min(focus[tgt] as f32 - 1.0, 4.0);
                        p = (0.045 + 0.13 * (1.0 - dist / BOT_RANGE)) / (1.0 + ang * 2.5) * (*b).skill * (0.8 + 0.5 * (*b).track) * stance * volley;
                    } else {
                        let (vx, vy, vz) = (th[tgt].vel[0], th[tgt].vel[1], th[tgt].vel[2]);
                        let along = (vx * dx + vy * dy + vz * dz) / dist;
                        let (tx, ty, tz) = (vx - along * dx / dist, vy - along * dy / dist, vz - along * dz / dist);
                        let ang = sqrtf(tx * tx + ty * ty + tz * tz) / (dist + 8.0);
                        let volley = 1.0 + 0.12 * d_min(focus[tgt] as f32 - 1.0, 4.0);
                        p = (0.06 + 0.14 * (1.0 - dist / 120.0)) / (1.0 + ang * 2.0) * (*b).skill * (0.8 + 0.4 * (*b).track) * stance * volley;
                    }
                    if rng_f(w) < p {
                        if (*b).skill < 1.1 {
                            (*b).skill += 0.01; // попал — пристрелялся
                        }
                        if uav {
                            uav_hit(w, tgt);
                        } else if (*dr).on {
                            (*dr).hp -= 6.0;
                            puff(w, (*w).body[(*dr).body as usize].pos.as_ptr(), 0.8, 0.3, true);
                            if (*dr).hp <= 0.0 {
                                (*dr).reason = DR_SHOT;
                            }
                        }
                    }
                }
            } else if (*b).state == BS_POST {
                // тревога: занять позицию и смотреть в сторону угрозы
                if (*b).reload <= 0.0 && (*b).ammo < BOT_MAG / 2 {
                    (*b).reload = 1.9 / (*b).skill;
                }
                let gx = (*b).go[0];
                let gz = (*b).go[1];
                if fabs(gx - (*b).pos[0]) + fabs(gz - (*b).pos[2]) > 1.5 {
                    run = true;
                    moving = bot_go(w, b, gx, gz, 9.0, dt);
                    if !moving {
                        (*b).walk += dt;
                        if (*b).walk > 1.5 {
                            (*b).walk = 0.0;
                            bot_pick_post(w, b);
                        }
                    }
                }
                if !moving {
                    let want = atan2f((*w).threat[0] - (*b).pos[0], (*w).threat[2] - (*b).pos[2]);
                    (*b).look += dt;
                    bot_turn(b, want + 0.5 * sinf((*b).look * 0.9 + i as f32), 4.0, dt);
                    aim = 0;
                }
                (*b).crouched = false;
            } else {
                // спокойный обход: от точки к точке с остановками
                (*b).crouched = false;
                if (*b).ammo < BOT_MAG && (*b).reload <= 0.0 && (*b).rest > 0.2 {
                    (*b).reload = 1.9 / (*b).skill;
                }
                if (*b).rest > 0.0 {
                    (*b).rest -= dt;
                    (*b).look += dt;
                    bot_turn(b, atan2f((*b).dir[0], (*b).dir[1]) + 0.9 * sinf((*b).look * 0.6 + i as f32 * 2.0), 2.0, dt);
                    if (*b).rest <= 0.0 {
                        (*b).walk = 0.0;
                    }
                } else {
                    moving = bot_go(w, b, (*b).go[0], (*b).go[1], 4.2, dt);
                    (*b).walk += if moving { 0.0 } else { dt };
                    if !moving && (*b).walk > 0.4 {
                        (*b).rest = -1.0;
                    }
                    if fabs((*b).go[0] - (*b).pos[0]) + fabs((*b).go[1] - (*b).pos[2]) < 1.5 || (*b).rest < 0.0 {
                        (*b).rest = 1.5 + 4.0 * rng_f(w);
                        if rng_f(w) < 0.25 {
                            (*b).point = 0.9;
                        }
                        for _ in 0..8 {
                            // следующая точка в пределах поста
                            let tx = (*b).home[0] + (rng_f(w) * 2.0 - 1.0) * 12.0;
                            let tz = (*b).home[2] + (rng_f(w) * 2.0 - 1.0) * 12.0;
                            if bot_spot_free(w, tx as i32, tz as i32) {
                                (*b).go[0] = tx;
                                (*b).go[1] = tz;
                                break;
                            }
                        }
                        (*b).dir[0] = (*b).go[0] - (*b).pos[0];
                        (*b).dir[1] = (*b).go[1] - (*b).pos[2];
                        let dl = sqrtf((*b).dir[0] * (*b).dir[0] + (*b).dir[1] * (*b).dir[1]);
                        if dl > 0.1 {
                            (*b).dir[0] /= dl;
                            (*b).dir[1] /= dl;
                        } else {
                            (*b).dir[0] = 0.0;
                            (*b).dir[1] = 1.0;
                        }
                    }
                }
            }
        }
        // шаг: фаза растёт со скоростью, чтобы ноги не скользили по земле
        let gait = if !moving { GAIT_IDLE } else if run { GAIT_RUN } else { GAIT_WALK };
        let cycle = if gait == GAIT_RUN { 7.0 } else { 5.0 };
        let speed_now = if gait == GAIT_RUN { 9.5 } else { 4.2 };
        let before = ((*b).phase * 8.0) as i32 & 7;
        if moving {
            (*b).phase += speed_now * dt / cycle;
        }
        (*b).phase -= floorf((*b).phase);
        let ph = ((*b).phase * 8.0) as i32 & 7;
        if moving && ph != before && (ph == 0 || ph == 4) {
            emit(w, EV_FOOT as i32, (*b).pos.as_ptr(), 0.3, 0);
        }
        let mut crouch = if (*b).crouched { 2 } else if (*b).scare > 0.0 && !moving { 1 } else { 0 };
        if (*b).state == BS_COVER && moving {
            crouch = 0;
        }
        let reload = if (*b).reload > 0.0 && !shoot { 1 } else { 0 };
        let key = pose_key(
            gait, ph, crouch,
            if reload != 0 { 0 } else { aim },
            if (*b).recoil > 0.0 && aim != 0 { 1 } else { 0 },
            reload,
            if (*b).point > 0.0 && aim == 0 && reload == 0 { 1 } else { 0 },
        );
        if key != (*b).pose {
            bot_frame(&mut BOT_FRAME, key);
            body_set_voxels(w, (*b).body, BOT_FRAME.as_ptr());
            (*b).pose = key;
        }
        let bob = if gait == GAIT_RUN { 0.3 * fabs(sinf((*b).phase * 6.2831853 * 2.0)) } else if gait == GAIT_WALK { 0.15 * fabs(sinf((*b).phase * 6.2831853 * 2.0)) } else { 0.0 };
        bot_pose(w, b, bob);
    }
}

#[no_mangle]
pub unsafe extern "C" fn bots_clear(w: *mut World) {
    for i in 0..MAX_BOTS {
        if (*w).bot[i].on {
            if (*w).body[(*w).bot[i].body as usize].used {
                body_free(w, (*w).bot[i].body);
            }
            (*w).bot[i].on = false;
        }
    }
}
