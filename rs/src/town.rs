//! Городок: перекрёсток, дома с обстановкой, магазин, кафе, библиотека, гараж, парк, кварталы и скоростная трасса (бывший town.c).
#![allow(non_snake_case, non_upper_case_globals, unused_mut, unused_variables, unused_assignments, unused_parens)]
use crate::car::{car_place, car_register, car_register_type};
use crate::drone::bots_spawn;
use crate::ffi::*;
use crate::types::*;
use crate::water::{water_box, water_source};
use crate::world::{fill, region_seal, set_voxel};

const G: i32 = GROUND;
const SXI: i32 = SX as i32;
const SZI: i32 = SZ as i32;
const VT_SCOOTER: i32 = 11;
const VT_MOPED: i32 = 12;
const HWY_CZ: i32 = 3;

#[inline(always)] unsafe fn F(w: *mut World, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, m: u8) { fill(w, x0, y0, z0, x1, y1, z1, m) }
#[inline(always)] unsafe fn S(w: *mut World, x: i32, y: i32, z: i32, m: u8) { set_voxel(w, x, y, z, m) }
#[inline(always)] unsafe fn CLEAR(w: *mut World, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) { fill(w, x0, y0, z0, x1, y1, z1, AIR) }

static mut gen_mode: bool = false; // строится кусок подгружаемого города: занятые места старого городка не учитываются
static mut road_old: bool = false; // продолжение улицы старого городка: её ширина 20, а не 24
static mut nresv: i32 = 0;
static mut resv: [[i32; 4]; 6] = [[0; 4]; 6];
const ROAD_X: [i32; 3] = [86, 278, 470];
const ROAD_Z: [i32; 3] = [86, 196, 306];
const WALLS_: [u8; 4] = [PLASTER_B, PLASTER_Y, PLASTER_G, PLASTER];
const ROOFS_: [u8; 3] = [ROOFRED, ROOF, ROOFRED];
const SOFT_: [u8; 4] = [BLUE, RED, GREEN, YELLOW];

unsafe fn paint(w: *mut World, x0: i32, z0: i32, x1: i32, z1: i32, m: u8) {
    for z in z0..=z1 {
        for x in x0..=x1 {
            if inside(x, 0, z) {
                (*w).v[idx(x, G - 1, z)] = m;
            }
        }
    }
}
unsafe fn region(w: *mut World, x0: i32, z0: i32, x1: i32, z1: i32) {
    if ((*w).nregions as usize) < MAX_REGIONS {
        (*w).region[(*w).nregions as usize] = Region { x0, z0, x1, z1, limit: 1e30 };
        (*w).nregions += 1;
    }
}
unsafe fn lamp(w: *mut World, x: i32, y: i32, z: i32) {
    S(w, x, y, z, LAMP);
    if ((*w).nlamps as usize) < MAX_LAMPS {
        let n = (*w).nlamps as usize;
        (*w).lamp[n] = [x, y, z];
        (*w).nlamps += 1;
    }
}
/// буквы из кубиков: (x,z) — левый край, (dx,dz) — направление чтения
unsafe fn sign(w: *mut World, text: *const u8, x: i32, y: i32, z: i32, dx: i32, dz: i32, m: u8) {
    let mut t = text;
    let mut n = 0;
    while *t != 0 {
        let rows = font_glyph(font_next(&mut t));
        n += 1;
        if rows.is_null() {
            continue;
        }
        for row in 0..7 {
            for c in 0..5 {
                if *rows.add(row as usize) as i32 & (16 >> c) != 0 {
                    S(w, x + dx * ((n - 1) * 6 + c), y + 6 - row, z + dz * ((n - 1) * 6 + c), m);
                }
            }
        }
    }
}
unsafe fn tree(w: *mut World, x: i32, z: i32, h: i32, r: i32) {
    // здесь стоят водонапорная башня, водохранилище и бассейн
    const BUSY: [[i32; 4]; 3] = [[14, 18, 34, 38], [10, 160, 74, 192], [116, 156, 164, 184]];
    if !gen_mode {
        for b in BUSY.iter() {
            if x + r >= b[0] && x - r <= b[2] && z + r >= b[1] && z - r <= b[3] {
                return;
            }
        }
    }
    F(w, x, G, z, x + 1, G + h, z + 1, TRUNK);
    let cy = G + h + r - 1;
    for dy in -r..=r {
        for dz in (-r - 1)..=(r + 1) {
            for dx in (-r - 1)..=(r + 1) {
                let n = ((x + dx) as u32).wrapping_mul(73856093) ^ ((cy + dy) as u32).wrapping_mul(19349663) ^ ((z + dz) as u32).wrapping_mul(83492791);
                let wobble = ((n >> 9) & 15) as f32 / 15.0 * 1.7 - 0.6;
                if sqrtf((dx * dx + dz * dz) as f32 + (dy * dy) as f32 * 1.5) < r as f32 + wobble {
                    S(w, x + dx, cy + dy, z + dz, LEAF);
                }
            }
        }
    }
}
unsafe fn bench(w: *mut World, x: i32, z: i32, along_x: bool, back: i32) {
    let ax = along_x as i32;
    let az = !along_x as i32;
    let mut e = 0;
    while e <= 6 {
        S(w, x + ax * e, G, z + az * e, BLACK);
        e += 6;
    }
    F(w, x, G + 1, z, x + ax * 6, G + 1, z + az * 6, WOOD);
    F(w, x + az * back, G + 1, z + ax * back, x + az * back + ax * 6, G + 1, z + ax * back + az * 6, WOOD);
    F(w, x + az * back, G + 2, z + ax * back, x + az * back + ax * 6, G + 3, z + ax * back + az * 6, WOOD);
}
fn crossing(roads: &[i32; 3], i: i32) -> bool {
    for k in 0..3 {
        if i > roads[k] - 10 && i < roads[k] + 30 {
            return true;
        }
    }
    false
}
unsafe fn park(w: *mut World) {
    paint(w, 108, 26, 168, 33, SIDEWALK);
    paint(w, 128, 8, 135, 46, SIDEWALK);
    for dz in -10..=10 {
        for dx in -10..=10 {
            let r = sqrtf((dx * dx + dz * dz) as f32);
            if r > 10.5 {
                continue;
            }
            paint(w, 132 + dx, 29 + dz, 132 + dx, 29 + dz, SIDEWALK);
            if r > 6.5 && r <= 8.3 {
                F(w, 132 + dx, G, 29 + dz, 132 + dx, G + 2, 29 + dz, CONCRETE);
            } else if r <= 6.5 {
                water_box(w, 132 + dx, G, 29 + dz, 132 + dx, G + 1, 29 + dz);
            }
        }
    }
    F(w, 131, G, 28, 133, G + 4, 30, CONCRETE);
    F(w, 130, G + 5, 27, 134, G + 5, 31, CONCRETE);
    F(w, 131, G + 6, 28, 133, G + 6, 30, WATER);
    S(w, 132, G + 7, 29, WATER);
    bench(w, 117, 20, true, -1);
    bench(w, 143, 20, true, -1);
    bench(w, 117, 38, true, 1);
    bench(w, 143, 38, true, 1);
    flowers(w, 112, 10, 124, 15);
    flowers(w, 142, 10, 154, 15);
    flowers(w, 112, 41, 123, 44);
    flowers(w, 142, 41, 154, 44);
    tree(w, 114, 20, 8, 5);
    tree(w, 152, 20, 9, 5);
    tree(w, 162, 42, 7, 4);
    tree(w, 119, 42, 7, 4);
    tree(w, 160, 10, 8, 5);
    // беседка
    paint(w, 156, 26, 168, 38, PARQUET);
    for i in 0..4 {
        F(w, 156 + (i & 1) * 12, G, 26 + (i >> 1) * 12, 156 + (i & 1) * 12, G + 10, 26 + (i >> 1) * 12, WHITE);
    }
    for k in 0..=6 {
        F(w, 155 + k, G + 11 + k / 2, 25 + k, 169 - k, G + 11 + k / 2, 39 - k, ROOFRED);
    }
    F(w, 156, G + 10, 26, 168, G + 10, 38, WOOD);
    table(w, 162, G, 32, 1, 1, WOOD);
    chair(w, 159, G, 32, -1, 0, WOOD);
    chair(w, 165, G, 32, 1, 0, WOOD);
}
unsafe fn water_tower(w: *mut World) {
    region(w, 14, 18, 34, 38);
    paint(w, 14, 18, 34, 38, SIDEWALK);
    for i in 0..4 {
        let x = 18 + (i & 1) * 11;
        let z = 22 + (i >> 1) * 11;
        F(w, x, G, z, x + 1, G + 13, z + 1, CONCRETE);
    }
    F(w, 20, G + 6, 22, 28, G + 6, 22, METAL);
    F(w, 20, G + 6, 34, 28, G + 6, 34, METAL);
    F(w, 18, G + 6, 24, 18, G + 6, 32, METAL);
    F(w, 30, G + 6, 24, 30, G + 6, 32, METAL);
    for z in 18..=38 {
        for x in 14..=34 {
            let fx = x as f32 - 24.0;
            let fz = z as f32 - 28.0;
            let r = sqrtf(fx * fx + fz * fz);
            if r > 9.3 {
                continue;
            }
            S(w, x, G + 14, z, CONCRETE);
            if r > 7.6 {
                for y in (G + 15)..=(G + 25) {
                    S(w, x, y, z, if (y - G) % 5 == 0 { METAL } else { BRICK });
                }
            } else {
                water_box(w, x, G + 15, z, x, G + 23, z);
            }
            if r <= 9.3 - 2.4 {
                S(w, x, G + 28, z, ROOF);
            } else {
                S(w, x, G + 26, z, ROOF);
            }
            if r > 6.0 && r <= 7.6 {
                S(w, x, G + 27, z, ROOF);
            }
        }
    }
    for y in G..G + 26 {
        // лесенка
        S(w, 23, y, 18, METAL);
        S(w, 25, y, 18, METAL);
        if y % 2 == 0 {
            S(w, 24, y, 18, METAL);
        }
    }
}
fn hsh(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E3779B1) ^ b.wrapping_mul(0x85EBCA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A2D39);
    h ^= h >> 15;
    h
}
unsafe fn gen_cottages(w: *mut World, bx: i32, bz: i32, lz0: i32, n: i32, h: u32) {
    for k in 0..n {
        let q = hsh(h, (lz0 * 7 + k) as u32);
        let x0 = 21 + 27 * k;
        if !lot_ok(x0 - 3, lz0 - 11, x0 + 26, lz0 + 26) {
            continue;
        }
        if q % 10 == 0 {
            tree(w, bx + x0 + 10, bz + lz0 + 8, 7, 4);
            continue;
        }
        cottage(w, bx + x0, bz + lz0, WALLS_[(q >> 4 & 3) as usize], ROOFS_[((q >> 8 & 3) % 3) as usize], SOFT_[(q >> 12 & 3) as usize]);
    }
}
/// дорога на сетке: вдоль z (vert) или вдоль x; (a0..a1) — вдоль, p — поперёк
unsafe fn gen_road(w: *mut World, bx: i32, bz: i32, vert: bool, a0: i32, a1: i32, p: i32) {
    for pass in 0..3 {
        let s = if pass == 0 { 0 } else { 2 };
        let e = if pass == 0 { if road_old { 19 } else { 23 } } else if pass == 1 { if road_old { 17 } else { 21 } } else { 12 };
        let m = if pass == 0 { SIDEWALK } else if pass == 1 { ASPHALT } else { MARK };
        if pass == 2 {
            for i in a0..=a1 {
                if i % 10 < 5 && i > 26 {
                    let mk = if road_old { 9 } else { 11 };
                    if vert {
                        pcl(w, bx, bz, p + mk, i, p + mk + 1, i, m);
                    } else {
                        pcl(w, bx, bz, i, p + mk, i, p + mk + 1, m);
                    }
                }
            }
            continue;
        }
        if vert {
            pcl(w, bx, bz, p + s, a0, p + e, a1, m);
        } else {
            pcl(w, bx, bz, a0, p + s, a1, p + e, m);
        }
    }
    let mut i = 26;
    while i + 4 < a1 + 1 {
        if i >= a0 {
            if vert {
                street_lamp(w, bx + p + 1, bz + i, 1, 0);
            } else {
                street_lamp(w, bx + i + 9, bz + p + 1, 0, 1);
            }
        }
        i += 26;
    }
}
unsafe fn pendant(w: *mut World, mut x: i32, mut y: i32, mut z: i32, mut ceiling: i32) {
F(w, x, y + 1, z, x, ceiling - 1, z, BLACK);
lamp(w, x, y, z);
}


unsafe fn walls(w: *mut World, mut x0: i32, mut z0: i32, mut x1: i32, mut z1: i32, mut y0: i32, mut y1: i32, mut out: u8, mut inn: u8) {
F(w, x0, y0, z0, x1, y1, z1, out);
F(w, x0 + 1, y0, z0 + 1, x1 - 1, y1, z1 - 1, inn);
CLEAR(w, x0 + 2, y0, z0 + 2, x1 - 2, y1, z1 - 2);
}


unsafe fn window_z(w: *mut World, mut x0: i32, mut x1: i32, mut y0: i32, mut y1: i32, mut z: i32, mut inward: i32) {
F(w, x0, y0, z, x1, y1, z, GLASS);
CLEAR(w, x0, y0, z + inward, x1, y1, z + inward);
F(w, x0, y0 - 1, z - inward, x1, y0 - 1, z - inward, WHITE);
}


unsafe fn window_x(w: *mut World, mut z0: i32, mut z1: i32, mut y0: i32, mut y1: i32, mut x: i32, mut inward: i32) {
F(w, x, y0, z0, x, y1, z1, GLASS);
CLEAR(w, x + inward, y0, z0, x + inward, y1, z1);
F(w, x - inward, y0 - 1, z0, x - inward, y0 - 1, z1, WHITE);
}


unsafe fn table(w: *mut World, mut x: i32, mut y: i32, mut z: i32, mut rx: i32, mut rz: i32, mut top: u8) {
F(w, x, y, z, x, y + 1, z, DARKWOOD);
F(w, x - rx, y + 2, z - rz, x + rx, y + 2, z + rz, top);
}


unsafe fn chair(w: *mut World, mut x: i32, mut y: i32, mut z: i32, mut bx: i32, mut bz: i32, mut m: u8) {
S(w, x, y, z, DARKWOOD);
S(w, x, y + 1, z, m);
S(w, x + bx, y + 1, z + bz, m);
F(w, x + bx, y + 2, z + bz, x + bx, y + 3, z + bz, m);
}


unsafe fn plant(w: *mut World, mut x: i32, mut y: i32, mut z: i32) {
F(w, x, y, z, x + 1, y + 1, z + 1, ROOFRED);
F(w, x, y + 2, z, x + 1, y + 4, z + 1, LEAF);
S(w, x - 1, y + 3, z, LEAF);
S(w, x + 2, y + 4, z + 1, LEAF);
S(w, x, y + 5, z + 1, LEAF);
}


unsafe fn rack(w: *mut World, mut x0: i32, mut y: i32, mut z0: i32, mut x1: i32, mut z1: i32, mut levels: i32, mut stuff: u8) {
for i in 0..levels {
F(w, x0, y + i * 2, z0, x1, y + i * 2, z1, DARKWOOD);
F(w, x0, y + i * 2 + 1, z0, x1, y + i * 2 + 1, z1, stuff);
}
F(w, x0, y + levels * 2, z0, x1, y + levels * 2, z1, DARKWOOD);
}


unsafe fn car(w: *mut World, mut x: i32, mut z: i32, mut paint_: u8, mut along_x: bool) {
let mut i: i32 = car_register(w, x, z, paint_, (if along_x { 1 } else { 0 }));
if i >= 0 {
car_place(w, i);
}
}


unsafe fn street_lamp(w: *mut World, mut x: i32, mut z: i32, mut dx: i32, mut dz: i32) {
F(w, x, G, z, x, G + 14, z, BLACK);
for k in 0..=3 {
S(w, x + dx * k, G + 14, z + dz * k, BLACK);
}
S(w, x + dx * 3, G + 13, z + dz * 3, LAMPGLASS);
}


unsafe fn bin(w: *mut World, mut x: i32, mut z: i32) {
F(w, x, G, z, x + 1, G + 2, z + 1, GREEN);
F(w, x, G + 3, z, x + 1, G + 3, z + 1, BLACK);
}


unsafe fn fence(w: *mut World, mut x0: i32, mut z0: i32, mut x1: i32, mut z1: i32) {
for x in x0..=x1 {
for z in z0..=z1 {
S(w, x, G + 2, z, WHITE);
if (x + z) % 2 == 0 {
F(w, x, G, z, x, G + 3, z, WHITE);
}
}
}
}


unsafe fn flowers(w: *mut World, mut x0: i32, mut z0: i32, mut x1: i32, mut z1: i32) {
paint(w, x0, z0, x1, z1, DIRT);
for x in x0..=x1 {
for z in z0..=z1 {
let mut n: i32 = (x * 7 + z * 13) % 11;
if n < 4 {
S(w, x, G, z, LEAF);
}
if n == 0 {
S(w, x, G + 1, z, RED);
}
if n == 1 {
S(w, x, G + 1, z, YELLOW);
}
}
}
}


unsafe fn shop(w: *mut World) {
region(w, 50, 29, 87, 85);
paint(w, 54, 32, 81, 81, TILE);
paint(w, 82, 30, 85, 83, SIDEWALK);
walls(w, 52, 30, 83, 83, G, G + 11, BRICK, PLASTER);
F(w, 52, G + 12, 30, 83, G + 12, 83, CONCRETE);
walls(w, 52, 30, 83, 83, G + 13, G + 14, BRICK, BRICK);
window_x(w, 33, 47, G + 2, G + 8, 83, -1);
window_x(w, 63, 79, G + 2, G + 8, 83, -1);
window_z(w, 60, 72, G + 3, G + 8, 30, 1);
window_z(w, 60, 72, G + 3, G + 8, 83, -1);
CLEAR(w, 82, G, 52, 83, G + 7, 57);
for z in 50..=59 {
F(w, 84, G + 9, z, 87, G + 9, z, (if ((z / 2) % 2) != 0 { RED } else { WHITE }));
}
F(w, 83, G + 13, 32, 83, G + 21, 81, DARKWOOD);
sign(w, "ПРОДУКТЫ\0".as_ptr(), 84, G + 14, 33, 0, 1, YELLOW);
let rows: [i32; 4] = [36, 45, 65, 74];
for i in 0..4 {
rack(w, 59, G, rows[(i) as usize], 74, rows[(i) as usize] + 1, 3, GOODS);
}
for z in 33..=80 {
let mut post: bool = (z - 33) % 8 == 0 || z == 80;
F(w, 54, G, z, 54, G + 7, z, (if post { WHITE } else { GOODS }));
F(w, 55, G + 1, z, 55, G + 6, z, (if post { WHITE } else { GLASS }));
S(w, 55, G, z, WHITE);
F(w, 54, G + 8, z, 55, G + 8, z, WHITE);
}
F(w, 75, G, 60, 76, G + 2, 68, DARKWOOD);
F(w, 75, G + 3, 60, 76, G + 3, 68, WOOD);
F(w, 75, G + 4, 62, 75, G + 5, 63, BLACK);
S(w, 76, G + 4, 66, GOODS);
for z in (35..=45).step_by(5) {
F(w, 78, G, z, 80, G + 1, z + 3, WOOD);
F(w, 78, G + 2, z, 80, G + 2, z + 3, (if z == 40 { RED } else { (if z == 35 { GREEN } else { YELLOW }) }));
}
plant(w, 79, G, 78);
pendant(w, 66, G + 10, 41, G + 12);
pendant(w, 66, G + 10, 70, G + 12);
pendant(w, 72, G + 10, 55, G + 12);
pendant(w, 58, G + 10, 55, G + 12);
}


unsafe fn cafe(w: *mut World) {
region(w, 104, 48, 141, 85);
paint(w, 110, 52, 137, 81, PARQUET);
paint(w, 106, 50, 107, 83, SIDEWALK);
walls(w, 108, 50, 139, 83, G, G + 10, BRICK, PLASTER_Y);
F(w, 108, G + 11, 50, 139, G + 11, 83, WOOD);
walls(w, 108, 50, 139, 83, G + 12, G + 13, BRICK, BRICK);
window_x(w, 53, 62, G + 2, G + 8, 108, 1);
window_x(w, 73, 80, G + 2, G + 8, 108, 1);
window_z(w, 115, 122, G + 3, G + 8, 50, 1);
window_z(w, 127, 134, G + 3, G + 8, 50, 1);
CLEAR(w, 108, G, 65, 109, G + 7, 70);
for z in 51..=82 {
F(w, 105, G + 9, z, 107, G + 9, z, (if ((z / 2) % 2) != 0 { GREEN } else { WHITE }));
}
F(w, 108, G + 12, 52, 108, G + 21, 81, DARKWOOD);
sign(w, "КАФЕ\0".as_ptr(), 107, G + 14, 78, 0, -1, WHITE);
F(w, 130, G, 55, 132, G + 2, 77, DARKWOOD);
F(w, 129, G + 3, 55, 132, G + 3, 77, WOOD);
F(w, 131, G + 4, 58, 132, G + 6, 61, METAL);
S(w, 130, G + 4, 59, BLACK);
for z in (65..=75).step_by(3) {
S(w, 130, G + 4, z, WHITE);
}
for z in (57..=75).step_by(6) {
S(w, 127, G, z, METAL);
S(w, 127, G + 1, z, METAL);
S(w, 127, G + 2, z, RED);
}
for i in 0..3 {
F(w, 137, G + 3 + i * 3, 56, 137, G + 3 + i * 3, 76, DARKWOOD);
F(w, 137, G + 4 + i * 3, 57, 137, G + 4 + i * 3, 75, GOODS);
}
let tables: [[i32; 2]; 5] = [[115, 57], [115, 77], [123, 63], [123, 74], [123, 54]];
for i in 0..5 {
let mut x: i32 = tables[(i) as usize][(0) as usize];
let mut z: i32 = tables[(i) as usize][(1) as usize];
table(w, x, G, z, 1, 1, WHITE);
chair(w, x - 2, G, z, -1, 0, RED);
chair(w, x + 2, G, z, 1, 0, RED);
S(w, x, G + 3, z, (if (i % 2) != 0 { YELLOW } else { BLUE }));
pendant(w, x, G + 8, z, G + 11);
}
plant(w, 111, G, 53);
plant(w, 111, G, 79);
plant(w, 135, G, 79);
pendant(w, 129, G + 8, 68, G + 11);
}


unsafe fn house(w: *mut World) {
region(w, 42, 103, 81, 141);
paint(w, 46, 110, 61, 137, PARQUET);
paint(w, 63, 110, 77, 137, TILE);
paint(w, 52, 106, 56, 109, SIDEWALK);
walls(w, 44, 108, 79, 139, G, G + 9, PLASTER_B, PLASTER);
F(w, 44, G + 10, 108, 79, G + 10, 139, WOOD);
walls(w, 44, 108, 79, 139, G + 11, G + 20, PLASTER_B, PLASTER_Y);
F(w, 44, G + 21, 108, 79, G + 21, 139, WOOD);
for y in G..=G + 20 {
S(w, 44, y, 108, WHITE);
S(w, 79, y, 108, WHITE);
S(w, 44, y, 139, WHITE);
S(w, 79, y, 139, WHITE);
}
F(w, 44, G + 10, 108, 79, G + 10, 108, WHITE);
for k in 0..=16 {
let mut y: i32 = G + 22 + k / 2;
F(w, 43, y, 107 + k, 80, y, 107 + k, ROOFRED);
F(w, 43, y, 140 - k, 80, y, 140 - k, ROOFRED);
if k / 2 > 0 {
F(w, 44, G + 22, 107 + k, 45, y - 1, 107 + k, PLASTER_B);
F(w, 44, G + 22, 140 - k, 45, y - 1, 140 - k, PLASTER_B);
F(w, 78, G + 22, 107 + k, 79, y - 1, 107 + k, PLASTER_B);
F(w, 78, G + 22, 140 - k, 79, y - 1, 140 - k, PLASTER_B);
}
}
F(w, 70, G + 22, 128, 73, G + 34, 131, BRICK);
F(w, 69, G + 35, 127, 74, G + 35, 132, CONCRETE);
F(w, 62, G, 110, 62, G + 20, 137, PLASTER);
CLEAR(w, 62, G, 115, 62, G + 7, 121);
CLEAR(w, 62, G + 11, 115, 62, G + 18, 121);
CLEAR(w, 52, G, 108, 56, G + 7, 109);
F(w, 49, G + 8, 104, 59, G + 8, 107, ROOFRED);
F(w, 49, G, 104, 49, G + 7, 104, WHITE);
F(w, 59, G, 104, 59, G + 7, 104, WHITE);
for floor in 0..2 {
let mut y: i32 = G + floor * 11;
if (floor) != 0 {
window_z(w, 49, 58, y + 2, y + 7, 108, 1);
} else {
window_z(w, 46, 49, y + 2, y + 7, 108, 1);
}

window_z(w, 66, 74, y + 2, y + 7, 108, 1);
window_z(w, 66, 72, y + 3, y + 7, 139, -1);
window_x(w, 114, 122, y + 2, y + 7, 44, 1);
window_x(w, 116, 124, y + 3, y + 7, 79, -1);
}
CLEAR(w, 51, G + 10, 132, 59, G + 10, 137);
for k in 0..=10 {
F(w, 49 + k, G, 132, 49 + k, G + k, 137, WOOD);
}
paint(w, 49, 115, 58, 126, CARPET);
F(w, 46, G, 114, 49, G + 1, 126, RED);
F(w, 46, G + 2, 114, 46, G + 4, 126, RED);
F(w, 46, G + 2, 114, 49, G + 2, 114, RED);
F(w, 46, G + 2, 126, 49, G + 2, 126, RED);
S(w, 47, G + 2, 117, YELLOW);
S(w, 47, G + 2, 123, BLUE);
F(w, 53, G, 118, 54, G, 122, DARKWOOD);
F(w, 52, G + 1, 117, 55, G + 1, 123, WOOD);
S(w, 53, G + 2, 119, WHITE);
S(w, 54, G + 2, 121, BOOKS);
F(w, 59, G, 124, 61, G + 1, 130, DARKWOOD);
F(w, 61, G + 2, 125, 61, G + 6, 129, BLACK);
plant(w, 59, G, 111);
pendant(w, 53, G + 8, 120, G + 10);
F(w, 64, G, 135, 77, G + 2, 137, WHITE);
F(w, 64, G + 3, 135, 77, G + 3, 137, DARKWOOD);
F(w, 68, G + 3, 135, 70, G + 3, 136, BLACK);
F(w, 68, G + 4, 135, 68, G + 4, 135, METAL);
F(w, 73, G + 3, 135, 74, G + 3, 136, METAL);
F(w, 64, G + 7, 137, 65, G + 9, 137, WOOD);
F(w, 73, G + 7, 137, 77, G + 9, 137, WOOD);
F(w, 75, G, 129, 77, G + 8, 133, WHITE);
F(w, 74, G + 3, 130, 74, G + 6, 130, METAL);
table(w, 69, G, 120, 2, 2, WOOD);
chair(w, 65, G, 120, -1, 0, DARKWOOD);
chair(w, 73, G, 120, 1, 0, DARKWOOD);
chair(w, 69, G, 116, 0, -1, DARKWOOD);
S(w, 68, G + 3, 120, WHITE);
S(w, 70, G + 3, 121, RED);
pendant(w, 69, G + 8, 120, G + 10);
let mut y: i32 = G + 11;
paint(w, 63, 110, 63, 110, TILE);
F(w, 68, y, 127, 77, y, 137, DARKWOOD);
F(w, 68, y + 1, 127, 76, y + 1, 137, WHITE);
F(w, 68, y + 1, 127, 73, y + 1, 137, BLUE);
F(w, 75, y + 2, 129, 76, y + 2, 131, WHITE);
F(w, 75, y + 2, 133, 76, y + 2, 135, WHITE);
F(w, 77, y + 1, 127, 77, y + 4, 137, DARKWOOD);
F(w, 75, y, 124, 77, y + 1, 125, WOOD);
lamp(w, 76, y + 2, 124);
F(w, 63, y, 133, 65, y + 7, 137, DARKWOOD);
F(w, 66, y + 2, 135, 66, y + 4, 135, METAL);
F(w, 66, y - 1, 112, 74, y - 1, 118, WOOD);
plant(w, 75, y, 111);
pendant(w, 70, y + 8, 121, y + 10);
F(w, 46, y, 112, 46, y + 1, 112, DARKWOOD);
F(w, 46, y, 120, 46, y + 1, 120, DARKWOOD);
F(w, 46, y + 2, 112, 49, y + 2, 120, WOOD);
F(w, 46, y + 3, 115, 46, y + 5, 118, BLACK);
S(w, 48, y + 3, 116, WHITE);
S(w, 47, y + 3, 113, YELLOW);
chair(w, 51, y, 116, 1, 0, BLUE);
rack(w, 58, y, 123, 61, 130, 3, BOOKS);
pendant(w, 53, y + 8, 120, y + 10);
}


unsafe fn library(w: *mut World) {
region(w, 110, 104, 149, 139);
paint(w, 114, 110, 145, 135, PARQUET);
paint(w, 127, 106, 132, 109, SIDEWALK);
walls(w, 112, 108, 147, 137, G, G + 11, BRICK, PLASTER_G);
F(w, 112, G + 12, 108, 147, G + 12, 137, CONCRETE);
walls(w, 112, 108, 147, 137, G + 13, G + 14, BRICK, BRICK);
window_z(w, 115, 123, G + 2, G + 8, 108, 1);
window_z(w, 136, 144, G + 2, G + 8, 108, 1);
window_x(w, 116, 122, G + 8, G + 10, 112, 1);
window_x(w, 116, 122, G + 8, G + 10, 147, -1);
CLEAR(w, 127, G, 108, 132, G + 7, 109);
for x in (125..=134).step_by(9) {
F(w, x, G, 107, x, G + 9, 107, WHITE);
}
F(w, 125, G + 9, 105, 134, G + 10, 107, WHITE);
F(w, 113, G + 13, 108, 146, G + 21, 108, DARKWOOD);
sign(w, "КНИГИ\0".as_ptr(), 115, G + 14, 107, 1, 0, YELLOW);
rack(w, 114, G, 113, 115, 133, 4, BOOKS);
rack(w, 144, G, 113, 145, 133, 4, BOOKS);
rack(w, 120, G, 127, 126, 128, 3, BOOKS);
rack(w, 133, G, 127, 139, 128, 3, BOOKS);
rack(w, 118, G, 134, 141, 135, 4, BOOKS);
for i in 0..2 {
let mut x: i32 = (if (i) != 0 { 138 } else { 120 });
table(w, x, G, 118, 2, 3, WOOD);
F(w, x, G, 120, x, G + 1, 120, DARKWOOD);
chair(w, x - 3, G, 117, -1, 0, DARKWOOD);
chair(w, x + 3, G, 119, 1, 0, DARKWOOD);
S(w, x, G + 3, 118, BLACK);
lamp(w, x, G + 4, 118);
S(w, x + 1, G + 3, 120, BOOKS);
S(w, x - 1, G + 3, 116, BOOKS);
}
F(w, 136, G, 111, 141, G + 2, 112, DARKWOOD);
F(w, 138, G + 3, 111, 139, G + 4, 111, BLACK);
F(w, 130, G, 121, 130, G + 2, 121, DARKWOOD);
for dy in -2..=2 {
for dz in -2..=2 {
for dx in -2..=2 {
if dx * dx + dy * dy + dz * dz <= 5 {
S(w, 130 + dx, G + 5 + dy, 121 + dz, (if (dx * 3 + dy * 5 + dz * 7 + 40) % 7 < 3 { GREEN } else { BLUE }));
}
}
}
}
paint(w, 126, 112, 133, 124, CARPET);
plant(w, 118, G, 111);
pendant(w, 122, G + 10, 122, G + 12);
pendant(w, 137, G + 10, 122, G + 12);
pendant(w, 130, G + 10, 114, G + 12);
pendant(w, 130, G + 10, 131, G + 12);
}


unsafe fn garage(w: *mut World) {
region(w, 154, 108, 181, 137);
paint(w, 158, 112, 177, 133, SIDEWALK);
paint(w, 160, 106, 174, 111, ASPHALT);
walls(w, 156, 110, 179, 135, G, G + 10, BRICK, CONCRETE);
F(w, 156, G + 11, 110, 179, G + 11, 135, METAL);
CLEAR(w, 160, G, 110, 175, G + 8, 111);
F(w, 160, G + 9, 109, 175, G + 9, 109, METAL);
window_x(w, 118, 126, G + 5, G + 8, 179, -1);
car(w, 161, 115, BLUE, false);
F(w, 174, G + 2, 122, 177, G + 2, 133, WOOD);
F(w, 174, G, 122, 174, G + 1, 122, METAL);
F(w, 174, G, 133, 174, G + 1, 133, METAL);
F(w, 176, G + 3, 124, 177, G + 4, 126, RED);
F(w, 175, G + 3, 129, 175, G + 3, 131, METAL);
for i in 0..3 {
F(w, 158, G + i * 2, 130, 160, G + i * 2 + 1, 132, BLACK);
S(w, 159, G + i * 2 + 1, 131, METAL);
}
rack(w, 162, G, 132, 170, 133, 3, GOODS);
pendant(w, 172, G + 9, 122, G + 11);
}


unsafe fn clock_tower(w: *mut World) {
region(w, 18, 56, 36, 74);
walls(w, 20, 58, 33, 71, G, G + 25, BRICK, PLASTER);
CLEAR(w, 32, G, 62, 33, G + 7, 66);
for y in (G + 9..=G + 25).step_by(8) {
F(w, 19, y, 57, 34, y, 72, CONCRETE);
}
CLEAR(w, 24, G + 9, 62, 29, G + 9, 67);
window_x(w, 62, 66, G + 11, G + 15, 33, -1);
window_z(w, 24, 29, G + 11, G + 15, 58, 1);
for a in -4..=4 {
for b in -4..=4 {
if a * a + b * b > 19 {
continue;
}
let mut m: u8 = (if (a == 0 && b >= 0 && b <= 3) || (b == 0 && a >= 0 && a <= 2) { BLACK } else { (if a * a + b * b > 11 { YELLOW } else { WHITE }) });
S(w, 34, G + 21 + b, 64 - a, m);
S(w, 26 + a, G + 21 + b, 57, m);
}
}
for k in 0..=7 {
F(w, 19 + k, G + 26 + k, 57 + k, 34 - k, G + 26 + k, 72 - k, ROOFRED);
}
pendant(w, 23, G + 7, 68, G + 9);
}


unsafe fn playground(w: *mut World) {
paint(w, 14, 112, 38, 138, DIRT);
paint(w, 18, 116, 26, 124, SAND);
for x in 17..=27 {
S(w, x, G, 115, WOOD);
S(w, x, G, 125, WOOD);
}
for z in 115..=125 {
S(w, 17, G, z, WOOD);
S(w, 27, G, z, WOOD);
}
F(w, 20, G, 119, 21, G, 120, SAND);
S(w, 24, G, 122, RED);
for x in (18..=34).step_by(16) {
F(w, x, G, 132, x, G + 10, 132, RED);
}
F(w, 18, G + 11, 132, 34, G + 11, 132, RED);
for x in (23..=29).step_by(6) {
F(w, x - 1, G + 3, 132, x - 1, G + 10, 132, BLACK);
F(w, x + 1, G + 3, 132, x + 1, G + 10, 132, BLACK);
F(w, x - 1, G + 2, 131, x + 1, G + 2, 133, YELLOW);
}
F(w, 34, G, 118, 36, G + 5, 118, BLUE);
for k in 0..=6 {
F(w, 34, G + 6 - k, 119 + k, 36, G + 6 - k, 120 + k, YELLOW);
}
}


unsafe fn streets(w: *mut World) {
paint(w, 0, 0, SXI - 1, SZI - 1, GRASS);
for r in 0..3 {
paint(w, ROAD_X[(r) as usize], 0, ROAD_X[(r) as usize] + 19, SZI - 1, SIDEWALK);
paint(w, 0, ROAD_Z[(r) as usize], SXI - 1, ROAD_Z[(r) as usize] + 19, SIDEWALK);
}
for r in 0..3 {
paint(w, ROAD_X[(r) as usize] + 2, 0, ROAD_X[(r) as usize] + 17, SZI - 1, ASPHALT);
paint(w, 0, ROAD_Z[(r) as usize] + 2, SXI - 1, ROAD_Z[(r) as usize] + 17, ASPHALT);
}
for r in 0..3 {
for i in 0..SXI {
if i % 10 < 5 && !crossing(&ROAD_X, i) {
paint(w, i, ROAD_Z[(r) as usize] + 9, i, ROAD_Z[(r) as usize] + 10, MARK);
}
}
for i in 0..SZI {
if i % 10 < 5 && !crossing(&ROAD_Z, i) {
paint(w, ROAD_X[(r) as usize] + 9, i, ROAD_X[(r) as usize] + 10, i, MARK);
}
}
}
for a in 0..3 {
for b in 0..3 {
let mut x: i32 = ROAD_X[(a) as usize];
let mut z: i32 = ROAD_Z[(b) as usize];
for k in (5..=14).step_by(3) {
paint(w, x + k, z - 4, x + k + 1, z + 2, MARK);
paint(w, x + k, z + 17, x + k + 1, z + 23, MARK);
paint(w, x - 4, z + k, x + 2, z + k + 1, MARK);
paint(w, x + 17, z + k, x + 23, z + k + 1, MARK);
}
}
}
for r in 0..3 {
for i in (18..SXI - 14).step_by(26) {
if !crossing(&ROAD_X, i + 9) {
street_lamp(w, i + 9, ROAD_Z[(r) as usize] + 1, 0, 1);
}
if !crossing(&ROAD_X, i) {
street_lamp(w, i, ROAD_Z[(r) as usize] + 18, 0, -1);
}
}
for i in (18..SZI - 14).step_by(26) {
if !crossing(&ROAD_Z, i) {
street_lamp(w, ROAD_X[(r) as usize] + 1, i, 1, 0);
}
if !crossing(&ROAD_Z, i + 9) {
street_lamp(w, ROAD_X[(r) as usize] + 18, i + 9, -1, 0);
}
}
}
}


unsafe fn bed(w: *mut World, mut x: i32, mut y: i32, mut z: i32, mut cover: u8) {
F(w, x, y, z, x + 4, y, z + 8, DARKWOOD);
F(w, x, y + 1, z + 1, x + 4, y + 1, z + 8, cover);
F(w, x + 1, y + 2, z + 1, x + 3, y + 2, z + 2, WHITE);
F(w, x, y + 1, z, x + 4, y + 3, z, DARKWOOD);
}


unsafe fn sofa(w: *mut World, mut x: i32, mut y: i32, mut z: i32, mut len: i32, mut m: u8) {
F(w, x, y, z, x + len - 1, y + 1, z + 2, m);
F(w, x, y + 2, z, x + len - 1, y + 3, z, m);
F(w, x, y + 2, z, x, y + 2, z + 2, m);
F(w, x + len - 1, y + 2, z, x + len - 1, y + 2, z + 2, m);
}


unsafe fn tv(w: *mut World, mut x: i32, mut y: i32, mut z: i32) {
F(w, x, y, z, x + 5, y + 1, z + 1, DARKWOOD);
F(w, x, y + 2, z + 1, x + 5, y + 5, z + 1, BLACK);
}


unsafe fn wardrobe(w: *mut World, mut x: i32, mut y: i32, mut z: i32) {
F(w, x, y, z, x + 4, y + 6, z + 1, DARKWOOD);
S(w, x + 1, y + 3, z - 1, METAL);
S(w, x + 3, y + 3, z - 1, METAL);
}


unsafe fn stairs_x(w: *mut World, mut x: i32, mut y: i32, mut z0: i32, mut z1: i32, mut rise: i32, mut dir: i32) {
for k in 0..rise {
F(w, x + dir * k, y + ((if (k) != 0 { k - 1 } else { 0 })), z0, x + dir * k, y + k, z1, CONCRETE);
}
}


unsafe fn stairs_z(w: *mut World, mut x0: i32, mut x1: i32, mut y: i32, mut z: i32, mut rise: i32, mut dir: i32) {
for k in 0..rise {
F(w, x0, y + ((if (k) != 0 { k - 1 } else { 0 })), z + dir * k, x1, y + k, z + dir * k, CONCRETE);
}
}


unsafe fn pump(w: *mut World, mut x: i32, mut z: i32) {
F(w, x, G, z - 1, x + 1, G, z + 2, CONCRETE);
F(w, x, G + 1, z, x + 1, G + 4, z + 1, BARREL);
F(w, x, G + 5, z, x + 1, G + 6, z + 1, WHITE);
F(w, x, G + 3, z - 1, x, G + 4, z - 1, BLACK);
}


unsafe fn gas_station(w: *mut World) {
region(w, 190, 30, 244, 72);
region(w, 248, 14, 272, 50);
paint(w, 186, 10, 274, 85, ASPHALT);
paint(w, 186, 8, 274, 9, SIDEWALK);
for i in 0..4 {
let mut x: i32 = 197 + (i & 1) * 39;
let mut z: i32 = 40 + (i >> 1) * 20;
F(w, x, G, z, x + 1, G + 13, z + 1, WHITE);
}
F(w, 192, G + 14, 32, 241, G + 15, 68, WHITE);
F(w, 192, G + 14, 32, 241, G + 14, 32, RED);
F(w, 192, G + 14, 32, 192, G + 14, 68, RED);
F(w, 241, G + 14, 32, 241, G + 14, 68, RED);
F(w, 192, G + 16, 68, 241, G + 24, 68, BLUE);
sign(w, "ЗАПРАВКА\0".as_ptr(), 240, G + 17, 69, -1, 0, WHITE);
for i in 0..4 {
pump(w, 208 + (i & 1) * 16, 44 + (i >> 1) * 12);
}
lamp(w, 204, G + 13, 50);
lamp(w, 218, G + 13, 50);
lamp(w, 232, G + 13, 50);
car(w, 213, 40, YELLOW, false);
car(w, 228, 46, WHITE, false);
paint(w, 252, 18, 268, 46, TILE);
walls(w, 250, 16, 270, 48, G, G + 10, PLASTER_Y, WHITE);
F(w, 250, G + 11, 16, 270, G + 11, 48, RED);
CLEAR(w, 250, G, 28, 251, G + 7, 34);
window_x(w, 37, 45, G + 2, G + 7, 250, 1);
window_z(w, 254, 266, G + 2, G + 7, 48, -1);
rack(w, 256, G, 21, 265, 22, 2, GOODS);
rack(w, 259, G, 30, 265, 31, 2, GOODS);
F(w, 255, G, 40, 256, G + 2, 45, DARKWOOD);
F(w, 255, G + 3, 42, 255, G + 4, 43, BLACK);
F(w, 268, G, 20, 268, G + 7, 44, GOODS);
pendant(w, 260, G + 8, 36, G + 11);
}


unsafe fn fire_truck(w: *mut World, mut x: i32, mut z: i32) {
for o in (2..=16).step_by(14) {
F(w, x, G, z + o, x, G + 2, z + o + 3, BLACK);
F(w, x + 8, G, z + o, x + 8, G + 2, z + o + 3, BLACK);
F(w, x + 1, G + 1, z + o + 1, x + 7, G + 1, z + o + 1, METAL);
}
F(w, x, G + 3, z, x + 8, G + 5, z + 21, RED);
F(w, x, G + 6, z + 16, x + 8, G + 9, z + 21, RED);
CLEAR(w, x + 1, G + 6, z + 17, x + 7, G + 8, z + 20);
F(w, x + 1, G + 7, z + 21, x + 7, G + 8, z + 21, GLASS);
F(w, x, G + 7, z + 18, x, G + 8, z + 19, GLASS);
F(w, x + 8, G + 7, z + 18, x + 8, G + 8, z + 19, GLASS);
F(w, x + 3, G + 10, z + 18, x + 5, G + 10, z + 19, BLUE);
S(w, x + 1, G + 4, z + 21, LAMPGLASS);
S(w, x + 7, G + 4, z + 21, LAMPGLASS);
F(w, x + 2, G + 6, z, x + 2, G + 6, z + 14, METAL);
F(w, x + 6, G + 6, z, x + 6, G + 6, z + 14, METAL);
for k in (0..=14).step_by(2) {
F(w, x + 3, G + 6, z + k, x + 5, G + 6, z + k, METAL);
}
}


unsafe fn fire_station(w: *mut World) {
region(w, 304, 18, 367, 62);
region(w, 368, 20, 382, 36);
paint(w, 308, 22, 364, 56, CONCRETE);
paint(w, 308, 59, 362, 85, SIDEWALK);
walls(w, 306, 20, 366, 58, G, G + 13, BRICK, CONCRETE);
F(w, 306, G + 14, 20, 366, G + 14, 58, CONCRETE);
walls(w, 306, 20, 366, 58, G + 15, G + 23, BRICK, PLASTER);
F(w, 306, G + 24, 20, 366, G + 24, 58, ROOF);
CLEAR(w, 312, G, 57, 328, G + 10, 58);
CLEAR(w, 336, G, 57, 352, G + 10, 58);
F(w, 311, G + 11, 59, 329, G + 11, 59, WHITE);
F(w, 335, G + 11, 59, 353, G + 11, 59, WHITE);
fire_truck(w, 316, 27);
fire_truck(w, 340, 30);
for x in (310..=354).step_by(11) {
window_z(w, x, x + 6, G + 17, G + 21, 58, -1);
}
window_x(w, 26, 34, G + 17, G + 21, 306, 1);
window_x(w, 42, 50, G + 17, G + 21, 306, 1);
CLEAR(w, 358, G + 14, 39, 363, G + 14, 51);
stairs_z(w, 358, 363, G, 52, 15, -1);
for i in 0..4 {
bed(w, 310 + i * 9, G + 15, 23, (if (i & 1) != 0 { BLUE } else { RED }));
}
table(w, 334, G + 15, 45, 3, 2, WOOD);
chair(w, 329, G + 15, 45, -1, 0, DARKWOOD);
chair(w, 339, G + 15, 45, 1, 0, DARKWOOD);
wardrobe(w, 348, G + 15, 22);
pendant(w, 322, G + 11, 40, G + 14);
pendant(w, 346, G + 11, 40, G + 14);
pendant(w, 322, G + 21, 38, G + 24);
pendant(w, 346, G + 21, 38, G + 24);
F(w, 310, G + 25, 58, 362, G + 33, 58, RED);
sign(w, "ПОЖАРНАЯ\0".as_ptr(), 359, G + 26, 59, -1, 0, WHITE);
walls(w, 370, 22, 380, 32, G, G + 36, BRICK, PLASTER);
CLEAR(w, 370, G, 25, 371, G + 7, 29);
F(w, 369, G + 37, 21, 381, G + 37, 33, CONCRETE);
for i in 0..2 {
window_x(w, 25, 29, G + 30, G + 34, (if (i) != 0 { 380 } else { 370 }), (if (i) != 0 { -1 } else { 1 }));
window_z(w, 373, 377, G + 30, G + 34, (if (i) != 0 { 32 } else { 22 }), (if (i) != 0 { -1 } else { 1 }));
}
for k in 0..=6 {
F(w, 369 + k, G + 38 + k, 21 + k, 381 - k, G + 38 + k, 33 - k, ROOFRED);
}
}


unsafe fn school(w: *mut World) {
region(w, 307, 112, 353, 190);
paint(w, 298, 146, 309, 158, SIDEWALK);
paint(w, 353, 114, 380, 190, SIDEWALK);
paint(w, 312, 116, 348, 186, PARQUET);
for f in 0..3 {
let mut y: i32 = G + f * 10;
walls(w, 310, 114, 350, 188, y, y + 8, BRICK, PLASTER);
F(w, 310, y + 9, 114, 350, y + 9, 188, CONCRETE);
for z in (118..=178).step_by(12) {
if (f) != 0 || z != 154 {
window_x(w, z, z + 6, y + 3, y + 6, 310, 1);
}
window_x(w, z, z + 6, y + 3, y + 6, 350, -1);
}
F(w, 320, y, 116, 320, y + 8, 186, PLASTER_B);
for c in 0..3 {
let mut z: i32 = 116 + c * 24;
if (c) != 0 {
F(w, 321, y, z - 1, 348, y + 8, z - 1, PLASTER);
}
CLEAR(w, 320, y, z + 8, 320, y + 6, z + 13);
F(w, 348, y + 2, z + 4, 348, y + 6, z + 17, GREEN);
for i in 0..2 {
for j in 0..2 {
let mut dx: i32 = 328 + i * 8;
let mut dz: i32 = z + 4 + j * 11;
F(w, dx + 1, y, dz, dx + 1, y + 1, dz, DARKWOOD);
F(w, dx, y + 2, dz - 2, dx + 1, y + 2, dz + 2, WOOD);
chair(w, dx - 2, y, dz, -1, 0, BLUE);
}
}
F(w, 344, y, z + 7, 345, y + 2, z + 12, DARKWOOD);
pendant(w, 334, y + 7, z + 11, y + 9);
}
let mut sz: i32 = (if (f % 2) != 0 { 150 } else { 124 });
CLEAR(w, 312, y + 9, sz, 316, y + 9, sz + 8);
stairs_z(w, 312, 316, y, sz, 10, 1);
pendant(w, 316, y + 7, 182, y + 9);
}
CLEAR(w, 310, G, 149, 311, G + 7, 156);
walls(w, 310, 114, 350, 188, G + 30, G + 31, BRICK, BRICK);
F(w, 309, G + 29, 136, 309, G + 39, 168, DARKWOOD);
sign(w, "ШКОЛА\0".as_ptr(), 308, G + 31, 166, 0, -1, WHITE);
F(w, 376, G, 150, 376, G + 13, 150, METAL);
F(w, 375, G + 10, 147, 375, G + 15, 153, WHITE);
F(w, 372, G + 11, 149, 374, G + 11, 151, RED);
CLEAR(w, 373, G + 11, 150, 373, G + 11, 150);
bench(w, 358, 118, true, -1);
bench(w, 358, 182, true, 1);
fence(w, 382, 112, 382, 192);
}


unsafe fn apartments(w: *mut World) {
region(w, 193, 112, 265, 152);
paint(w, 224, 106, 234, 117, SIDEWALK);
paint(w, 198, 120, 260, 146, PARQUET);
for f in 0..4 {
let mut y: i32 = G + f * 10;
walls(w, 196, 118, 262, 148, y, y + 8, BRICK, (if (f % 2) != 0 { PLASTER_G } else { PLASTER_Y }));
F(w, 196, y + 9, 118, 262, y + 9, 148, CONCRETE);
F(w, 220, y, 120, 220, y + 8, 146, PLASTER);
F(w, 238, y, 120, 238, y + 8, 146, PLASTER);
CLEAR(w, 220, y, 136, 220, y + 6, 141);
CLEAR(w, 238, y, 136, 238, y + 6, 141);
let wx: [i32; 4] = [201, 210, 243, 252];
for i in 0..4 {
window_z(w, wx[(i) as usize], wx[(i) as usize] + 5, y + 3, y + 6, 118, 1);
window_z(w, wx[(i) as usize], wx[(i) as usize] + 5, y + 3, y + 6, 148, -1);
}
window_z(w, 227, 231, y + 3, y + 6, 148, -1);
if (f) != 0 {
for i in 0..2 {
let mut x: i32 = (if (i) != 0 { 242 } else { 200 });
F(w, x, y - 1, 115, x + 16, y - 1, 117, CONCRETE);
F(w, x, y, 115, x + 16, y + 1, 115, METAL);
F(w, x, y, 116, x, y + 1, 117, METAL);
F(w, x + 16, y, 116, x + 16, y + 1, 117, METAL);
}
}
bed(w, 199, y, 137, BLUE);
wardrobe(w, 208, y, 144);
sofa(w, 199, y, 121, 9, RED);
tv(w, 200, y, 131);
table(w, 213, y, 128, 2, 1, WOOD);
chair(w, 209, y, 128, -1, 0, DARKWOOD);
chair(w, 217, y, 128, 1, 0, DARKWOOD);
F(w, 214, y, 144, 218, y + 2, 146, WHITE);
pendant(w, 208, y + 7, 134, y + 9);
bed(w, 255, y, 137, RED);
wardrobe(w, 246, y, 144);
sofa(w, 250, y, 121, 9, GREEN);
tv(w, 252, y, 131);
table(w, 244, y, 128, 1, 1, WHITE);
chair(w, 247, y, 128, 1, 0, DARKWOOD);
F(w, 240, y, 120, 242, y + 6, 122, WHITE);
pendant(w, 250, y + 7, 134, y + 9);
let mut z: i32 = (if (f % 2) != 0 { 132 } else { 123 });
CLEAR(w, 224, y + 9, z, 232, y + 9, z + 5);
stairs_x(w, 224, y, z, z + 5, 10, 1);
pendant(w, 229, y + 7, 142, y + 9);
}
CLEAR(w, 226, G, 118, 232, G + 7, 119);
F(w, 224, G + 8, 114, 234, G + 8, 117, CONCRETE);
walls(w, 196, 118, 262, 148, G + 40, G + 41, BRICK, BRICK);
}


unsafe fn construction(w: *mut World) {
region(w, 196, 158, 240, 190);
region(w, 246, 166, 262, 182);
paint(w, 192, 154, 274, 192, DIRT);
for x in (198..=237).step_by(13) {
for z in (160..=186).step_by(13) {
let mut top: i32 = (if x > 215 { G + 22 } else { G + 33 });
F(w, x, G, z, x + 1, top, z + 1, CONCRETE);
F(w, x, top + 1, z, x, top + 3, z, METAL);
F(w, x + 1, top + 1, z + 1, x + 1, top + 2, z + 1, METAL);
}
}
F(w, 198, G + 11, 160, 238, G + 11, 187, CONCRETE);
F(w, 198, G + 22, 160, 238, G + 22, 187, CONCRETE);
F(w, 198, G + 33, 160, 212, G + 33, 187, CONCRETE);
CLEAR(w, 214, G + 11, 180, 224, G + 11, 184);
stairs_x(w, 214, G, 180, 184, 12, 1);
F(w, 198, G, 162, 198, G + 6, 185, BRICK);
F(w, 200, G, 187, 222, G + 4, 187, BRICK);
for i in 0..4 {
F(w, 252 + (i & 1) * 4, G, 172 + (i >> 1) * 4, 252 + (i & 1) * 4, G + 48, 172 + (i >> 1) * 4, YELLOW);
}
for y in (G + 4..=G + 48).step_by(4) {
F(w, 252, y, 172, 256, y, 172, YELLOW);
F(w, 252, y, 176, 256, y, 176, YELLOW);
F(w, 252, y, 172, 252, y, 176, YELLOW);
F(w, 256, y, 172, 256, y, 176, YELLOW);
}
F(w, 214, G + 49, 173, 272, G + 49, 175, YELLOW);
F(w, 222, G + 53, 174, 264, G + 53, 174, YELLOW);
for x in (222..=264).step_by(6) {
F(w, x, G + 50, 174, x, G + 52, 174, YELLOW);
}
F(w, 266, G + 45, 171, 272, G + 48, 177, CONCRETE);
F(w, 247, G + 43, 173, 251, G + 48, 175, YELLOW);
F(w, 247, G + 44, 173, 247, G + 47, 175, GLASS);
F(w, 220, G + 43, 174, 220, G + 48, 174, BLACK);
F(w, 217, G + 39, 172, 223, G + 42, 176, WOOD);
for i in 0..3 {
F(w, 242 + i * 8, G, 158, 247 + i * 8, G + 2 + i % 2, 162, BRICK);
}
for k in 0..4 {
F(w, 262 + k, G + k, 182 + k, 272 - k, G + k, 190 - k, SAND);
}
for k in 0..3 {
F(w, 240, G + k, 184 + k, 248, G + k, 185 + k, METAL);
}
}


unsafe fn chimney(w: *mut World, mut x: i32, mut z: i32) {
region(w, x - 1, z - 1, x + 7, z + 7);
walls(w, x, z, x + 6, z + 6, G, G + 52, BRICK, BRICK);
for y in (G + 40..=G + 52).step_by(6) {
walls(w, x, z, x + 6, z + 6, y, y + 2, WHITE, WHITE);
walls(w, x, z, x + 6, z + 6, y - 3, y - 1, RED, RED);
}
}


unsafe fn factory(w: *mut World) {
region(w, 8, 224, 74, 280);
paint(w, 4, 218, 84, 284, CONCRETE);
walls(w, 10, 228, 72, 276, G, G + 18, BRICK, CONCRETE);
for s in 0..3 {
let mut x0: i32 = 10 + s * 21;
for k in 0..=20 {
let mut y: i32 = G + 19 + k / 3;
F(w, x0 + k, y - 1, 228, x0 + k, y, 276, METAL);
F(w, x0 + k, G + 19, 228, x0 + k, y - 1, 229, BRICK);
F(w, x0 + k, G + 19, 275, x0 + k, y - 1, 276, BRICK);
}
F(w, x0 + 20, G + 19, 230, x0 + 20, G + 24, 274, GLASS);
}
CLEAR(w, 36, G, 228, 46, G + 10, 229);
for x in (14..=62).step_by(16) {
if x != 30 && x != 46 {
window_z(w, x, x + 8, G + 6, G + 12, 228, 1);
}
window_z(w, x, x + 8, G + 6, G + 12, 276, -1);
}
window_x(w, 236, 248, G + 6, G + 12, 10, 1);
window_x(w, 256, 268, G + 6, G + 12, 10, 1);
for x in (16..=60).step_by(11) {
F(w, x, G, 244, x, G + 1, 246, BLACK);
}
F(w, 16, G + 2, 243, 61, G + 2, 247, METAL);
for x in (19..=55).step_by(9) {
F(w, x, G + 3, 244, x + 3, G + 5, 246, WOOD);
}
for i in 0..3 {
let mut cx: i32 = 22 + i * 14;
let mut cz: i32 = 265;
for y in G..=G + 12 {
for z in cz - 5..=cz + 5 {
for x in cx - 5..=cx + 5 {
if (x - cx) * (x - cx) + (z - cz) * (z - cz) <= 25 {
S(w, x, y, z, METAL);
}
}
}
}
}
for i in 0..4 {
let mut x: i32 = 61 + (i & 1) * 5;
let mut z: i32 = 260 + (i >> 1) * 6;
F(w, x, G, z, x + 2, G + 3, z + 2, BARREL);
}
pendant(w, 24, G + 14, 238, G + 22);
pendant(w, 45, G + 14, 238, G + 22);
pendant(w, 66, G + 14, 238, G + 22);
pendant(w, 34, G + 14, 255, G + 19 + 3 / 3);
F(w, 26, G + 16, 227, 56, G + 25, 227, DARKWOOD);
sign(w, "ЗАВОД\0".as_ptr(), 27, G + 17, 226, 1, 0, YELLOW);
chimney(w, 75, 232);
chimney(w, 75, 262);
}


unsafe fn cinema(w: *mut World) {
region(w, 110, 222, 175, 284);
paint(w, 130, 216, 154, 223, SIDEWALK);
paint(w, 114, 226, 170, 240, TILE);
paint(w, 114, 243, 170, 280, CARPET);
walls(w, 112, 224, 172, 282, G, G + 20, PLASTER_B, DARKWOOD);
F(w, 112, G + 21, 224, 172, G + 21, 282, CONCRETE);
CLEAR(w, 136, G, 224, 148, G + 8, 225);
window_z(w, 116, 128, G + 3, G + 9, 224, 1);
window_z(w, 156, 168, G + 3, G + 9, 224, 1);
F(w, 130, G + 10, 220, 154, G + 11, 223, RED);
F(w, 128, G + 22, 224, 156, G + 30, 224, BLACK);
sign(w, "КИНО\0".as_ptr(), 131, G + 23, 223, 1, 0, YELLOW);
F(w, 116, G, 232, 126, G + 2, 234, RED);
F(w, 116, G + 3, 232, 126, G + 3, 234, WOOD);
F(w, 118, G + 4, 233, 120, G + 6, 233, YELLOW);
sofa(w, 158, G, 234, 10, BLUE);
plant(w, 166, G, 228);
for i in 0..3 {
F(w, 130 + i * 12, G + 5, 241, 136 + i * 12, G + 12, 241, (if i == 0 { RED } else { (if i == 1 { BLUE } else { YELLOW }) }));
}
F(w, 114, G, 242, 170, G + 20, 242, PLASTER_Y);
CLEAR(w, 118, G, 242, 125, G + 7, 242);
CLEAR(w, 159, G, 242, 166, G + 7, 242);
F(w, 122, G + 6, 280, 162, G + 17, 280, WHITE);
for row in 0..6 {
let mut z: i32 = 248 + row * 5;
for x in (119..=161).step_by(6) {
if x > 135 && x < 147 {
continue;
}
F(w, x, G, z, x + 4, G + 1, z + 1, RED);
F(w, x, G + 2, z, x + 4, G + 3, z, RED);
}
}
pendant(w, 128, G + 15, 234, G + 21);
pendant(w, 156, G + 15, 234, G + 21);
pendant(w, 118, G + 16, 262, G + 21);
pendant(w, 166, G + 16, 262, G + 21);
}


unsafe fn cottage(w: *mut World, mut x0: i32, mut z0: i32, mut wall: u8, mut roof: u8, mut soft: u8) {
let mut x1: i32 = x0 + 23;
let mut z1: i32 = z0 + 23;
region(w, x0 - 2, z0 - 3, x1 + 2, z1 + 2);
paint(w, x0 + 2, z0 + 2, x1 - 2, z1 - 2, PARQUET);
paint(w, x0 + 4, z0 - 10, x0 + 8, z0 + 1, SIDEWALK);
walls(w, x0, z0, x1, z1, G, G + 9, wall, PLASTER);
F(w, x0, G + 10, z0, x1, G + 10, z1, WOOD);
for k in 0..=12 {
let mut y: i32 = G + 11 + k / 2;
F(w, x0 - 1, y, z0 - 1 + k, x1 + 1, y, z0 - 1 + k, roof);
F(w, x0 - 1, y, z1 + 1 - k, x1 + 1, y, z1 + 1 - k, roof);
if k / 2 > 0 {
for side in 0..2 {
let mut x: i32 = (if (side) != 0 { x1 - 1 } else { x0 });
F(w, x, G + 11, z0 - 1 + k, x + 1, y - 1, z0 - 1 + k, wall);
F(w, x, G + 11, z1 + 1 - k, x + 1, y - 1, z1 + 1 - k, wall);
}
}
}
CLEAR(w, x0 + 4, G, z0, x0 + 8, G + 7, z0 + 1);
window_z(w, x0 + 12, x0 + 19, G + 3, G + 7, z0, 1);
window_z(w, x0 + 8, x0 + 16, G + 3, G + 7, z1, -1);
window_x(w, z0 + 8, z0 + 15, G + 3, G + 7, x0, 1);
window_x(w, z0 + 8, z0 + 15, G + 3, G + 7, x1, -1);
bed(w, x1 - 6, G, z1 - 10, soft);
sofa(w, x0 + 3, G, z0 + 11, 8, soft);
tv(w, x0 + 4, G, z0 + 19);
table(w, x1 - 6, G, z0 + 6, 1, 1, WOOD);
chair(w, x1 - 9, G, z0 + 6, -1, 0, DARKWOOD);
pendant(w, x0 + 12, G + 7, z0 + 12, G + 10);
fence(w, x0 - 3, z0 - 6, x0 + 2, z0 - 6);
fence(w, x0 + 10, z0 - 6, x1 + 3, z0 - 6);
flowers(w, x0 + 11, z0 - 3, x1 - 1, z0 - 2);
}


unsafe fn stadium(w: *mut World) {
paint(w, 306, 224, 378, 278, SIDEWALK);
paint(w, 309, 227, 375, 275, GRASS);
paint(w, 311, 229, 373, 229, MARK);
paint(w, 311, 273, 373, 273, MARK);
paint(w, 311, 229, 311, 273, MARK);
paint(w, 373, 229, 373, 273, MARK);
paint(w, 342, 229, 342, 273, MARK);
for dz in -9..=9 {
for dx in -9..=9 {
if dx * dx + dz * dz <= 81 && dx * dx + dz * dz > 62 {
paint(w, 342 + dx, 251 + dz, 342 + dx, 251 + dz, MARK);
}
}
}
for i in 0..2 {
let mut x: i32 = (if (i) != 0 { 373 } else { 311 });
F(w, x, G, 242, x, G + 8, 242, WHITE);
F(w, x, G, 260, x, G + 8, 260, WHITE);
F(w, x, G + 9, 242, x, G + 9, 260, WHITE);
}
for s in 0..5 {
F(w, 316, G, 279 + s, 368, G + s * 2, 279 + s, CONCRETE);
F(w, 316, G + s * 2 + 1, 279 + s, 368, G + s * 2 + 1, 279 + s, (if (s % 2) != 0 { RED } else { BLUE }));
}
for i in 0..4 {
let mut x: i32 = (if (i & 1) != 0 { 379 } else { 305 });
let mut z: i32 = (if (i >> 1) != 0 { 280 } else { 224 });
F(w, x, G, z, x, G + 30, z, METAL);
F(w, x - 2, G + 31, z, x + 2, G + 34, z, METAL);
F(w, x - 1, G + 32, z + ((if (i >> 1) != 0 { -1 } else { 1 })), x + 1, G + 33, z + ((if (i >> 1) != 0 { -1 } else { 1 })), LAMPGLASS);
}
}


unsafe fn reservoir(w: *mut World) {
region(w, 10, 160, 74, 192);
paint(w, 8, 158, 76, 194, SIDEWALK);
paint(w, 14, 164, 70, 188, TILE);
F(w, 12, G, 162, 72, G + 9, 190, BRICK);
CLEAR(w, 14, G, 164, 70, G + 9, 188);
water_box(w, 14, G, 164, 70, G + 7, 188);
F(w, 12, G + 10, 162, 72, G + 10, 190, CONCRETE);
CLEAR(w, 14, G + 10, 164, 70, G + 10, 188);
for x in (12..=72).step_by(12) {
F(w, x, G, 160, x + 1, G + 7, 161, CONCRETE);
F(w, x, G, 191, x + 1, G + 7, 192, CONCRETE);
}
F(w, 24, G + 11, 189, 58, G + 19, 189, DARKWOOD);
sign(w, "ДАМБА\0".as_ptr(), 56, G + 11, 190, -1, 0, WHITE);
}


unsafe fn pool(w: *mut World) {
paint(w, 114, 154, 166, 186, TILE);
F(w, 118, G, 158, 162, G + 3, 182, WHITE);
CLEAR(w, 120, G, 160, 160, G + 3, 180);
paint(w, 120, 160, 160, 180, SIDEWALK);
water_box(w, 120, G, 160, 160, G + 2, 180);
for z in (164..=176).step_by(6) {
F(w, 120, G, z, 160, G, z, BLUE);
}
F(w, 154, G + 4, 169, 161, G + 4, 171, METAL);
for k in 0..3 {
F(w, 139, G + k, 154 + k, 141, G + k, 157, CONCRETE);
}
for x in (122..=154).step_by(16) {
F(w, x, G, 185, x + 6, G, 186, RED);
F(w, x, G + 1, 186, x + 6, G + 2, 186, RED);
}
}


unsafe fn hydrant(w: *mut World, mut x: i32, mut z: i32) {
F(w, x, G, z, x, G + 2, z, RED);
S(w, x - 1, G + 1, z, METAL);
S(w, x + 1, G + 1, z, METAL);
S(w, x, G + 3, z, METAL);
water_source(w, x, G + 1, z, 30000);
}


unsafe fn districts(w: *mut World) {
gas_station(w);
fire_station(w);
school(w);
apartments(w);
construction(w);
factory(w);
cinema(w);
cottage(w, 190, 230, PLASTER_B, ROOFRED, BLUE);
cottage(w, 221, 236, PLASTER_Y, ROOF, RED);
cottage(w, 251, 230, PLASTER_G, ROOFRED, GREEN);
stadium(w);
car(w, 283, 40, BLUE, false);
car(w, 287, 150, RED, false);
car(w, 283, 244, WHITE, false);
car(w, 140, 201, YELLOW, true);
car(w, 232, 205, BLUE, true);
car(w, 320, 91, RED, true);
let trees: [[i32; 2]; 30] = [[190, 80], [118, 188], [134, 182], [150, 190], [166, 184], [182, 176], [30, 188], [62, 184], [10, 220], [100 + 10, 270], [180, 270], [182, 230], [270, 270], [236, 276], [204, 276], [300, 70], [372, 56], [374, 76], [300, 130], [368, 106], [300, 176], [366, 194], [96 + 14, 8], [298 + 6, 8], [350, 8], [376, 8], [320, 8], [8, 284 - 2], [90 + 20, 250], [376, 216 + 2]];
for i in 0..(trees.len() as i32) {
tree(w, trees[(i as usize) as usize][(0) as usize], trees[(i as usize) as usize][(1) as usize], 6 + i % 4, 4 + i % 2);
}
}


unsafe fn tower(w: *mut World, mut x0: i32, mut z0: i32, mut sx: i32, mut sz: i32, mut floors: i32, mut wall: u8, mut soft: u8) {
let mut x1: i32 = x0 + sx - 1;
let mut z1: i32 = z0 + sz - 1;
region(w, x0 - 2, z0 - 3, x1 + 2, z1 + 2);
paint(w, x0 + 9, z0 - 8, x0 + 13, z0 + 1, SIDEWALK);
for f in 0..floors {
let mut y: i32 = G + f * 9;
walls(w, x0, z0, x1, z1, y, y + 7, wall, PLASTER);
F(w, x0, y + 8, z0, x1, y + 8, z1, CONCRETE);
if (f) != 0 {
CLEAR(w, x0 + 2, y - 1, z0 + 2, x0 + 4, y - 1, z0 + 10);
}
if f < floors - 1 {
CLEAR(w, x0 + 2, y + 8, z0 + 2, x0 + 4, y + 8, z0 + 9);
}
stairs_z(w, x0 + 2, x0 + 4, y, z0 + 2, 8, 1);
{
let mut k: i32 = 6;
while k + 4 < sx - 4 {
window_z(w, x0 + k, x0 + k + 3, y + 2, y + 5, z0, 1);
window_z(w, x0 + k, x0 + k + 3, y + 2, y + 5, z1, -1);
k += 7;
}
}
{
let mut k: i32 = 6;
while k + 4 < sz - 4 {
window_x(w, z0 + k, z0 + k + 3, y + 2, y + 5, x0, 1);
window_x(w, z0 + k, z0 + k + 3, y + 2, y + 5, x1, -1);
k += 7;
}
}
let mut px: i32 = x0 + sx / 2;
F(w, px, y, z0 + 2, px, y + 7, z1 - 2, PLASTER);
CLEAR(w, px, y, z0 + 12, px, y + 5, z0 + 15);
bed(w, x1 - 8, y, z1 - 11, soft);
sofa(w, px + 3, y, z0 + 4, 7, soft);
tv(w, px + 3, y, z0 + 11);
table(w, x0 + 8, y, z1 - 9, 1, 1, WOOD);
chair(w, x0 + 11, y, z1 - 9, -1, 0, DARKWOOD);
wardrobe(w, x0 + 6, y, z1 - 3);
pendant(w, x0 + sx / 4 + 3, y + 5, z0 + sz / 2, y + 8);
}
let mut top: i32 = G + floors * 9 - 1;
F(w, x0 - 1, top + 1, z0 - 1, x1 + 1, top + 1, z1 + 1, CONCRETE);
F(w, x0 - 1, top + 2, z0 - 1, x1 + 1, top + 2, z0 - 1, CONCRETE);
F(w, x0 - 1, top + 2, z1 + 1, x1 + 1, top + 2, z1 + 1, CONCRETE);
F(w, x0 - 1, top + 2, z0, x0 - 1, top + 2, z1, CONCRETE);
F(w, x1 + 1, top + 2, z0, x1 + 1, top + 2, z1, CONCRETE);
F(w, x1 - 6, top + 2, z0 + 6, x1 - 2, top + 5, z0 + 10, METAL);
CLEAR(w, x0 + 10, G, z0, x0 + 12, G + 5, z0 + 1);
}


unsafe fn market(w: *mut World, mut x0: i32, mut z0: i32) {
let mut x1: i32 = x0 + 59;
let mut z1: i32 = z0 + 35;
region(w, x0 - 2, z0 - 3, x1 + 2, z1 + 2);
paint(w, x0, z0 - 8, x1, z0 + 1, SIDEWALK);
walls(w, x0, z0, x1, z1, G, G + 11, BRICK, PLASTER);
F(w, x0, G + 12, z0, x1, G + 12, z1, CONCRETE);
F(w, x0 - 1, G + 13, z0 - 1, x1 + 1, G + 13, z1 + 1, ROOF);
F(w, x0 + 2, G + 14, z0 + 2, x1 - 2, G + 14, z1 - 2, ROOF);
window_z(w, x0 + 4, x0 + 36, G + 2, G + 8, z0, 1);
CLEAR(w, x0 + 40, G, z0, x0 + 46, G + 6, z0 + 1);
for k in 0..4 {
let mut z: i32 = z0 + 8 + k * 6;
F(w, x0 + 8, G, z, x1 - 20, G + 1, z + 1, METAL);
F(w, x0 + 8, G + 2, z, x1 - 20, G + 4, z + 1, GOODS);
F(w, x0 + 8, G + 5, z, x1 - 20, G + 5, z + 1, METAL);
}
for k in 0..3 {
F(w, x1 - 14, G, z0 + 6 + k * 8, x1 - 8, G + 2, z0 + 8 + k * 8, DARKWOOD);
F(w, x1 - 14, G + 3, z0 + 6 + k * 8, x1 - 12, G + 3, z0 + 8 + k * 8, BLACK);
}
for k in 0..4 {
pendant(w, x0 + 12 + k * 14, G + 8, z0 + 17, G + 12);
}
window_x(w, z0 + 8, z0 + 26, G + 3, G + 8, x1, -1);
F(w, x0 + 10, G + 14, z0 - 1, x0 + 50, G + 18, z0 - 1, RED);
F(w, x0 + 12, G + 15, z0 - 2, x0 + 48, G + 17, z0 - 2, WHITE);
}


unsafe fn cottage_row(w: *mut World, mut x0: i32, mut z0: i32, mut n: i32, mut step: i32) {
let wall: [u8; 4] = [PLASTER_B, PLASTER_Y, PLASTER_G, PLASTER];
let roof: [u8; 3] = [ROOFRED, ROOF, ROOFRED];
let soft: [u8; 4] = [BLUE, RED, GREEN, YELLOW];
for i in 0..n {
cottage(w, x0 + i * step, z0, wall[(i % 4) as usize], roof[(i % 3) as usize], soft[(i % 4) as usize]);
}
}


unsafe fn districts_east(w: *mut World) {
cottage_row(w, 388, 14, 3, 27);
cottage_row(w, 388, 52, 3, 27);
tower(w, 392, 122, 22, 22, 6, BRICK, BLUE);
tower(w, 426, 122, 22, 22, 4, PLASTER_Y, RED);
paint(w, 386, 158, 466, 196, GRASS);
for x in (392..462).step_by(16) {
tree(w, x, 170, 7, 4);
}
bench(w, 400, 184, true, -1);
bench(w, 430, 184, true, -1);
flowers(w, 410, 160, 440, 162);
market(w, 396, 226);
cottage_row(w, 388, 270, 3, 27);
cottage_row(w, 4, 340, 3, 27);
cottage_row(w, 108, 340, 6, 27);
cottage_row(w, 300, 340, 6, 27);
tower(w, 242, 262, 22, 22, 5, BRICK, BLUE);
car(w, 300, 312, RED, true);
car(w, 150, 318, YELLOW, true);
car(w, 420, 108, BLUE, true);
car(w, 478, 150, WHITE, false);
car(w, 478, 250, GREEN, false);
car(w, 60, 318, BLUE, true);
hydrant(w, 395, 110);
hydrant(w, 395, 215);
hydrant(w, 100, 330);
hydrant(w, 300, 330);
bin(w, 394, 106);
bin(w, 90, 330);
let trees: [[i32; 2]; 17] = [[300, 340], [120, 330], [260, 330], [470 + 30, 40], [500, 120], [502, 220], [500, 320], [440, 330], [10, 330], [200, 330], [360, 330], [380, 330], [500, 370], [250, 372], [100, 372], [20, 372], [400, 372]];
for i in 0..(trees.len() as i32) {
tree(w, trees[(i as usize) as usize][(0) as usize], trees[(i as usize) as usize][(1) as usize], 6 + i % 4, 4 + i % 2);
}
}


#[no_mangle] pub unsafe extern "C" fn build_town(w: *mut World) {
(*w).ground = GRASS;
(*w).sun[0] = 0.42;
(*w).sun[1] = 0.60;
(*w).sun[2] = -0.62;
streets(w);
shop(w);
cafe(w);
house(w);
library(w);
garage(w);
clock_tower(w);
park(w);
playground(w);
districts(w);
districts_east(w);
water_tower(w);
reservoir(w);
pool(w);
let taps: [[i32; 2]; 8] = [[88, 44], [104, 66], [88, 126], [200, 108], [276, 150], [108, 194], [88, 222], [296, 60]];
for i in 0..(taps.len() as i32) {
hydrant(w, taps[(i as usize) as usize][(0) as usize], taps[(i as usize) as usize][(1) as usize]);
}
let mut mine: i32 = car_register(w, 90, 27, RED, 2);
if mine >= 0 {
car_place(w, mine);
}
car(w, 91, 138, RED, false);
car(w, 95, 128, YELLOW, false);
car(w, 30, 91, GREEN, true);
car(w, 132, 94, WHITE, true);
F(w, 104, G, 30, 104, G + 9, 30, BLACK);
F(w, 104, G, 44, 104, G + 9, 44, BLACK);
F(w, 105, G + 1, 31, 105, G + 8, 43, GLASS);
F(w, 105, G, 30, 105, G + 9, 30, BLACK);
F(w, 105, G, 44, 105, G + 9, 44, BLACK);
F(w, 105, G + 9, 31, 105, G + 9, 43, BLACK);
F(w, 101, G + 10, 30, 105, G + 10, 44, BLUE);
bin(w, 86, 80);
bin(w, 104, 108);
bin(w, 108, 86);
F(w, 84, G, 106, 84, G + 3, 106, BLACK);
F(w, 83, G + 4, 105, 85, G + 6, 107, BLUE);
F(w, 107, G, 84, 108, G + 2, 84, RED);
bench(w, 62, 85, true, -1);
bench(w, 118, 105, true, -1);
fence(w, 40, 106, 40, 150);
fence(w, 40, 150, 83, 150);
fence(w, 83, 108, 83, 150);
flowers(w, 45, 105, 48, 106);
flowers(w, 62, 105, 78, 106);
flowers(w, 112, 141, 147, 144);
tree(w, 56, 147, 8, 4);
tree(w, 72, 147, 7, 3);
let trees: [[i32; 2]; 29] = [[12, 16], [30, 12], [50, 18], [68, 12], [78, 24], [14, 36], [30, 44], [12, 80], [40, 78], [12, 162], [28, 170], [48, 166], [66, 172], [80, 162], [112, 156], [128, 168], [146, 158], [164, 170], [178, 156], [176, 56], [160, 66], [178, 80], [152, 78], [174, 16], [30, 150], [12, 110], [180, 144], [42, 34], [40, 20]];
for i in 0..(trees.len() as i32) {
tree(w, trees[(i as usize) as usize][(0) as usize], trees[(i as usize) as usize][(1) as usize], 6 + i % 4, 4 + i % 2);
}
}


unsafe fn warehouse(w: *mut World, mut x0: i32, mut z0: i32, mut sx: i32, mut sz: i32, mut wall: u8) {
let mut x1: i32 = x0 + sx - 1;
let mut z1: i32 = z0 + sz - 1;
region(w, x0 - 2, z0 - 3, x1 + 2, z1 + 2);
paint(w, x0 - 2, z0 - 12, x1 + 2, z0 + 1, ASPHALT);
walls(w, x0, z0, x1, z1, G, G + 12, wall, PLASTER);
F(w, x0, G + 13, z0, x1, G + 13, z1, METAL);
F(w, x0 - 1, G + 14, z0 - 1, x1 + 1, G + 14, z1 + 1, ROOF);
CLEAR(w, x0 + sx / 2 - 5, G, z0, x0 + sx / 2 + 5, G + 8, z0 + 1);
window_z(w, x0 + 5, x0 + 15, G + 8, G + 10, z0, 1);
window_z(w, x0 + sx - 16, x0 + sx - 6, G + 8, G + 10, z0, 1);
for k in 0..sx / 12 {
let mut x: i32 = x0 + 5 + k * 12;
F(w, x, G, z0 + 10, x + 7, G + 3, z0 + 15, DARKWOOD);
F(w, x, G + 4, z0 + 10, x + 5, G + 6, z0 + 14, GOODS);
F(w, x + 1, G, z1 - 12, x + 8, G + 3, z1 - 6, GOODS);
}
for k in 0..3 {
pendant(w, x0 + sx / 4 + k * sx / 4, G + 8, z0 + sz / 2, G + 12);
}
}


unsafe fn gen_park(w: *mut World, mut bx: i32, mut bz: i32, mut h: u32) {
paint(w, bx + 24, bz + 24, bx + 127, bz + 127, GRASS);
let mut c: i32 = 56 + (((h % 24)) as i32);
paint(w, bx + c, bz + 24, bx + c + 3, bz + 127, SIDEWALK);
paint(w, bx + 24, bz + c, bx + 127, bz + c + 3, SIDEWALK);
for i in 0..24 {
let mut q: u32 = hsh(h, ((i) as u32));
let mut x: i32 = bx + 24 + (((q % 100)) as i32);
let mut z: i32 = bz + 24 + (((q / 100 % 100)) as i32);
if (x - bx >= c - 6 && x - bx <= c + 9) || (z - bz >= c - 6 && z - bz <= c + 9) {
continue;
}
tree(w, x, z, 6 + (((q >> 20)) as i32) % 4, 4 + (((q >> 24)) as i32) % 2);
}
bench(w, bx + c - 8, bz + 40, false, -1);
bench(w, bx + c + 6, bz + 90, false, 1);
bench(w, bx + 36, bz + c - 3, true, -1);
bench(w, bx + 100, bz + c + 5, true, 1);
flowers(w, bx + c + 8, bz + c + 8, bx + c + 22, bz + c + 12);
flowers(w, bx + c - 22, bz + c - 12, bx + c - 8, bz + c - 8);
bin(w, bx + c - 6, bz + c - 6);
}


unsafe fn lot_ok(mut x0: i32, mut z0: i32, mut x1: i32, mut z1: i32) -> bool {
for i in 0..nresv {
if x1 >= resv[(i) as usize][(0) as usize] && x0 <= resv[(i) as usize][(2) as usize] && z1 >= resv[(i) as usize][(1) as usize] && z0 <= resv[(i) as usize][(3) as usize] {
return false;
}
}
return true;
}


unsafe fn pcl(w: *mut World, mut bx: i32, mut bz: i32, mut x0: i32, mut z0: i32, mut x1: i32, mut z1: i32, mut m: u8) {
if x0 < 0 {
x0 = 0;
}
if z0 < 0 {
z0 = 0;
}
if x1 > CH - 1 {
x1 = CH - 1;
}
if z1 > CH - 1 {
z1 = CH - 1;
}
if x0 <= x1 && z0 <= z1 {
paint(w, bx + x0, bz + z0, bx + x1, bz + z1, m);
}
}


unsafe fn hwy_gap_rail(w: *mut World, mut bx: i32, mut bz: i32, mut zl: i32, mut gap0: i32, mut gap1: i32) {
for x in 0..CH {
if x >= gap0 && x <= gap1 {
continue;
}
F(w, bx + x, G, bz + zl, bx + x, G + 1, bz + zl, (if x % 6 == 0 { BLACK } else { METAL }));
}
}


unsafe fn highway(w: *mut World, mut bx: i32, mut bz: i32, mut gcx: i32, mut h: u32) {
pcl(w, bx, bz, 0, 35, CH - 1, 86, ASPHALT);
let solid: [i32; 4] = [38, 56, 65, 83];
let dashed: [i32; 4] = [44, 50, 71, 77];
for i in 0..4 {
pcl(w, bx, bz, 0, solid[(i) as usize], CH - 1, solid[(i) as usize], MARK);
}
for i in 0..4 {
for x in 0..CH {
if (bx + x) % 14 < 7 {
pcl(w, bx, bz, x, dashed[(i) as usize], x, dashed[(i) as usize], MARK);
}
}
}
pcl(w, bx, bz, 0, 59, CH - 1, 62, CONCRETE);
F(w, bx, G, bz + 59, bx + CH - 1, G + 2, bz + 62, CONCRETE);
F(w, bx, G + 3, bz + 59, bx + CH - 1, G + 3, bz + 59, METAL);
pcl(w, bx, bz, 56, 16, 67, 36, ASPHALT);
pcl(w, bx, bz, 61, 16, 61, 34, MARK);
pcl(w, bx, bz, 56, 85, 67, 86, ASPHALT);
hwy_gap_rail(w, bx, bz, 34, 56, 67);
hwy_gap_rail(w, bx, bz, 87, 56, 67);
for x in (14..CH).step_by(28) {
F(w, bx + x, G + 4, bz + 60, bx + x, G + 13, bz + 60, BLACK);
F(w, bx + x, G + 13, bz + 55, bx + x, G + 13, bz + 65, BLACK);
S(w, bx + x, G + 12, bz + 55, LAMPGLASS);
S(w, bx + x, G + 12, bz + 65, LAMPGLASS);
lamp(w, bx + x, G + 12, bz + 56);
lamp(w, bx + x, G + 12, bz + 64);
}
if (gcx + 40) % 3 == 0 {
let mut x: i32 = bx + 70;
F(w, x, G, bz + 33, x, G + 13, bz + 33, METAL);
F(w, x, G, bz + 88, x, G + 13, bz + 88, METAL);
F(w, x, G + 13, bz + 33, x, G + 13, bz + 88, METAL);
F(w, x + 1, G + 9, bz + 40, x + 1, G + 12, bz + 54, BLUE);
F(w, x + 3, G + 9, bz + 67, x + 3, G + 12, bz + 81, BLUE);
sign(w, "ТРАССА\0".as_ptr(), x + 1, G + 8, bz + 53, 0, -1, WHITE);
sign(w, "ГОРОД\0".as_ptr(), x + 3, G + 8, bz + 68, 0, 1, WHITE);
}
for i in 0..5 {
let mut q: u32 = hsh(h, (((i + 50)) as u32));
tree(w, bx + 8 + (((q % 110)) as i32), bz + 24 + (((q >> 9)) as i32) % 7, 6 + (((q >> 14)) as i32) % 4, 4);
tree(w, bx + 8 + ((((q >> 3) % 110)) as i32), bz + 94 + (((q >> 11)) as i32) % 26, 6 + (((q >> 16)) as i32) % 4, 4);
}
}


#[no_mangle]
pub unsafe extern "C" fn gen_chunk(w: *mut World, gcx: i32, gcz: i32, bx: i32, bz: i32) {
    gen_mode = true;
    let reg0 = (*w).nregions;
    let h = hsh((gcx + 100) as u32, (gcz + 100) as u32);
    nresv = 0;
    paint(w, bx, bz, bx + CH - 1, bz + CH - 1, GRASS);
    // улицы по краю куска: вдоль x у северной стороны, вдоль z у западной
    gen_road(w, bx, bz, false, 0, CH - 1, 0);
    let hwy = gcz == HWY_CZ;
    if !hwy {
        gen_road(w, bx, bz, true, 24, CH - 1, 0);
    }
    pcl(w, bx, bz, 0, 0, 23, 23, SIDEWALK);
    pcl(w, bx, bz, 2, 0, 21, 23, ASPHALT);
    pcl(w, bx, bz, 0, 2, 23, 21, ASPHALT);
    // продолжения улиц старого городка, не доходящих до сетки
    if gcx == -1 && gcz >= 0 && gcz <= 2 {
        let lz = ROAD_Z[gcz as usize] - gcz * CH;
        road_old = true;
        gen_road(w, bx, bz, false, 24, CH - 1, lz);
        road_old = false;
        resv[nresv as usize] = [20, lz, CH - 1, lz + 23];
        nresv += 1;
    }
    if gcz == -1 && gcx >= 0 && gcx <= 3 {
        let lx = ROAD_X[if gcx == 0 { 0 } else if gcx == 2 { 1 } else if gcx == 3 { 2 } else { 0 }] - gcx * CH;
        if gcx != 1 && lx >= 0 && lx <= CH - 20 {
            road_old = true;
            gen_road(w, bx, bz, true, 24, CH - 1, lx);
            road_old = false;
            resv[nresv as usize] = [lx, 20, lx + 23, CH - 1];
            nresv += 1;
        }
    }
    // кварталы
    let mut kind = ((h >> 8) % 7) as i32;
    if gcx == 0 && gcz == -1 {
        kind = 0;
    }
    if hwy {
        highway(w, bx, bz, gcx, h);
    } else {
        match kind {
            0 | 1 => {
                gen_cottages(w, bx, bz, 30, 4, h);
                gen_cottages(w, bx, bz, 64, 4, h);
                gen_cottages(w, bx, bz, 98, 4, h);
            }
            2 => {
                for r in 0..2 {
                    for k in 0..3 {
                        let x0 = 24 + 34 * k;
                        let z0 = 34 + 50 * r;
                        if !lot_ok(x0 - 3, z0 - 10, x0 + 26, z0 + 26) {
                            continue;
                        }
                        let q = hsh(h, (r * 3 + k) as u32);
                        tower(w, bx + x0, bz + z0, 22, 22, 4 + (q % 3) as i32, if q >> 8 & 1 != 0 { BRICK } else { PLASTER_Y }, SOFT_[(q >> 12 & 3) as usize]);
                    }
                }
                for k in 0..4 {
                    tree(w, bx + 30 + 25 * k, bz + 118, 7, 4);
                }
            }
            3 => {
                if lot_ok(27, 24, 93, 76) {
                    market(w, bx + 30, bz + 34);
                    paint(w, bx + 24, bz + 74, bx + 98, bz + 90, ASPHALT);
                    for k in 0..6 {
                        paint(w, bx + 30 + k * 12, bz + 76, bx + 30 + k * 12, bz + 84, MARK);
                    }
                    let col = [RED, BLUE, WHITE, YELLOW];
                    for k in 0..4 {
                        if hsh(h, k as u32) % 3 != 0 {
                            car(w, bx + 33 + k * 24, bz + 78, col[((h >> k) & 3) as usize], false);
                        }
                    }
                }
                gen_cottages(w, bx, bz, 100, 4, h);
            }
            4 => {
                if lot_ok(24, 24, CH - 1, CH - 1) {
                    gen_park(w, bx, bz, h);
                } else {
                    gen_cottages(w, bx, bz, 30, 4, h);
                }
            }
            5 => {
                for k in 0..2 {
                    let x0 = 24 + 40 * k;
                    if !lot_ok(x0 - 3, 24, x0 + 26, 60) {
                        continue;
                    }
                    let q = hsh(h, k as u32 + 9);
                    tower(w, bx + x0, bz + 34, 22, 22, 5 + (q % 2) as i32, BRICK, SOFT_[(q >> 12 & 3) as usize]);
                }
                gen_cottages(w, bx, bz, 78, 4, h);
                for k in 0..4 {
                    tree(w, bx + 30 + 25 * k, bz + 112, 7, 4);
                }
            }
            _ => {
                if lot_ok(24, 26, CH - 1, 120) {
                    warehouse(w, bx + 30, bz + 40, 66, 40, if h >> 12 & 1 != 0 { CONCRETE } else { BRICK });
                    warehouse(w, bx + 30, bz + 98, 48, 26, BRICK);
                } else {
                    gen_cottages(w, bx, bz, 64, 4, h);
                }
            }
        }
    }
    // мелочи на улицах
    let col = [RED, BLUE, GREEN, WHITE, YELLOW];
    if !hwy {
        if h & 3 != 0 {
            car(w, bx + 5, bz + 36 + ((h >> 4) as i32) % 70, col[(h >> 20 & 3) as usize], false);
        }
        let hz = bz + 28 + ((h >> 14) as i32) % 90;
        hydrant(w, bx + 22, hz);
        if h >> 9 & 1 != 0 {
            // электросамокаты и скутер у тротуара: берите и катайтесь
            let zs = if hz >= bz + 46 { hz - 18 } else { hz + 4 };
            let sc = car_register_type(w, bx + 19, zs, col[(h >> 24 & 3) as usize], 0, if h >> 11 & 1 != 0 { VT_MOPED } else { VT_SCOOTER });
            if sc >= 0 {
                car_place(w, sc);
            }
        }
        bin(w, bx + 22, bz + 104);
        if h >> 17 & 1 != 0 {
            let spot = [[bx + 50 + ((h >> 5) as i32) % 60, bz + 22]];
            bots_spawn(w, spot.as_ptr(), 1);
        }
    }
    // край мира: высокая земляная стена
    if gcx == CHUNK_X0 {
        F(w, bx, G, bz, bx + 5, G + 14, bz + CH - 1, EARTH);
    }
    if gcx == CHUNK_X1 - 1 {
        F(w, bx + CH - 6, G, bz, bx + CH - 1, G + 14, bz + CH - 1, EARTH);
    }
    if gcz == CHUNK_Z0 {
        F(w, bx, G, bz, bx + CH - 1, G + 14, bz + 5, EARTH);
    }
    if gcz == CHUNK_Z1 - 1 {
        F(w, bx, G, bz + CH - 6, bx + CH - 1, G + 14, bz + CH - 1, EARTH);
    }
    for r in reg0..(*w).nregions {
        region_seal(w, r);
    }
    gen_mode = false;
}
