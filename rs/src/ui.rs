//! Рисование интерфейса: сглаженные фигуры и шрифт на прозрачном слое (бывший ui.c).
use crate::ffi::*;
use crate::font::font_next;
use crate::fontdata::{FONT_BODY, FONT_TITLE};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Canvas { pub px: *mut u32, pub w: i32, pub h: i32 }
#[repr(C)]
pub struct Glyph { pub code: i32, pub w: i32, pub h: i32, pub x: i32, pub y: i32, pub advance: i32, pub offset: i32 }
#[repr(C)]
pub struct Face { pub bits: *const u8, pub glyphs: *const Glyph, pub count: i32, pub size: i32, pub cap: i32 }
unsafe impl Sync for Face {}

#[inline(always)] fn clamp01(v: f32) -> f32 { if v < 0.0 { 0.0 } else if v > 1.0 { 1.0 } else { v } }
#[inline(always)] fn fabs(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7fff_ffff) }

/// слой хранит цвет, уже умноженный на прозрачность
#[inline(always)]
unsafe fn blend(d: *mut u32, color: u32, alpha: f32) {
    let mut a = (alpha * 256.0) as i32;
    if a <= 0 {
        return;
    }
    if a > 256 {
        a = 256;
    }
    let a = a as u32;
    let p = *d;
    let inv = 256 - a;
    let r = ((p & 255) * inv + ((color >> 16) & 255) * a) >> 8;
    let g = (((p >> 8) & 255) * inv + ((color >> 8) & 255) * a) >> 8;
    let b = (((p >> 16) & 255) * inv + (color & 255) * a) >> 8;
    let al = (((p >> 24) & 255) * inv + 255 * a) >> 8;
    *d = r | g << 8 | b << 16 | al << 24;
}
#[inline(always)]
fn mix_color(a: u32, b: u32, k: f32) -> u32 {
    let t = (clamp01(k) * 256.0) as i32 as u32;
    let r = (((a >> 16) & 255) * (256 - t) + ((b >> 16) & 255) * t) >> 8;
    let g = (((a >> 8) & 255) * (256 - t) + ((b >> 8) & 255) * t) >> 8;
    let c = ((a & 255) * (256 - t) + (b & 255) * t) >> 8;
    r << 16 | g << 8 | c
}
/// расстояние до скруглённого прямоугольника: отрицательное внутри
#[inline(always)]
unsafe fn rounded(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let qx = fabs(px - (x + w / 2.0)) - (w / 2.0 - r);
    let qy = fabs(py - (y + h / 2.0)) - (h / 2.0 - r);
    let ox = if qx > 0.0 { qx } else { 0.0 };
    let oy = if qy > 0.0 { qy } else { 0.0 };
    let inn = if qx > qy { qx } else { qy };
    sqrtf(ox * ox + oy * oy) + (if inn < 0.0 { inn } else { 0.0 }) - r
}
#[inline(always)]
unsafe fn bounds(c: &Canvas, a: f32, b: f32, cc: f32, d: f32) -> (i32, i32, i32, i32) {
    let mut x0 = floorf(a) as i32;
    let mut y0 = floorf(b) as i32;
    let mut x1 = ceilf(cc) as i32;
    let mut y1 = ceilf(d) as i32;
    if x0 < 0 { x0 = 0; }
    if y0 < 0 { y0 = 0; }
    if x1 > c.w { x1 = c.w; }
    if y1 > c.h { y1 = c.h; }
    (x0, y0, x1, y1)
}
#[inline(always)]
unsafe fn px(c: &Canvas, i: i32, j: i32) -> *mut u32 { c.px.add((j * c.w + i) as usize) }

#[no_mangle]
pub unsafe extern "C" fn ui_rect(c: Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, top: u32, bottom: u32, alpha: f32) {
    let (x0, y0, x1, y1) = bounds(&c, x, y, x + w, y + h);
    for j in y0..y1 {
        let color = mix_color(top, bottom, (j as f32 + 0.5 - y) / h);
        for i in x0..x1 {
            let mut cover = 1.0;
            let fi = i as f32 + 0.5;
            let fj = j as f32 + 0.5;
            if fi < x + r + 1.0 || fi > x + w - r - 1.0 || fj < y + 1.5 || fj > y + h - 1.5 {
                cover = clamp01(0.5 - rounded(fi, fj, x, y, w, h, r));
            }
            blend(px(&c, i, j), color, alpha * cover);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn ui_frame(c: Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, thick: f32, color: u32, alpha: f32) {
    let (x0, y0, x1, y1) = bounds(&c, x, y, x + w, y + h);
    for j in y0..y1 {
        for i in x0..x1 {
            let (fi, fj) = (i as f32, j as f32);
            if fi > x + r + thick && fi < x + w - r - thick && fj > y + thick + 1.0 && fj < y + h - thick - 1.0 {
                continue;
            }
            let d = rounded(fi + 0.5, fj + 0.5, x, y, w, h, r);
            let cover = clamp01(0.5 - d) * clamp01(d + thick + 0.5);
            blend(px(&c, i, j), color, alpha * cover);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn ui_circle(c: Canvas, cx: f32, cy: f32, r: f32, color: u32, alpha: f32) {
    let (x0, y0, x1, y1) = bounds(&c, cx - r - 1.0, cy - r - 1.0, cx + r + 1.0, cy + r + 1.0);
    for j in y0..y1 {
        for i in x0..x1 {
            let dx = i as f32 + 0.5 - cx;
            let dy = j as f32 + 0.5 - cy;
            blend(px(&c, i, j), color, alpha * clamp01(r - sqrtf(dx * dx + dy * dy) + 0.5));
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn ui_ring(c: Canvas, cx: f32, cy: f32, r: f32, thick: f32, color: u32, alpha: f32) {
    let (x0, y0, x1, y1) = bounds(&c, cx - r - 1.0, cy - r - 1.0, cx + r + 1.0, cy + r + 1.0);
    for j in y0..y1 {
        for i in x0..x1 {
            let dx = i as f32 + 0.5 - cx;
            let dy = j as f32 + 0.5 - cy;
            let d = sqrtf(dx * dx + dy * dy);
            blend(px(&c, i, j), color, alpha * clamp01(r - d + 0.5) * clamp01(d - (r - thick) + 0.5));
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn ui_line(c: Canvas, ax: f32, ay: f32, bx: f32, by: f32, thick: f32, color: u32, alpha: f32) {
    let r = thick / 2.0;
    let (x0, y0, x1, y1) = bounds(
        &c,
        (if ax < bx { ax } else { bx }) - r - 1.0,
        (if ay < by { ay } else { by }) - r - 1.0,
        (if ax > bx { ax } else { bx }) + r + 1.0,
        (if ay > by { ay } else { by }) + r + 1.0,
    );
    let vx = bx - ax;
    let vy = by - ay;
    let len = vx * vx + vy * vy + 1e-6;
    for j in y0..y1 {
        for i in x0..x1 {
            let pxx = i as f32 + 0.5 - ax;
            let pyy = j as f32 + 0.5 - ay;
            let t = clamp01((pxx * vx + pyy * vy) / len);
            let dx = pxx - vx * t;
            let dy = pyy - vy * t;
            blend(px(&c, i, j), color, alpha * clamp01(r - sqrtf(dx * dx + dy * dy) + 0.5));
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn ui_triangle(c: Canvas, ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32, color: u32, alpha: f32) {
    let lo_x = if ax < bx { if ax < cx { ax } else { cx } } else if bx < cx { bx } else { cx };
    let hi_x = if ax > bx { if ax > cx { ax } else { cx } } else if bx > cx { bx } else { cx };
    let lo_y = if ay < by { if ay < cy { ay } else { cy } } else if by < cy { by } else { cy };
    let hi_y = if ay > by { if ay > cy { ay } else { cy } } else if by > cy { by } else { cy };
    let (x0, y0, x1, y1) = bounds(&c, lo_x - 1.0, lo_y - 1.0, hi_x + 1.0, hi_y + 1.0);
    let p = [[ax, ay], [bx, by], [cx, cy]];
    let turn = if (bx - ax) * (cy - ay) - (by - ay) * (cx - ax) > 0.0 { 1.0 } else { -1.0 };
    for j in y0..y1 {
        for i in x0..x1 {
            let mut cover = 1.0f32;
            for k in 0..3 {
                let ex = p[(k + 1) % 3][0] - p[k][0];
                let ey = p[(k + 1) % 3][1] - p[k][1];
                let len = sqrtf(ex * ex + ey * ey) + 1e-6;
                let d = (ex * (j as f32 + 0.5 - p[k][1]) - ey * (i as f32 + 0.5 - p[k][0])) / len * turn;
                let a = clamp01(d + 0.5);
                if a < cover {
                    cover = a;
                }
            }
            blend(px(&c, i, j), color, alpha * cover);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn ui_shade(c: Canvas, left: f32, right: f32, color: u32) {
    for i in 0..c.w {
        let a = left + (right - left) * clamp01(((i as f32) / (c.w as f32) - 0.12) * 1.7);
        if a <= 0.004 {
            continue;
        }
        for j in 0..c.h {
            blend(px(&c, i, j), color, a);
        }
    }
}

// таблица «код символа → глиф» для ASCII и кириллицы: линейный поиск по сотне глифов съедал почти весь кадр интерфейса
const GLYPH_FAST: usize = 0x460;
struct Cache { face: *const Face, at: [i16; GLYPH_FAST] }
static mut CACHE: [Cache; 4] = [const { Cache { face: core::ptr::null(), at: [0; GLYPH_FAST] } }; 4];

unsafe fn glyph(f: *const Face, code: u32) -> *const Glyph {
    let fc = &*f;
    if (code as usize) < GLYPH_FAST {
        let mut slot = 0;
        while slot < 4 && !CACHE[slot].face.is_null() && CACHE[slot].face != f {
            slot += 1;
        }
        if slot < 4 {
            if CACHE[slot].face.is_null() {
                CACHE[slot].face = f;
                for k in 0..GLYPH_FAST {
                    CACHE[slot].at[k] = -1;
                }
                for i in 0..fc.count {
                    let g = &*fc.glyphs.add(i as usize);
                    if (g.code as u32) < GLYPH_FAST as u32 {
                        CACHE[slot].at[g.code as usize] = i as i16;
                    }
                }
            }
            let i = CACHE[slot].at[code as usize];
            return if i < 0 { core::ptr::null() } else { fc.glyphs.add(i as usize) };
        }
    }
    for i in 0..fc.count {
        let g = fc.glyphs.add(i as usize);
        if (*g).code as u32 == code {
            return g;
        }
    }
    core::ptr::null()
}
unsafe fn measure(f: *const Face, size: f32, s: *const u8) -> f32 {
    let mut w = 0.0f32;
    let mut p = s;
    while *p != 0 {
        let g = glyph(f, font_next(&mut p));
        if !g.is_null() {
            w += (*g).advance as f32;
        }
    }
    w * size / (*f).cap as f32
}
/// отдельный символ: выборка из атласа с усреднением, чтобы мелкий текст не рябил
unsafe fn draw_glyph(c: &Canvas, f: *const Face, g: *const Glyph, x: f32, base: f32, k: f32, top: u32, bottom: u32, cap: f32, alpha: f32) {
    let g = &*g;
    if g.w == 0 {
        return;
    }
    let bits = (*f).bits.add(g.offset as usize);
    let gx = x + g.x as f32 * k;
    let gy = base + g.y as f32 * k;
    let (x0, y0, x1, y1) = bounds(c, gx, gy, gx + g.w as f32 * k + 1.0, gy + g.h as f32 * k + 1.0);
    let taps: i32 = if k < 0.3 { 3 } else if k < 0.9 { 2 } else { 1 };
    let step = 1.0 / (k * taps as f32);
    let at = |p: i32, q: i32| -> f32 { if p >= 0 && q >= 0 && p < g.w && q < g.h { *bits.add((q * g.w + p) as usize) as f32 } else { 0.0 } };
    for j in y0..y1 {
        let color = if top == bottom { top } else { mix_color(top, bottom, (j as f32 + 0.5 - (base - cap)) / cap) };
        for i in x0..x1 {
            let mut sum = 0.0f32;
            let u0 = (i as f32 + 0.5 - gx) / k - 0.5;
            let v0 = (j as f32 + 0.5 - gy) / k - 0.5;
            for b in 0..taps {
                for a in 0..taps {
                    let u = u0 + (a as f32 - (taps - 1) as f32 * 0.5) * step;
                    let v = v0 + (b as f32 - (taps - 1) as f32 * 0.5) * step;
                    let iu = floorf(u) as i32;
                    let iv = floorf(v) as i32;
                    let du = u - iu as f32;
                    let dv = v - iv as f32;
                    sum += (at(iu, iv) * (1.0 - du) + at(iu + 1, iv) * du) * (1.0 - dv) + (at(iu, iv + 1) * (1.0 - du) + at(iu + 1, iv + 1) * du) * dv;
                }
            }
            if sum > 0.0 {
                blend(px(c, i, j), color, alpha * sum / (255.0 * (taps * taps) as f32));
            }
        }
    }
}
unsafe fn draw(c: &Canvas, f: *const Face, x: f32, y: f32, size: f32, align: i32, top: u32, bottom: u32, alpha: f32, s: *const u8, shadow: f32) -> f32 {
    let k = size / (*f).cap as f32;
    let w = measure(f, size, s);
    let mut x = x;
    if align == 1 {
        x -= w / 2.0;
    } else if align == 2 {
        x -= w;
    }
    let base = y + size / 2.0;
    for pass in (if shadow > 0.0 { 0 } else { 1 })..2 {
        let mut p = s;
        let mut pen = x;
        while *p != 0 {
            let g = glyph(f, font_next(&mut p));
            if g.is_null() {
                continue;
            }
            if pass == 0 {
                draw_glyph(c, f, g, pen + size * 0.05, base + size * 0.09, k, 0, 0, size, alpha * shadow);
            } else {
                draw_glyph(c, f, g, pen, base, k, top, bottom, size, alpha);
            }
            pen += (*g).advance as f32 * k;
        }
    }
    w
}
#[no_mangle]
pub unsafe extern "C" fn ui_text(c: Canvas, x: f32, y: f32, size: f32, align: i32, color: u32, alpha: f32, s: *const u8) -> f32 {
    draw(&c, &FONT_BODY, x, y, size, align, color, color, alpha, s, 0.45)
}
#[no_mangle]
pub unsafe extern "C" fn ui_title(c: Canvas, x: f32, y: f32, size: f32, align: i32, top: u32, bottom: u32, alpha: f32, s: *const u8) -> f32 {
    draw(&c, &FONT_TITLE, x, y, size, align, top, bottom, alpha, s, 0.55)
}
#[no_mangle]
pub unsafe extern "C" fn ui_width(size: f32, s: *const u8) -> f32 {
    measure(&FONT_BODY, size, s)
}
#[no_mangle]
pub unsafe extern "C" fn ui_image(c: Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, img: *const u16, iw: i32, ih: i32, alpha: f32) {
    let (x0, y0, x1, y1) = bounds(&c, x, y, x + w, y + h);
    for j in y0..y1 {
        for i in x0..x1 {
            let fi = i as f32 + 0.5;
            let fj = j as f32 + 0.5;
            let cover = clamp01(0.5 - rounded(fi, fj, x, y, w, h, r));
            if cover <= 0.0 {
                continue;
            }
            let u = clamp01((fi - x) / w) * (iw - 1) as f32;
            let v = clamp01((fj - y) / h) * (ih - 1) as f32;
            let iu = u as i32;
            let iv = v as i32;
            let ju = if iu + 1 < iw { iu + 1 } else { iu };
            let jv = if iv + 1 < ih { iv + 1 } else { iv };
            let du = u - iu as f32;
            let dv = v - iv as f32;
            let q = [*img.add((iv * iw + iu) as usize), *img.add((iv * iw + ju) as usize), *img.add((jv * iw + iu) as usize), *img.add((jv * iw + ju) as usize)];
            let wq = [(1.0 - du) * (1.0 - dv), du * (1.0 - dv), (1.0 - du) * dv, du * dv];
            let mut col = [0.0f32; 3];
            for n in 0..4 {
                col[0] += ((q[n] >> 11) & 31) as f32 * 8.22 * wq[n];
                col[1] += ((q[n] >> 5) & 63) as f32 * 4.05 * wq[n];
                col[2] += (q[n] & 31) as f32 * 8.22 * wq[n];
            }
            blend(px(&c, i, j), (col[0] as u32) << 16 | (col[1] as u32) << 8 | col[2] as u32, alpha * cover);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn ui_sprite(c: Canvas, x: f32, y: f32, k: f32, img: *const u32, w: i32, h: i32) {
    let (x0, y0, x1, y1) = bounds(&c, x, y, x + w as f32 * k, y + h as f32 * k);
    let pix = |a: i32, b: i32| -> u32 { if a >= 0 && b >= 0 && a < w && b < h { *img.add((b * w + a) as usize) } else { 0 } };
    for j in y0..y1 {
        let v = (j as f32 + 0.5 - y) / k - 0.5;
        let iv = floorf(v) as i32;
        let tv = ((v - iv as f32) * 256.0) as i32 as u32;
        for i in x0..x1 {
            let u = (i as f32 + 0.5 - x) / k - 0.5;
            let iu = floorf(u) as i32;
            let tu = ((u - iu as f32) * 256.0) as i32 as u32;
            let p = [pix(iu, iv), pix(iu + 1, iv), pix(iu, iv + 1), pix(iu + 1, iv + 1)];
            if (p[0] | p[1] | p[2] | p[3]) == 0 {
                continue;
            }
            let mut s = 0u32;
            let mut sh = 0;
            while sh < 32 {
                let top = ((p[0] >> sh & 255) * (256 - tu) + (p[1] >> sh & 255) * tu) >> 8;
                let low = ((p[2] >> sh & 255) * (256 - tu) + (p[3] >> sh & 255) * tu) >> 8;
                s |= ((top * (256 - tv) + low * tv) >> 8) << sh;
                sh += 8;
            }
            let dptr = px(&c, i, j);
            let d = *dptr;
            let keep = 255 - (s >> 24);
            let mut out = 0u32;
            let mut sh = 0;
            while sh < 32 {
                let sum = (s >> sh & 255) + ((d >> sh & 255) * keep + 127) / 255;
                out |= (if sum > 255 { 255 } else { sum }) << sh;
                sh += 8;
            }
            *dptr = out;
        }
    }
}
