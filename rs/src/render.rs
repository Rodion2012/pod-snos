//! Программный рендер с трассировкой лучей по воксельной сетке (бывший render.c).
use crate::ffi::*;
use crate::phys::body_ray;
use crate::types::*;
use core::sync::atomic::{AtomicI32, Ordering::Relaxed};

#[derive(Clone, Copy)]
struct V { x: f32, y: f32, z: f32 }
#[inline(always)] fn v3(x: f32, y: f32, z: f32) -> V { V { x, y, z } }
#[inline(always)] fn add(a: V, b: V) -> V { v3(a.x + b.x, a.y + b.y, a.z + b.z) }
#[inline(always)] fn sub(a: V, b: V) -> V { v3(a.x - b.x, a.y - b.y, a.z - b.z) }
#[inline(always)] fn mul(a: V, b: V) -> V { v3(a.x * b.x, a.y * b.y, a.z * b.z) }
#[inline(always)] fn sc(a: V, k: f32) -> V { v3(a.x * k, a.y * k, a.z * k) }
#[inline(always)] fn dot(a: V, b: V) -> f32 { a.x * b.x + a.y * b.y + a.z * b.z }
#[inline(always)] unsafe fn norm(a: V) -> V { sc(a, 1.0 / sqrtf(dot(a, a))) }
#[inline(always)] fn lerp(a: V, b: V, k: f32) -> V { add(a, sc(sub(b, a), k)) }
#[inline(always)] fn maxf(a: f32, b: f32) -> f32 { if a > b { a } else { b } }
#[inline(always)] fn minf(a: f32, b: f32) -> f32 { if a < b { a } else { b } }
#[inline(always)] unsafe fn frac1(v: f32) -> f32 { v - floorf(v) }
#[inline(always)] fn fabsf(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7fff_ffff) }
fn ipow(mut x: f32, mut n: i32) -> f32 {
    let mut r = 1.0;
    while n != 0 {
        if n & 1 != 0 {
            r *= x;
        }
        n >>= 1;
        x *= x;
    }
    r
}
#[inline(always)] fn is_zero(a: V) -> bool { a.x == 0.0 && a.y == 0.0 && a.z == 0.0 }
#[inline(always)]
unsafe fn get_voxel(w: *const World, x: i32, y: i32, z: i32) -> u8 {
    if inside(x, y, z) { (*w).v[idx(x, y, z)] } else { AIR }
}

const FOV: f32 = 0.72;
const BX: usize = SX / 8;
const BZ: usize = SZ / 8;
const BLOCKS: usize = BX * BZ * (SY / 8);

#[no_mangle]
pub unsafe extern "C" fn rgb(r: f32, g: f32, b: f32) -> u32 {
    0xFF000000u32 | (clampf(b, 0.0, 255.0) as u32) << 16 | (clampf(g, 0.0, 255.0) as u32) << 8 | clampf(r, 0.0, 255.0) as u32
}

const SUN_COLOR: V = V { x: 1.18, y: 1.00, z: 0.76 };
const SKY_LIGHT: V = V { x: 0.36, y: 0.46, z: 0.68 };
const BOUNCE: V = V { x: 0.34, y: 0.29, z: 0.22 };
const SUN_RADIUS: f32 = 0.038;
const PATTERN: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

static mut G_SUN: V = V { x: 0.0, y: 0.0, z: 0.0 }; // задаётся перед кадром, до запуска потоков
#[inline(always)] unsafe fn sun_dir() -> V { G_SUN }

const CHARGE: u8 = 8;

fn material(m: u8) -> V {
    match m {
        EARTH => v3(112.0, 128.0, 84.0),
        BRICK => v3(160.0, 88.0, 70.0),
        CONCRETE => v3(168.0, 166.0, 158.0),
        WOOD => v3(142.0, 110.0, 76.0),
        METAL => v3(98.0, 112.0, 128.0),
        GLASS => v3(132.0, 196.0, 218.0),
        ROOF => v3(86.0, 74.0, 82.0),
        CHARGE => v3(245.0, 40.0, 30.0),
        GRASS => v3(100.0, 130.0, 62.0),
        ASPHALT => v3(78.0, 80.0, 86.0),
        MARK => v3(212.0, 212.0, 204.0),
        SIDEWALK => v3(160.0, 156.0, 148.0),
        PARQUET => v3(162.0, 116.0, 74.0),
        TILE => v3(196.0, 192.0, 182.0),
        CARPET => v3(142.0, 58.0, 66.0),
        SAND => v3(204.0, 180.0, 128.0),
        DIRT => v3(132.0, 106.0, 80.0),
        PLASTER => v3(214.0, 206.0, 190.0),
        PLASTER_Y => v3(222.0, 190.0, 130.0),
        PLASTER_B => v3(122.0, 158.0, 178.0),
        PLASTER_G => v3(154.0, 178.0, 144.0),
        DARKWOOD => v3(98.0, 68.0, 48.0),
        WHITE => v3(224.0, 226.0, 230.0),
        BLACK => v3(36.0, 38.0, 44.0),
        RED => v3(176.0, 54.0, 48.0),
        BLUE => v3(54.0, 92.0, 164.0),
        GREEN => v3(64.0, 134.0, 84.0),
        YELLOW => v3(228.0, 180.0, 54.0),
        LEAF => v3(76.0, 128.0, 52.0),
        TRUNK => v3(104.0, 78.0, 54.0),
        BOOKS => v3(150.0, 100.0, 80.0),
        GOODS => v3(186.0, 150.0, 100.0),
        WATER => v3(44.0, 88.0, 110.0),
        LAMP => v3(255.0, 228.0, 170.0),
        LAMPGLASS => v3(235.0, 232.0, 210.0),
        ROOFRED => v3(156.0, 66.0, 52.0),
        BURNING => v3(255.0, 140.0, 30.0),
        BARREL => v3(186.0, 44.0, 36.0),
        _ => v3(255.0, 0.0, 255.0),
    }
}

#[no_mangle]
pub unsafe extern "C" fn material_color(m: u8, out: *mut f32) {
    let c = material(m);
    *out = c.x;
    *out.add(1) = c.y;
    *out.add(2) = c.z;
}

#[no_mangle]
pub unsafe extern "C" fn camera_basis(c: *const Camera, f: *mut f32, r: *mut f32, u: *mut f32) {
    let c = &*c;
    if c.full {
        for k in 0..3 {
            *f.add(k) = c.f[k];
            *r.add(k) = c.r[k];
            *u.add(k) = c.u[k];
        }
        return;
    }
    let (sy, cy, sp, cp) = (sinf(c.yaw), cosf(c.yaw), sinf(c.pitch), cosf(c.pitch));
    *f = sy * cp; *f.add(1) = sp; *f.add(2) = cy * cp;
    *r = cy; *r.add(1) = 0.0; *r.add(2) = -sy;
    *u = -sy * sp; *u.add(1) = cp; *u.add(2) = -cy * sp;
    if c.roll != 0.0 {
        // крен вокруг взгляда: правая сторона идёт вверх при положительном
        let s = sinf(c.roll);
        let k = cosf(c.roll);
        for i in 0..3 {
            let a = *r.add(i);
            let b = *u.add(i);
            *r.add(i) = a * k + b * s;
            *u.add(i) = b * k - a * s;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn make_blocks(w: *const World, b: *mut u8) {
    core::ptr::write_bytes(b, 0, BLOCKS);
    let top = if ((*w).top as usize) < SY { (*w).top } else { SY as i32 };
    for y in GROUND..top {
        for z in 0..SZ {
            let base = y as usize * SX * SZ + z * SX;
            for x in 0..SX {
                if (*w).v[base + x] != AIR || (*w).water[base + x] != 0 {
                    *b.add(x / 8 + z / 8 * BX + y as usize / 8 * BX * BZ) = 1;
                }
            }
        }
    }
}

#[inline(always)]
fn smallest(v: &[f32; 3]) -> usize {
    if v[0] < v[1] {
        return if v[0] < v[2] { 0 } else { 2 };
    }
    if v[1] < v[2] { 1 } else { 2 }
}

#[no_mangle]
pub unsafe extern "C" fn cast_ray(w: *const World, blocks: *const u8, o: *const f32, d: *const f32, max: f32, through_glass: bool) -> Hit {
    let none: Hit = core::mem::zeroed();
    let o = [*o, *o.add(1), *o.add(2)];
    let d = [*d, *d.add(1), *d.add(2)];
    let size = [SX as i32, SY as i32, SZ as i32];
    let mut t0 = 0.0f32;
    let mut entry = 1usize;
    for k in 0..3 {
        if o[k] < 0.0 || o[k] >= size[k] as f32 {
            if d[k] == 0.0 {
                return none;
            }
            let edge = if d[k] > 0.0 { 0.0 } else { size[k] as f32 };
            let t = (edge - o[k]) / d[k];
            if t < 0.0 {
                return none;
            }
            if t > t0 {
                t0 = t;
                entry = k;
            }
        }
    }
    let mut cell = [0i32; 3];
    let mut step = [0i32; 3];
    let mut next = [3e38f32; 3];
    let mut delta = [3e38f32; 3];
    for k in 0..3 {
        let p = o[k] + d[k] * (t0 + 1e-3);
        cell[k] = floorf(p) as i32;
        if cell[k] < 0 || cell[k] >= size[k] {
            return none;
        }
        if d[k] != 0.0 {
            step[k] = if d[k] > 0.0 { 1 } else { -1 };
            delta[k] = fabsf(1.0 / d[k]);
            let edge = cell[k] as f32 + if d[k] > 0.0 { 1.0 } else { 0.0 };
            next[k] = (edge - o[k]) / d[k];
        }
    }
    let stride = [1i32, (SX * SZ) as i32, SX as i32];
    let mut i = idx(cell[0], cell[1], cell[2]) as i32;
    let mut axis = entry;
    let mut t = t0;
    loop {
        let mut m = (*w).v[i as usize];
        if m == 0 && !blocks.is_null() && !through_glass && (*w).water[i as usize] >= 3 {
            m = WATER; // запасной рендер: вода плоским цветом
        }
        if m != AIR && !(through_glass && m == GLASS) {
            return Hit { ok: true, t, cell, axis: axis as i32, mat: m, body: false, n: [0.0; 3], local: [0.0; 3] };
        }
        if !blocks.is_null() && cell[1] >= GROUND && *blocks.add(((cell[0] >> 3) as usize) + ((cell[2] >> 3) as usize) * BX + ((cell[1] >> 3) as usize) * BX * BZ) == 0 {
            // пустой блок проходим одним прыжком
            let mut left = [0i32; 3];
            let mut exit = [3e38f32; 3];
            for k in 0..3 {
                if step[k] != 0 {
                    left[k] = if step[k] > 0 { 8 - (cell[k] & 7) } else { (cell[k] & 7) + 1 };
                    if k == 1 && step[1] < 0 && cell[1] < 8 {
                        left[1] = cell[1] - GROUND + 1;
                    }
                    exit[k] = next[k] + (left[k] - 1) as f32 * delta[k];
                }
            }
            axis = smallest(&exit);
            t = exit[axis];
            for k in 0..3 {
                let mut n = 0;
                if k == axis {
                    n = left[k];
                } else if step[k] != 0 && t >= next[k] {
                    n = ((t - next[k]) / delta[k]) as i32 + 1;
                    if n > left[k] - 1 {
                        n = left[k] - 1;
                    }
                }
                if n > 0 {
                    cell[k] += step[k] * n;
                    next[k] += delta[k] * n as f32;
                    i += stride[k] * step[k] * n;
                }
            }
        } else {
            axis = smallest(&next);
            t = next[axis];
            cell[axis] += step[axis];
            next[axis] += delta[axis];
            i += stride[axis] * step[axis];
        }
        if t > max || cell[axis] < 0 || cell[axis] >= size[axis] || (step[1] > 0 && cell[1] >= (*w).top) {
            return none;
        }
    }
}

#[inline(always)]
unsafe fn castv(w: *const World, b: *const u8, o: V, d: V, max: f32, through: bool) -> Hit {
    let oo = [o.x, o.y, o.z];
    let dd = [d.x, d.y, d.z];
    let mut h = cast_ray(w, b, oo.as_ptr(), dd.as_ptr(), max, through);
    let k = body_ray(w, oo.as_ptr(), dd.as_ptr(), if h.ok { h.t } else { max }, through);
    if k.ok {
        h = Hit { ok: true, t: k.t, cell: k.cell, axis: k.axis, mat: k.mat, body: true, n: k.n, local: k.local };
    }
    h
}

unsafe fn hash3(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ (z as u32).wrapping_mul(1274126177);
    h = (h ^ (h >> 13)).wrapping_mul(1103515245);
    ((h ^ (h >> 16)) & 1023) as f32 / 1023.0
}
unsafe fn noise(x: f32, y: f32) -> f32 {
    let ix = floorf(x);
    let iy = floorf(y);
    let fx = x - ix;
    let fy = y - iy;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let a0 = ix as i32;
    let b0 = iy as i32;
    let mut a = hash3(a0, b0, 7);
    let b = hash3(a0 + 1, b0, 7);
    let mut c = hash3(a0, b0 + 1, 7);
    let d = hash3(a0 + 1, b0 + 1, 7);
    a += (b - a) * sx;
    c += (d - c) * sx;
    a + (c - a) * sy
}

unsafe fn sky(d: V) -> V {
    let up = maxf(d.y, 0.0);
    let mut c = lerp(v3(214.0, 222.0, 228.0), v3(74.0, 128.0, 204.0), sqrtf(up));
    let s = maxf(dot(d, sun_dir()), 0.0);
    let halo = ipow(s, 12) * 0.35 + ipow(s, 180) * 0.6;
    c = lerp(c, v3(255.0, 232.0, 180.0), minf(halo, 1.0));
    if s > 0.9993 {
        c = v3(255.0, 250.0, 225.0);
    }
    if d.y > 0.02 {
        let u = d.x / (d.y + 0.12);
        let v = d.z / (d.y + 0.12);
        let n = noise(u * 1.7, v * 1.7) * 0.6 + noise(u * 4.3, v * 4.3) * 0.28 + noise(u * 11.0, v * 11.0) * 0.12;
        let cover = clampf((n - 0.52) * 3.2, 0.0, 1.0) * minf(d.y * 7.0, 1.0);
        c = lerp(c, lerp(v3(250.0, 247.0, 240.0), v3(190.0, 198.0, 214.0), clampf(n - 0.65, 0.0, 0.35) * 2.5), cover * 0.9);
    }
    if d.y < 0.075 && d.y > -0.02 {
        let a = atan2f(d.z, d.x);
        let h = 0.012 + noise(a * 14.0, 0.0) * 0.028 + noise(a * 60.0, 3.0) * 0.012;
        if d.y < h {
            c = lerp(v3(118.0, 144.0, 154.0), c, 0.2);
        }
    }
    c
}

#[inline(always)] unsafe fn band(v: f32, w: f32) -> bool { frac1(v) < w }

unsafe fn texture(mat: u8, p: &[f32; 3], cell: &[i32; 3], axis: usize, detail: f32) -> V {
    let a = if axis == 0 { p[2] } else { p[0] };
    let b = if axis == 1 { p[2] } else { p[1] };
    let base = material(mat);
    let mut c = base;
    let cube = hash3(cell[0], cell[1], cell[2]) - 0.5;
    let grain = hash3(floorf(a * 7.0) as i32, floorf(b * 7.0) as i32, axis as i32) - 0.5;
    let mut k = 1.0 + (cube * 0.10 + grain * 0.14) * detail;
    match mat {
        EARTH => {
            let r = sqrtf((p[0] - 64.0) * (p[0] - 64.0) + (p[2] - 64.0) * (p[2] - 64.0));
            let n = noise(p[0] * 0.13, p[2] * 0.13);
            let soil = clampf((34.0 + n * 16.0 - r) * 0.16, 0.0, 1.0);
            let grass = lerp(v3(86.0, 118.0, 56.0), v3(138.0, 142.0, 74.0), noise(p[0] * 0.31, p[2] * 0.31));
            let dirt = lerp(v3(150.0, 126.0, 98.0), v3(118.0, 102.0, 86.0), noise(p[0] * 0.7, p[2] * 0.7));
            c = lerp(grass, dirt, soil);
            let pebble = hash3(floorf(p[0] * 4.0) as i32, floorf(p[2] * 4.0) as i32, 3) - 0.5;
            k = 1.0 + pebble * 0.22 * detail;
        }
        BRICK => {
            if axis != 1 {
                let row = floorf(b * 2.0) as i32;
                let shifted = a + (row & 1) as f32 * 0.5;
                let tone = hash3(floorf(shifted) as i32, row, cell[0] ^ cell[2]) - 0.5;
                k = 1.0 + (tone * 0.28 + grain * 0.10) * detail;
                if band(b * 2.0, 0.14) || band(shifted, 0.07) {
                    c = lerp(base, v3(184.0, 172.0, 158.0), 0.6 * detail);
                }
            }
        }
        CONCRETE => {
            k += (noise(a * 1.3, b * 1.3) - 0.5) * 0.22;
            if band(a / 4.0, 0.015) || band(b / 4.0, 0.015) {
                k *= 1.0 - 0.25 * detail;
            }
        }
        WOOD => {
            let plank = floorf(a * 2.0) as i32;
            k = 1.0 + ((hash3(plank, 5, 1) - 0.5) * 0.3 + (noise(a * 9.0, b * 0.8) - 0.5) * 0.35) * detail;
            if band(a * 2.0, 0.08) {
                k *= 1.0 - 0.4 * detail;
            }
        }
        METAL => {
            k = 1.0 + grain * 0.06 * detail + (if band(a * 2.0, 0.4) { 0.14 * detail } else { -0.04 * detail });
            c = lerp(base, v3(138.0, 84.0, 52.0), clampf((noise(a * 0.9, b * 0.9) - 0.58) * 3.0, 0.0, 0.7));
        }
        ROOF => {
            let row = floorf(p[2] * 2.0) as i32;
            k = 1.0 + (hash3(floorf(p[0] * 1.5 + (row & 1) as f32 * 0.5) as i32, row, 9) - 0.5) * 0.3 * detail;
            if band(p[2] * 2.0, 0.16) {
                k *= 1.0 - 0.35 * detail;
            }
        }
        CHARGE => {
            k = if band(b * 3.0, 0.3) { 0.45 } else { 1.0 };
        }
        GRASS => {
            c = lerp(v3(88.0, 122.0, 52.0), v3(142.0, 152.0, 80.0), noise(p[0] * 0.31, p[2] * 0.31));
            c = lerp(c, v3(70.0, 104.0, 50.0), clampf((noise(p[0] * 0.08, p[2] * 0.08) - 0.55) * 3.0, 0.0, 1.0));
            let blade = hash3(floorf(p[0] * 5.0) as i32, floorf(p[2] * 5.0) as i32, floorf(p[1] * 5.0) as i32) - 0.5;
            k = 1.0 + blade * 0.34 * detail;
        }
        ASPHALT => {
            let speck = hash3(floorf(a * 6.0) as i32, floorf(b * 6.0) as i32, 11) - 0.5;
            k = 1.0 + speck * 0.26 * detail + (noise(a * 0.21, b * 0.21) - 0.5) * 0.22;
            if fabsf(noise(a * 0.33, b * 0.33) - 0.5) < 0.012 {
                k *= 1.0 - 0.34 * detail;
            }
        }
        MARK => {
            k = 1.0 - clampf((noise(a * 1.7, b * 1.7) - 0.55) * 1.6, 0.0, 0.45) * detail;
        }
        SIDEWALK => {
            let tone_ = hash3(floorf(a / 3.0) as i32, floorf(b / 3.0) as i32, 13) - 0.5;
            k = 1.0 + (tone_ * 0.14 + grain * 0.12) * detail;
            if band(a / 3.0, 0.035) || band(b / 3.0, 0.035) {
                k *= 1.0 - 0.3 * detail;
            }
        }
        SAND | DIRT => {
            k = 1.0 + grain * 0.3 * detail + (noise(a * 0.6, b * 0.6) - 0.5) * 0.25;
        }
        PARQUET => {
            let row = floorf(b * 1.5) as i32;
            let shifted = a / 4.0 + (row * 3 % 7) as f32 / 7.0;
            k = 1.0 + ((hash3(floorf(shifted) as i32, row, 17) - 0.5) * 0.3 + (noise(a * 0.7, b * 11.0) - 0.5) * 0.2) * detail;
            if band(b * 1.5, 0.06) || band(shifted, 0.02) {
                k *= 1.0 - 0.34 * detail;
            }
        }
        TILE => {
            k = if ((floorf(a / 2.0) as i32 + floorf(b / 2.0) as i32) & 1) != 0 { 1.07 } else { 0.82 };
            if band(a / 2.0, 0.04) || band(b / 2.0, 0.04) {
                k *= 1.0 - 0.25 * detail;
            }
        }
        CARPET | RED | BLUE | GREEN | YELLOW => {
            k = 1.0 + (hash3(floorf(a * 9.0) as i32, floorf(b * 9.0) as i32, 19) - 0.5) * 0.2 * detail;
        }
        PLASTER | PLASTER_Y | PLASTER_B | PLASTER_G => {
            k = 1.0 + (noise(a * 2.3, b * 2.3) - 0.5) * 0.09 * detail + grain * 0.04 * detail;
            if axis != 1 && p[1] < GROUND as f32 + 0.8 {
                k *= 0.62;
            }
            if mat == PLASTER_B && axis != 1 && band(b * 2.0, 0.1) {
                k *= 1.0 - 0.22 * detail; // сайдинг
            }
        }
        DARKWOOD => {
            k = 1.0 + (noise(a * 9.0, b * 0.9) - 0.5) * 0.4 * detail;
            if band(b, 0.05) {
                k *= 1.0 - 0.3 * detail;
            }
        }
        BOOKS | GOODS => {
            const PAL: [[u8; 3]; 8] = [[170, 58, 48], [52, 92, 150], [62, 124, 80], [214, 170, 62], [230, 222, 204], [120, 70, 130], [60, 140, 150], [190, 112, 60]];
            if axis == 1 {
                c = if mat == BOOKS { v3(206.0, 194.0, 168.0) } else { v3(176.0, 148.0, 104.0) };
            } else {
                let per = if mat == BOOKS { 3.0 } else { 2.0 };
                let item = floorf(a * per) as i32;
                let shelf = floorf(b) as i32;
                let h = hash3(item, shelf, cell[0] + cell[2]);
                let q = &PAL[(h * 7.99) as usize];
                c = lerp(base, v3(q[0] as f32, q[1] as f32, q[2] as f32), detail);
                let fa = frac1(a * per);
                let fb = frac1(b);
                k = 1.0;
                if detail > 0.3 {
                    if fa < 0.1 {
                        k = 0.45;
                    }
                    if mat == BOOKS {
                        if fb > 0.78 + h * 0.2 {
                            k = 0.3;
                        } else if fb > 0.56 && fb < 0.66 {
                            c = v3(222.0, 190.0, 112.0);
                        }
                    } else if fb > 0.84 {
                        k = 0.4;
                    } else if fb > 0.3 && fb < 0.58 && fa > 0.22 && fa < 0.86 {
                        c = v3(238.0, 232.0, 214.0);
                    }
                }
            }
        }
        LEAF => {
            let n = hash3(floorf(p[0] * 4.0) as i32, floorf(p[1] * 4.0) as i32, floorf(p[2] * 4.0) as i32) - 0.5;
            c = lerp(v3(60.0, 108.0, 46.0), v3(120.0, 156.0, 58.0), hash3(cell[0], cell[1], cell[2]));
            k = 1.0 + n * 0.62 * detail;
        }
        TRUNK => {
            k = 1.0 + (noise((a + p[0]) * 6.0, b * 1.3) - 0.5) * 0.6 * detail;
        }
        WATER => {
            k = 1.0 + (noise(a * 1.7, b * 1.7) - 0.5) * 0.25;
        }
        ROOFRED => {
            let row = floorf((p[1] + p[2]) * 2.0) as i32;
            k = 1.0 + (hash3(floorf(p[0] * 1.4 + (row & 1) as f32 * 0.5) as i32, row, 9) - 0.5) * 0.3 * detail;
            if band((p[1] + p[2]) * 2.0, 0.16) {
                k *= 1.0 - 0.3 * detail;
            }
        }
        _ => {
            k = 1.0 + cube * 0.08;
        }
    }
    sc(c, k)
}

unsafe fn solid_near(w: *const World, c: &[i32; 3]) -> i32 {
    (c[1] < GROUND || get_voxel(w, c[0], c[1], c[2]) != AIR) as i32
}
unsafe fn corner_occlusion(w: *const World, cell: &[i32; 3], n: &[i32; 3], axis: usize, p: &[f32; 3]) -> f32 {
    let ua = (axis + 1) % 3;
    let va = (axis + 2) % 3;
    let front = [cell[0] + n[0], cell[1] + n[1], cell[2] + n[2]];
    let solid = |du: i32, dv: i32| -> i32 {
        let mut c = front;
        c[ua] += du;
        c[va] += dv;
        solid_near(w, &c)
    };
    let s0 = solid(-1, 0);
    let s1 = solid(1, 0);
    let s2 = solid(0, -1);
    let s3 = solid(0, 1);
    let corner = |a: i32, b: i32, du: i32, dv: i32| -> f32 { if (a & b) != 0 { 0.0 } else { (3 - a - b - solid(du, dv)) as f32 / 3.0 } };
    let u = clampf(p[ua] - cell[ua] as f32, 0.0, 1.0);
    let v = clampf(p[va] - cell[va] as f32, 0.0, 1.0);
    let low = corner(s0, s2, -1, -1) * (1.0 - u) + corner(s1, s2, 1, -1) * u;
    let high = corner(s0, s3, -1, 1) * (1.0 - u) + corner(s1, s3, 1, 1) * u;
    low * (1.0 - v) + high * v
}

#[derive(Clone, Copy)]
struct Pixel { base: V, sun: V, albedo: V, pos: V, fallback: V, ray: V, lit: f32, t: f32, key: u32, has_ray: bool, glow: bool }
#[derive(Clone, Copy)]
struct Light { color: V, count: f32, key: u32 }

pub struct Frame {
    pix: *mut Pixel,
    depth: *mut f32,
    light: *mut Light,
    old: *mut Light,
    copy: *mut u32,
    size: i32,
    has_cam: bool,
    exposure: f32,
    bloom: *mut f32,
    cam_pos: V, cam_f: V, cam_r: V, cam_u: V,
    number: u32,
}
#[no_mangle]
pub unsafe extern "C" fn frame_new() -> *mut Frame {
    let p = malloc(core::mem::size_of::<Frame>()) as *mut Frame;
    core::ptr::write_bytes(p as *mut u8, 0, core::mem::size_of::<Frame>());
    p
}

unsafe fn sky_open(w: *const World, p: V) -> f32 {
    let x = floorf(p.x) as i32;
    let y = floorf(p.y) as i32;
    let z = floorf(p.z) as i32;
    for k in 1..12 {
        if y + k >= (*w).top {
            break;
        }
        if get_voxel(w, x, y + k, z) != AIR {
            return 0.55 + 0.035 * k as f32;
        }
    }
    1.0
}

unsafe fn secondary(w: *const World, blocks: *const u8, o: V, d: V, max: f32, mirror: bool) -> V {
    let h = castv(w, blocks, o, d, max, true);
    let mut t = h.t;
    let mut mat = h.mat;
    let mut axis = h.axis as usize;
    let mut found = h.ok;
    if !found {
        t = (GROUND as f32 - o.y) / d.y;
        if d.y < -0.001 && t > 0.0 && t < max {
            found = true;
            mat = (*w).ground;
            axis = 1;
        }
    }
    if !found {
        if mirror {
            return sky(d);
        }
        let up = clampf(d.y, 0.0, 1.0);
        return lerp(v3(150.0, 160.0, 175.0), v3(0.56 * 215.0, 0.72 * 215.0, 1.02 * 215.0), sqrtf(up));
    }
    if mat == LAMP {
        return v3(255.0, 222.0, 165.0);
    }
    let dd = [d.x, d.y, d.z];
    let mut n = [0.0f32; 3];
    n[axis] = if dd[axis] > 0.0 { -1.0 } else { 1.0 };
    let nv = v3(n[0], n[1], n[2]);
    let p = add(add(o, sc(d, t)), sc(nv, 0.02));
    let sd = sun_dir();
    let ndl = maxf(dot(nv, sd), 0.0);
    let sun = if ndl > 0.0 && !castv(w, blocks, p, sd, 70.0, true).ok { ndl } else { 0.0 };
    let m = if mat == EARTH { v3(120.0, 122.0, 80.0) } else { material(mat) };
    let amb = (if mirror { 0.6 } else { 0.22 }) * sky_open(w, p);
    mul(m, add(sc(SUN_COLOR, sun * (if mirror { 1.0 } else { 1.7 })), sc(SKY_LIGHT, amb)))
}

unsafe fn scatter(n: &[f32; 3], axis: usize, a: f32, b: f32) -> V {
    let r = sqrtf(a);
    let s = sinf(b * 6.2831853);
    let c = cosf(b * 6.2831853);
    let mut d = [0.0f32; 3];
    d[axis] = n[axis] * sqrtf(maxf(1.0 - a, 0.0));
    d[(axis + 1) % 3] = r * c;
    d[(axis + 2) % 3] = r * s;
    v3(d[0], d[1], d[2])
}

unsafe fn first_pass(w: *const World, blocks: *const u8, lamps: *const V, zones: *const f32, nlamps: i32, o: V, d: V, sample: i32, rays: bool, seeded: bool, sa: f32, sb: f32) -> Pixel {
    let mut out: Pixel = core::mem::zeroed();
    let mut h = castv(w, blocks, o, d, 400.0, false);
    // сквозь стекло видно то, что за ним; поверх ложится отражение
    let mut through = 0.0f32;
    let mut mirrored = v3(0.0, 0.0, 0.0);
    let mut frame_mat = 0u8;
    if h.ok && h.mat == GLASS {
        let gp = add(o, sc(d, h.t));
        let a = if h.axis == 0 { gp.z } else { gp.x };
        if band(a / 4.0 + 0.015, 0.03) || (h.axis != 1 && band(gp.y / 4.0 + 0.015, 0.03)) {
            frame_mat = WHITE;
        } else {
            let mut n = [0.0f32; 3];
            let dd = [d.x, d.y, d.z];
            n[h.axis as usize] = if dd[h.axis as usize] > 0.0 { -1.0 } else { 1.0 };
            let nv = v3(n[0], n[1], n[2]);
            let r = sub(d, sc(nv, 2.0 * dot(d, nv)));
            let e = 1.0 - fabsf(dot(d, nv));
            through = 0.09 + 0.7 * e * e * e;
            mirrored = secondary(w, blocks, add(gp, sc(nv, 0.02)), r, 110.0, true);
            let glint = ipow(maxf(dot(r, sun_dir()), 0.0), 60) * 240.0;
            mirrored = add(mirrored, v3(glint, glint, glint * 0.85));
            h = castv(w, blocks, o, d, 400.0, true);
        }
    }
    let mut t = h.t;
    let mut mat = h.mat;
    let mut axis = h.axis as usize;
    let mut cell = h.cell;
    if !h.ok {
        if d.y < -0.001 {
            t = (GROUND as f32 - o.y) / d.y;
            cell[0] = floorf(o.x + d.x * t) as i32;
            cell[1] = GROUND - 1;
            cell[2] = floorf(o.z + d.z * t) as i32;
            mat = (*w).ground;
            axis = 1;
        } else {
            out.base = sky(d);
            if through > 0.0 {
                out.base = add(sc(out.base, 1.0 - through), sc(mirrored, through));
            }
            out.t = 1e9;
            return out;
        }
    }
    if frame_mat != 0 {
        mat = frame_mat;
    }
    let pv = add(o, sc(d, t));
    let p = [pv.x, pv.y, pv.z];
    let dd = [d.x, d.y, d.z];
    let side: i32 = if dd[axis] > 0.0 { -1 } else { 1 };
    let mut n = [0i32; 3];
    n[axis] = side;
    let mut nf = [n[0] as f32, n[1] as f32, n[2] as f32];
    let mut nv = v3(nf[0], nf[1], nf[2]);
    let body = h.ok && h.body;
    if body {
        nf = h.n;
        nv = v3(nf[0], nf[1], nf[2]);
    }
    let detail = clampf(1.0 - (t - 35.0) / 70.0, 0.0, 1.0);
    let albedo = texture(mat, if body { &h.local } else { &p }, &cell, axis, detail);
    let from = add(pv, sc(nv, 0.02));
    let ao = if body { 0.85 } else { 0.42 + 0.58 * corner_occlusion(w, &cell, &n, axis, &p) };
    let open = sky_open(w, from);
    let ambient = lerp(BOUNCE, SKY_LIGHT, 0.5 + 0.5 * nf[1]);
    let mut base = v3(0.0, 0.0, 0.0);
    let mut diffuse = v3(0.0, 0.0, 0.0);
    let mut fallback = v3(0.0, 0.0, 0.0);
    if rays {
        diffuse = albedo;
        fallback = sc(ambient, ao * open);
    } else {
        base = sc(mul(albedo, ambient), ao * open * 1.12);
    }
    if seeded && rays {
        out.ray = sc(secondary(w, blocks, from, scatter(&nf, axis, sa, sb), 48.0, false), 1.0 / 255.0);
        out.has_ray = true;
    }
    let sd = sun_dir();
    let mut sun = v3(0.0, 0.0, 0.0);
    let ndl = maxf(dot(nv, sd), 0.0);
    let mut lit = 0.0f32;
    if ndl > 0.0 {
        sun = sc(mul(albedo, SUN_COLOR), ndl * (0.75 + 0.25 * ao));
        let r = sqrtf((sample as f32 + 0.5) / 16.0) * SUN_RADIUS;
        let a = sample as f32 * 2.399963;
        let s = sinf(a);
        let c = cosf(a);
        let ray = v3(sd.x + r * c * 0.6, sd.y + r * s, sd.z - r * c * 0.8);
        let clear = t > 220.0 || from.y >= (*w).top as f32 || !castv(w, blocks, from, ray, 110.0, true).ok;
        lit = if clear { 1.0 } else { 0.0 };
    }
    // свет ламп: два самых сильных, каждый с тенью
    if mat == BURNING {
        let f = 0.6 + 0.4 * noise(p[0] * 2.0 + p[2] * 2.0, p[1] * 3.0 - (*w).rng as f32 * 1e-9);
        base = v3(380.0 * f, 150.0 * f, 30.0 * f);
        sun = v3(0.0, 0.0, 0.0);
        diffuse = v3(0.0, 0.0, 0.0);
        out.glow = true;
    } else if mat == LAMP {
        base = v3(300.0, 262.0, 188.0);
        sun = v3(0.0, 0.0, 0.0);
        diffuse = v3(0.0, 0.0, 0.0);
        out.glow = true;
    } else if nlamps != 0 {
        let mut best = [0.0f32; 2];
        let mut pick = [-1i32; 2];
        for i in 0..nlamps as usize {
            let zone = zones.add(i * 4);
            if from.x < *zone || from.z < *zone.add(1) || from.x > *zone.add(2) || from.z > *zone.add(3) {
                continue;
            }
            let v = sub(*lamps.add(i), from);
            let d2 = dot(v, v);
            if d2 > 900.0 {
                continue;
            }
            let facing = dot(nv, v) / sqrtf(d2 + 0.01);
            if facing <= 0.0 {
                continue;
            }
            let power = (0.25 + 0.75 * facing) * 1.25 / (1.0 + d2 / 60.0) * (1.0 - d2 / 900.0);
            if power > best[0] {
                best[1] = best[0];
                pick[1] = pick[0];
                best[0] = power;
                pick[0] = i as i32;
            } else if power > best[1] {
                best[1] = power;
                pick[1] = i as i32;
            }
        }
        for k in 0..2 {
            if pick[k] < 0 || best[k] < 0.02 {
                continue;
            }
            let v = sub(*lamps.add(pick[k] as usize), from);
            let dist = sqrtf(dot(v, v));
            let hit = castv(w, blocks, from, sc(v, 1.0 / dist), dist, true);
            if hit.ok && hit.mat != LAMP && hit.t < dist - 0.7 {
                continue;
            }
            base = add(base, sc(mul(albedo, v3(1.2, 0.93, 0.62)), best[k] * (0.6 + 0.4 * ao)));
        }
    }
    let mut wet = 0.0f32;
    if axis == 1 && (mat == EARTH || mat == ASPHALT) {
        let puddle = noise(p[0] * 0.16 + 31.0, p[2] * 0.16 + 7.0);
        let mut soil = 1.0f32;
        if mat == EARTH {
            let r = sqrtf((p[0] - 64.0) * (p[0] - 64.0) + (p[2] - 64.0) * (p[2] - 64.0));
            soil = clampf((31.0 - r) * 0.2, 0.0, 1.0);
        }
        wet = clampf((puddle - 0.63) * 7.0 + (noise(p[0] * 1.1, p[2] * 1.1) - 0.5) * 0.35, 0.0, 1.0) * soil;
    }
    let shiny = mat == METAL || mat == WATER || ((mat == TILE || mat == BLACK || mat == PARQUET) && t < 60.0);
    if rays && (wet > 0.0 || (shiny && t < 90.0)) {
        let mut nn = nv;
        if mat == WATER {
            nn = norm(add(nv, v3((noise(p[0] * 2.1, p[2] * 2.1) - 0.5) * 0.16, 0.0, (noise(p[2] * 2.1, p[0] * 2.1) - 0.5) * 0.16)));
        }
        let r = sub(d, sc(nn, 2.0 * dot(d, nn)));
        let seen = secondary(w, blocks, from, r, 110.0, true);
        let e = 1.0 - fabsf(dot(d, nv));
        let edge = e * e * e;
        let mirror = if mat == METAL { 0.14 + 0.4 * edge }
            else if mat == WATER { 0.28 + 0.65 * edge }
            else if mat == TILE { 0.05 + 0.3 * edge }
            else if mat == BLACK { 0.1 + 0.4 * edge }
            else if mat == PARQUET { 0.02 + 0.22 * edge }
            else { clampf((wet - 0.35) * 2.5, 0.0, 1.0) * (0.22 + 0.6 * edge) };
        let dim = (1.0 - mirror) * (1.0 - 0.45 * wet);
        diffuse = sc(diffuse, dim);
        sun = sc(sun, dim);
        base = add(sc(base, dim), sc(seen, mirror));
    }
    if through > 0.0 {
        let tint = v3(0.88 * (1.0 - through), 0.95 * (1.0 - through), 1.0 * (1.0 - through));
        diffuse = mul(diffuse, tint);
        sun = mul(sun, tint);
        base = add(mul(base, tint), sc(mirrored, through));
    }
    let plane = cell[axis] + (side > 0) as i32;
    out.base = base;
    out.sun = sun;
    out.lit = lit;
    out.albedo = diffuse;
    out.pos = from;
    out.fallback = fallback;
    out.t = t;
    out.key = 1 + (axis as u32) * 2 + (side > 0) as u32 + ((plane + 4096) as u32) * 8;
    if body {
        out.key = 0x40000000u32 + ((cell[0] + cell[1] * 32 + cell[2] * 1024) as u32) * 8 + axis as u32;
    }
    out
}

unsafe fn soft_lit(pix: *const Pixel, w: i32, h: i32, x: i32, y: i32) -> f32 {
    let key = (*pix.add((y * w + x) as usize)).key;
    let mut sum = 0.0f32;
    let mut n = 0.0f32;
    let mut yy = if y > 2 { y - 2 } else { 0 };
    while yy < y + 2 && yy < h {
        let mut xx = if x > 2 { x - 2 } else { 0 };
        while xx < x + 2 && xx < w {
            let q = &*pix.add((yy * w + xx) as usize);
            if q.key == key {
                sum += q.lit;
                n += 1.0;
            }
            xx += 1;
        }
        yy += 1;
    }
    if n > 0.0 { sum / n } else { (*pix.add((y * w + x) as usize)).lit }
}
unsafe fn gather(light: *const Light, w: i32, h: i32, x: i32, y: i32, key: u32, fallback: V) -> V {
    let mut sum = v3(0.0, 0.0, 0.0);
    let mut total = 0.0f32;
    let mut yy = if y > 2 { y - 2 } else { 0 };
    while yy < y + 3 && yy < h {
        let mut xx = if x > 2 { x - 2 } else { 0 };
        while xx < x + 3 && xx < w {
            let q = &*light.add((yy * w + xx) as usize);
            if q.key == key && q.count > 0.0 {
                sum = add(sum, sc(q.color, q.count));
                total += q.count;
            }
            xx += 1;
        }
        yy += 1;
    }
    if total == 0.0 {
        return fallback;
    }
    lerp(fallback, sc(sum, 1.0 / total), minf(total / 40.0, 1.0))
}
unsafe fn tone(v: f32) -> f32 {
    let mut x = maxf(v / 255.0, 0.0);
    if x > 0.8 {
        x = 0.8 + 0.2 * (1.0 - expf(-(x - 0.8) * 5.0));
    }
    let s = x * x * (3.0 - 2.0 * x);
    (x + (s - x) * 0.18) * 255.0
}

// всё, что нужно потокам на время кадра
struct Job {
    world: *const World,
    cam: *const Camera,
    fr: *mut Frame,
    blocks: [u8; BLOCKS],
    buf: *mut u32,
    w: i32, h: i32, pass: i32,
    next_row: AtomicI32,
    rays: bool,
    lamps: [V; MAX_LAMPS],
    zones: [f32; MAX_LAMPS * 4],
    nlamps: i32,
    exposure: f32,
    f: V, r: V, u: V,
    aspect: f32,
}

static mut G_FOV: f32 = FOV; // тангенс половины обзора текущего кадра
unsafe fn set_fov(c: *const Camera) {
    G_FOV = if (*c).fov > 0.0 { (*c).fov } else { FOV };
}
unsafe fn pixel_ray(j: &Job, x: i32, y: i32) -> V {
    let sx = ((x as f32 + 0.5) / j.w as f32 * 2.0 - 1.0) * G_FOV * j.aspect;
    let sy = (1.0 - (y as f32 + 0.5) / j.h as f32 * 2.0) * G_FOV;
    norm(add(add(j.f, sc(j.r, sx)), sc(j.u, sy)))
}

unsafe fn do_row(j: &mut Job, y: i32) {
    let w = j.w;
    let h = j.h;
    let fr = &mut *j.fr;
    let world = j.world;
    let cam = v3((*j.cam).pos[0], (*j.cam).pos[1], (*j.cam).pos[2]);
    for x in 0..w {
        let i = (y * w + x) as usize;
        if j.pass == 0 {
            const TURNS: [[i32; 2]; 4] = [[0, 0], [1, 1], [1, 0], [0, 1]];
            let turn = TURNS[(fr.number % 4) as usize];
            let seeded = (x & 1) == turn[0] && (y & 1) == turn[1];
            let mut a = 0.0f32;
            let mut b = 0.0f32;
            if seeded {
                let n = (fr.number / 4) as i32;
                a = hash3(x, y, n);
                b = hash3(y + 917, x, n + 53);
            }
            *fr.pix.add(i) = first_pass(world, j.blocks.as_ptr(), j.lamps.as_ptr(), j.zones.as_ptr(), j.nlamps, cam, pixel_ray(j, x, y), PATTERN[((x & 3) + (y & 3) * 4) as usize] as i32, j.rays, seeded, a, b);
        } else if j.pass == 1 {
            let px = *fr.pix.add(i);
            let mut light = Light { color: v3(0.0, 0.0, 0.0), count: 0.0, key: px.key };
            if px.key != 0 {
                if fr.has_cam {
                    let v = sub(px.pos, fr.cam_pos);
                    let z = dot(v, fr.cam_f);
                    if z > 0.1 {
                        let sx = (dot(v, fr.cam_r) / z / (G_FOV * j.aspect) + 1.0) * 0.5 * w as f32;
                        let sy = (1.0 - dot(v, fr.cam_u) / z / G_FOV) * 0.5 * h as f32;
                        if sx >= 0.0 && sy >= 0.0 && (sx as i32) < w && (sy as i32) < h {
                            let was = *fr.old.add(((sy as i32) * w + sx as i32) as usize);
                            if was.key == px.key {
                                light = was;
                            }
                        }
                    }
                }
                if px.has_ray {
                    light.count = minf(light.count + 1.0, 24.0);
                    light.color = lerp(light.color, px.ray, 1.0 / light.count);
                }
            }
            *fr.light.add(i) = light;
        } else {
            let px = *fr.pix.add(i);
            let mut c = px.base;
            let vx = x as f32 / w as f32 - 0.5;
            let vy = y as f32 / h as f32 - 0.5;
            let vignette = 1.0 - 0.42 * (vx * vx + vy * vy);
            if px.key == 0 {
                *j.buf.add(i) = rgb(c.x * vignette, c.y * vignette, c.z * vignette);
                continue;
            }
            if j.rays && !is_zero(px.albedo) {
                let got = gather(fr.light, w, h, x, y, px.key, px.fallback);
                c = add(c, mul(px.albedo, add(sc(got, 1.05), v3(0.05, 0.05, 0.05))));
            }
            if !is_zero(px.sun) {
                c = add(c, sc(px.sun, soft_lit(fr.pix, w, h, x, y)));
            }
            for f in 0..(*world).nflash as usize {
                let fl = &(*world).flash[f];
                let v = sub(px.pos, v3(fl.pos[0], fl.pos[1], fl.pos[2]));
                let dist = maxf(sqrtf(dot(v, v)), 0.01);
                let toward = sc(v, -1.0 / dist);
                if j.rays && dist < 60.0 {
                    let hit = castv(world, j.blocks.as_ptr(), px.pos, toward, dist - 1.0, true);
                    if hit.ok && hit.t < dist - 1.0 {
                        continue;
                    }
                }
                let power = fl.life * fl.life * 14.0 / (1.0 + dot(v, v) / 30.0);
                c = add(c, sc(v3(70.0, 40.0, 14.0), power));
            }
            let fog = 1.0 - expf(-maxf(px.t - 45.0, 0.0) / 260.0);
            c = lerp(c, v3(146.0, 168.0, 176.0), minf(fog, 0.8));
            let e = j.exposure;
            *j.buf.add(i) = rgb(tone(c.x * e) * vignette, tone(c.y * e) * vignette, tone(c.z * e) * vignette);
        }
    }
}
extern "C" fn worker(arg: *mut u8) -> *mut u8 {
    unsafe {
        let j = &mut *(arg as *mut Job);
        loop {
            let y = j.next_row.fetch_add(4, Relaxed);
            if y >= j.h {
                return core::ptr::null_mut();
            }
            let mut k = y;
            while k < y + 4 && k < j.h {
                do_row(&mut *(arg as *mut Job), k);
                k += 1;
            }
        }
    }
}
unsafe fn run_pass(j: *mut Job, pass: i32, threads: i32) {
    (*j).pass = pass;
    (*j).next_row.store(0, Relaxed);
    let mut t = [0usize; 8];
    let mut n = 0;
    let mut i = 1;
    while i < threads && i < 8 {
        if pthread_create(&mut t[n], core::ptr::null(), worker, j as *mut u8) == 0 {
            n += 1;
        }
        i += 1;
    }
    worker(j as *mut u8);
    for i in 0..n {
        pthread_join(t[i], core::ptr::null_mut());
    }
}

unsafe fn smooth_edges(buf: *mut u32, pix: *const Pixel, copy: *mut u32, w: i32, h: i32) {
    core::ptr::copy_nonoverlapping(buf, copy, (w * h) as usize);
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let k = (*pix.add(i as usize)).key;
            if (*pix.add((i - 1) as usize)).key == k && (*pix.add((i + 1) as usize)).key == k && (*pix.add((i - w) as usize)).key == k && (*pix.add((i + w) as usize)).key == k {
                continue;
            }
            let around = [*copy.add((i - 1) as usize), *copy.add((i + 1) as usize), *copy.add((i - w) as usize), *copy.add((i + w) as usize)];
            let mut out = 0xFF000000u32;
            let mut sh = 0;
            while sh < 24 {
                let mut sum = 0u32;
                for n in 0..4 {
                    sum += around[n] >> sh & 255;
                }
                out |= ((sum + (*copy.add(i as usize) >> sh & 255) * 4) / 8) << sh;
                sh += 8;
            }
            *buf.add(i as usize) = out;
        }
    }
}

// мягкое свечение вокруг ламп
unsafe fn bloom(buf: *mut u32, pix: *const Pixel, b: *mut f32, w: i32, h: i32) {
    let bw = w / 4;
    let bh = h / 4;
    let mut any = 0;
    let a = b;
    let t = b.add((bw * bh) as usize);
    for y in 0..bh {
        for x in 0..bw {
            let mut n = 0;
            for k in 0..16 {
                n += (*pix.add(((y * 4 + k / 4) * w + x * 4 + k % 4) as usize)).glow as i32;
            }
            *a.add((y * bw + x) as usize) = n as f32 / 16.0;
            any += n;
        }
    }
    if any == 0 {
        return;
    }
    for _pass in 0..2 {
        for dir in 0..2 {
            for y in 0..bh {
                for x in 0..bw {
                    let mut sum = 0.0f32;
                    for k in -3..=3 {
                        let xx = if dir != 0 { x } else { x + k };
                        let yy = if dir != 0 { y + k } else { y };
                        if xx >= 0 && yy >= 0 && xx < bw && yy < bh {
                            sum += *a.add((yy * bw + xx) as usize);
                        }
                    }
                    *t.add((y * bw + x) as usize) = sum / 7.0;
                }
            }
            core::ptr::copy_nonoverlapping(t, a, (bw * bh) as usize);
        }
    }
    for y in 0..h {
        for x in 0..w {
            let fx = clampf((x as f32 - 1.5) / 4.0, 0.0, bw as f32 - 1.001);
            let fy = clampf((y as f32 - 1.5) / 4.0, 0.0, bh as f32 - 1.001);
            let ix = fx as i32;
            let iy = fy as i32;
            let dx = fx - ix as f32;
            let dy = fy - iy as f32;
            let at = |yy: i32, xx: i32| *a.add((yy * bw + xx) as usize);
            let v = (at(iy, ix) * (1.0 - dx) + at(iy, ix + 1) * dx) * (1.0 - dy) + (at(iy + 1, ix) * (1.0 - dx) + at(iy + 1, ix + 1) * dx) * dy;
            if v < 0.004 {
                continue;
            }
            let p = *buf.add((y * w + x) as usize);
            *buf.add((y * w + x) as usize) = rgb((p & 255) as f32 + v * 420.0, (p >> 8 & 255) as f32 + v * 310.0, (p >> 16 & 255) as f32 + v * 160.0);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn render_point(cam: *const Camera, w: i32, h: i32, buf: *mut u32, fr: *const Frame, p: *const f32, size: f32, c: *const f32) {
    set_fov(cam);
    let mut f = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    camera_basis(cam, f.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    let d = v3(*p - (*cam).pos[0], *p.add(1) - (*cam).pos[1], *p.add(2) - (*cam).pos[2]);
    let z = dot(v3(f[0], f[1], f[2]), d);
    if z < 1.0 {
        return;
    }
    let scale = h as f32 / (2.0 * G_FOV * z);
    let sx = w as f32 / 2.0 + dot(v3(r[0], r[1], r[2]), d) * scale;
    let sy = h as f32 / 2.0 - dot(v3(u[0], u[1], u[2]), d) * scale;
    let half = clampf(size * scale / 2.0, 0.6, 14.0);
    let dist = sqrtf(dot(d, d));
    let col = rgb(*c * 0.9, *c.add(1) * 0.9, *c.add(2) * 0.9);
    let y0 = (sy - half) as i32;
    let y1 = (sy + half) as i32;
    let x0 = (sx - half) as i32;
    let x1 = (sx + half) as i32;
    let mut y = if y0 > 0 { y0 } else { 0 };
    while y < y1 && y < h {
        let mut x = if x0 > 0 { x0 } else { 0 };
        while x < x1 && x < w {
            if dist < *(*fr).depth.add((y * w + x) as usize) {
                *buf.add((y * w + x) as usize) = col;
            }
            x += 1;
        }
        y += 1;
    }
}

#[derive(Clone, Copy)]
struct Item { z: f32, x: f32, y: f32, s: *const Puff }

unsafe fn draw_smoke(world: *const World, cam: *const Camera, w: i32, h: i32, buf: *mut u32, depth: *const f32) {
    set_fov(cam);
    let mut f = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    camera_basis(cam, f.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    let mut list = [Item { z: 0.0, x: 0.0, y: 0.0, s: core::ptr::null() }; MAX_SMOKE];
    let mut n = 0usize;
    for i in 0..(*world).nsmoke as usize {
        let s = &(*world).smoke[i] as *const Puff;
        let d = v3((*s).pos[0] - (*cam).pos[0], (*s).pos[1] - (*cam).pos[1], (*s).pos[2] - (*cam).pos[2]);
        let z = dot(d, v3(f[0], f[1], f[2]));
        if z <= 2.0 {
            continue;
        }
        let tmp = Item { z, x: dot(d, v3(r[0], r[1], r[2])), y: dot(d, v3(u[0], u[1], u[2])), s };
        let mut k = n;
        n += 1;
        while k > 0 && list[k - 1].z < z {
            list[k] = list[k - 1];
            k -= 1;
        }
        list[k] = tmp;
    }
    for q in 0..n {
        let s = &*list[q].s;
        let z = list[q].z;
        let scale = h as f32 / (2.0 * G_FOV * z);
        let cx = w as f32 / 2.0 + list[q].x * scale;
        let cy = h as f32 / 2.0 - list[q].y * scale;
        let rad = minf(s.radius * scale, h as f32 * 0.3);
        let age = clampf(s.life / s.max, 0.0, 1.0);
        let color = if s.fire { lerp(v3(90.0, 70.0, 66.0), v3(255.0, 190.0, 70.0), age * age) } else { v3(172.0, 158.0, 142.0) };
        let strength = minf(age, 0.75) * (if s.fire { 1.0 } else { 0.7 });
        let y0 = (cy - rad) as i32;
        let y1 = (cy + rad) as i32 + 1;
        let x0 = (cx - rad) as i32;
        let x1 = (cx + rad) as i32 + 1;
        let mut y = if y0 > 0 { y0 } else { 0 };
        while y < y1 && y < h {
            let mut x = if x0 > 0 { x0 } else { 0 };
            while x < x1 && x < w {
                let dx = (x as f32 - cx) / rad;
                let dy = (y as f32 - cy) / rad;
                let qq = 1.0 - dx * dx - dy * dy;
                let i = (y * w + x) as usize;
                if qq <= 0.0 || *depth.add(i) < z - s.radius {
                    x += 1;
                    continue;
                }
                let a = (qq * strength * 256.0) as u32;
                let shade = 1.0 - (dx + dy) * 0.14;
                let col = rgb(color.x * shade, color.y * shade, color.z * shade);
                let old = *buf.add(i);
                let mut out = 0xFF000000u32;
                let mut sh = 0;
                while sh < 24 {
                    out |= ((((old >> sh & 255) * (256 - a)) + ((col >> sh & 255) * a)) >> 8) << sh;
                    sh += 8;
                }
                *buf.add(i) = out;
                x += 1;
            }
            y += 1;
        }
    }
}

static mut JOB: *mut Job = core::ptr::null_mut();
static mut LAST_FOV: f32 = 0.0;

#[no_mangle]
pub unsafe extern "C" fn render(world: *const World, cam: *const Camera, w: i32, h: i32, buf: *mut u32, fr: *mut Frame, threads: i32, rays: bool) {
    let size = w * h;
    let frm = &mut *fr;
    if frm.size != size {
        let n = size as usize;
        frm.pix = realloc(frm.pix as *mut u8, n * core::mem::size_of::<Pixel>()) as *mut Pixel;
        frm.depth = realloc(frm.depth as *mut u8, n * 4) as *mut f32;
        frm.light = realloc(frm.light as *mut u8, n * core::mem::size_of::<Light>()) as *mut Light;
        frm.old = realloc(frm.old as *mut u8, n * core::mem::size_of::<Light>()) as *mut Light;
        frm.copy = realloc(frm.copy as *mut u8, n * 4) as *mut u32;
        frm.bloom = realloc(frm.bloom as *mut u8, n / 8 * 4 + 64) as *mut f32;
        core::ptr::write_bytes(frm.light as *mut u8, 0, n * core::mem::size_of::<Light>());
        core::ptr::write_bytes(frm.old as *mut u8, 0, n * core::mem::size_of::<Light>());
        frm.size = size;
        frm.has_cam = false;
    }
    if !rays {
        frm.has_cam = false;
    }
    frm.number = frm.number.wrapping_add(1);
    let want_fov = if (*cam).fov > 0.0 { (*cam).fov } else { FOV };
    if want_fov != LAST_FOV {
        frm.has_cam = false; // обзор сменился: прошлый кадр не подходит
    }
    LAST_FOV = want_fov;
    set_fov(cam);
    if JOB.is_null() {
        JOB = malloc(core::mem::size_of::<Job>()) as *mut Job;
        core::ptr::write_bytes(JOB as *mut u8, 0, core::mem::size_of::<Job>());
    }
    let j = &mut *JOB;
    let mut f = [0.0f32; 3];
    let mut r = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    camera_basis(cam, f.as_mut_ptr(), r.as_mut_ptr(), u.as_mut_ptr());
    j.world = world; j.cam = cam; j.fr = fr; j.buf = buf; j.w = w; j.h = h; j.rays = rays;
    j.f = v3(f[0], f[1], f[2]); j.r = v3(r[0], r[1], r[2]); j.u = v3(u[0], u[1], u[2]);
    j.aspect = w as f32 / h as f32;
    G_SUN = norm(v3((*world).sun[0], (*world).sun[1], (*world).sun[2]));
    j.nlamps = 0;
    for i in 0..(*world).nlamps as usize {
        let l = (*world).lamp[i];
        if get_voxel(world, l[0], l[1], l[2]) != LAMP {
            continue;
        }
        let zi = j.nlamps as usize * 4;
        j.zones[zi] = -1e6;
        j.zones[zi + 1] = -1e6;
        j.zones[zi + 2] = 1e6;
        j.zones[zi + 3] = 1e6;
        for rr in 0..(*world).nregions as usize {
            let g = &(*world).region[rr];
            if l[0] >= g.x0 && l[0] <= g.x1 && l[2] >= g.z0 && l[2] <= g.z1 {
                j.zones[zi] = g.x0 as f32;
                j.zones[zi + 1] = g.z0 as f32;
                j.zones[zi + 2] = g.x1 as f32 + 1.0;
                j.zones[zi + 3] = g.z1 as f32 + 1.0;
                break;
            }
        }
        j.lamps[j.nlamps as usize] = v3(l[0] as f32 + 0.5, l[1] as f32 + 0.5, l[2] as f32 + 0.5);
        j.nlamps += 1;
    }
    // в помещении «глаз» привыкает и картинка светлеет
    let mut target = 1.12f32;
    for k in 1..24 {
        if get_voxel(world, (*cam).pos[0] as i32, (*cam).pos[1] as i32 + k, (*cam).pos[2] as i32) != AIR {
            target = 1.22;
            break;
        }
    }
    frm.exposure = if frm.exposure > 0.0 { frm.exposure + (target - frm.exposure) * 0.12 } else { target };
    j.exposure = frm.exposure;
    make_blocks(world, j.blocks.as_mut_ptr());
    run_pass(JOB, 0, threads);
    if rays {
        run_pass(JOB, 1, threads);
        frm.has_cam = true;
        frm.cam_pos = v3((*cam).pos[0], (*cam).pos[1], (*cam).pos[2]);
        frm.cam_f = j.f;
        frm.cam_r = j.r;
        frm.cam_u = j.u;
    }
    run_pass(JOB, 2, threads);
    for i in 0..size as usize {
        *frm.depth.add(i) = (*frm.pix.add(i)).t;
    }
    smooth_edges(buf, frm.pix, frm.copy, w, h);
    bloom(buf, frm.pix, frm.bloom, w, h);
    let t = frm.light;
    frm.light = frm.old;
    frm.old = t;
    let sd = sun_dir();
    for i in 0..(*world).ndebris as usize {
        let d = &(*world).debris[i];
        let hit = castv(world, j.blocks.as_ptr(), v3(d.pos[0], d.pos[1], d.pos[2]), sd, 40.0, true);
        let k = if hit.ok && hit.t > 0.6 { 0.55 } else { 1.05 };
        let m = sc(material(d.mat), k);
        let c = [m.x, m.y, m.z];
        render_point(cam, w, h, buf, fr, d.pos.as_ptr(), 0.55, c.as_ptr());
    }
    draw_smoke(world, cam, w, h, buf, frm.depth);
}
