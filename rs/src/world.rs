//! Воксельный мир: постройки, взрывы, опора, обрушение, огонь, обломки (бывший world.c).
use crate::ffi::*;
use crate::phys::{emit, phys_blast, phys_reset, phys_step, phys_wake, settle_local};
use crate::car::{car_blast, car_update};
use crate::drone::{bot_blast, bots_update, drone_blast, drone_update, uav_update};
use crate::types::*;

#[no_mangle]
pub unsafe extern "C" fn rng_next(w: *mut World) -> u32 {
    let w = &mut *w;
    let mut x = w.rng;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    w.rng = x;
    x
}
#[no_mangle]
pub unsafe extern "C" fn rng_f(w: *mut World) -> f32 {
    (rng_next(w) >> 8) as f32 / 16777216.0
}
#[inline(always)]
unsafe fn rn(w: &mut World) -> u32 {
    rng_next(w as *mut World)
}
#[inline(always)]
unsafe fn rf(w: &mut World) -> f32 {
    rng_f(w as *mut World)
}

#[no_mangle]
pub unsafe extern "C" fn world_reset(w: *mut World) {
    *core::ptr::addr_of_mut!(SBOX) = NO_BOX;
    *core::ptr::addr_of_mut!(CBOX) = NO_BOX;
    WATER_QUIET = false;
    crate::stream::stream_end();
    phys_reset(w);
    crate::water::water_reset(w);
    let w = &mut *w;
    w.ncar = 0;
    core::ptr::write_bytes(&mut w.drone as *mut Drone, 0, 1);
    core::ptr::write_bytes(w.uav.as_mut_ptr(), 0, MAX_UAV);
    core::ptr::write_bytes(w.bot.as_mut_ptr(), 0, MAX_BOTS);
    w.uav_shot = 0;
    w.bots_lost = 0;
    w.bots_shots = 0;
    core::ptr::write_bytes(w.v.as_mut_ptr(), AIR, VOL);
    core::ptr::write_bytes(w.v.as_mut_ptr(), EARTH, SX * SZ * GROUND as usize);
    w.ndebris = 0;
    w.nsmoke = 0;
    w.nflash = 0;
    w.nburn = 0;
    w.nevent = 0;
    w.npending = 0;
    w.burn_tick = 0.0;
    w.settle_wait = 0.0;
    w.burnt = false;
    w.rng = 0x9E3779B9;
    w.top = GROUND;
    w.initial_high = 0;
    w.dirty = false;
    w.nregions = 0;
    w.nlamps = 0;
    w.ground = EARTH;
    w.stream = false;
    w.ox = 0;
    w.oz = 0;
    w.fog_on = false;
    w.sun = [-0.80, 0.50, -0.33];
}

#[no_mangle]
pub unsafe extern "C" fn set_voxel(w: *mut World, x: i32, y: i32, z: i32, m: u8) {
    let w = &mut *w;
    if inside(x, y, z) && y >= GROUND {
        w.v[idx(x, y, z)] = m;
        if m == AIR {
            mark_damage(x, y, z, x, y, z);
        }
        if m != AIR && y + 1 > w.top {
            w.top = y + 1;
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn fill(w: *mut World, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, m: u8) {
    for y in y0..=y1 {
        for z in z0..=z1 {
            for x in x0..=x1 {
                set_voxel(w, x, y, z, m);
            }
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn count_high(w: *const World) -> i32 {
    let w = &*w;
    let end = SX * SZ * if (w.top as usize) < SY { w.top as usize } else { SY };
    let mut n = 0;
    for i in SX * SZ * LINE as usize..end {
        n += (w.v[i] != AIR) as i32;
    }
    n
}
#[no_mangle]
pub unsafe extern "C" fn demolished(w: *const World) -> f32 {
    if (*w).initial_high == 0 {
        return 0.0;
    }
    clampf(1.0 - count_high(w) as f32 / (*w).initial_high as f32, 0.0, 1.0)
}

/// Слои постройки сверху вниз: наибольшая нагрузка и самый нижний слой сверх limit.
unsafe fn layer_loads(w: &World, g0: &Region, limit: f32, weak: Option<&mut i32>) -> f32 {
    let mut c = *g0;
    if c.x0 < 0 { c.x0 = 0; }
    if c.z0 < 0 { c.z0 = 0; }
    if c.x1 > SX as i32 - 1 { c.x1 = SX as i32 - 1; }
    if c.z1 > SZ as i32 - 1 { c.z1 = SZ as i32 - 1; }
    if c.x0 > c.x1 || c.z0 > c.z1 {
        return 0.0;
    }
    let mut weak = weak;
    let mut above = 0i32;
    let mut worst = 0.0f32;
    let top = if (w.top as usize) < SY { w.top } else { SY as i32 };
    let mut y = top - 1;
    while y >= GROUND {
        let mut n = 0i32;
        for z in c.z0..=c.z1 {
            let a = idx(c.x0, y, z);
            let b = idx(c.x1, y, z);
            for i in a..=b {
                n += (w.v[i] != AIR) as i32;
            }
        }
        if n > 0 && above > 150 {
            let load = above as f32 / n as f32;
            if load > worst {
                worst = load;
            }
            if load > limit {
                if let Some(wk) = weak.as_deref_mut() {
                    *wk = y;
                }
            }
        }
        above += n;
        y -= 1;
    }
    worst
}
#[no_mangle]
pub unsafe extern "C" fn region_seal(w: *mut World, r: i32) {
    let w = &mut *w;
    let limit = layer_loads(w, &w.region[r as usize], 1e30, None) * 2.0;
    w.region[r as usize].limit = if limit > 60.0 { limit } else { 60.0 };
}
#[no_mangle]
pub unsafe extern "C" fn seal(w: *mut World) {
    let wr = &mut *w;
    wr.initial_high = count_high(w);
    if wr.nregions == 0 {
        // одно здание: берём границы построенного, а не всю карту (иначе каждая проверка этажей читает десятки миллионов клеток)
        let (mut x0, mut z0, mut x1, mut z1) = (SX as i32, SZ as i32, -1i32, -1i32);
        for y in GROUND + 2..SY as i32 {
            for z in 0..SZ as i32 {
                let row = idx(0, y, z);
                let cells = &wr.v[row..row + SX];
                let mut first = SX;
                for (x, c) in cells.iter().enumerate() {
                    if *c != AIR {
                        first = x;
                        break;
                    }
                }
                if first == SX {
                    continue;
                }
                let mut last = first;
                for x in (first..SX).rev() {
                    if cells[x] != AIR {
                        last = x;
                        break;
                    }
                }
                if (first as i32) < x0 { x0 = first as i32; }
                if (last as i32) > x1 { x1 = last as i32; }
                if z < z0 { z0 = z; }
                if z > z1 { z1 = z; }
            }
        }
        wr.region[0] = if x1 < 0 {
            Region { x0: 0, z0: 0, x1: SX as i32 - 1, z1: SZ as i32 - 1, limit: 0.0 }
        } else {
            Region { x0: x0 - 2, z0: z0 - 2, x1: x1 + 2, z1: z1 + 2, limit: 0.0 }
        };
        wr.nregions = 1;
    }
    for r in 0..wr.nregions as usize {
        let limit = layer_loads(wr, &wr.region[r], 1e30, None) * 2.0;
        wr.region[r].limit = if limit > 60.0 { limit } else { 60.0 };
    }
}

/// Где с прошлой проверки что-то убрали из мира: проверять отрыв кусков и перегрузку этажей нужно только там.
/// Коробка: x0, y0, z0, x1, y1, z1; пустая — когда x0 > x1.
pub(crate) const NO_BOX: [i32; 6] = [i32::MAX, i32::MAX, i32::MAX, i32::MIN, i32::MIN, i32::MIN];
pub(crate) static mut SBOX: [i32; 6] = NO_BOX; // для поиска оторванных кусков
pub(crate) static mut CBOX: [i32; 6] = NO_BOX; // для проверки этажей
pub(crate) static mut WATER_QUIET: bool = false;
pub(crate) fn box_add(b: &mut [i32; 6], r: &[i32; 6]) {
    for k in 0..3 {
        if r[k] < b[k] { b[k] = r[k]; }
        if r[k + 3] > b[k + 3] { b[k + 3] = r[k + 3]; }
    }
}
pub(crate) fn box_empty(b: &[i32; 6]) -> bool {
    b[0] > b[3]
}
pub(crate) fn box_hits(b: &[i32; 6], r: &[i32; 6]) -> bool {
    b[0] <= r[3] && r[0] <= b[3] && b[1] <= r[4] && r[1] <= b[4] && b[2] <= r[5] && r[2] <= b[5]
}
/// Запомнить, что в этом ящике кубики убирали.
pub unsafe fn mark_damage(x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
    let r = [x0, y0, z0, x1, y1, z1];
    box_add(&mut *core::ptr::addr_of_mut!(SBOX), &r);
    box_add(&mut *core::ptr::addr_of_mut!(CBOX), &r);
    WATER_QUIET = false;
}
/// Неизвестно где: проверить весь мир (так делают тесты, которые правят мир напрямую).
#[no_mangle]
pub unsafe extern "C" fn mark_damage_all() {
    mark_damage(0, 0, 0, SX as i32 - 1, SY as i32 - 1, SZ as i32 - 1);
}

pub(crate) static mut SEEN: [u8; VOL] = [0; VOL];
pub(crate) static mut STACK: [i32; VOL] = [0; VOL];

/// Убирает всё, что ни на что не опирается; возвращает число убранных (кроме листвы).
#[no_mangle]
pub unsafe extern "C" fn prune(w: *mut World) -> i32 {
    let w = &mut *w;
    let seen = &mut SEEN;
    let stack = &mut STACK;
    core::ptr::write_bytes(seen.as_mut_ptr(), 0, VOL);
    let mut sp = 0usize;
    let mut removed = 0i32;
    let base = SX * SZ * (GROUND as usize - 1);
    for i in base..base + SX * SZ {
        seen[i] = 1;
        stack[sp] = i as i32;
        sp += 1;
    }
    while sp > 0 {
        sp -= 1;
        let i = stack[sp];
        let (x, y, z) = coords(i as usize);
        let nb = [
            if x > 0 { i - 1 } else { -1 },
            if x < SX as i32 - 1 { i + 1 } else { -1 },
            if z > 0 { i - SX as i32 } else { -1 },
            if z < SZ as i32 - 1 { i + SX as i32 } else { -1 },
            if y > 0 { i - LAYER as i32 } else { -1 },
            if y < SY as i32 - 1 { i + LAYER as i32 } else { -1 },
        ];
        for k in 0..6 {
            let j = nb[k];
            if j >= 0 && seen[j as usize] == 0 && w.v[j as usize] != AIR {
                seen[j as usize] = 1;
                stack[sp] = j;
                sp += 1;
            }
        }
    }
    for i in SX * SZ * GROUND as usize..VOL {
        if w.v[i] != AIR && seen[i] == 0 {
            removed += (w.v[i] != LEAF) as i32;
            w.v[i] = AIR;
        }
    }
    removed
}

static mut RUBBLE_BUDGET: i32 = 0;

/// Осевший обломок становится кубиком щебня: развалины остаются кучами.
unsafe fn rubble_settle(w: &mut World, d: &Debris) -> bool {
    if RUBBLE_BUDGET <= 0 || matches!(d.mat, WATER | LEAF | BURNING | LAMPGLASS | AIR) {
        return false;
    }
    if rn(w) % 2 != 0 {
        return false;
    }
    let (x, y, z) = (d.pos[0] as i32, d.pos[1] as i32, d.pos[2] as i32);
    if !inside(x, y, z) || y < GROUND || y > GROUND + 40 || w.v[idx(x, y, z)] != AIR {
        return false;
    }
    let under = y == GROUND || (y > 0 && w.v[idx(x, y - 1, z)] != AIR && w.v[idx(x, y - 1, z)] != WATER);
    if !under {
        return false;
    }
    let p = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5];
    if crate::water::water_at(w as *const World, p.as_ptr()) {
        return false;
    }
    set_voxel(w as *mut World, x, y, z, d.mat);
    w.dirty = true;
    RUBBLE_BUDGET -= 1;
    true
}

#[no_mangle]
pub unsafe extern "C" fn spawn_debris(w: *mut World, p: *const f32, m: u8, from: *const f32, power: f32) {
    let w = &mut *w;
    if w.ndebris as usize >= MAX_DEBRIS {
        return;
    }
    let p = core::slice::from_raw_parts(p, 3);
    let from = core::slice::from_raw_parts(from, 3);
    let d = [p[0] - from[0], p[1] - from[1], p[2] - from[2]];
    let mut l = sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
    if l < 0.5 {
        l = 0.5;
    }
    let mut b = Debris { pos: [0.0; 3], vel: [0.0; 3], life: 0.0, mat: 0 };
    for k in 0..3 {
        let a = 0.4 + rf(w);
        let c = (rf(w) - 0.5) * 6.0;
        b.vel[k] = d[k] / l * power * a + c;
        b.pos[k] = p[k];
    }
    b.vel[1] += 5.0;
    b.mat = if m == BURNING { DARKWOOD } else { m };
    b.life = 1.2 + rf(w) * 2.2;
    let n = w.ndebris as usize;
    w.debris[n] = b;
    w.ndebris += 1;
}
unsafe fn cell_debris(w: &mut World, i: usize, m: u8, from: &[f32; 3], power: f32) {
    let (x, y, z) = coords(i);
    let p = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5];
    spawn_debris(w as *mut World, p.as_ptr(), m, from.as_ptr(), power);
}
#[no_mangle]
pub unsafe extern "C" fn puff(w: *mut World, at: *const f32, spread: f32, radius: f32, fire: bool) {
    let w = &mut *w;
    if w.nsmoke as usize >= MAX_SMOKE {
        return;
    }
    let at = core::slice::from_raw_parts(at, 3);
    let mut s = Puff { pos: [0.0; 3], vel: [0.0; 3], radius: 0.0, life: 0.0, max: 0.0, fire };
    for k in 0..3 {
        s.pos[k] = at[k] + (rf(w) - 0.5) * spread;
    }
    s.vel[0] = (rf(w) - 0.5) * 5.0;
    s.vel[1] = 1.0 + rf(w) * 3.0;
    s.vel[2] = (rf(w) - 0.5) * 5.0;
    s.max = if fire { 0.5 + rf(w) * 0.6 } else { 1.0 + rf(w) * 1.6 };
    s.radius = radius * (0.6 + rf(w) * 0.7);
    s.life = s.max;
    let n = w.nsmoke as usize;
    w.smoke[n] = s;
    w.nsmoke += 1;
}

#[no_mangle]
pub extern "C" fn flammable(m: u8) -> bool {
    matches!(m, WOOD | DARKWOOD | PARQUET | BOOKS | GOODS | CARPET | LEAF | TRUNK | ROOF)
}
#[no_mangle]
pub unsafe extern "C" fn ignite(w: *mut World, i: i32) {
    let w = &mut *w;
    if w.nburn as usize >= MAX_BURN || !flammable(w.v[i as usize]) {
        return;
    }
    let m = w.v[i as usize];
    let life = if m == LEAF { 1.0 } else if m == CARPET || m == BOOKS || m == GOODS { 2.5 } else { 4.5 };
    let n = w.nburn as usize;
    w.burn[n] = Burn { i, time: 0.0, life: life * (0.7 + rf(w) * 0.8), was: m };
    w.nburn += 1;
    w.v[i as usize] = BURNING;
}
/// Бочка с топливом: взрыв с маленькой задержкой, чтобы шла цепная реакция.
unsafe fn queue_barrel(w: &mut World, i: usize) {
    let (x, y, z) = coords(i);
    for k in 0..w.npending as usize {
        let dx = w.pending[k].pos[0] - x as f32;
        let dy = w.pending[k].pos[1] - y as f32;
        let dz = w.pending[k].pos[2] - z as f32;
        if dx * dx + dy * dy + dz * dz < 25.0 {
            return;
        }
    }
    if w.npending < 16 {
        let delay = 0.1 + rf(w) * 0.15;
        let n = w.npending as usize;
        w.pending[n] = Pending { pos: [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5], delay };
        w.npending += 1;
    }
}
/// Кубик разрушен ударом: осколки, звук взрыва бочки.
#[no_mangle]
pub unsafe extern "C" fn break_voxel(w: *mut World, i: i32) {
    let w = &mut *w;
    let m = w.v[i as usize];
    if m == AIR {
        return;
    }
    if m == BARREL {
        queue_barrel(w, i as usize);
    }
    let (x, y, z) = coords(i as usize);
    w.v[i as usize] = AIR;
    mark_damage(x, y, z, x, y, z);
    if rn(w) % 100 < 30 {
        let from = [x as f32, y as f32 + 2.0, z as f32];
        cell_debris(w, i as usize, m, &from, 6.0);
    }
}

static mut CRUSH_RR: usize = 0;
unsafe fn crush_weak_layers(w: &mut World) {
    // проверяем только здания, рядом с которыми что-то разрушили, и по одному дополнительному за вызов (на случай нагрузки от обломков)
    let hit = *core::ptr::addr_of!(CBOX);
    *core::ptr::addr_of_mut!(CBOX) = NO_BOX;
    let nr = w.nregions as usize;
    if nr == 0 {
        return;
    }
    CRUSH_RR = (CRUSH_RR + 1) % nr;
    let rr = CRUSH_RR;
    for r in 0..nr {
        let mut cr = w.region[r];
        if cr.x0 < 0 { cr.x0 = 0; }
        if cr.z0 < 0 { cr.z0 = 0; }
        if cr.x1 > SX as i32 - 1 { cr.x1 = SX as i32 - 1; }
        if cr.z1 > SZ as i32 - 1 { cr.z1 = SZ as i32 - 1; }
        if cr.x0 > cr.x1 || cr.z0 > cr.z1 {
            continue;
        }
        if r != rr && !box_hits(&hit, &[cr.x0 - 2, 0, cr.z0 - 2, cr.x1 + 2, SY as i32, cr.z1 + 2]) {
            continue;
        }
        let mut weak = -1i32;
        let reg = w.region[r];
        layer_loads(w, &reg, reg.limit, Some(&mut weak));
        if weak < 0 {
            continue;
        }
        for z in cr.z0..=cr.z1 {
            let a = idx(cr.x0, weak, z);
            let b = idx(cr.x1, weak, z);
            for i in a..=b {
                let m = w.v[i];
                if m == AIR {
                    continue;
                }
                w.v[i] = AIR;
                let (_, _, zz) = coords(i);
                let (x, _, _) = coords(i);
                let from = [x as f32, weak as f32 - 1.0, zz as f32];
                if rn(w) % 3 == 0 {
                    cell_debris(w, i, m, &from, 4.0);
                }
            }
        }
        mark_damage(cr.x0, weak - 1, cr.z0, cr.x1, weak + 1, cr.z1);
        w.dirty = true;
    }
    if w.dirty {
        settle_local(w as *mut World);
    }
}
unsafe fn settle(w: &mut World) {
    w.dirty = false;
    settle_local(w as *mut World);
}

#[no_mangle]
pub unsafe extern "C" fn blast(wp: *mut World, c: *const f32, r: f32) -> i32 {
    let w = &mut *wp;
    let c = [*c, *c.add(1), *c.add(2)];
    let mut removed = 0i32;
    let big = ceilf(r * 1.9) as i32;
    let (cx, cy, cz) = (c[0] as i32, c[1] as i32, c[2] as i32);
    let y0 = if cy - big > GROUND { cy - big } else { GROUND };
    let y1 = if cy + big < SY as i32 - 1 { cy + big } else { SY as i32 - 1 };
    let mut hit = 0u8;
    mark_damage(cx - big, y0, cz - big, cx + big, y1, cz + big);
    drone_blast(wp, c.as_ptr(), r);
    bot_blast(wp, c.as_ptr(), r);
    car_blast(wp, c.as_ptr(), r); // припаркованные машины становятся живыми и разлетаются
    for y in y0..=y1 {
        for z in cz - big..=cz + big {
            for x in cx - big..=cx + big {
                if !inside(x, y, z) {
                    continue;
                }
                let i = idx(x, y, z);
                let m = w.v[i];
                if m == AIR {
                    continue;
                }
                let k = if m == GLASS || m == LAMP {
                    1.45
                } else if m == WOOD || (m >= DARKWOOD && m <= GOODS) {
                    1.2
                } else if m == CONCRETE {
                    0.85
                } else if m == METAL {
                    0.72
                } else {
                    1.0
                };
                let dx = x as f32 + 0.5 - c[0];
                let dy = y as f32 + 0.5 - c[1];
                let dz = z as f32 + 0.5 - c[2];
                let dist = sqrtf(dx * dx + dy * dy + dz * dz);
                if dist <= r * k {
                    if m == BARREL {
                        queue_barrel(w, i);
                    }
                    w.v[i] = AIR;
                    hit = m;
                    removed += 1;
                    if rn(w) % 4 == 0 {
                        cell_debris(w, i, m, &c, r * 3.0);
                    }
                } else if r > 4.0 {
                    // вокруг взрыва — огонь, бочки детонируют
                    if dist <= r * 1.5 && m == BARREL {
                        queue_barrel(w, i);
                    } else if dist <= r * 1.75 && flammable(m) && rn(w) % 100 < 9 {
                        ignite(wp, i as i32);
                    }
                }
            }
        }
    }
    if r > 4.0 {
        // ударная волна: стёкла и плафоны в радиусе втрое больше воронки бьются, чем дальше, тем реже
        let reach = ceilf(r * 3.4) as i32;
        let wy0 = if cy - reach > GROUND { cy - reach } else { GROUND };
        let wy1 = if cy + reach < SY as i32 - 1 { cy + reach } else { SY as i32 - 1 };
        for y in wy0..=wy1 {
            for z in cz - reach..=cz + reach {
                for x in cx - reach..=cx + reach {
                    if !inside(x, y, z) {
                        continue;
                    }
                    let i = idx(x, y, z);
                    let m = w.v[i];
                    if m != GLASS && m != LAMPGLASS {
                        continue;
                    }
                    let dx = x as f32 + 0.5 - c[0];
                    let dy = y as f32 + 0.5 - c[1];
                    let dz = z as f32 + 0.5 - c[2];
                    let t = sqrtf(dx * dx + dy * dy + dz * dz) / (r * 3.4);
                    if t >= 1.0 || rf(w) < t * t {
                        continue;
                    }
                    w.v[i] = AIR;
                    removed += 1;
                    if rn(w) % 3 == 0 {
                        cell_debris(w, i, m, &c, r * 1.4);
                    }
                }
            }
        }
    }
    if removed != 0 {
        phys_wake(wp, c.as_ptr(), r + 3.0);
        settle(w);
    }
    phys_blast(wp, c.as_ptr(), r); // после отделения, чтобы новые куски тоже разлетелись
    crate::water::water_splash(wp, c.as_ptr(), r);
    if r > 4.0 {
        let mut near = false;
        for f in 0..w.nflash as usize {
            let mut d = 0.0;
            for k in 0..3 {
                d += (w.flash[f].pos[k] - c[k]) * (w.flash[f].pos[k] - c[k]);
            }
            if d < 196.0 {
                near = true;
            }
        }
        if !near && w.nflash < 3 {
            let n = w.nflash as usize;
            w.flash[n] = Flash { pos: c, life: 0.45 };
            w.nflash += 1;
        }
        for n in 0..26 {
            puff(wp, c.as_ptr(), r * 0.9, r * 0.35, n < 10);
        }
        emit(wp, EV_BLAST as i32, c.as_ptr(), clampf(r / 7.0, 0.5, 1.0), hit);
    }
    if removed != 0 && r <= 4.0 {
        puff(wp, c.as_ptr(), 1.0, 0.8, false);
        emit(wp, EV_BREAK as i32, c.as_ptr(), 0.5, hit);
    }
    removed
}
#[no_mangle]
pub unsafe extern "C" fn after_damage(w: *mut World) {
    crush_weak_layers(&mut *w);
}

unsafe fn burn_step(w: &mut World) {
    let tick = 0.25f32;
    let mut keep = 0usize;
    let n = w.nburn as usize;
    for q in 0..n {
        let mut b = w.burn[q];
        if w.v[b.i as usize] != BURNING {
            continue; // выбило взрывом
        }
        b.time += tick;
        let (x, y, z) = coords(b.i as usize);
        if b.time > 0.5 && rn(w) % 100 < (if b.was == LEAF { 38 } else { 12 }) {
            const NB: [[i32; 3]; 7] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1], [0, 2, 0]];
            let d = NB[(rn(w) % 7) as usize];
            if inside(x + d[0], y + d[1], z + d[2]) {
                let j = idx(x + d[0], y + d[1], z + d[2]);
                if w.v[j] == BARREL {
                    queue_barrel(w, j);
                } else if flammable(w.v[j]) {
                    ignite(w as *mut World, j as i32);
                }
            }
        }
        let p = [x as f32 + 0.5, y as f32 + 1.2, z as f32 + 0.5];
        if rn(w) % 100 < 7 {
            puff(w as *mut World, p.as_ptr(), 0.6, 0.7, true);
        } else if rn(w) % 100 < 3 {
            puff(w as *mut World, p.as_ptr(), 1.0, 1.3, false);
        }
        if b.time >= b.life {
            w.v[b.i as usize] = AIR;
            let (bx, by, bz) = coords(b.i as usize);
            mark_damage(bx, by, bz, bx, by, bz);
            w.burnt = true;
            continue;
        }
        w.burn[keep] = b;
        keep += 1;
    }
    // новые очаги, добавленные во время обхода
    for q in n..w.nburn as usize {
        w.burn[keep] = w.burn[q];
        keep += 1;
    }
    w.nburn = keep as i32;
    if w.nburn != 0 {
        let b = w.burn[(rn(w) % w.nburn as u32) as usize];
        let (x, y, z) = coords(b.i as usize);
        let p = [x as f32, y as f32, z as f32];
        emit(w as *mut World, EV_IGNITE as i32, p.as_ptr(), clampf(w.nburn as f32 / 60.0, 0.2, 1.0), 0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn world_step(wp: *mut World, dt: f32) -> f32 {
    RUBBLE_BUDGET = 6;
    let w = &mut *wp;
    // отложенные взрывы бочек
    let mut q = 0i32;
    while q < w.npending {
        w.pending[q as usize].delay -= dt;
        if w.pending[q as usize].delay > 0.0 {
            q += 1;
            continue;
        }
        let c = w.pending[q as usize].pos;
        mark_damage(c[0] as i32 - 2, c[1] as i32 - 4, c[2] as i32 - 2, c[0] as i32 + 2, c[1] as i32 + 4, c[2] as i32 + 2);
        w.npending -= 1;
        w.pending[q as usize] = w.pending[w.npending as usize];
        for y in c[1] as i32 - 4..=c[1] as i32 + 4 {
            for z in c[2] as i32 - 2..=c[2] as i32 + 2 {
                for x in c[0] as i32 - 2..=c[0] as i32 + 2 {
                    if inside(x, y, z) && w.v[idx(x, y, z)] == BARREL {
                        w.v[idx(x, y, z)] = AIR;
                    }
                }
            }
        }
        blast(wp, c.as_ptr(), 7.0);
        crush_weak_layers(w);
        // как в C: после замены элемента проверяем ту же позицию заново (q не растёт)
    }
    let mut shake = 0.0f32;
    for f in 0..w.nflash as usize {
        if w.flash[f].life > 0.4 {
            shake = 0.8;
        }
    }
    let hit = phys_step(wp, dt);
    if hit > shake {
        shake = hit;
    }
    w.burn_tick += dt;
    if w.burn_tick >= 0.25 {
        w.burn_tick = 0.0;
        burn_step(w);
    }
    w.settle_wait += dt;
    if (w.dirty || w.burnt || !box_empty(&*core::ptr::addr_of!(SBOX)) || !box_empty(&*core::ptr::addr_of!(CBOX))) && w.settle_wait > 0.3 {
        w.settle_wait = 0.0;
        w.burnt = false;
        settle(w);
        crush_weak_layers(w);
    }
    let mut m = 0usize;
    for i in 0..w.nsmoke as usize {
        let mut s = w.smoke[i];
        s.life -= dt;
        for k in 0..3 {
            s.pos[k] += s.vel[k] * dt;
            s.vel[k] *= 1.0 - 1.4 * dt;
        }
        s.vel[1] += 1.6 * dt;
        s.radius += dt * 1.8;
        if s.life > 0.0 {
            w.smoke[m] = s;
            m += 1;
        }
    }
    w.nsmoke = m as i32;
    m = 0;
    for i in 0..w.nflash as usize {
        w.flash[i].life -= dt;
        if w.flash[i].life > 0.0 {
            w.flash[m] = w.flash[i];
            m += 1;
        }
    }
    w.nflash = m as i32;
    m = 0;
    for i in 0..w.ndebris as usize {
        let mut d = w.debris[i];
        d.life -= dt;
        d.vel[1] -= 30.0 * dt;
        let mut n = [0.0f32; 3];
        for k in 0..3 {
            n[k] = d.pos[k] + d.vel[k] * dt;
        }
        let (x, y, z) = (n[0] as i32, n[1] as i32, n[2] as i32);
        if crate::water::water_at(wp as *const World, n.as_ptr()) {
            if d.mat == WATER {
                continue; // капля вернулась в воду
            }
            for k in 0..3 {
                d.vel[k] *= 1.0 - 5.0 * dt;
            }
            d.vel[1] += 36.0 * dt; // мелочь всплывает
            d.life += dt * 0.7;
        }
        let hit = n[1] < GROUND as f32 || (inside(x, y, z) && w.v[idx(x, y, z)] != AIR);
        if hit {
            d.vel[0] *= 0.6;
            d.vel[1] *= -0.3;
            d.vel[2] *= 0.6;
            if d.vel[0] * d.vel[0] + d.vel[1] * d.vel[1] + d.vel[2] * d.vel[2] < 16.0 && rubble_settle(w, &d) {
                continue;
            }
        } else {
            d.pos = n;
        }
        if d.life > 0.0 {
            w.debris[m] = d;
            m += 1;
        } else if rn(w) % 4 == 0 {
            rubble_settle(w, &d); // срок вышел: часть обломков остаётся щебнем
        }
    }
    w.ndebris = m as i32;
    crate::water::water_step(wp, dt);
    car_update(wp, dt);
    drone_update(wp, dt);
    uav_update(wp, dt);
    bots_update(wp, dt);
    shake
}
