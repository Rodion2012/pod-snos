#include "ui.h"
#include "font_ui.h"

uint32_t font_next(const char **);

static inline float clamp01(float v) { return v < 0 ? 0 : v > 1 ? 1 : v; }
/* слой хранит цвет, уже умноженный на прозрачность */
static inline void blend(uint32_t *d, uint32_t color, float alpha) {
    int a = (int)(alpha * 256.0f);
    if (a <= 0) return;
    if (a > 256) a = 256;
    uint32_t p = *d, inv = 256 - a;
    uint32_t r = ((p & 255) * inv + ((color >> 16) & 255) * a) >> 8;
    uint32_t g = (((p >> 8) & 255) * inv + ((color >> 8) & 255) * a) >> 8;
    uint32_t b = (((p >> 16) & 255) * inv + (color & 255) * a) >> 8;
    uint32_t al = (((p >> 24) & 255) * inv + 255 * a) >> 8;
    *d = r | g << 8 | b << 16 | al << 24;
}
static inline uint32_t mix_color(uint32_t a, uint32_t b, float k) {
    int t = (int)(clamp01(k) * 256);
    uint32_t r = (((a >> 16) & 255) * (256 - t) + ((b >> 16) & 255) * t) >> 8;
    uint32_t g = (((a >> 8) & 255) * (256 - t) + ((b >> 8) & 255) * t) >> 8;
    uint32_t c = ((a & 255) * (256 - t) + (b & 255) * t) >> 8;
    return r << 16 | g << 8 | c;
}
/* расстояние до скруглённого прямоугольника: отрицательное внутри */
static inline float rounded(float px, float py, float x, float y, float w, float h, float r) {
    float qx = fabsf(px - (x + w / 2)) - (w / 2 - r), qy = fabsf(py - (y + h / 2)) - (h / 2 - r);
    float ox = qx > 0 ? qx : 0, oy = qy > 0 ? qy : 0, in = qx > qy ? qx : qy;
    return sqrtf(ox * ox + oy * oy) + (in < 0 ? in : 0) - r;
}
#define BOUNDS(c, x0_, y0_, x1_, y1_)                                                 \
    int x0 = (int)floorf(x0_), y0 = (int)floorf(y0_), x1 = (int)ceilf(x1_), y1 = (int)ceilf(y1_); \
    if (x0 < 0) x0 = 0;                                                               \
    if (y0 < 0) y0 = 0;                                                               \
    if (x1 > c.w) x1 = c.w;                                                           \
    if (y1 > c.h) y1 = c.h;

void ui_rect(Canvas c, float x, float y, float w, float h, float r, uint32_t top, uint32_t bottom, float alpha) {
    BOUNDS(c, x, y, x + w, y + h)
    for (int j = y0; j < y1; j++) {
        uint32_t color = mix_color(top, bottom, (j + 0.5f - y) / h);
        for (int i = x0; i < x1; i++) {
            float cover = 1;
            if (i + 0.5f < x + r + 1 || i + 0.5f > x + w - r - 1 || j + 0.5f < y + 1.5f || j + 0.5f > y + h - 1.5f)
                cover = clamp01(0.5f - rounded(i + 0.5f, j + 0.5f, x, y, w, h, r));
            blend(&c.px[j * c.w + i], color, alpha * cover);
        }
    }
}
void ui_frame(Canvas c, float x, float y, float w, float h, float r, float thick, uint32_t color, float alpha) {
    BOUNDS(c, x, y, x + w, y + h)
    for (int j = y0; j < y1; j++)
        for (int i = x0; i < x1; i++) {
            if (i > x + r + thick && i < x + w - r - thick && j > y + thick + 1 && j < y + h - thick - 1) continue;
            float d = rounded(i + 0.5f, j + 0.5f, x, y, w, h, r);
            float cover = clamp01(0.5f - d) * clamp01(d + thick + 0.5f);
            blend(&c.px[j * c.w + i], color, alpha * cover);
        }
}
void ui_circle(Canvas c, float cx, float cy, float r, uint32_t color, float alpha) {
    BOUNDS(c, cx - r - 1, cy - r - 1, cx + r + 1, cy + r + 1)
    for (int j = y0; j < y1; j++)
        for (int i = x0; i < x1; i++) {
            float dx = i + 0.5f - cx, dy = j + 0.5f - cy;
            blend(&c.px[j * c.w + i], color, alpha * clamp01(r - sqrtf(dx * dx + dy * dy) + 0.5f));
        }
}
void ui_ring(Canvas c, float cx, float cy, float r, float thick, uint32_t color, float alpha) {
    BOUNDS(c, cx - r - 1, cy - r - 1, cx + r + 1, cy + r + 1)
    for (int j = y0; j < y1; j++)
        for (int i = x0; i < x1; i++) {
            float dx = i + 0.5f - cx, dy = j + 0.5f - cy, d = sqrtf(dx * dx + dy * dy);
            blend(&c.px[j * c.w + i], color, alpha * clamp01(r - d + 0.5f) * clamp01(d - (r - thick) + 0.5f));
        }
}
void ui_line(Canvas c, float ax, float ay, float bx, float by, float thick, uint32_t color, float alpha) {
    float r = thick / 2;
    BOUNDS(c, (ax < bx ? ax : bx) - r - 1, (ay < by ? ay : by) - r - 1, (ax > bx ? ax : bx) + r + 1, (ay > by ? ay : by) + r + 1)
    float vx = bx - ax, vy = by - ay, len = vx * vx + vy * vy + 1e-6f;
    for (int j = y0; j < y1; j++)
        for (int i = x0; i < x1; i++) {
            float px = i + 0.5f - ax, py = j + 0.5f - ay, t = clamp01((px * vx + py * vy) / len);
            float dx = px - vx * t, dy = py - vy * t;
            blend(&c.px[j * c.w + i], color, alpha * clamp01(r - sqrtf(dx * dx + dy * dy) + 0.5f));
        }
}
void ui_triangle(Canvas c, float ax, float ay, float bx, float by, float cx, float cy, uint32_t color, float alpha) {
    float lo_x = ax < bx ? (ax < cx ? ax : cx) : (bx < cx ? bx : cx), hi_x = ax > bx ? (ax > cx ? ax : cx) : (bx > cx ? bx : cx);
    float lo_y = ay < by ? (ay < cy ? ay : cy) : (by < cy ? by : cy), hi_y = ay > by ? (ay > cy ? ay : cy) : (by > cy ? by : cy);
    BOUNDS(c, lo_x - 1, lo_y - 1, hi_x + 1, hi_y + 1)
    float p[3][2] = {{ax, ay}, {bx, by}, {cx, cy}};
    float turn = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax) > 0 ? 1.0f : -1.0f;
    for (int j = y0; j < y1; j++)
        for (int i = x0; i < x1; i++) {
            float cover = 1;
            for (int k = 0; k < 3; k++) {
                float ex = p[(k + 1) % 3][0] - p[k][0], ey = p[(k + 1) % 3][1] - p[k][1], len = sqrtf(ex * ex + ey * ey) + 1e-6f;
                float d = (ex * (j + 0.5f - p[k][1]) - ey * (i + 0.5f - p[k][0])) / len * turn;
                float a = clamp01(d + 0.5f);
                if (a < cover) cover = a;
            }
            blend(&c.px[j * c.w + i], color, alpha * cover);
        }
}
void ui_shade(Canvas c, float left, float right, uint32_t color) {
    for (int i = 0; i < c.w; i++) {
        float a = left + (right - left) * clamp01(((float)i / c.w - 0.12f) * 1.7f);
        if (a <= 0.004f) continue;
        for (int j = 0; j < c.h; j++) blend(&c.px[j * c.w + i], color, a);
    }
}

/* таблица «код символа → глyph» для ASCII и кириллицы: линейный поиск по сотне глифов съедал почти весь кадр интерфейса */
#define GLYPH_FAST 0x460
static const Glyph *glyph(const Face *f, uint32_t code) {
    static struct { const Face *face; short at[GLYPH_FAST]; } cache[4];
    if (code < GLYPH_FAST) {
        int slot = 0;
        while (slot < 4 && cache[slot].face && cache[slot].face != f) slot++;
        if (slot < 4) {
            if (!cache[slot].face) {
                cache[slot].face = f;
                for (int k = 0; k < GLYPH_FAST; k++) cache[slot].at[k] = -1;
                for (int i = 0; i < f->count; i++)
                    if ((uint32_t)f->glyphs[i].code < GLYPH_FAST) cache[slot].at[f->glyphs[i].code] = (short)i;
            }
            int i = cache[slot].at[code];
            return i < 0 ? 0 : &f->glyphs[i];
        }
    }
    for (int i = 0; i < f->count; i++)
        if ((uint32_t)f->glyphs[i].code == code) return &f->glyphs[i];
    return 0;
}
static float measure(const Face *f, float size, const char *s) {
    float w = 0;
    while (*s) {
        const Glyph *g = glyph(f, font_next(&s));
        if (g) w += g->advance;
    }
    return w * size / f->cap;
}
/* отдельный символ: выборка из атласа с усреднением, чтобы мелкий текст не рябил */
static void draw_glyph(Canvas c, const Face *f, const Glyph *g, float x, float base, float k, uint32_t top, uint32_t bottom, float cap, float alpha) {
    if (!g->w) return;
    const unsigned char *bits = f->bits + g->offset;
    float gx = x + g->x * k, gy = base + g->y * k;
    BOUNDS(c, gx, gy, gx + g->w * k + 1, gy + g->h * k + 1)
    int taps = k < 0.3f ? 3 : k < 0.9f ? 2 : 1;
    float step = 1.0f / (k * taps);
    for (int j = y0; j < y1; j++) {
        uint32_t color = top == bottom ? top : mix_color(top, bottom, (j + 0.5f - (base - cap)) / cap);
        for (int i = x0; i < x1; i++) {
            float sum = 0;
            float u0 = (i + 0.5f - gx) / k - 0.5f, v0 = (j + 0.5f - gy) / k - 0.5f;
            for (int b = 0; b < taps; b++)
                for (int a = 0; a < taps; a++) {
                    float u = u0 + (a - (taps - 1) * 0.5f) * step, v = v0 + (b - (taps - 1) * 0.5f) * step;
                    int iu = (int)floorf(u), iv = (int)floorf(v);
                    float du = u - iu, dv = v - iv;
#define AT(p, q) ((p) >= 0 && (q) >= 0 && (p) < g->w && (q) < g->h ? (float)bits[(q) * g->w + (p)] : 0.0f)
                    sum += (AT(iu, iv) * (1 - du) + AT(iu + 1, iv) * du) * (1 - dv) + (AT(iu, iv + 1) * (1 - du) + AT(iu + 1, iv + 1) * du) * dv;
                }
            if (sum > 0) blend(&c.px[j * c.w + i], color, alpha * sum / (255.0f * taps * taps));
        }
    }
}
static float draw(Canvas c, const Face *f, float x, float y, float size, int align, uint32_t top, uint32_t bottom, float alpha, const char *s, float shadow) {
    float k = size / f->cap, w = measure(f, size, s);
    if (align == 1) x -= w / 2;
    else if (align == 2) x -= w;
    float base = y + size / 2;
    for (int pass = shadow > 0 ? 0 : 1; pass < 2; pass++) {
        const char *p = s;
        float pen = x;
        while (*p) {
            const Glyph *g = glyph(f, font_next(&p));
            if (!g) continue;
            if (pass == 0) draw_glyph(c, f, g, pen + size * 0.05f, base + size * 0.09f, k, 0x000000, 0x000000, size, alpha * shadow);
            else draw_glyph(c, f, g, pen, base, k, top, bottom, size, alpha);
            pen += g->advance * k;
        }
    }
    return w;
}
float ui_text(Canvas c, float x, float y, float size, int align, uint32_t color, float alpha, const char *s) {
    return draw(c, &font_body, x, y, size, align, color, color, alpha, s, 0.45f);
}
float ui_title(Canvas c, float x, float y, float size, int align, uint32_t top, uint32_t bottom, float alpha, const char *s) {
    return draw(c, &font_title, x, y, size, align, top, bottom, alpha, s, 0.55f);
}
float ui_width(float size, const char *s) { return measure(&font_body, size, s); }

void ui_image(Canvas c, float x, float y, float w, float h, float r, const uint16_t *img, int iw, int ih, float alpha) {
    BOUNDS(c, x, y, x + w, y + h)
    for (int j = y0; j < y1; j++)
        for (int i = x0; i < x1; i++) {
            float cover = clamp01(0.5f - rounded(i + 0.5f, j + 0.5f, x, y, w, h, r));
            if (cover <= 0) continue;
            float u = clamp01((i + 0.5f - x) / w) * (iw - 1), v = clamp01((j + 0.5f - y) / h) * (ih - 1);
            int iu = (int)u, iv = (int)v, ju = iu + 1 < iw ? iu + 1 : iu, jv = iv + 1 < ih ? iv + 1 : iv;
            float du = u - iu, dv = v - iv, col[3];
            uint16_t q[4] = {img[iv * iw + iu], img[iv * iw + ju], img[jv * iw + iu], img[jv * iw + ju]};
            float wq[4] = {(1 - du) * (1 - dv), du * (1 - dv), (1 - du) * dv, du * dv};
            col[0] = col[1] = col[2] = 0;
            for (int n = 0; n < 4; n++) {
                col[0] += ((q[n] >> 11) & 31) * 8.22f * wq[n];
                col[1] += ((q[n] >> 5) & 63) * 4.05f * wq[n];
                col[2] += (q[n] & 31) * 8.22f * wq[n];
            }
            blend(&c.px[j * c.w + i], (uint32_t)col[0] << 16 | (uint32_t)col[1] << 8 | (uint32_t)col[2], alpha * cover);
        }
}

void ui_sprite(Canvas c, float x, float y, float k, const uint32_t *img, int w, int h) {
    BOUNDS(c, x, y, x + w * k, y + h * k)
    for (int j = y0; j < y1; j++) {
        float v = (j + 0.5f - y) / k - 0.5f;
        int iv = (int)floorf(v);
        int tv = (int)((v - iv) * 256);
        for (int i = x0; i < x1; i++) {
            float u = (i + 0.5f - x) / k - 0.5f;
            int iu = (int)floorf(u);
            int tu = (int)((u - iu) * 256);
#define PIX(a, b) ((a) >= 0 && (b) >= 0 && (a) < w && (b) < h ? img[(b) * w + (a)] : 0u)
            uint32_t p[4] = {PIX(iu, iv), PIX(iu + 1, iv), PIX(iu, iv + 1), PIX(iu + 1, iv + 1)};
            if (!(p[0] | p[1] | p[2] | p[3])) continue;
            uint32_t s = 0;
            for (int sh = 0; sh < 32; sh += 8) {
                uint32_t top = ((p[0] >> sh & 255) * (256 - tu) + (p[1] >> sh & 255) * tu) >> 8;
                uint32_t low = ((p[2] >> sh & 255) * (256 - tu) + (p[3] >> sh & 255) * tu) >> 8;
                s |= ((top * (256 - tv) + low * tv) >> 8) << sh;
            }
            uint32_t d = c.px[j * c.w + i], keep = 255 - (s >> 24), out = 0;
            for (int sh = 0; sh < 32; sh += 8) {
                uint32_t sum = (s >> sh & 255) + ((d >> sh & 255) * keep + 127) / 255;
                out |= (sum > 255 ? 255 : sum) << sh;
            }
            c.px[j * c.w + i] = out;
        }
    }
}
