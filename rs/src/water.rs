//! Вода: клеточный поток по воксельному миру (бывший water.c). В пустой клетке лежит от 0 до 8 долей воды;
//! она падает вниз, растекается по бокам, затапливает комнаты и тушит огонь.
use crate::ffi::*;
use crate::phys::emit;
use crate::types::*;
use crate::world::{puff, rng_next, spawn_debris, WATER_QUIET};

const TICK: f32 = 1.0 / 30.0;

#[no_mangle]
pub unsafe extern "C" fn water_reset(w: *mut World) {
    let w = &mut *w;
    core::ptr::write_bytes(w.water.as_mut_ptr(), 0, VOL);
    core::ptr::write_bytes(w.listed.as_mut_ptr(), 0, VOL / 8);
    w.nwet = 0;
    w.nsource = 0;
    w.water_wait = 0.0;
    w.water_tick = 0;
}
#[no_mangle]
pub unsafe extern "C" fn water_rebuild(w: *mut World) {
    let w = &mut *w;
    core::ptr::write_bytes(w.listed.as_mut_ptr(), 0, VOL / 8);
    w.nwet = 0;
    let mut i = 0;
    while i < VOL && (w.nwet as usize) < MAX_WET {
        if w.water[i] != 0 {
            w.listed[i >> 3] |= 1 << (i & 7);
            w.wet[w.nwet as usize] = i as i32;
            w.nwet += 1;
        }
        i += 1;
    }
}
static mut WATER_CHANGED: bool = false;
static mut QUIET_FOR: f32 = 0.0;
#[inline]
fn add(w: &mut World, i: usize, amount: i32) {
    unsafe { WATER_CHANGED = true; }
    if w.listed[i >> 3] & (1 << (i & 7)) == 0 {
        if w.nwet as usize >= MAX_WET {
            return;
        }
        w.listed[i >> 3] |= 1 << (i & 7);
        w.wet[w.nwet as usize] = i as i32;
        w.nwet += 1;
    }
    let v = w.water[i] as i32 + amount;
    w.water[i] = (if v > WATER_FULL { WATER_FULL } else { v }) as u8;
}
#[no_mangle]
pub unsafe extern "C" fn water_put(w: *mut World, x: i32, y: i32, z: i32, level: i32) {
    let w = &mut *w;
    if !inside(x, y, z) || y < GROUND || level <= 0 || w.v[idx(x, y, z)] != AIR {
        return;
    }
    let i = idx(x, y, z);
    let cur = w.water[i] as i32;
    WATER_QUIET = false;
    add(w, i, level - cur);
    if y + 1 > w.top {
        w.top = y + 1;
    }
}
#[no_mangle]
pub unsafe extern "C" fn water_box(w: *mut World, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
    for y in y0..=y1 {
        for z in z0..=z1 {
            for x in x0..=x1 {
                water_put(w, x, y, z, WATER_FULL);
            }
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn water_source(w: *mut World, x: i32, y: i32, z: i32, amount: i32) {
    let w = &mut *w;
    if (w.nsource as usize) < MAX_SOURCES {
        let n = w.nsource as usize;
        w.source[n] = Source { x, y, z, left: amount, on: false, spray: 0.0 };
        w.nsource += 1;
    }
}

/// Гидранты: выбитый бьёт вверх столбом, который падает и растекается.
unsafe fn sources(wp: *mut World) {
    let w = &mut *wp;
    for s in 0..w.nsource as usize {
        let (qx, qy, qz) = (w.source[s].x, w.source[s].y, w.source[s].z);
        if !w.source[s].on {
            if w.v[idx(qx, qy, qz)] != AIR {
                continue;
            }
            w.source[s].on = true;
        }
        if w.source[s].left <= 0 {
            continue;
        }
        let mut k = 2;
        while k <= 5 && w.source[s].left > 0 {
            let x = qx + (rng_next(wp) % 3) as i32 - 1;
            let z = qz + (rng_next(wp) % 3) as i32 - 1;
            let y = qy + k;
            if inside(x, y, z) && w.v[idx(x, y, z)] == AIR {
                let room = WATER_FULL - w.water[idx(x, y, z)] as i32;
                water_put(wp, x, y, z, WATER_FULL);
                w.source[s].left -= room;
            }
            k += 1;
        }
        let at = [qx as f32 + 0.5, qy as f32 + 1.0, qz as f32 + 0.5];
        if rng_next(wp) % 3 == 0 && (w.ndebris as usize) < MAX_DEBRIS - 100 {
            let from = [at[0], at[1] - 3.0, at[2]];
            spawn_debris(wp, at.as_ptr(), WATER, from.as_ptr(), 9.0);
        }
    }
}

unsafe fn extinguish(wp: *mut World) {
    let w = &mut *wp;
    let mut keep = 0usize;
    for q in 0..w.nburn as usize {
        let b = w.burn[q];
        let i = b.i as usize;
        let (x, y, z) = (i % SX, i / LAYER, i / SX % SZ);
        let wet = (x > 0 && w.water[i - 1] != 0)
            || (x < SX - 1 && w.water[i + 1] != 0)
            || (z > 0 && w.water[i - SX] != 0)
            || (z < SZ - 1 && w.water[i + SX] != 0)
            || (y < SY - 1 && w.water[i + LAYER] != 0)
            || (y > 0 && w.water[i - LAYER] != 0);
        if wet && w.v[i] == BURNING {
            w.v[i] = b.was;
            if rng_next(wp) % 4 == 0 {
                let p = [x as f32 + 0.5, y as f32 + 1.5, z as f32 + 0.5];
                puff(wp, p.as_ptr(), 0.8, 0.9, false);
            }
            continue;
        }
        w.burn[keep] = b;
        keep += 1;
    }
    w.nburn = keep as i32;
}

unsafe fn tick(wp: *mut World) {
    WATER_CHANGED = false;
    (*wp).water_tick = (*wp).water_tick.wrapping_add(1);
    sources(wp);
    let w = &mut *wp;
    let n = w.nwet as usize; // появившиеся в этот такт потекут в следующий
    const SIDE: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];
    for k in 0..n {
        // то с начала, то с конца, чтобы не текло в одну сторону
        let i = w.wet[if w.water_tick & 1 != 0 { k } else { n - 1 - k }] as usize;
        let mut level = w.water[i] as i32;
        if level == 0 {
            continue;
        }
        let (x, y, z) = ((i % SX) as i32, (i / LAYER) as i32, (i / SX % SZ) as i32);
        if w.v[i] != AIR {
            // сюда встала стена или обломок: воду выдавило вверх
            if y < SY as i32 - 1 && w.v[i + LAYER] == AIR {
                add(w, i + LAYER, level);
            }
            w.water[i] = 0;
            continue;
        }
        if y > GROUND && w.v[i - LAYER] == AIR && (w.water[i - LAYER] as i32) < WATER_FULL {
            let mut mv = WATER_FULL - w.water[i - LAYER] as i32;
            if mv > level {
                mv = level;
            }
            add(w, i - LAYER, mv);
            level -= mv;
        }
        let turn = rng_next(wp);
        let mut d = 0u32;
        while d < 4 && level > 0 {
            let s = SIDE[(d.wrapping_add(turn) & 3) as usize];
            let (nx, nz) = (x + s[0], z + s[1]);
            if nx < 0 || nz < 0 || nx >= SX as i32 || nz >= SZ as i32 {
                // утекла за край карты
                if turn & 16 != 0 {
                    level -= 1;
                }
                d += 1;
                continue;
            }
            let j = (i as i32 + s[0] + s[1] * SX as i32) as usize;
            if w.v[j] != AIR {
                d += 1;
                continue;
            }
            let diff = level - w.water[j] as i32;
            if diff >= 2 {
                let mv = diff / 2;
                add(w, j, mv);
                level -= mv;
            } else if w.water[j] == 0 && y > GROUND && w.v[j - LAYER] == AIR && (w.water[j - LAYER] as i32) < WATER_FULL {
                add(w, j, level); // перелив через край
                level = 0;
            } else if diff == 1 {
                // дальше ниже — пропускаем долю туда, иначе вода лежит ступенькой
                let (fx, fz) = (nx + s[0], nz + s[1]);
                if fx >= 0 && fz >= 0 && fx < SX as i32 && fz < SZ as i32 {
                    let f = (j as i32 + s[0] + s[1] * SX as i32) as usize;
                    if w.v[f] == AIR && w.water[f] as i32 + 2 <= level {
                        add(w, j, 1);
                        level -= 1;
                    }
                }
            }
            d += 1;
        }
        // тонкая плёнка уходит в землю и высыхает
        if level == 1 && (y == GROUND || w.v[i - LAYER] != AIR) && rng_next(wp) % (if y == GROUND { 130 } else { 260 }) == 0 {
            level = 0;
        }
        if w.water[i] != level as u8 {
            WATER_CHANGED = true;
        }
        w.water[i] = level as u8;
    }
    let mut keep = 0usize;
    for k in 0..w.nwet as usize {
        let i = w.wet[k] as usize;
        if w.water[i] != 0 {
            w.wet[keep] = i as i32;
            keep += 1;
        } else {
            w.listed[i >> 3] &= !(1u8 << (i & 7));
        }
    }
    w.nwet = keep as i32;
    if w.nburn != 0 {
        extinguish(wp);
    }
    if !WATER_CHANGED {
        WATER_QUIET = true; // вода улеглась: пока в мире ничего не ломают, считать её незачем
    }
}

#[no_mangle]
pub unsafe extern "C" fn water_step(wp: *mut World, dt: f32) {
    (*wp).water_wait += dt;
    let mut n = 0;
    while (*wp).water_wait >= TICK && n < 2 {
        (*wp).water_wait -= TICK;
        QUIET_FOR += TICK;
        if QUIET_FOR > 3.0 {
            WATER_QUIET = false; // раз в несколько секунд всё равно проверяем
            QUIET_FOR = 0.0;
        }
        if ((*wp).nwet != 0 || (*wp).nsource != 0) && !WATER_QUIET {
            tick(wp);
        }
        n += 1;
    }
    if (*wp).water_wait > TICK {
        (*wp).water_wait = TICK;
    }
}

#[no_mangle]
pub unsafe extern "C" fn water_at(w: *const World, p: *const f32) -> bool {
    let w = &*w;
    let p = core::slice::from_raw_parts(p, 3);
    let (x, y, z) = (floorf(p[0]) as i32, floorf(p[1]) as i32, floorf(p[2]) as i32);
    if !inside(x, y, z) {
        return false;
    }
    let level = w.water[idx(x, y, z)] as i32;
    level != 0 && w.v[idx(x, y, z)] == AIR && (level >= WATER_FULL - 1 || p[1] - y as f32 <= level as f32 / WATER_FULL as f32)
}

/// Куда тянет течение: в сторону, где воды на том же уровне меньше.
#[no_mangle]
pub unsafe extern "C" fn water_flow(w: *const World, p: *const f32, out: *mut f32) {
    let w = &*w;
    let p = core::slice::from_raw_parts(p, 3);
    let out = core::slice::from_raw_parts_mut(out, 2);
    out[0] = 0.0;
    out[1] = 0.0;
    let (x, y, z) = (floorf(p[0]) as i32, floorf(p[1]) as i32, floorf(p[2]) as i32);
    if !inside(x, y, z) {
        return;
    }
    let here = w.water[idx(x, y, z)] as i32;
    if here == 0 {
        return;
    }
    for axis in 0..2 {
        let mut s = -1;
        while s <= 1 {
            let nx = x + if axis != 0 { 0 } else { s * 2 };
            let nz = z + if axis != 0 { s * 2 } else { 0 };
            if nx >= 0 && nz >= 0 && nx < SX as i32 && nz < SZ as i32 {
                let i = idx(nx, y, nz);
                if w.v[i] == AIR && (w.water[i] as i32) < here {
                    out[axis] += (s * (here - w.water[i] as i32)) as f32 / WATER_FULL as f32;
                }
            }
            s += 2;
        }
    }
}

/// Взрыв в воде: часть воды разлетается брызгами.
#[no_mangle]
pub unsafe extern "C" fn water_splash(wp: *mut World, c: *const f32, r: f32) {
    WATER_QUIET = false;
    let w = &mut *wp;
    if w.nwet == 0 {
        return;
    }
    let c = core::slice::from_raw_parts(c, 3);
    let big = ceilf(r) as i32;
    let (cx, cy, cz) = (c[0] as i32, c[1] as i32, c[2] as i32);
    let mut spray = 0;
    for y in cy - big..=cy + big {
        for z in cz - big..=cz + big {
            for x in cx - big..=cx + big {
                if !inside(x, y, z) || y < GROUND || w.water[idx(x, y, z)] == 0 {
                    continue;
                }
                let dx = x as f32 + 0.5 - c[0];
                let dy = y as f32 + 0.5 - c[1];
                let dz = z as f32 + 0.5 - c[2];
                if dx * dx + dy * dy + dz * dz > r * r {
                    continue;
                }
                w.water[idx(x, y, z)] /= 2;
                if rng_next(wp) % 5 == 0 && spray < 140 {
                    let at = [x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5];
                    spawn_debris(wp, at.as_ptr(), WATER, c.as_ptr(), r * 3.5);
                    spray += 1;
                }
            }
        }
    }
    if spray > 8 {
        for _ in 0..6 {
            puff(wp, c.as_ptr(), r, r * 0.3, false);
        }
        emit(wp, EV_SPLASH as i32, c.as_ptr(), clampf(spray as f32 / 60.0, 0.3, 1.0), WATER);
    }
}
