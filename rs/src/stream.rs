//! Подгрузка мира: окно SX×SZ в памяти движется по большому городу (бывший stream.c).
//! Мир нарезан на куски 128×128. Кусок, который окно покидает, сжимается и ложится в хранилище вместе
//! с постройками (области, лампы, гидранты, припаркованные машины, солдаты); кусок, в который окно входит,
//! берётся оттуда или строится заново.
use crate::ffi::*;
use crate::phys::body_free;
use crate::car::car_register_type;
use crate::drone::bots_spawn;
use crate::town::gen_chunk;
use crate::types::*;
use core::ptr::{null_mut, copy, write_bytes};

const WCX: i32 = SX as i32 / CH;
const WCZ: i32 = SZ as i32 / CH;
const NCX: i32 = CHUNK_X1 - CHUNK_X0;
const NCZ: i32 = CHUNK_Z1 - CHUNK_Z0;
const NCHUNKS: usize = (NCX * NCZ) as usize;
const CHU: usize = CH as usize;

#[derive(Clone, Copy)]
struct CarRec { x: i32, z: i32, paint: u8, heading: u8, kind: u8 }

#[derive(Clone, Copy)]
struct Chunk {
    have: bool,
    top: i32,
    len: i32,
    rle: *mut u8, // тройки: материал, длина (2 байта) — слои от GROUND до top
    nreg: i32, nlamp: i32, nsrc: i32, ncar: i32,
    reg: *mut Region, // координаты считаются от угла куска
    lamp: *mut [i32; 3],
    src: *mut Source,
    car: *mut CarRec,
    nbot: i32,
    bot: *mut [i32; 2], // солдаты, стоявшие в куске
}
const EMPTY: Chunk = Chunk {
    have: false, top: 0, len: 0, rle: null_mut(), nreg: 0, nlamp: 0, nsrc: 0, ncar: 0,
    reg: null_mut(), lamp: null_mut(), src: null_mut(), car: null_mut(), nbot: 0, bot: null_mut(),
};
static mut STORE: [Chunk; NCHUNKS] = [EMPTY; NCHUNKS];
static mut STORED_BYTES: usize = 0;

unsafe fn chunk_at(gcx: i32, gcz: i32) -> *mut Chunk {
    if gcx < CHUNK_X0 || gcx >= CHUNK_X1 || gcz < CHUNK_Z0 || gcz >= CHUNK_Z1 {
        return null_mut();
    }
    &mut STORE[((gcz - CHUNK_Z0) * NCX + (gcx - CHUNK_X0)) as usize] as *mut Chunk
}
unsafe fn release(c: &mut Chunk) {
    free(c.rle as *mut u8);
    free(c.reg as *mut u8);
    free(c.lamp as *mut u8);
    free(c.src as *mut u8);
    free(c.car as *mut u8);
    free(c.bot as *mut u8);
}
unsafe fn chunk_free(c: *mut Chunk) {
    release(&mut *c);
    STORED_BYTES -= (*c).len as usize;
    *c = EMPTY;
}
#[no_mangle]
pub unsafe extern "C" fn stream_begin(w: *mut World) {
    stream_end();
    (*w).stream = true;
    (*w).ox = 0;
    (*w).oz = 0;
}
#[no_mangle]
pub unsafe extern "C" fn stream_end() {
    for i in 0..NCHUNKS {
        release(&mut STORE[i]);
        STORE[i] = EMPTY;
    }
    STORED_BYTES = 0;
}
#[no_mangle]
pub unsafe extern "C" fn stream_stored() -> i32 {
    STORE.iter().filter(|c| c.have).count() as i32
}
#[no_mangle]
pub unsafe extern "C" fn stream_bytes() -> usize {
    STORED_BYTES
}

// ---- сжатие вокселей куска ----
unsafe fn evict_voxels(w: &World, c: &mut Chunk, bx: i32, bz: i32) {
    let mut top = GROUND;
    let mut y = SY as i32 - 1;
    while y >= GROUND && top == GROUND {
        let mut z = 0;
        while z < CH && top == GROUND {
            let a = idx(bx, y, bz + z);
            if w.v[a..a + CHU].iter().any(|&m| m != 0) {
                top = y + 1;
            }
            z += 1;
        }
        y -= 1;
    }
    let mut cap = 4096usize;
    let mut n = 0usize;
    let mut out = malloc(cap);
    let mut cur: i32 = -1;
    let mut run: u32 = 0;
    macro_rules! put {
        ($m:expr, $r:expr) => {{
            if n + 3 > cap {
                cap *= 2;
                out = realloc(out, cap);
            }
            *out.add(n) = $m as u8;
            *out.add(n + 1) = ($r & 255) as u8;
            *out.add(n + 2) = ($r >> 8) as u8;
            n += 3;
        }};
    }
    for y in 0..top {
        for z in 0..CH {
            let row = w.v.as_ptr().add(idx(bx, y, bz + z));
            for x in 0..CHU {
                let m = *row.add(x) as i32;
                if m == cur && run < 65535 {
                    run += 1;
                    continue;
                }
                if run != 0 {
                    put!(cur, run);
                }
                cur = m;
                run = 1;
            }
        }
    }
    if run != 0 {
        put!(cur, run);
    }
    c.rle = realloc(out, if n != 0 { n } else { 1 });
    c.len = n as i32;
    c.top = top;
    STORED_BYTES += n;
}
unsafe fn clear_chunk(w: &mut World, bx: i32, bz: i32) {
    for y in 0..SY as i32 {
        for z in 0..CH {
            let a = idx(bx, y, bz + z);
            write_bytes(w.v.as_mut_ptr().add(a), if y < GROUND { EARTH } else { AIR }, CHU);
        }
    }
}
unsafe fn load_voxels(w: &mut World, c: &Chunk, bx: i32, bz: i32) {
    clear_chunk(w, bx, bz);
    let mut pos: i64 = 0;
    let total: i64 = c.top as i64 * CH as i64 * CH as i64;
    let mut k = 0i32;
    while k + 2 < c.len && pos < total {
        let m = *c.rle.add(k as usize);
        let mut run: i64 = *c.rle.add(k as usize + 1) as i64 | ((*c.rle.add(k as usize + 2) as i64) << 8);
        while run > 0 && pos < total {
            let x = (pos % CH as i64) as i32;
            let z = (pos / CH as i64 % CH as i64) as i32;
            let y = (pos / (CH as i64 * CH as i64)) as i32;
            let mut n = (CH - x) as i64;
            if n > run { n = run; }
            if pos + n > total { n = total - pos; }
            write_bytes(w.v.as_mut_ptr().add(idx(bx + x, y, bz + z)), m, n as usize);
            pos += n;
            run -= n;
        }
        k += 3;
    }
}

// ---- сдвиг массива окна: new(x, z) = old(x + sx, z + sz) ----
// По x двигаем слой целиком одним куском: в освобождённых столбцах окажется чужое, но туда тут же загружается новый кусок.
// Для воды такие столбцы и строки обнуляем сами.
unsafe fn shift_array(a: *mut u8, sx: i32, sz: i32, zero: bool) {
    for y in 0..SY {
        let l = a.add(y * SX * SZ);
        if sz > 0 {
            let s = sz as usize;
            copy(l.add(s * SX), l, (SZ - s) * SX);
            if zero { write_bytes(l.add((SZ - s) * SX), 0, s * SX); }
        } else if sz < 0 {
            let s = (-sz) as usize;
            copy(l, l.add(s * SX), (SZ - s) * SX);
            if zero { write_bytes(l, 0, s * SX); }
        }
        if sx > 0 {
            let s = sx as usize;
            copy(l.add(s), l, SX * SZ - s);
            if zero { for z in 0..SZ { write_bytes(l.add(z * SX + SX - s), 0, s); } }
        } else if sx < 0 {
            let s = (-sx) as usize;
            copy(l, l.add(s), SX * SZ - s);
            if zero { for z in 0..SZ { write_bytes(l.add(z * SX), 0, s); } }
        }
    }
}

#[inline]
fn in_chunk(x: i32, z: i32, ci: i32, cj: i32) -> bool {
    x >= ci * CH && x < (ci + 1) * CH && z >= cj * CH && z < (cj + 1) * CH
}

/// Кусок покидает окно: всё, что к нему привязано, уходит в хранилище.
unsafe fn evict(wp: *mut World, ci: i32, cj: i32) {
    let w = &mut *wp;
    let (gcx, gcz) = (w.ox / CH + ci, w.oz / CH + cj);
    let c = chunk_at(gcx, gcz);
    if c.is_null() {
        return;
    }
    let c = &mut *c;
    let (bx, bz) = (ci * CH, cj * CH);
    if c.have {
        chunk_free(c as *mut Chunk);
    }
    evict_voxels(w, c, bx, bz);
    c.have = true;
    // области
    let mut n = 0usize;
    let mut keep = 0usize;
    for r in 0..w.nregions as usize {
        let g = w.region[r];
        n += in_chunk((g.x0 + g.x1) / 2, (g.z0 + g.z1) / 2, ci, cj) as usize;
    }
    c.reg = malloc(core::mem::size_of::<Region>() * if n != 0 { n } else { 1 }) as *mut Region;
    for r in 0..w.nregions as usize {
        let mut g = w.region[r];
        if in_chunk((g.x0 + g.x1) / 2, (g.z0 + g.z1) / 2, ci, cj) {
            g.x0 -= bx; g.x1 -= bx; g.z0 -= bz; g.z1 -= bz;
            *c.reg.add(c.nreg as usize) = g;
            c.nreg += 1;
        } else {
            w.region[keep] = g;
            keep += 1;
        }
    }
    w.nregions = keep as i32;
    // лампы
    n = 0;
    for l in 0..w.nlamps as usize {
        n += in_chunk(w.lamp[l][0], w.lamp[l][2], ci, cj) as usize;
    }
    c.lamp = malloc(core::mem::size_of::<[i32; 3]>() * if n != 0 { n } else { 1 }) as *mut [i32; 3];
    keep = 0;
    for l in 0..w.nlamps as usize {
        let p = w.lamp[l];
        if in_chunk(p[0], p[2], ci, cj) {
            *c.lamp.add(c.nlamp as usize) = [p[0] - bx, p[1], p[2] - bz];
            c.nlamp += 1;
        } else {
            w.lamp[keep] = p;
            keep += 1;
        }
    }
    w.nlamps = keep as i32;
    // гидранты
    n = 0;
    for s in 0..w.nsource as usize {
        n += in_chunk(w.source[s].x, w.source[s].z, ci, cj) as usize;
    }
    c.src = malloc(core::mem::size_of::<Source>() * if n != 0 { n } else { 1 }) as *mut Source;
    keep = 0;
    for s in 0..w.nsource as usize {
        let mut q = w.source[s];
        if in_chunk(q.x, q.z, ci, cj) {
            q.x -= bx;
            q.z -= bz;
            *c.src.add(c.nsrc as usize) = q;
            c.nsrc += 1;
        } else {
            w.source[keep] = q;
            keep += 1;
        }
    }
    w.nsource = keep as i32;
    // солдаты ПВО: запоминаем, где стояли; в окне их не остаётся
    c.bot = malloc(core::mem::size_of::<[i32; 2]>() * MAX_BOTS) as *mut [i32; 2];
    for k in 0..MAX_BOTS {
        let b = &mut w.bot[k];
        if !b.on || !in_chunk(b.pos[0] as i32, b.pos[2] as i32, ci, cj) {
            continue;
        }
        *c.bot.add(c.nbot as usize) = [b.pos[0] as i32 - bx, b.pos[2] as i32 - bz];
        c.nbot += 1;
        let bi = b.body;
        if w.body[bi as usize].used {
            body_free(wp, bi);
        }
        w.bot[k].on = false;
    }
    // припаркованные машины: их кубики уже в слое куска; живые и разбитые просто пропадают
    n = 0;
    for k in 0..w.ncar as usize {
        let q = &w.car[k];
        n += (q.state == CAR_PARKED && in_chunk(q.x, q.z, ci, cj)) as usize;
    }
    c.car = malloc(core::mem::size_of::<CarRec>() * if n != 0 { n } else { 1 }) as *mut CarRec;
    for k in 0..w.ncar as usize {
        let q = w.car[k];
        if q.state == CAR_NONE || !in_chunk(q.x, q.z, ci, cj) {
            continue;
        }
        if q.state == CAR_PARKED {
            *c.car.add(c.ncar as usize) = CarRec { x: q.x - bx, z: q.z - bz, paint: q.paint, heading: q.heading, kind: q.kind };
            c.ncar += 1;
        } else if q.driven {
            continue; // за рулём игрок: машина остаётся
        } else if q.body >= 0 && w.body[q.body as usize].used {
            body_free(wp, q.body);
        }
        w.car[k].state = CAR_NONE;
    }
}

unsafe fn load(wp: *mut World, ci: i32, cj: i32) {
    let w = &mut *wp;
    let (gcx, gcz, bx, bz) = (w.ox / CH + ci, w.oz / CH + cj, ci * CH, cj * CH);
    let c = chunk_at(gcx, gcz);
    if c.is_null() || !(*c).have {
        clear_chunk(w, bx, bz);
        gen_chunk(wp, gcx, gcz, bx, bz);
        return;
    }
    let cc = &mut *c;
    load_voxels(w, cc, bx, bz);
    let mut r = 0;
    while r < cc.nreg && (w.nregions as usize) < MAX_REGIONS {
        let mut g = *cc.reg.add(r as usize);
        g.x0 += bx; g.x1 += bx; g.z0 += bz; g.z1 += bz;
        w.region[w.nregions as usize] = g;
        w.nregions += 1;
        r += 1;
    }
    let mut l = 0;
    while l < cc.nlamp && (w.nlamps as usize) < MAX_LAMPS {
        let p = *cc.lamp.add(l as usize);
        w.lamp[w.nlamps as usize] = [p[0] + bx, p[1], p[2] + bz];
        w.nlamps += 1;
        l += 1;
    }
    let mut s = 0;
    while s < cc.nsrc && (w.nsource as usize) < MAX_SOURCES {
        let mut q = *cc.src.add(s as usize);
        q.x += bx;
        q.z += bz;
        w.source[w.nsource as usize] = q;
        w.nsource += 1;
        s += 1;
    }
    if cc.nbot != 0 {
        let mut spots = [[0i32; 2]; MAX_BOTS];
        for k in 0..cc.nbot as usize {
            let p = *cc.bot.add(k);
            spots[k] = [p[0] + bx, p[1] + bz];
        }
        bots_spawn(wp, spots.as_ptr(), cc.nbot);
    }
    for k in 0..cc.ncar as usize {
        let q = *cc.car.add(k);
        car_register_type(wp, q.x + bx, q.z + bz, q.paint, q.heading as i32, q.kind as i32);
    }
    chunk_free(c); // дальше кусок живёт в окне; при выходе запишется заново
}

// ---- перевод координат всех сущностей ----
#[no_mangle]
pub unsafe extern "C" fn world_translate(wp: *mut World, dx: i32, dz: i32) {
    let w = &mut *wp;
    let (fx, fz) = (dx as f32, dz as f32);
    for i in 0..MAX_BODIES {
        if !w.body[i].used {
            continue;
        }
        let b = &mut w.body[i];
        b.pos[0] -= fx; b.pos[2] -= fz;
        b.lo[0] -= fx; b.lo[2] -= fz; b.hi[0] -= fx; b.hi[2] -= fz;
        if b.pos[0] < -6.0 || b.pos[0] > SX as f32 + 6.0 || b.pos[2] < -6.0 || b.pos[2] > SZ as f32 + 6.0 {
            let car = b.car;
            if car > 0 && car <= w.ncar && !w.car[(car - 1) as usize].driven {
                w.car[(car - 1) as usize].state = CAR_NONE;
            }
            body_free(wp, i as i32);
        }
    }
    for k in 0..w.ncar as usize {
        w.car[k].x -= dx;
        w.car[k].z -= dz;
    }
    let mut keep = 0usize;
    for i in 0..w.ndebris as usize {
        let mut d = w.debris[i];
        d.pos[0] -= fx;
        d.pos[2] -= fz;
        if d.pos[0] >= 0.0 && d.pos[0] < SX as f32 && d.pos[2] >= 0.0 && d.pos[2] < SZ as f32 {
            w.debris[keep] = d;
            keep += 1;
        }
    }
    w.ndebris = keep as i32;
    keep = 0;
    for i in 0..w.nsmoke as usize {
        let mut p = w.smoke[i];
        p.pos[0] -= fx;
        p.pos[2] -= fz;
        if p.pos[0] >= 0.0 && p.pos[0] < SX as f32 && p.pos[2] >= 0.0 && p.pos[2] < SZ as f32 {
            w.smoke[keep] = p;
            keep += 1;
        }
    }
    w.nsmoke = keep as i32;
    for i in 0..w.nflash as usize {
        w.flash[i].pos[0] -= fx;
        w.flash[i].pos[2] -= fz;
    }
    for i in 0..w.npending as usize {
        w.pending[i].pos[0] -= fx;
        w.pending[i].pos[2] -= fz;
    }
    w.nevent = 0;
    for l in 0..w.nlamps as usize {
        w.lamp[l][0] -= dx;
        w.lamp[l][2] -= dz;
    }
    for r in 0..w.nregions as usize {
        w.region[r].x0 -= dx; w.region[r].x1 -= dx; w.region[r].z0 -= dz; w.region[r].z1 -= dz;
    }
    for s in 0..w.nsource as usize {
        w.source[s].x -= dx;
        w.source[s].z -= dz;
    }
    // огонь: номера клеток
    keep = 0;
    for q in 0..w.nburn as usize {
        let mut b = w.burn[q];
        let x = b.i % SX as i32 - dx;
        let y = b.i / (SX * SZ) as i32;
        let z = b.i / SX as i32 % SZ as i32 - dz;
        if !inside(x, y, z) {
            continue;
        }
        b.i = idx(x, y, z) as i32;
        w.burn[keep] = b;
        keep += 1;
    }
    w.nburn = keep as i32;
    // дрон, шахеды, солдаты
    {
        let d = &mut w.drone;
        d.pilot[0] -= fx; d.pilot[2] -= fz; d.home[0] -= fx; d.home[2] -= fz; d.hold[0] -= fx; d.hold[2] -= fz;
        let bi = d.body as usize;
        if d.on && !w.body[bi].used {
            w.drone.on = false;
            w.drone.armed = false;
            w.drone.controlled = false;
        }
    }
    for k in 0..MAX_UAV {
        if !w.uav[k].on {
            continue;
        }
        let u = &mut w.uav[k];
        u.pos[0] -= fx; u.pos[2] -= fz; u.target[0] -= fx; u.target[2] -= fz;
        let bi = u.body as usize;
        if !w.body[bi].used {
            w.uav[k].on = false;
        }
    }
    w.threat[0] -= fx;
    w.threat[2] -= fz;
    for k in 0..MAX_BOTS {
        if !w.bot[k].on {
            continue;
        }
        let b = &mut w.bot[k];
        b.pos[0] -= fx; b.pos[2] -= fz; b.home[0] -= fx; b.home[2] -= fz; b.go[0] -= fx; b.go[1] -= fz;
        let bi = b.body as usize;
        if !w.body[bi].used {
            w.bot[k].on = false;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn stream_shift(wp: *mut World, dcx: i32, dcz: i32) -> bool {
    if !(*wp).stream || (dcx == 0 && dcz == 0) {
        return false;
    }
    // 1. кто уходит
    for j in 0..WCZ {
        for i in 0..WCX {
            let (ni, nj) = (i - dcx, j - dcz);
            if ni < 0 || ni >= WCX || nj < 0 || nj >= WCZ {
                evict(wp, i, j);
            }
        }
    }
    // 2. сдвиг данных
    let (sx, sz) = (dcx * CH, dcz * CH);
    shift_array((*wp).v.as_mut_ptr(), sx, sz, false);
    if (*wp).nwet != 0 {
        shift_array((*wp).water.as_mut_ptr(), sx, sz, true);
        crate::water::water_rebuild(wp);
    }
    // 3. сущности
    world_translate(wp, sx, sz);
    (*wp).ox += sx;
    (*wp).oz += sz;
    // 4. кто приходит
    for j in 0..WCZ {
        for i in 0..WCX {
            let (oi, oj) = (i + dcx, j + dcz);
            if oi < 0 || oi >= WCX || oj < 0 || oj >= WCZ {
                load(wp, i, j);
            }
        }
    }
    let w = &mut *wp;
    let mut top = GROUND;
    let mut y = SY as i32 - 1;
    while y >= GROUND && top == GROUND {
        let l = &w.v[y as usize * SX * SZ..(y as usize + 1) * SX * SZ];
        if l.iter().any(|&m| m != 0) {
            top = y + 1;
        }
        y -= 1;
    }
    w.top = top;
    true
}
