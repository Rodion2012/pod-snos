//! Твёрдые тела из кубиков: вращение, столкновения, раскалывание (бывший phys.c).
use crate::ffi::*;
use crate::car::{car_carve, car_forces, car_hit, car_supported};
use crate::drone::{drone_blast, drone_forces, drone_hit};
use crate::types::*;
use crate::world::{box_add, box_empty, break_voxel, puff, rng_f, rng_next, set_voxel, spawn_debris, NO_BOX, SBOX, SEEN, STACK};
use core::ptr::{copy_nonoverlapping, null_mut, write_bytes};

const GRAVITY: f32 = 32.0;
const STEP: f32 = 1.0 / 120.0;
const RADIUS: f32 = 0.45; // каждая точка тела — маленький шар
const MAX_POINTS: usize = 140;
const MAX_CONTACTS: usize = 2600;
const ITERATIONS: usize = 8;
const SLOT: usize = 32; // наибольший размер куска по каждой оси
const SLOT3: usize = SLOT * SLOT * SLOT;

#[repr(C)] #[derive(Clone, Copy)]
struct Cell { x: i16, y: i16, z: i16, m: u8 }
#[derive(Clone, Copy)]
struct Parent { o: [f32; 3], r: [f32; 9], q: [f32; 4], pos: [f32; 3], vel: [f32; 3], ang: [f32; 3], gen: i32 }

#[repr(C)] #[derive(Clone, Copy)]
pub struct BodyHit { pub ok: bool, pub t: f32, pub body: i32, pub cell: [i32; 3], pub axis: i32, pub mat: u8, pub n: [f32; 3], pub local: [f32; 3] }

#[inline(always)] fn fabs(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7fff_ffff) }
#[inline(always)] fn dot3(a: &[f32], b: &[f32]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
#[inline(always)]
fn cross3(a: &[f32], b: &[f32], o: &mut [f32; 3]) {
    let x = a[1] * b[2] - a[2] * b[1];
    let y = a[2] * b[0] - a[0] * b[2];
    let z = a[0] * b[1] - a[1] * b[0];
    o[0] = x; o[1] = y; o[2] = z;
}
#[inline(always)]
fn mv(m: &[f32], v: &[f32], o: &mut [f32; 3]) {
    let x = m[0] * v[0] + m[1] * v[1] + m[2] * v[2];
    let y = m[3] * v[0] + m[4] * v[1] + m[5] * v[2];
    let z = m[6] * v[0] + m[7] * v[1] + m[8] * v[2];
    o[0] = x; o[1] = y; o[2] = z;
}
#[inline(always)]
fn mtv(m: &[f32], v: &[f32], o: &mut [f32; 3]) {
    let x = m[0] * v[0] + m[3] * v[1] + m[6] * v[2];
    let y = m[1] * v[0] + m[4] * v[1] + m[7] * v[2];
    let z = m[2] * v[0] + m[5] * v[1] + m[8] * v[2];
    o[0] = x; o[1] = y; o[2] = z;
}
fn quat_matrix(q: &[f32; 4], m: &mut [f32; 9]) {
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    m[0] = 1.0 - 2.0 * (y * y + z * z); m[1] = 2.0 * (x * y - z * w); m[2] = 2.0 * (x * z + y * w);
    m[3] = 2.0 * (x * y + z * w); m[4] = 1.0 - 2.0 * (x * x + z * z); m[5] = 2.0 * (y * z - x * w);
    m[6] = 2.0 * (x * z - y * w); m[7] = 2.0 * (y * z + x * w); m[8] = 1.0 - 2.0 * (x * x + y * y);
}

fn density(m: u8) -> f32 {
    match m {
        METAL => 3.0,
        CONCRETE => 2.4,
        BRICK | 14 | 12 => 2.0, // BRICK, TILE, SIDEWALK
        GLASS => 1.4,
        WOOD | DARKWOOD | PARQUET | TRUNK => 0.8,
        LEAF | CARPET => 0.25,
        _ => 1.0,
    }
}
/// С какой скорости удара материал трескается.
fn toughness(m: u8) -> f32 {
    match m {
        GLASS | LAMP | LAMPGLASS => 6.0,
        BRICK | 14 => 14.0,
        CONCRETE => 18.0,
        WOOD | DARKWOOD | TRUNK => 22.0,
        METAL => 42.0,
        _ => 16.0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn emit(w: *mut World, kind: i32, pos: *const f32, power: f32, mat: u8) {
    let w = &mut *w;
    if w.nevent as usize >= MAX_EVENTS {
        return;
    }
    let p = core::slice::from_raw_parts(pos, 3);
    w.event[w.nevent as usize] = Event { kind: kind as u8, mat, pos: [p[0], p[1], p[2]], power };
    w.nevent += 1;
}

unsafe fn free_body(b: *mut Body) {
    free((*b).vox);
    free((*b).pts as *mut u8);
    (*b).vox = null_mut();
    (*b).pts = null_mut();
    (*b).used = false;
}
#[no_mangle]
pub unsafe extern "C" fn phys_reset(w: *mut World) {
    for i in 0..MAX_BODIES {
        if (*w).body[i].used {
            free_body(&mut (*w).body[i]);
        }
    }
}

unsafe fn update_pose(b: &mut Body) {
    quat_matrix(&b.q, &mut b.rot);
    // обратный тензор инерции в мире: R I⁻¹ Rᵀ
    let mut t = [0.0f32; 9];
    for r in 0..3 {
        for c in 0..3 {
            t[r * 3 + c] = b.rot[r * 3] * b.inv_local[c] + b.rot[r * 3 + 1] * b.inv_local[3 + c] + b.rot[r * 3 + 2] * b.inv_local[6 + c];
        }
    }
    for r in 0..3 {
        for c in 0..3 {
            b.inv_world[r * 3 + c] = t[r * 3] * b.rot[c * 3] + t[r * 3 + 1] * b.rot[c * 3 + 1] + t[r * 3 + 2] * b.rot[c * 3 + 2];
        }
    }
    let half = [b.w as f32 * 0.5, b.h as f32 * 0.5, b.d as f32 * 0.5];
    let mut mid = [0.0f32; 3];
    let mut c = [0.0f32; 3];
    for k in 0..3 {
        mid[k] = half[k] - b.com[k];
    }
    mv(&b.rot, &mid, &mut c);
    for k in 0..3 {
        let e = fabs(b.rot[k * 3]) * half[0] + fabs(b.rot[k * 3 + 1]) * half[1] + fabs(b.rot[k * 3 + 2]) * half[2];
        b.lo[k] = b.pos[k] + c[k] - e;
        b.hi[k] = b.pos[k] + c[k] + e;
    }
}

#[inline(always)]
unsafe fn body_voxel(b: &Body, x: i32, y: i32, z: i32) -> u8 {
    if x < 0 || y < 0 || z < 0 || x >= b.w || y >= b.h || z >= b.d {
        return AIR;
    }
    *b.vox.add((x + y * b.w + z * b.w * b.h) as usize)
}

static mut LIST: [[[i16; 3]; SLOT3]; 4] = [[[0; 3]; SLOT3]; 4];

/// Масса, инерция и точки столкновений по сетке.
unsafe fn measure(w: &mut World, b: &mut Body) {
    let mut m = 0.0f32;
    let mut c = [0.0f32; 3];
    let mut n = 0;
    for z in 0..b.d {
        for y in 0..b.h {
            for x in 0..b.w {
                let v = body_voxel(b, x, y, z);
                if v == AIR {
                    continue;
                }
                let k = density(v);
                m += k;
                c[0] += k * (x as f32 + 0.5);
                c[1] += k * (y as f32 + 0.5);
                c[2] += k * (z as f32 + 0.5);
                n += 1;
            }
        }
    }
    b.count = n;
    b.mass = if m > 0.1 { m } else { 0.1 };
    b.inv_mass = 1.0 / b.mass;
    for k in 0..3 {
        b.com[k] = c[k] / b.mass;
    }
    let mut ii = [0.0f32; 6]; // xx yy zz xy xz yz
    // поверхностные клетки: по числу открытых сторон — углы важнее всего
    let mut count = [0usize; 4];
    for z in 0..b.d {
        for y in 0..b.h {
            for x in 0..b.w {
                let v = body_voxel(b, x, y, z);
                if v == AIR {
                    continue;
                }
                let k = density(v);
                let r = [x as f32 + 0.5 - b.com[0], y as f32 + 0.5 - b.com[1], z as f32 + 0.5 - b.com[2]];
                ii[0] += k * (r[1] * r[1] + r[2] * r[2] + 1.0 / 6.0);
                ii[1] += k * (r[0] * r[0] + r[2] * r[2] + 1.0 / 6.0);
                ii[2] += k * (r[0] * r[0] + r[1] * r[1] + 1.0 / 6.0);
                ii[3] -= k * r[0] * r[1];
                ii[4] -= k * r[0] * r[2];
                ii[5] -= k * r[1] * r[2];
                let open = (body_voxel(b, x - 1, y, z) == AIR || body_voxel(b, x + 1, y, z) == AIR) as usize
                    + (body_voxel(b, x, y - 1, z) == AIR || body_voxel(b, x, y + 1, z) == AIR) as usize
                    + (body_voxel(b, x, y, z - 1) == AIR || body_voxel(b, x, y, z + 1) == AIR) as usize;
                if open == 0 || (b.car != 0 && y < 2) {
                    continue;
                }
                LIST[open][count[open]] = [x as i16, y as i16, z as i16];
                count[open] += 1;
            }
        }
    }
    let (a, e, f, d, g, h) = (ii[0], ii[1], ii[2], ii[3], ii[4], ii[5]);
    let aa = e * f - h * h;
    let bb = g * h - d * f;
    let cc = d * h - g * e;
    let mut det = a * aa + d * bb + g * cc;
    if det < 1e-4 {
        det = 1e-4;
    }
    let inv = [aa, bb, cc, bb, a * f - g * g, d * g - a * h, cc, d * g - a * h, a * e - d * d];
    for i in 0..9 {
        b.inv_local[i] = inv[i] / det;
    }
    free(b.pts as *mut u8);
    b.pts = malloc(MAX_POINTS * 3 * 4) as *mut f32;
    b.npts = 0;
    let mut open = 3usize;
    while open >= 1 {
        let room = MAX_POINTS as i32 - b.npts;
        if room > 0 && count[open] != 0 {
            let take = if (count[open] as i32) < room { count[open] as i32 } else { room };
            for i in 0..take {
                let p = LIST[open][(i as i64 * count[open] as i64 / take as i64) as usize];
                let o = b.pts.add(b.npts as usize * 3);
                b.npts += 1;
                for k in 0..3 {
                    *o.add(k) = p[k] as f32 + 0.5 - b.com[k];
                }
            }
        }
        open -= 1;
    }
    w.version = w.version.wrapping_add(1);
    b.version = w.version;
}

/// Свободное место: если всё занято, самый мелкий лежащий кусок становится частью мира.
unsafe fn bake(w: *mut World, b: *mut Body) {
    let bb = &*b;
    for z in 0..bb.d {
        for y in 0..bb.h {
            for x in 0..bb.w {
                let v = body_voxel(bb, x, y, z);
                if v == AIR {
                    continue;
                }
                let l = [x as f32 + 0.5 - bb.com[0], y as f32 + 0.5 - bb.com[1], z as f32 + 0.5 - bb.com[2]];
                let mut p = [0.0f32; 3];
                mv(&bb.rot, &l, &mut p);
                let (cx, cy, cz) = (floorf(p[0] + bb.pos[0]) as i32, floorf(p[1] + bb.pos[1]) as i32, floorf(p[2] + bb.pos[2]) as i32);
                if inside(cx, cy, cz) && cy >= GROUND && (*w).v[idx(cx, cy, cz)] == AIR {
                    set_voxel(w, cx, cy, cz, v);
                }
            }
        }
    }
    free_body(b);
}
unsafe fn alloc_body(w: *mut World) -> *mut Body {
    for i in 0..MAX_BODIES {
        if !(*w).body[i].used {
            return &mut (*w).body[i];
        }
    }
    let mut best: *mut Body = null_mut();
    for i in 0..MAX_BODIES {
        let b = &mut (*w).body[i] as *mut Body;
        if (*b).car != 0 || (*b).drone || (*b).uav || (*b).bot {
            continue;
        }
        if best.is_null() || ((*b).asleep && !(*best).asleep) || ((*b).asleep == (*best).asleep && (*b).count < (*best).count) {
            best = b;
        }
    }
    if best.is_null() {
        best = &mut (*w).body[0];
    }
    bake(w, best);
    best
}

unsafe fn crumbs(w: *mut World, c: *const Cell, n: usize, p: &Parent) {
    for i in 0..n {
        let ci = *c.add(i);
        let l = [ci.x as f32 + 0.5, ci.y as f32 + 0.5, ci.z as f32 + 0.5];
        let mut at = [0.0f32; 3];
        mv(&p.r, &l, &mut at);
        for k in 0..3 {
            at[k] += p.o[k];
        }
        let from = [at[0], at[1] - 1.0, at[2]];
        spawn_debris(w, at.as_ptr(), ci.m, from.as_ptr(), 2.0);
    }
}

unsafe fn make_body(w: *mut World, c: *const Cell, n: usize, lo: &[i32; 3], size: &[i32; 3], p: &Parent) {
    let b = alloc_body(w);
    core::ptr::write_bytes(b as *mut u8, 0, core::mem::size_of::<Body>());
    let b = &mut *b;
    b.used = true;
    b.gen = p.gen;
    b.w = size[0];
    b.h = size[1];
    b.d = size[2];
    let total = (b.w * b.h * b.d) as usize;
    b.vox = malloc(total);
    write_bytes(b.vox, 0, total);
    for i in 0..n {
        let ci = *c.add(i);
        *b.vox.add(((ci.x as i32 - lo[0]) + (ci.y as i32 - lo[1]) * b.w + (ci.z as i32 - lo[2]) * b.w * b.h) as usize) = ci.m;
    }
    measure(&mut *w, b);
    let mut l = [0.0f32; 3];
    let mut at = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut sp = [0.0f32; 3];
    for k in 0..3 {
        l[k] = lo[k] as f32 + b.com[k];
    }
    mv(&p.r, &l, &mut at);
    for k in 0..3 {
        b.pos[k] = p.o[k] + at[k];
    }
    b.q = p.q;
    for k in 0..3 {
        r[k] = b.pos[k] - p.pos[k];
    }
    cross3(&p.ang, &r, &mut sp);
    for k in 0..3 {
        b.vel[k] = p.vel[k] + sp[k];
        b.ang[k] = p.ang[k] + (rng_f(w) - 0.5) * 0.25;
    }
    update_pose(b);
}

#[no_mangle]
pub unsafe extern "C" fn body_spawn(w: *mut World, vox: *const u8, sw: i32, sh: i32, sd: i32, origin: *const f32, q: *const f32, car: i32) -> i32 {
    let b = alloc_body(w);
    core::ptr::write_bytes(b as *mut u8, 0, core::mem::size_of::<Body>());
    let bb = &mut *b;
    bb.used = true;
    bb.car = car;
    bb.gen = 9;
    bb.w = sw;
    bb.h = sh;
    bb.d = sd;
    let total = (sw * sh * sd) as usize;
    bb.vox = malloc(total);
    copy_nonoverlapping(vox, bb.vox, total);
    measure(&mut *w, bb);
    for k in 0..4 {
        bb.q[k] = *q.add(k);
    }
    quat_matrix(&bb.q, &mut bb.rot);
    let mut at = [0.0f32; 3];
    mv(&bb.rot, &bb.com, &mut at);
    for k in 0..3 {
        bb.pos[k] = *origin.add(k) + at[k];
    }
    update_pose(bb);
    b.offset_from((*w).body.as_ptr()) as i32
}
#[no_mangle]
pub unsafe extern "C" fn body_move(w: *mut World, index: i32, pos: *const f32, q: *const f32) {
    let b = &mut (*w).body[index as usize];
    for k in 0..3 {
        b.pos[k] = *pos.add(k);
        b.vel[k] = 0.0;
        b.ang[k] = 0.0;
    }
    for k in 0..4 {
        b.q[k] = *q.add(k);
    }
    update_pose(b);
}
#[no_mangle]
pub unsafe extern "C" fn body_free(w: *mut World, index: i32) {
    free_body(&mut (*w).body[index as usize]);
}
#[no_mangle]
pub unsafe extern "C" fn body_set_voxels(w: *mut World, index: i32, vox: *const u8) {
    let b = &mut (*w).body[index as usize];
    if !b.used {
        return;
    }
    copy_nonoverlapping(vox, b.vox, (b.w * b.h * b.d) as usize);
    (*w).version = (*w).version.wrapping_add(1);
    b.version = (*w).version;
}
#[no_mangle]
pub unsafe extern "C" fn body_reshape(w: *mut World, index: i32) {
    let b = &mut (*w).body[index as usize] as *mut Body;
    let old = (*b).com;
    measure(&mut *w, &mut *b);
    let mut mvv = [0.0f32; 3];
    let mut at = [0.0f32; 3];
    for k in 0..3 {
        mvv[k] = (*b).com[k] - old[k];
    }
    quat_matrix(&(*b).q, &mut (*b).rot);
    mv(&(*b).rot, &mvv, &mut at);
    for k in 0..3 {
        (*b).pos[k] += at[k];
    }
    update_pose(&mut *b);
}

/// Режет набор клеток на связные куски, крупные — на обломки по соседним «семенам».
unsafe fn pieces(w: *mut World, c: *mut Cell, n: usize, p: &Parent, depth: i32) {
    if n == 0 {
        return;
    }
    let mut lo = [32767i32; 3];
    let mut hi = [-32768i32; 3];
    for i in 0..n {
        let ci = *c.add(i);
        let v = [ci.x as i32, ci.y as i32, ci.z as i32];
        for k in 0..3 {
            if v[k] < lo[k] { lo[k] = v[k]; }
            if v[k] > hi[k] { hi[k] = v[k]; }
        }
    }
    let (sx, sy, sz) = (hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1);
    let vol = sx as usize * sy as usize * sz as usize;
    let grid = malloc(vol * 4) as *mut i32;
    let stack = malloc(n * 4) as *mut i32;
    let found = malloc(n * 4) as *mut i32;
    write_bytes(grid, 0, vol);
    let gi = |x: i32, y: i32, z: i32| -> usize { x as usize + y as usize * sx as usize + z as usize * sx as usize * sy as usize };
    for i in 0..n {
        let ci = *c.add(i);
        *grid.add(gi(ci.x as i32 - lo[0], ci.y as i32 - lo[1], ci.z as i32 - lo[2])) = i as i32 + 1;
    }
    let seen = malloc(n);
    write_bytes(seen, 0, n);
    let part = malloc(n * core::mem::size_of::<Cell>()) as *mut Cell;
    for start in 0..n {
        if *seen.add(start) != 0 {
            continue;
        }
        let mut sp = 0usize;
        let mut count = 0usize;
        *stack.add(sp) = start as i32;
        sp += 1;
        *seen.add(start) = 1;
        while sp > 0 {
            sp -= 1;
            let i = *stack.add(sp) as usize;
            *found.add(count) = i as i32;
            count += 1;
            const NB: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
            let ci = *c.add(i);
            for k in 0..6 {
                let x = ci.x as i32 - lo[0] + NB[k][0];
                let y = ci.y as i32 - lo[1] + NB[k][1];
                let z = ci.z as i32 - lo[2] + NB[k][2];
                if x < 0 || y < 0 || z < 0 || x >= sx || y >= sy || z >= sz {
                    continue;
                }
                let j = *grid.add(gi(x, y, z)) - 1;
                if j >= 0 && *seen.add(j as usize) == 0 {
                    *seen.add(j as usize) = 1;
                    *stack.add(sp) = j;
                    sp += 1;
                }
            }
        }
        let mut plo = [32767i32; 3];
        let mut phi = [-32768i32; 3];
        let mut leaves = 0usize;
        for q in 0..count {
            let cell = *c.add(*found.add(q) as usize);
            *part.add(q) = cell;
            leaves += (cell.m == LEAF) as usize;
            let v = [cell.x as i32, cell.y as i32, cell.z as i32];
            for k in 0..3 {
                if v[k] < plo[k] { plo[k] = v[k]; }
                if v[k] > phi[k] { phi[k] = v[k]; }
            }
        }
        let size = [phi[0] - plo[0] + 1, phi[1] - plo[1] + 1, phi[2] - plo[2] + 1];
        if count < 24 || (leaves == count && count < 60) {
            crumbs(w, part, count, p);
        } else if size[0] <= SLOT as i32 && size[1] <= SLOT as i32 && size[2] <= SLOT as i32 && (count <= 3600 || depth > 3) {
            make_body(w, part, count, &plo, &size, p);
        } else {
            // семена на неровной решётке: получаются куски произвольной формы
            let mut spacing = if depth == 0 { 22.0f32 } else { 17.0f32 };
            let mut seed = [[0.0f32; 3]; 64];
            let mut gx = ceilf(size[0] as f32 / spacing) as i32;
            let mut gy = ceilf(size[1] as f32 / spacing) as i32;
            let mut gz = ceilf(size[2] as f32 / spacing) as i32;
            let mut ns = 0usize;
            while gx * gy * gz > 40 {
                spacing *= 1.25;
                gx = ceilf(size[0] as f32 / spacing) as i32;
                gy = ceilf(size[1] as f32 / spacing) as i32;
                gz = ceilf(size[2] as f32 / spacing) as i32;
            }
            if gx * gy * gz < 2 {
                if size[0] >= size[1] && size[0] >= size[2] { gx = 2; } else if size[1] >= size[2] { gy = 2; } else { gz = 2; }
            }
            for a in 0..gx {
                for b in 0..gy {
                    for d in 0..gz {
                        seed[ns][0] = plo[0] as f32 + (a as f32 + 0.15 + 0.7 * rng_f(w)) * size[0] as f32 / gx as f32;
                        seed[ns][1] = plo[1] as f32 + (b as f32 + 0.15 + 0.7 * rng_f(w)) * size[1] as f32 / gy as f32;
                        seed[ns][2] = plo[2] as f32 + (d as f32 + 0.15 + 0.7 * rng_f(w)) * size[2] as f32 / gz as f32;
                        ns += 1;
                    }
                }
            }
            let owner = malloc(count);
            for q in 0..count {
                let pc = *part.add(q);
                let mut best = 1e30f32;
                for s in 0..ns {
                    let dx = pc.x as f32 - seed[s][0];
                    let dy = pc.y as f32 - seed[s][1];
                    let dz = pc.z as f32 - seed[s][2];
                    let d2 = dx * dx + dy * dy * 1.6 + dz * dz;
                    if d2 < best {
                        best = d2;
                        *owner.add(q) = s as u8;
                    }
                }
            }
            let sub = malloc(count * core::mem::size_of::<Cell>()) as *mut Cell;
            for s in 0..ns {
                let mut m = 0usize;
                for q in 0..count {
                    if *owner.add(q) as usize == s {
                        *sub.add(m) = *part.add(q);
                        m += 1;
                    }
                }
                if m == count {
                    if depth > 6 { crumbs(w, sub, m, p); } else { pieces(w, sub, m, p, depth + 4); }
                } else {
                    pieces(w, sub, m, p, depth + 1);
                }
            }
            free(sub as *mut u8);
            free(owner);
        }
    }
    free(part as *mut u8);
    free(seen);
    free(found as *mut u8);
    free(stack as *mut u8);
    free(grid as *mut u8);
}

static mut CELLS_ALL: [Cell; VOL / 8] = [Cell { x: 0, y: 0, z: 0, m: 0 }; VOL / 8];

/// Всё, что потеряло опору, отделяется от мира и становится телами.
#[no_mangle]
pub unsafe extern "C" fn settle_loose(wp: *mut World) {
    let w = &mut *wp;
    let seen = &mut SEEN;
    let stack = &mut STACK;
    write_bytes(seen.as_mut_ptr(), 0, VOL);
    let mut sp = 0usize;
    let base = SX * SZ * GROUND as usize;
    // всё, что стоит на земле; саму землю обходить незачем
    for i in base..base + SX * SZ {
        if w.v[i] != AIR {
            seen[i] = 1;
            stack[sp] = i as i32;
            sp += 1;
        }
    }
    write_bytes(seen.as_mut_ptr(), 1, base);
    macro_rules! spread {
        ($found:expr) => {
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
                        $found(j as usize);
                    }
                }
            }
        };
    }
    spread!(|_j: usize| {});
    let cells = &mut CELLS_ALL;
    let mut n = 0usize;
    let top = if (w.top as usize) < SY { w.top as usize } else { SY };
    let mut start = SX * SZ * GROUND as usize;
    while start < SX * SZ * top {
        if start & 7 == 0 {
            // восемь пустых клеток разом
            let eight = core::ptr::read_unaligned(w.v.as_ptr().add(start) as *const u64);
            if eight == 0 {
                start += 8;
                continue;
            }
        }
        if seen[start] != 0 || w.v[start] == AIR {
            start += 1;
            continue;
        }
        seen[start] = 1;
        stack[sp] = start as i32;
        sp += 1;
        let mut found = |j: usize| {
            if n < VOL / 8 {
                let (x, y, z) = coords(j);
                cells[n] = Cell { x: x as i16, y: y as i16, z: z as i16, m: 0 };
                n += 1;
            }
        };
        found(start);
        spread!(|j: usize| found(j));
        start += 1;
    }
    if n == 0 {
        return;
    }
    for i in 0..n {
        let at = idx(cells[i].x as i32, cells[i].y as i32, cells[i].z as i32);
        let mut m = w.v[at];
        if m == BURNING {
            for k in 0..w.nburn as usize {
                if w.burn[k].i == at as i32 {
                    m = w.burn[k].was;
                    break;
                }
            }
            if m == BURNING {
                m = DARKWOOD;
            }
        }
        cells[i].m = m;
        w.v[at] = AIR;
    }
    let p = Parent { o: [0.0; 3], r: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], q: [0.0, 0.0, 0.0, 1.0], pos: [0.0; 3], vel: [0.0; 3], ang: [0.0; 3], gen: 0 };
    pieces(wp, cells.as_mut_ptr(), n, &p, 0);
}

static mut LSEEN: [u8; VOL] = [0; VOL];
static mut LEPOCH: u32 = 0;

/// Отрыв кусков только там, где недавно что-то убрали (SBOX): оторваться может лишь то, что касалось убранного.
/// Для каждой постройки рядом с повреждением ищем путь вниз до земли; нашли путь — всё пройденное опирается, дальше не ищем.
/// Раньше после каждого взрыва обходился весь мир (десятки миллионов клеток): отсюда были подвисания.
pub unsafe fn settle_local(wp: *mut World) {
    let hit = *core::ptr::addr_of!(SBOX);
    *core::ptr::addr_of_mut!(SBOX) = NO_BOX;
    if box_empty(&hit) {
        return;
    }
    if hit[0] <= 0 && hit[2] <= 0 && hit[3] >= SX as i32 - 1 && hit[5] >= SZ as i32 - 1 {
        settle_loose(wp); // «весь мир»: так просят тесты
        return;
    }
    let w = &mut *wp;
    let x0 = if hit[0] - 1 > 0 { hit[0] - 1 } else { 0 };
    let x1 = if hit[3] + 1 < SX as i32 - 1 { hit[3] + 1 } else { SX as i32 - 1 };
    let z0 = if hit[2] - 1 > 0 { hit[2] - 1 } else { 0 };
    let z1 = if hit[5] + 1 < SZ as i32 - 1 { hit[5] + 1 } else { SZ as i32 - 1 };
    let y0 = if hit[1] - 1 > GROUND { hit[1] - 1 } else { GROUND };
    let top = if (w.top as usize) < SY { w.top } else { SY as i32 };
    let y1 = if hit[4] + 1 < top - 1 { hit[4] + 1 } else { top - 1 };
    if x0 > x1 || z0 > z1 || y0 > y1 {
        return;
    }
    if LEPOCH >= 250 || LEPOCH == 0 {
        write_bytes((*core::ptr::addr_of_mut!(LSEEN)).as_mut_ptr(), 0, VOL);
        LEPOCH = 0;
    }
    LEPOCH += 2;
    let (search, support) = ((LEPOCH - 1) as u8, LEPOCH as u8);
    let seen = &mut *core::ptr::addr_of_mut!(LSEEN);
    let stack = &mut *core::ptr::addr_of_mut!(STACK);
    let cells = &mut *core::ptr::addr_of_mut!(CELLS_ALL);
    let ground_end = SX * SZ * (GROUND as usize + 1); // индексы до этого — слой земли и ниже
    let mut n = 0usize;
    for y in y0..=y1 {
        for z in z0..=z1 {
            let row = idx(0, y, z);
            for x in x0..=x1 {
                let i = row + x as usize;
                if w.v[i] == AIR || seen[i] >= search {
                    continue;
                }
                // поиск пути вниз: вниз идём первыми, чтобы стена находила землю за несколько шагов
                let start = n;
                let mut sp = 1usize;
                stack[0] = i as i32;
                seen[i] = search;
                if n < VOL / 8 {
                    cells[n] = Cell { x: x as i16, y: y as i16, z: z as i16, m: 0 };
                    n += 1;
                }
                let mut grounded = i < ground_end;
                while sp > 0 && !grounded {
                    sp -= 1;
                    let c = stack[sp];
                    let (cx, cy, cz) = coords(c as usize);
                    let nb = [
                        if cy < SY as i32 - 1 { c + LAYER as i32 } else { -1 },
                        if cx > 0 { c - 1 } else { -1 },
                        if cx < SX as i32 - 1 { c + 1 } else { -1 },
                        if cz > 0 { c - SX as i32 } else { -1 },
                        if cz < SZ as i32 - 1 { c + SX as i32 } else { -1 },
                        if cy > 0 { c - LAYER as i32 } else { -1 },
                    ];
                    for k in 0..6 {
                        let j = nb[k];
                        if j < 0 {
                            continue;
                        }
                        let ju = j as usize;
                        if w.v[ju] == AIR {
                            continue;
                        }
                        let s = seen[ju];
                        if s == support || ju < ground_end {
                            grounded = true;
                            break;
                        }
                        if s == search {
                            continue;
                        }
                        seen[ju] = search;
                        stack[sp] = j;
                        sp += 1;
                        if n < VOL / 8 {
                            let (jx, jy, jz) = coords(ju);
                            cells[n] = Cell { x: jx as i16, y: jy as i16, z: jz as i16, m: 0 };
                            n += 1;
                        }
                    }
                }
                if grounded {
                    for q in start..n {
                        seen[idx(cells[q].x as i32, cells[q].y as i32, cells[q].z as i32)] = support;
                    }
                    n = start;
                }
            }
        }
    }
    if n == 0 {
        return;
    }
    for i in 0..n {
        let at = idx(cells[i].x as i32, cells[i].y as i32, cells[i].z as i32);
        let mut m = w.v[at];
        if m == BURNING {
            for k in 0..w.nburn as usize {
                if w.burn[k].i == at as i32 {
                    m = w.burn[k].was;
                    break;
                }
            }
            if m == BURNING {
                m = DARKWOOD;
            }
        }
        cells[i].m = m;
        w.v[at] = AIR;
    }
    let p = Parent { o: [0.0; 3], r: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], q: [0.0, 0.0, 0.0, 1.0], pos: [0.0; 3], vel: [0.0; 3], ang: [0.0; 3], gen: 0 };
    pieces(wp, cells.as_mut_ptr(), n, &p, 0);
}

// ---------- изменение тела ----------
unsafe fn parent_of(b: &Body) -> Parent {
    let mut c = [0.0f32; 3];
    mv(&b.rot, &b.com, &mut c);
    let mut p = Parent { o: [0.0; 3], r: b.rot, q: b.q, pos: b.pos, vel: b.vel, ang: b.ang, gen: b.gen };
    for k in 0..3 {
        p.o[k] = b.pos[k] - c[k];
    }
    p
}
unsafe fn cells_of(b: &Body, out: *mut Cell) -> usize {
    let mut n = 0;
    for z in 0..b.d {
        for y in 0..b.h {
            for x in 0..b.w {
                let v = body_voxel(b, x, y, z);
                if v != AIR {
                    *out.add(n) = Cell { x: x as i16, y: y as i16, z: z as i16, m: v };
                    n += 1;
                }
            }
        }
    }
    n
}

static mut CARVE_CELLS: [Cell; SLOT3] = [Cell { x: 0, y: 0, z: 0, m: 0 }; SLOT3];
static mut FRACT_CELLS: [Cell; SLOT3] = [Cell { x: 0, y: 0, z: 0, m: 0 }; SLOT3];
static mut FRACT_PART: [Cell; SLOT3] = [Cell { x: 0, y: 0, z: 0, m: 0 }; SLOT3];
static mut FRACT_SIDE: [u8; SLOT3] = [0; SLOT3];

/// Выбивает из тела шар и раскладывает остаток на куски.
#[no_mangle]
pub unsafe extern "C" fn body_carve(wp: *mut World, index: i32, at: *const f32, r: f32, push: *const f32) {
    let w = &mut *wp;
    let b = &mut w.body[index as usize] as *mut Body;
    if !(*b).used {
        return;
    }
    if (*b).uav || (*b).bot {
        return; // камикадзе летит по своей прямой
    }
    if (*b).drone {
        // дрон не крошится: взрыв и удары бьют по корпусу
        drone_blast(wp, at, r);
        return;
    }
    if (*b).car != 0 {
        car_carve(wp, index, at, r, push);
        return;
    }
    let b = &mut *b;
    let atv = [*at, *at.add(1), *at.add(2)];
    let mut removed = 0;
    let mut rel = [0.0f32; 3];
    let mut l = [0.0f32; 3];
    for k in 0..3 {
        rel[k] = atv[k] - b.pos[k];
    }
    mtv(&b.rot, &rel, &mut l);
    for k in 0..3 {
        l[k] += b.com[k];
    }
    for z in 0..b.d {
        for y in 0..b.h {
            for x in 0..b.w {
                let v = b.vox.add((x + y * b.w + z * b.w * b.h) as usize);
                if *v == AIR {
                    continue;
                }
                let dx = x as f32 + 0.5 - l[0];
                let dy = y as f32 + 0.5 - l[1];
                let dz = z as f32 + 0.5 - l[2];
                let k = if *v == GLASS { 1.45 } else if *v == METAL { 0.75 } else { 1.0 };
                if dx * dx + dy * dy + dz * dz > r * r * k * k {
                    continue;
                }
                let q = [x as f32 + 0.5 - b.com[0], y as f32 + 0.5 - b.com[1], z as f32 + 0.5 - b.com[2]];
                let mut pw = [0.0f32; 3];
                mv(&b.rot, &q, &mut pw);
                for i in 0..3 {
                    pw[i] += b.pos[i];
                }
                if rng_next(wp) % 3 == 0 {
                    spawn_debris(wp, pw.as_ptr(), *v, atv.as_ptr(), r * 2.5);
                }
                if *v == BARREL && w.npending < 16 {
                    let n = w.npending as usize;
                    w.pending[n] = Pending { pos: pw, delay: 0.12 };
                    w.npending += 1;
                }
                *v = AIR;
                removed += 1;
            }
        }
    }
    b.asleep = false;
    b.still = 0.0;
    if !push.is_null() {
        let pu = [*push, *push.add(1), *push.add(2)];
        let mut arm = [0.0f32; 3];
        let mut t = [0.0f32; 3];
        let mut dw = [0.0f32; 3];
        for k in 0..3 {
            b.vel[k] += pu[k] * b.inv_mass;
            arm[k] = atv[k] - b.pos[k];
        }
        cross3(&arm, &pu, &mut t);
        mv(&b.inv_world, &t, &mut dw);
        for k in 0..3 {
            b.ang[k] += dw[k];
        }
    }
    if removed == 0 {
        return;
    }
    let cells = CARVE_CELLS.as_mut_ptr();
    let n = cells_of(b, cells);
    let p = parent_of(b);
    free_body(b);
    pieces(wp, cells, n, &p, 1);
}

/// Удар расколол тело: режем его двумя случайными плоскостями через точку удара.
unsafe fn fracture(wp: *mut World, index: i32, at: &[f32; 3]) {
    let w = &mut *wp;
    let b = &mut w.body[index as usize] as *mut Body;
    let cells = FRACT_CELLS.as_mut_ptr();
    let part = FRACT_PART.as_mut_ptr();
    let side = &mut FRACT_SIDE;
    let n = cells_of(&*b, cells);
    let mut rel = [0.0f32; 3];
    let mut l = [0.0f32; 3];
    for k in 0..3 {
        rel[k] = at[k] - (*b).pos[k];
    }
    mtv(&(*b).rot, &rel, &mut l);
    for k in 0..3 {
        l[k] = (l[k] + (*b).com[k]) * 0.4 + (*b).com[k] * 0.6;
    }
    let mut plane = [[0.0f32; 3]; 2];
    for i in 0..2 {
        let mut len;
        loop {
            for k in 0..3 {
                plane[i][k] = rng_f(wp) - 0.5;
            }
            len = sqrtf(dot3(&plane[i], &plane[i]));
            if len >= 0.15 {
                break;
            }
        }
        for k in 0..3 {
            plane[i][k] /= len;
        }
    }
    for q in 0..n {
        let c = *cells.add(q);
        let d = [c.x as f32 + 0.5 - l[0], c.y as f32 + 0.5 - l[1], c.z as f32 + 0.5 - l[2]];
        let jag = (rng_f(wp) - 0.5) * 0.9;
        let s0 = (dot3(&d, &plane[0]) + jag > 0.0) as u8;
        let s1 = if (*b).count > 700 { ((dot3(&d, &plane[1]) + jag > 0.0) as u8) << 1 } else { 0 };
        side[q] = s0 | s1;
    }
    let mut p = parent_of(&*b);
    p.gen += 1;
    free_body(b);
    for s in 0..4u8 {
        let mut m = 0usize;
        for q in 0..n {
            if side[q] == s {
                *part.add(m) = *cells.add(q);
                m += 1;
            }
        }
        if m == 0 {
            continue;
        }
        // pieces() пользуется своими буферами, part можно переиспользовать после возврата
        pieces(wp, part, m, &p, 1);
    }
}

// ---------- запросы ----------
#[no_mangle]
pub unsafe extern "C" fn body_solid(w: *const World, p: *const f32) -> bool {
    let w = &*w;
    let p = core::slice::from_raw_parts(p, 3);
    for i in 0..MAX_BODIES {
        let b = &w.body[i];
        if !b.used || p[0] < b.lo[0] || p[0] > b.hi[0] || p[1] < b.lo[1] || p[1] > b.hi[1] || p[2] < b.lo[2] || p[2] > b.hi[2] {
            continue;
        }
        let rel = [p[0] - b.pos[0], p[1] - b.pos[1], p[2] - b.pos[2]];
        let mut l = [0.0f32; 3];
        mtv(&b.rot, &rel, &mut l);
        if body_voxel(b, floorf(l[0] + b.com[0]) as i32, floorf(l[1] + b.com[1]) as i32, floorf(l[2] + b.com[2]) as i32) != AIR {
            return true;
        }
    }
    false
}

#[no_mangle]
pub unsafe extern "C" fn body_ray(w: *const World, o: *const f32, d: *const f32, max: f32, through_glass: bool) -> BodyHit {
    let w = &*w;
    let o = core::slice::from_raw_parts(o, 3);
    let d = core::slice::from_raw_parts(d, 3);
    let mut best = BodyHit { ok: false, t: max, body: 0, cell: [0; 3], axis: 0, mat: 0, n: [0.0; 3], local: [0.0; 3] };
    let mut inv = [0.0f32; 3];
    for k in 0..3 {
        inv[k] = 1.0 / (if fabs(d[k]) < 1e-5 { 1e-5 } else { d[k] });
    }
    for i in 0..MAX_BODIES {
        let b = &w.body[i];
        if !b.used {
            continue;
        }
        let mut enter = 0.0f32;
        let mut leave = best.t;
        for k in 0..3 {
            let a = (b.lo[k] - o[k]) * inv[k];
            let c = (b.hi[k] - o[k]) * inv[k];
            let n = if a < c { a } else { c };
            let f = if a < c { c } else { a };
            if n > enter { enter = n; }
            if f < leave { leave = f; }
        }
        if enter >= leave {
            continue;
        }
        let rel = [o[0] - b.pos[0], o[1] - b.pos[1], o[2] - b.pos[2]];
        let mut lo = [0.0f32; 3];
        let mut ld = [0.0f32; 3];
        mtv(&b.rot, &rel, &mut lo);
        for k in 0..3 {
            lo[k] += b.com[k];
        }
        mtv(&b.rot, d, &mut ld);
        let size = [b.w, b.h, b.d];
        let mut cell = [0i32; 3];
        let mut step = [0i32; 3];
        let mut axis = 0usize;
        let mut li = [0.0f32; 3];
        let mut next = [0.0f32; 3];
        let mut delta = [0.0f32; 3];
        let mut tn = 0.0f32;
        let mut tf = best.t;
        for k in 0..3 {
            li[k] = 1.0 / (if fabs(ld[k]) < 1e-5 { 1e-5 } else { ld[k] });
            let a = -lo[k] * li[k];
            let c = (size[k] as f32 - lo[k]) * li[k];
            let n = if a < c { a } else { c };
            let f = if a < c { c } else { a };
            if n > tn { tn = n; axis = k; }
            if f < tf { tf = f; }
        }
        if tn >= tf {
            continue;
        }
        for k in 0..3 {
            let p = lo[k] + ld[k] * (tn + 1e-3);
            cell[k] = floorf(p) as i32;
            if cell[k] < 0 { cell[k] = 0; }
            if cell[k] >= size[k] { cell[k] = size[k] - 1; }
            step[k] = if li[k] > 0.0 { 1 } else { -1 };
            delta[k] = fabs(li[k]);
            next[k] = (cell[k] as f32 + (li[k] > 0.0) as i32 as f32 - lo[k]) * li[k];
        }
        let mut t = tn;
        loop {
            let m = body_voxel(b, cell[0], cell[1], cell[2]);
            if m != AIR && !(through_glass && m == GLASS) {
                best.ok = true;
                best.t = t;
                best.body = i as i32;
                best.mat = m;
                best.axis = axis as i32;
                let mut ln = [0.0f32; 3];
                ln[axis] = if ld[axis] > 0.0 { -1.0 } else { 1.0 };
                mv(&b.rot, &ln, &mut best.n);
                for k in 0..3 {
                    best.cell[k] = cell[k];
                    best.local[k] = lo[k] + ld[k] * t;
                }
                break;
            }
            axis = if next[0] < next[1] { if next[0] < next[2] { 0 } else { 2 } } else if next[1] < next[2] { 1 } else { 2 };
            t = next[axis];
            next[axis] += delta[axis];
            cell[axis] += step[axis];
            if t >= tf || cell[axis] < 0 || cell[axis] >= size[axis] {
                break;
            }
        }
    }
    best
}

#[inline]
fn dist2_box(c: &[f32], b: &Body) -> f32 {
    let mut d2 = 0.0;
    for k in 0..3 {
        let v = if c[k] < b.lo[k] { b.lo[k] - c[k] } else if c[k] > b.hi[k] { c[k] - b.hi[k] } else { 0.0 };
        d2 += v * v;
    }
    d2
}

#[no_mangle]
pub unsafe extern "C" fn phys_wake(w: *mut World, c: *const f32, r: f32) {
    let w = &mut *w;
    let c = core::slice::from_raw_parts(c, 3);
    for i in 0..MAX_BODIES {
        let b = &mut w.body[i];
        if !b.used {
            continue;
        }
        if dist2_box(c, b) < r * r {
            b.asleep = false;
            b.still = 0.0;
        }
    }
}

/// Взрыв выбивает кубики из тел и расшвыривает их.
#[no_mangle]
pub unsafe extern "C" fn phys_blast(wp: *mut World, cp: *const f32, r: f32) {
    let w = &mut *wp;
    let c = [*cp, *cp.add(1), *cp.add(2)];
    let reach = r * 2.6;
    let before = w.version;
    let mut targets = [0usize; MAX_BODIES];
    let mut n = 0usize;
    for i in 0..MAX_BODIES {
        if w.body[i].used {
            targets[n] = i;
            n += 1;
        }
    }
    for q in 0..n {
        let b = &mut w.body[targets[q]];
        if !b.used || b.version > before {
            continue; // кусок, только что родившийся от этого взрыва
        }
        let d2 = dist2_box(&c, b);
        if d2 > reach * reach {
            continue;
        }
        b.asleep = false;
        b.still = 0.0;
        if d2 < r * r {
            body_carve(wp, targets[q] as i32, c.as_ptr(), r, null_mut());
        }
    }
    for i in 0..MAX_BODIES {
        let b = &mut w.body[i];
        if !b.used {
            continue;
        }
        let d = [b.pos[0] - c[0], b.pos[1] - c[1] + 1.5, b.pos[2] - c[2]];
        let len = sqrtf(dot3(&d, &d)) + 0.01;
        if len > reach + 8.0 {
            continue;
        }
        let fall = 1.0 - len / (reach + 8.0);
        let dv = r * (if r > 4.0 { 6.5 } else { 2.0 }) * fall / (1.0 + b.mass / 500.0);
        for k in 0..3 {
            b.vel[k] += d[k] / len * dv;
            b.ang[k] += (rng_f(wp) - 0.5) * dv * 0.35;
        }
        b.asleep = false;
        b.still = 0.0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn bodies_awake(w: *const World) -> i32 {
    let w = &*w;
    w.body.iter().filter(|b| b.used && !b.asleep).count() as i32
}

// ---------- столкновения ----------
#[derive(Clone, Copy)]
struct Contact {
    a: i32, b: i32, // b = -1 — неподвижный мир
    ra: [f32; 3], rb: [f32; 3], n: [f32; 3], t1: [f32; 3], t2: [f32; 3],
    depth: f32, jn: f32, j1: f32, j2: f32, mn: f32, m1: f32, m2: f32, bounce: f32, jp: f32, speed: f32,
    cell: i32, // клетка мира, в которую упёрлись
    mat: u8,
}
const ZERO_CONTACT: Contact = Contact {
    a: 0, b: 0, ra: [0.0; 3], rb: [0.0; 3], n: [0.0; 3], t1: [0.0; 3], t2: [0.0; 3],
    depth: 0.0, jn: 0.0, j1: 0.0, j2: 0.0, mn: 0.0, m1: 0.0, m2: 0.0, bounce: 0.0, jp: 0.0, speed: 0.0, cell: 0, mat: 0,
};
static mut CONTACTS: [Contact; MAX_CONTACTS] = [ZERO_CONTACT; MAX_CONTACTS];
static mut NCONTACTS: usize = 0;

#[inline(always)]
fn world_solid(w: &World, x: i32, y: i32, z: i32) -> bool {
    if y < GROUND {
        return true;
    }
    if !inside(x, y, z) {
        return false;
    }
    w.v[idx(x, y, z)] != AIR
}
/// Ближайшая твёрдая клетка к шару; solid — мир (b == null) или сетка тела.
#[inline(always)]
unsafe fn solid_in(w: &World, b: *const Body, x: i32, y: i32, z: i32) -> bool {
    if b.is_null() { world_solid(w, x, y, z) } else { body_voxel(&*b, x, y, z) != AIR }
}
unsafe fn probe(w: &World, b: *const Body, p: &[f32; 3], normal: &mut [f32; 3], depth: &mut f32, cell: &mut [i32; 3]) -> bool {
    let mut best = RADIUS * RADIUS;
    let mut hit = false;
    let mut lo = [0i32; 3];
    let mut hi = [0i32; 3];
    for k in 0..3 {
        lo[k] = floorf(p[k] - RADIUS) as i32;
        hi[k] = floorf(p[k] + RADIUS) as i32;
    }
    for y in lo[1]..=hi[1] {
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                if !solid_in(w, b, x, y, z) {
                    continue;
                }
                let c = [x, y, z];
                let mut d = [0.0f32; 3];
                let mut d2 = 0.0f32;
                for k in 0..3 {
                    d[k] = if p[k] < c[k] as f32 { p[k] - c[k] as f32 } else if p[k] > (c[k] + 1) as f32 { p[k] - c[k] as f32 - 1.0 } else { 0.0 };
                    d2 += d[k] * d[k];
                }
                if d2 >= best {
                    continue;
                }
                best = d2;
                hit = true;
                *cell = c;
                if d2 > 1e-6 {
                    let len = sqrtf(d2);
                    for k in 0..3 {
                        normal[k] = d[k] / len;
                    }
                    *depth = RADIUS - len;
                } else {
                    // центр внутри: выходим через ближайшую открытую грань
                    let mut near = 1e9f32;
                    *normal = [0.0, 1.0, 0.0];
                    for k in 0..3 {
                        let mut s = -1i32;
                        while s <= 1 {
                            let mut nb = [x, y, z];
                            nb[k] += s;
                            if solid_in(w, b, nb[0], nb[1], nb[2]) {
                                s += 2;
                                continue;
                            }
                            let dist = if s < 0 { p[k] - c[k] as f32 } else { c[k] as f32 + 1.0 - p[k] };
                            if dist < near {
                                near = dist;
                                *normal = [0.0; 3];
                                normal[k] = s as f32;
                            }
                            s += 2;
                        }
                    }
                    *depth = RADIUS + if near < 1e8 { near } else { 0.5 };
                }
            }
        }
    }
    hit
}

unsafe fn add_contact(a: i32, b: i32, point: &[f32; 3], pa: &[f32; 3], pb: Option<&[f32; 3]>, n: &[f32; 3], depth: f32, cell: i32, mat: u8) {
    if NCONTACTS >= MAX_CONTACTS {
        return;
    }
    let c = &mut CONTACTS[NCONTACTS];
    NCONTACTS += 1;
    *c = ZERO_CONTACT;
    c.a = a;
    c.b = b;
    for k in 0..3 {
        c.ra[k] = point[k] - pa[k];
        c.rb[k] = match pb { Some(pb) => point[k] - pb[k], None => 0.0 };
        c.n[k] = n[k];
    }
    c.depth = depth;
    c.cell = cell;
    c.mat = mat;
}

unsafe fn find_contacts(w: &mut World) {
    NCONTACTS = 0;
    let top = w.top;
    for i in 0..MAX_BODIES {
        let a = &w.body[i];
        if !a.used || a.asleep {
            continue;
        }
        for q in 0..a.npts as usize {
            let mut p = [0.0f32; 3];
            let mut n = [0.0f32; 3];
            let mut depth = 0.0f32;
            let mut cell = [0i32; 3];
            let pt = core::slice::from_raw_parts(a.pts.add(q * 3), 3);
            mv(&a.rot, pt, &mut p);
            for k in 0..3 {
                p[k] += a.pos[k];
            }
            if p[1] > (top + 1) as f32 {
                continue;
            }
            if probe(w, core::ptr::null(), &p, &mut n, &mut depth, &mut cell) {
                let at = if inside(cell[0], cell[1], cell[2]) { idx(cell[0], cell[1], cell[2]) as i32 } else { -1 };
                let cp = [p[0] - n[0] * RADIUS, p[1] - n[1] * RADIUS, p[2] - n[2] * RADIUS];
                add_contact(i as i32, -1, &cp, &a.pos, None, &n, depth, at, if at >= 0 { w.v[at as usize] } else { EARTH });
            }
        }
    }
    // тело о тело: точки одного в сетке другого, в обе стороны
    for i in 0..MAX_BODIES {
        let a = &w.body[i];
        if !a.used || a.asleep {
            continue; // двигаются только бодрствующие
        }
        for j in 0..MAX_BODIES {
            let b = &w.body[j];
            if j == i || !b.used {
                continue;
            }
            if a.lo[0] > b.hi[0] || b.lo[0] > a.hi[0] || a.lo[1] > b.hi[1] || b.lo[1] > a.hi[1] || a.lo[2] > b.hi[2] || b.lo[2] > a.hi[2] {
                continue;
            }
            for q in 0..a.npts as usize {
                let mut p = [0.0f32; 3];
                let mut l = [0.0f32; 3];
                let mut n = [0.0f32; 3];
                let mut nw = [0.0f32; 3];
                let mut depth = 0.0f32;
                let mut cell = [0i32; 3];
                let pt = core::slice::from_raw_parts(a.pts.add(q * 3), 3);
                mv(&a.rot, pt, &mut p);
                for k in 0..3 {
                    p[k] += a.pos[k];
                }
                if p[0] < b.lo[0] - RADIUS || p[0] > b.hi[0] + RADIUS || p[1] < b.lo[1] - RADIUS || p[1] > b.hi[1] + RADIUS
                    || p[2] < b.lo[2] - RADIUS || p[2] > b.hi[2] + RADIUS {
                    continue;
                }
                let mut rel = [0.0f32; 3];
                for k in 0..3 {
                    rel[k] = p[k] - b.pos[k];
                }
                mtv(&b.rot, &rel, &mut l);
                for k in 0..3 {
                    l[k] += b.com[k];
                }
                if !probe(w, b as *const Body, &l, &mut n, &mut depth, &mut cell) {
                    continue;
                }
                mv(&b.rot, &n, &mut nw);
                let cp = [p[0] - nw[0] * RADIUS, p[1] - nw[1] * RADIUS, p[2] - nw[2] * RADIUS];
                add_contact(i as i32, j as i32, &cp, &a.pos, Some(&b.pos), &nw, depth, -1, body_voxel(b, cell[0], cell[1], cell[2]));
            }
        }
    }
}

fn point_velocity(b: &Body, r: &[f32; 3], v: &mut [f32; 3]) {
    cross3(&b.ang, r, v);
    for k in 0..3 {
        v[k] += b.vel[k];
    }
}
fn apply(b: &mut Body, r: &[f32; 3], j: &[f32; 3], sign: f32) {
    let mut t = [0.0f32; 3];
    let mut dw = [0.0f32; 3];
    cross3(r, j, &mut t);
    mv(&b.inv_world, &t, &mut dw);
    for k in 0..3 {
        b.vel[k] += sign * j[k] * b.inv_mass;
        b.ang[k] += sign * dw[k];
    }
}
fn mass_along(b: &Body, r: &[f32; 3], n: &[f32; 3]) -> f32 {
    let mut a = [0.0f32; 3];
    let mut c = [0.0f32; 3];
    let mut d = [0.0f32; 3];
    cross3(r, n, &mut a);
    mv(&b.inv_world, &a, &mut c);
    cross3(&c, r, &mut d);
    b.inv_mass + dot3(&d, n)
}

#[derive(Clone, Copy)]
struct Impact { body: i32, speed: f32, at: [f32; 3], mat: u8, cell: i32 }
const ZERO_IMPACT: Impact = Impact { body: 0, speed: 0.0, at: [0.0; 3], mat: 0, cell: 0 };

unsafe fn solve(w: &mut World, dt: f32, impact: &mut [Impact; 32], nimpact: &mut usize) {
    let wp = w as *mut World;
    let bodies = (*wp).body.as_mut_ptr();
    let mut hardest = [-1i32; MAX_BODIES];
    let mut speed = [0.0f32; MAX_BODIES];
    for i in 0..NCONTACTS {
        let c = &mut CONTACTS[i];
        let a = &mut *bodies.add(c.a as usize);
        let b: *mut Body = if c.b >= 0 { bodies.add(c.b as usize) } else { null_mut() };
        let mut va = [0.0f32; 3];
        let mut vb = [0.0f32; 3];
        point_velocity(a, &c.ra, &mut va);
        if !b.is_null() {
            point_velocity(&*b, &c.rb, &mut vb);
        }
        let rel = [va[0] - vb[0], va[1] - vb[1], va[2] - vb[2]];
        let vn = dot3(&rel, &c.n);
        // быстрый удар будит лежащее тело
        if !b.is_null() && (*b).asleep && vn < -4.0 {
            (*b).asleep = false;
            (*b).still = 0.0;
        }
        let fixed_b = !b.is_null() && (*b).asleep;
        let second = |r: &[f32; 3], n: &[f32; 3]| -> f32 { if !b.is_null() && !fixed_b { mass_along(&*b, r, n) } else { 0.0 } };
        c.mn = 1.0 / (mass_along(a, &c.ra, &c.n) + second(&c.rb, &c.n));
        let mut t1 = [rel[0] - c.n[0] * vn, rel[1] - c.n[1] * vn, rel[2] - c.n[2] * vn];
        let mut len = sqrtf(dot3(&t1, &t1));
        if len < 1e-4 {
            let axis = [if fabs(c.n[0]) < 0.8 { 1.0 } else { 0.0 }, if fabs(c.n[0]) < 0.8 { 0.0 } else { 1.0 }, 0.0];
            cross3(&c.n, &axis, &mut t1);
            len = sqrtf(dot3(&t1, &t1));
        }
        for k in 0..3 {
            c.t1[k] = t1[k] / len;
        }
        let (nn, t1c) = (c.n, c.t1);
        cross3(&nn, &t1c, &mut c.t2);
        c.m1 = 1.0 / (mass_along(a, &c.ra, &c.t1) + second(&c.rb, &c.t1));
        c.m2 = 1.0 / (mass_along(a, &c.ra, &c.t2) + second(&c.rb, &c.t2));
        c.bounce = if vn < -5.0 { -vn * 0.18 } else { 0.0 };
        c.speed = -vn;
        a.contacts += 1;
        if -vn > speed[c.a as usize] {
            speed[c.a as usize] = -vn;
            hardest[c.a as usize] = i as i32;
        }
    }
    for i in 0..MAX_BODIES {
        if hardest[i] < 0 || speed[i] < 5.5 || *nimpact >= 24 {
            continue;
        }
        let c = &CONTACTS[hardest[i] as usize];
        let m = &mut impact[*nimpact];
        *nimpact += 1;
        m.body = i as i32;
        m.speed = speed[i];
        for k in 0..3 {
            m.at[k] = (*wp).body[i].pos[k] + c.ra[k];
        }
        m.mat = c.mat;
        m.cell = c.cell;
    }
    for _ in 0..ITERATIONS {
        for i in 0..NCONTACTS {
            let c = &mut CONTACTS[i];
            let a = &mut *bodies.add(c.a as usize);
            let b: *mut Body = if c.b >= 0 { bodies.add(c.b as usize) } else { null_mut() };
            let moves = !b.is_null() && !(*b).asleep;
            let mut va = [0.0f32; 3];
            let mut vb = [0.0f32; 3];
            let mut j = [0.0f32; 3];
            point_velocity(a, &c.ra, &mut va);
            if moves {
                point_velocity(&*b, &c.rb, &mut vb);
            }
            let vn = (va[0] - vb[0]) * c.n[0] + (va[1] - vb[1]) * c.n[1] + (va[2] - vb[2]) * c.n[2];
            let mut dj = (c.bounce - vn) * c.mn;
            let old = c.jn;
            c.jn = if old + dj > 0.0 { old + dj } else { 0.0 };
            dj = c.jn - old;
            for k in 0..3 {
                j[k] = c.n[k] * dj;
            }
            apply(a, &c.ra, &j, 1.0);
            if moves {
                apply(&mut *b, &c.rb, &j, -1.0);
            }
            // трение
            let limit = 0.65 * c.jn;
            for f in 0..2 {
                let t = if f != 0 { c.t2 } else { c.t1 };
                point_velocity(a, &c.ra, &mut va);
                if moves {
                    point_velocity(&*b, &c.rb, &mut vb);
                }
                let vt = (va[0] - vb[0]) * t[0] + (va[1] - vb[1]) * t[1] + (va[2] - vb[2]) * t[2];
                let was = if f != 0 { c.j2 } else { c.j1 };
                let mut d = -vt * (if f != 0 { c.m2 } else { c.m1 });
                let acc = clampf(was + d, -limit, limit);
                if f != 0 { c.j2 = acc; } else { c.j1 = acc; }
                d = acc - was;
                for k in 0..3 {
                    j[k] = t[k] * d;
                }
                apply(a, &c.ra, &j, 1.0);
                if moves {
                    apply(&mut *b, &c.rb, &j, -1.0);
                }
            }
        }
    }
    // выталкивание из проникновения отдельной «ненастоящей» скоростью: не добавляет энергии
    for _ in 0..4 {
        for i in 0..NCONTACTS {
            let c = &mut CONTACTS[i];
            let a = &mut *bodies.add(c.a as usize);
            let b: *mut Body = if c.b >= 0 { bodies.add(c.b as usize) } else { null_mut() };
            let moves = !b.is_null() && !(*b).asleep;
            let mut want = (c.depth - 0.04) * 0.25 / dt;
            if want <= 0.0 {
                continue;
            }
            if want > 7.0 {
                want = 7.0;
            }
            let mut va = [0.0f32; 3];
            let mut vb = [0.0f32; 3];
            let mut t = [0.0f32; 3];
            let mut dw = [0.0f32; 3];
            cross3(&a.turn, &c.ra, &mut va);
            for k in 0..3 {
                va[k] += a.push[k];
            }
            if moves {
                cross3(&(*b).turn, &c.rb, &mut vb);
                for k in 0..3 {
                    vb[k] += (*b).push[k];
                }
            }
            let vn = (va[0] - vb[0]) * c.n[0] + (va[1] - vb[1]) * c.n[1] + (va[2] - vb[2]) * c.n[2];
            let mut dj = (want - vn) * c.mn;
            let old = c.jp;
            c.jp = if old + dj > 0.0 { old + dj } else { 0.0 };
            dj = c.jp - old;
            let j = [c.n[0] * dj, c.n[1] * dj, c.n[2] * dj];
            cross3(&c.ra, &j, &mut t);
            mv(&a.inv_world, &t, &mut dw);
            for k in 0..3 {
                a.push[k] += j[k] * a.inv_mass;
                a.turn[k] += dw[k];
            }
            if moves {
                cross3(&c.rb, &j, &mut t);
                mv(&(*b).inv_world, &t, &mut dw);
                for k in 0..3 {
                    (*b).push[k] -= j[k] * (*b).inv_mass;
                    (*b).turn[k] -= dw[k];
                }
            }
        }
    }
}

unsafe fn integrate(b: &mut Body, dt: f32) {
    let wx = (b.ang[0] + b.turn[0]) * 0.5 * dt;
    let wy = (b.ang[1] + b.turn[1]) * 0.5 * dt;
    let wz = (b.ang[2] + b.turn[2]) * 0.5 * dt;
    let (x, y, z, s) = (b.q[0], b.q[1], b.q[2], b.q[3]);
    b.q[0] += wx * s + wy * z - wz * y;
    b.q[1] += wy * s + wz * x - wx * z;
    b.q[2] += wz * s + wx * y - wy * x;
    b.q[3] += -wx * x - wy * y - wz * z;
    let l = sqrtf(b.q[0] * b.q[0] + b.q[1] * b.q[1] + b.q[2] * b.q[2] + b.q[3] * b.q[3]);
    for k in 0..4 {
        b.q[k] /= l;
    }
    for k in 0..3 {
        b.pos[k] += (b.vel[k] + b.push[k]) * dt;
        b.push[k] = 0.0;
        b.turn[k] = 0.0;
    }
    update_pose(b);
}

/// Лежит ли тело на чём-нибудь: пробуем сдвинуть его точки чуть вниз.
unsafe fn supported(w: &World, index: usize) -> bool {
    let a = &w.body[index];
    for q in 0..a.npts as usize {
        let mut p = [0.0f32; 3];
        let mut n = [0.0f32; 3];
        let mut depth = 0.0f32;
        let mut cell = [0i32; 3];
        let pt = core::slice::from_raw_parts(a.pts.add(q * 3), 3);
        mv(&a.rot, pt, &mut p);
        for k in 0..3 {
            p[k] += a.pos[k];
        }
        p[1] -= 0.2;
        if probe(w, core::ptr::null(), &p, &mut n, &mut depth, &mut cell) {
            return true;
        }
        for j in 0..MAX_BODIES {
            let b = &w.body[j];
            if j == index || !b.used || p[1] < b.lo[1] - 0.5 || p[1] > b.hi[1] + 0.5 || p[0] < b.lo[0] - 0.5
                || p[0] > b.hi[0] + 0.5 || p[2] < b.lo[2] - 0.5 || p[2] > b.hi[2] + 0.5 {
                continue;
            }
            let rel = [p[0] - b.pos[0], p[1] - b.pos[1], p[2] - b.pos[2]];
            let mut l = [0.0f32; 3];
            mtv(&b.rot, &rel, &mut l);
            for k in 0..3 {
                l[k] += b.com[k];
            }
            if probe(w, b as *const Body, &l, &mut n, &mut depth, &mut cell) {
                return true;
            }
        }
    }
    false
}

/// Крупный кусок «висит» не на одной точке: центр тяжести должен лежать над опорой (выпуклая оболочка точек касания, запас 1.5 клетки).
/// Иначе кусок, севший краем на обломок, засыпал бы в воздухе, хотя ему положено опрокинуться и упасть.
unsafe fn stable(w: &World, index: usize) -> bool {
    let a = &w.body[index];
    if a.count < 120 {
        return supported(w, index);
    }
    const CAP: usize = 1024;
    static mut PTS: [[f32; 2]; CAP] = [[0.0; 2]; CAP];
    static mut HULL: [[f32; 2]; CAP + 2] = [[0.0; 2]; CAP + 2];
    let pts = &mut *core::ptr::addr_of_mut!(PTS);
    let mut n = 0usize;
    for q in 0..a.npts as usize {
        let mut p = [0.0f32; 3];
        let mut nn = [0.0f32; 3];
        let mut depth = 0.0f32;
        let mut cell = [0i32; 3];
        let pt = core::slice::from_raw_parts(a.pts.add(q * 3), 3);
        mv(&a.rot, pt, &mut p);
        for k in 0..3 {
            p[k] += a.pos[k];
        }
        p[1] -= 0.2;
        let mut hit = probe(w, core::ptr::null(), &p, &mut nn, &mut depth, &mut cell);
        if !hit {
            for j in 0..MAX_BODIES {
                let b = &w.body[j];
                if j == index || !b.used || p[1] < b.lo[1] - 0.5 || p[1] > b.hi[1] + 0.5 || p[0] < b.lo[0] - 0.5
                    || p[0] > b.hi[0] + 0.5 || p[2] < b.lo[2] - 0.5 || p[2] > b.hi[2] + 0.5 {
                    continue;
                }
                let rel = [p[0] - b.pos[0], p[1] - b.pos[1], p[2] - b.pos[2]];
                let mut l = [0.0f32; 3];
                mtv(&b.rot, &rel, &mut l);
                for k in 0..3 {
                    l[k] += b.com[k];
                }
                if probe(w, b as *const Body, &l, &mut nn, &mut depth, &mut cell) {
                    hit = true;
                    break;
                }
            }
        }
        if hit && n < CAP {
            pts[n] = [p[0], p[2]];
            n += 1;
        }
    }
    if n == 0 {
        return false;
    }
    let c = [a.pos[0], a.pos[2]];
    let pts = &mut pts[..n];
    pts.sort_unstable_by(|u, v| u[0].partial_cmp(&v[0]).unwrap_or(core::cmp::Ordering::Equal).then(u[1].partial_cmp(&v[1]).unwrap_or(core::cmp::Ordering::Equal)));
    let hull = &mut *core::ptr::addr_of_mut!(HULL);
    let cross = |o: [f32; 2], p: [f32; 2], q: [f32; 2]| (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0]);
    let mut k = 0usize;
    for i in 0..n {
        while k >= 2 && cross(hull[k - 2], hull[k - 1], pts[i]) <= 0.0 {
            k -= 1;
        }
        hull[k] = pts[i];
        k += 1;
    }
    let lower = k + 1;
    let mut i = n as isize - 2;
    while i >= 0 {
        while k >= lower && cross(hull[k - 2], hull[k - 1], pts[i as usize]) <= 0.0 {
            k -= 1;
        }
        hull[k] = pts[i as usize];
        k += 1;
        i -= 1;
    }
    if k > 1 {
        k -= 1; // последняя точка повторяет первую
    }
    let tol = 1.5f32;
    if k >= 3 {
        for i in 0..k {
            let u = hull[i];
            let v = hull[(i + 1) % k];
            let len = sqrtf((v[0] - u[0]) * (v[0] - u[0]) + (v[1] - u[1]) * (v[1] - u[1])) + 1e-6;
            if cross(u, v, c) / len < -tol {
                return false;
            }
        }
        return true;
    }
    // опора — точка или отрезок
    let u = hull[0];
    let v = if k >= 2 { hull[1] } else { hull[0] };
    let (dx, dz) = (v[0] - u[0], v[1] - u[1]);
    let l2 = dx * dx + dz * dz;
    let t = if l2 > 1e-6 { clampf(((c[0] - u[0]) * dx + (c[1] - u[1]) * dz) / l2, 0.0, 1.0) } else { 0.0 };
    let (ex, ez) = (u[0] + dx * t - c[0], u[1] + dz * t - c[1]);
    sqrtf(ex * ex + ez * ez) <= tol
}

/// Вода выталкивает, тормозит и несёт по течению.
unsafe fn buoyancy(wp: *mut World, bi: usize, dt: f32) {
    let w = &mut *wp;
    let b = &mut w.body[bi] as *mut Body;
    let b = &mut *b;
    let mut under = 0;
    let mut arm = [0.0f32; 3];
    for q in 0..b.npts as usize {
        let mut r = [0.0f32; 3];
        let mut p = [0.0f32; 3];
        let pt = core::slice::from_raw_parts(b.pts.add(q * 3), 3);
        mv(&b.rot, pt, &mut r);
        for k in 0..3 {
            p[k] = r[k] + b.pos[k];
        }
        if !crate::water::water_at(wp, p.as_ptr()) {
            continue;
        }
        under += 1;
        for k in 0..3 {
            arm[k] += r[k];
        }
    }
    let before = b.wet;
    b.wet = if b.npts != 0 { under as f32 / b.npts as f32 } else { 0.0 };
    if under == 0 {
        return;
    }
    for k in 0..3 {
        arm[k] /= under as f32;
    }
    let heavy = b.mass / (if b.count > 0 { b.count } else { 1 }) as f32;
    let lift = if b.car != 0 { 1.55 - w.car[(b.car - 1) as usize].flooded } else { clampf(1.15 / heavy, 0.35, 1.6) };
    let j = [0.0f32, b.mass * GRAVITY * b.wet * lift * dt, 0.0];
    let mut t = [0.0f32; 3];
    let mut dw = [0.0f32; 3];
    b.vel[1] += j[1] * b.inv_mass;
    cross3(&arm, &j, &mut t);
    mv(&b.inv_world, &t, &mut dw);
    let drag = 1.0 - clampf(b.wet * 2.4 * dt, 0.0, 0.5);
    let mut flow = [0.0f32; 2];
    crate::water::water_flow(wp, b.pos.as_ptr(), flow.as_mut_ptr());
    for k in 0..3 {
        b.vel[k] *= drag;
        b.ang[k] = (b.ang[k] + dw[k] * 0.6) * drag;
    }
    b.vel[0] += flow[0] * 26.0 * b.wet * dt;
    b.vel[2] += flow[1] * 26.0 * b.wet * dt;
    if before == 0.0 && b.vel[1] < -7.0 && b.mass > 20.0 {
        emit(wp, EV_SPLASH as i32, b.pos.as_ptr(), clampf(-b.vel[1] / 30.0, 0.3, 1.0), WATER);
        for _ in 0..4 {
            puff(wp, b.pos.as_ptr(), 4.0, 1.0, false);
        }
    }
}

static mut ACC: f32 = 0.0;
static mut IMPACT: [Impact; 32] = [ZERO_IMPACT; 32];

/// Возвращает силу тряски от ударов.
#[no_mangle]
pub unsafe extern "C" fn phys_step(wp: *mut World, dt: f32) -> f32 {
    let w = &mut *wp;
    let mut shake = 0.0f32;
    let mut any = false;
    for i in 0..MAX_BODIES {
        any |= w.body[i].used;
    }
    if !any {
        ACC = 0.0;
        return 0.0;
    }
    ACC += dt;
    let mut steps = 0;
    while ACC >= STEP && steps < 5 {
        ACC -= STEP;
        steps += 1;
        let mut nimpact = 0usize;
        for i in 0..MAX_BODIES {
            if !w.body[i].used {
                continue;
            }
            w.body[i].contacts = 0;
            w.body[i].age += STEP;
            if w.body[i].asleep {
                continue;
            }
            w.body[i].vel[1] -= GRAVITY * STEP;
            if w.nwet != 0 {
                buoyancy(wp, i, STEP);
            } else {
                w.body[i].wet = 0.0;
            }
        }
        car_forces(wp, STEP);
        drone_forces(wp, STEP);
        find_contacts(w);
        solve(w, STEP, &mut IMPACT, &mut nimpact);
        for i in 0..MAX_BODIES {
            let b = &mut w.body[i] as *mut Body;
            let b = &mut *b;
            if !b.used || b.asleep {
                continue;
            }
            let v = sqrtf(dot3(&b.vel, &b.vel));
            let a = sqrtf(dot3(&b.ang, &b.ang));
            if v > 55.0 {
                for k in 0..3 { b.vel[k] *= 55.0 / v; }
            }
            if a > 9.0 {
                for k in 0..3 { b.ang[k] *= 9.0 / a; }
            }
            // чем дольше лежит и дрожит, тем сильнее гасим
            let damp = if b.contacts > 2 && v < 2.5 && a < 1.5 { 0.96 } else { 0.9995 };
            for k in 0..3 {
                b.vel[k] *= damp;
                b.ang[k] *= damp;
            }
            integrate(b, STEP);
            if b.contacts != 0 && v < 1.1 && a < 0.6 {
                b.still += STEP;
            } else {
                b.still *= 0.9;
            }
            if b.car == 0 && !b.uav && !b.bot && !(b.drone && w.drone.armed) && (b.still > 0.5 || (b.age > 14.0 && v < 3.5 && b.contacts != 0)) && b.check >= 0.0 {
                if stable(&*(wp as *const World), i) {
                    b.asleep = true;
                    b.check = 0.0;
                    b.vel = [0.0; 3];
                    b.ang = [0.0; 3];
                } else {
                    b.check = -0.5; // опрокидывается: пусть падает, проверим позже
                    b.still = 0.0;
                }
            }
            if b.check < 0.0 {
                b.check += STEP;
            }
            if b.pos[1] < -20.0 || b.pos[0] < -60.0 || b.pos[0] > SX as f32 + 60.0 || b.pos[2] < -60.0 || b.pos[2] > SZ as f32 + 60.0 {
                free_body(b);
            }
        }
        // последствия ударов: трещины, пролом перекрытий, звук и пыль
        let mut fractures = 0;
        for q in 0..nimpact {
            let m = IMPACT[q];
            let b = &mut w.body[m.body as usize] as *mut Body;
            if !(*b).used {
                continue;
            }
            if (*b).car != 0 {
                car_hit(wp, (*b).car - 1, m.at.as_ptr(), m.speed);
            }
            if (*b).drone {
                drone_hit(wp, m.at.as_ptr(), m.speed);
            }
            if !(*b).used {
                continue;
            }
            let b = &mut *b;
            let heavy = clampf(b.mass / 900.0, 0.0, 1.0);
            if m.speed > 7.0 && b.age > 0.08 {
                emit(wp, EV_IMPACT as i32, m.at.as_ptr(), clampf(m.speed / 28.0, 0.1, 1.0) * (0.35 + 0.65 * clampf(b.mass / 300.0, 0.0, 1.0)), m.mat);
                if m.speed > 9.0 && m.mat != AIR {
                    // брызги обломков и искры от удара
                    let from = [m.at[0], m.at[1] - 1.0, m.at[2]];
                    let bits = 1 + (heavy * 5.0 + m.speed / 12.0) as i32;
                    for _ in 0..bits {
                        spawn_debris(wp, m.at.as_ptr(), m.mat, from.as_ptr(), 5.0 + m.speed * 0.25);
                    }
                }
                if m.speed > 10.0 && b.mass > 60.0 {
                    puff(wp, m.at.as_ptr(), 3.0, 1.2 + heavy * 2.0, false);
                    if heavy * m.speed / 28.0 > shake {
                        shake = heavy * m.speed / 28.0;
                    }
                }
            }
            // проламываем то, на что упали
            if b.mass > 90.0 && m.speed > 13.0 && m.cell >= (SX * SZ) as i32 * GROUND {
                let cx = m.cell % SX as i32;
                let cy = m.cell / (SX * SZ) as i32;
                let cz = m.cell / SX as i32 % SZ as i32;
                let mut broken = 0;
                let reach = if b.mass > 500.0 { 2 } else { 1 };
                for y in cy - reach..=cy {
                    for z in cz - reach..=cz + reach {
                        for x in cx - reach..=cx + reach {
                            if !inside(x, y, z) || y < GROUND {
                                continue;
                            }
                            let v = w.v[idx(x, y, z)];
                            if v != AIR && m.speed > toughness(v) - 2.0 && rng_next(wp) % 100 < 65 {
                                break_voxel(wp, idx(x, y, z) as i32);
                                broken += 1;
                            }
                        }
                    }
                }
                if broken != 0 {
                    w.dirty = true;
                    for k in 0..3 {
                        b.vel[k] *= 0.9;
                    }
                }
            }
            if b.car == 0 && !b.drone && !b.uav && !b.bot && b.count > 120 && b.gen < 2 && b.age > 0.3 && fractures < 2
                && m.speed > toughness(m.mat) && m.speed * b.mass > 2600.0 {
                fractures += 1;
                emit(wp, EV_BREAK as i32, m.at.as_ptr(), clampf(m.speed / 30.0, 0.3, 1.0), m.mat);
                fracture(wp, m.body, &m.at);
            }
        }
    }
    if ACC > STEP {
        ACC = STEP;
    }
    // раз в полсекунды проверяем, не выбило ли опору из-под лежащих
    for i in 0..MAX_BODIES {
        if !w.body[i].used || !w.body[i].asleep {
            continue;
        }
        w.body[i].check += dt;
        if w.body[i].check < 0.5 {
            continue;
        }
        w.body[i].check = 0.0;
        let held = if w.body[i].car != 0 { car_supported(wp, &w.body[i]) || supported(w, i) } else { stable(w, i) };
        // лёгкое всплывает, когда подходит вода
        let b = &w.body[i];
        let floats = w.nwet != 0 && crate::water::water_at(wp, b.pos.as_ptr()) && b.mass < 1.3 * b.count as f32;
        if !held || floats {
            w.body[i].asleep = false;
            w.body[i].still = 0.0;
        }
    }
    shake
}
