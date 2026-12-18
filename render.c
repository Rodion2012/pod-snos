/* Программный рендер с трассировкой лучей по воксельной сетке. */
#include "core.h"

typedef struct { float x, y, z; } V;
static inline V v3(float x, float y, float z) { return (V){x, y, z}; }
static inline V add(V a, V b) { return v3(a.x + b.x, a.y + b.y, a.z + b.z); }
static inline V sub(V a, V b) { return v3(a.x - b.x, a.y - b.y, a.z - b.z); }
static inline V mul(V a, V b) { return v3(a.x * b.x, a.y * b.y, a.z * b.z); }
static inline V sc(V a, float k) { return v3(a.x * k, a.y * k, a.z * k); }
static inline float dot(V a, V b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static inline V norm(V a) { return sc(a, 1.0f / sqrtf(dot(a, a))); }
static inline V lerp(V a, V b, float k) { return add(a, sc(sub(b, a), k)); }
static inline float maxf(float a, float b) { return a > b ? a : b; }
static inline float minf(float a, float b) { return a < b ? a : b; }
static inline float frac1(float v) { return v - floorf(v); }
static inline float ipow(float x, int n) {
    float r = 1;
    for (; n; n >>= 1, x *= x)
        if (n & 1) r *= x;
    return r;
}
static inline bool is_zero(V a) { return a.x == 0 && a.y == 0 && a.z == 0; }

uint32_t rgb(float r, float g, float b) {
    return 0xFF000000u | (uint32_t)clampf(b, 0, 255) << 16 | (uint32_t)clampf(g, 0, 255) << 8 | (uint32_t)clampf(r, 0, 255);
}

static const V SUN_COLOR = {1.18f, 1.00f, 0.76f}, SKY_LIGHT = {0.36f, 0.46f, 0.68f}, BOUNCE = {0.34f, 0.29f, 0.22f};
#define SUN_RADIUS 0.038f
static const uint8_t PATTERN[16] = {0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5};

static V g_sun; /* задаётся перед кадром, до запуска потоков */
static V sun_dir(void) { return g_sun; }

static V material(uint8_t m) {
    switch (m) {
    case EARTH: return v3(112, 128, 84);
    case BRICK: return v3(160, 88, 70);
    case CONCRETE: return v3(168, 166, 158);
    case WOOD: return v3(142, 110, 76);
    case METAL: return v3(98, 112, 128);
    case GLASS: return v3(132, 196, 218);
    case ROOF: return v3(86, 74, 82);
    case CHARGE: return v3(245, 40, 30);
    case GRASS: return v3(100, 130, 62);
    case ASPHALT: return v3(78, 80, 86);
    case MARK: return v3(212, 212, 204);
    case SIDEWALK: return v3(160, 156, 148);
    case PARQUET: return v3(162, 116, 74);
    case TILE: return v3(196, 192, 182);
    case CARPET: return v3(142, 58, 66);
    case SAND: return v3(204, 180, 128);
    case DIRT: return v3(132, 106, 80);
    case PLASTER: return v3(214, 206, 190);
    case PLASTER_Y: return v3(222, 190, 130);
    case PLASTER_B: return v3(122, 158, 178);
    case PLASTER_G: return v3(154, 178, 144);
    case DARKWOOD: return v3(98, 68, 48);
    case WHITE: return v3(224, 226, 230);
    case BLACK: return v3(36, 38, 44);
    case RED: return v3(176, 54, 48);
    case BLUE: return v3(54, 92, 164);
    case GREEN: return v3(64, 134, 84);
    case YELLOW: return v3(228, 180, 54);
    case LEAF: return v3(76, 128, 52);
    case TRUNK: return v3(104, 78, 54);
    case BOOKS: return v3(150, 100, 80);
    case GOODS: return v3(186, 150, 100);
    case WATER: return v3(44, 88, 110);
    case LAMP: return v3(255, 228, 170);
    case LAMPGLASS: return v3(235, 232, 210);
    case ROOFRED: return v3(156, 66, 52);
    case BURNING: return v3(255, 140, 30);
    case BARREL: return v3(186, 44, 36);
    default: return v3(255, 0, 255);
    }
}

void material_color(uint8_t m, float out[3]) {
    V c = material(m);
    out[0] = c.x; out[1] = c.y; out[2] = c.z;
}

void camera_basis(const Camera *c, float f[3], float r[3], float u[3]) {
    if (c->full) {
        memcpy(f, c->f, 12); memcpy(r, c->r, 12); memcpy(u, c->u, 12);
        return;
    }
    float sy = sinf(c->yaw), cy = cosf(c->yaw), sp = sinf(c->pitch), cp = cosf(c->pitch);
    f[0] = sy * cp; f[1] = sp; f[2] = cy * cp;
    r[0] = cy; r[1] = 0; r[2] = -sy;
    u[0] = -sy * sp; u[1] = cp; u[2] = -cy * sp;
    if (c->roll != 0) { /* крен вокруг взгляда: правая сторона идёт вверх при положительном */
        float s = sinf(c->roll), k = cosf(c->roll);
        for (int i = 0; i < 3; i++) {
            float a = r[i], b = u[i];
            r[i] = a * k + b * s;
            u[i] = b * k - a * s;
        }
    }
}

#define BX (SX / 8)
#define BZ (SZ / 8)
void make_blocks(const World *w, uint8_t *b) {
    memset(b, 0, BX * BZ * (SY / 8));
    int top = w->top < SY ? w->top : SY;
    for (int y = GROUND; y < top; y++)
        for (int z = 0; z < SZ; z++) {
            const uint8_t *row = &w->v[y * SX * SZ + z * SX], *wet = &w->water[y * SX * SZ + z * SX];
            for (int x = 0; x < SX; x++)
                if (row[x] != AIR || wet[x]) b[x / 8 + z / 8 * BX + y / 8 * BX * BZ] = 1;
        }
}

static inline int smallest(const float v[3]) {
    if (v[0] < v[1]) return v[0] < v[2] ? 0 : 2;
    return v[1] < v[2] ? 1 : 2;
}

Hit cast_ray(const World *w, const uint8_t *blocks, const float o[3], const float d[3], float max, bool through_glass) {
    const Hit none = {0};
    const int size[3] = {SX, SY, SZ};
    float t0 = 0;
    int entry = 1;
    for (int k = 0; k < 3; k++) {
        if (o[k] < 0 || o[k] >= (float)size[k]) {
            if (d[k] == 0) return none;
            float edge = d[k] > 0 ? 0 : (float)size[k];
            float t = (edge - o[k]) / d[k];
            if (t < 0) return none;
            if (t > t0) { t0 = t; entry = k; }
        }
    }
    int cell[3], step[3] = {0, 0, 0};
    float next[3] = {3e38f, 3e38f, 3e38f}, delta[3] = {3e38f, 3e38f, 3e38f};
    for (int k = 0; k < 3; k++) {
        float p = o[k] + d[k] * (t0 + 1e-3f);
        cell[k] = (int)floorf(p);
        if (cell[k] < 0 || cell[k] >= size[k]) return none;
        if (d[k] != 0) {
            step[k] = d[k] > 0 ? 1 : -1;
            delta[k] = fabsf(1.0f / d[k]);
            float edge = (float)cell[k] + (d[k] > 0 ? 1.0f : 0.0f);
            next[k] = (edge - o[k]) / d[k];
        }
    }
    const int stride[3] = {1, SX * SZ, SX};
    int i = IDX(cell[0], cell[1], cell[2]), axis = entry;
    float t = t0;
    for (;;) {
        uint8_t m = w->v[i];
        if (!m && blocks && !through_glass && w->water[i] >= 3) m = WATER; /* запасной рендер: вода плоским цветом */
        if (m != AIR && !(through_glass && m == GLASS)) return (Hit){true, t, {cell[0], cell[1], cell[2]}, axis, m, false, {0}, {0}};
        if (blocks && cell[1] >= GROUND && !blocks[(cell[0] >> 3) + (cell[2] >> 3) * BX + (cell[1] >> 3) * BX * BZ]) {
            /* пустой блок проходим одним прыжком */
            int left[3] = {0, 0, 0};
            float exit[3] = {3e38f, 3e38f, 3e38f};
            for (int k = 0; k < 3; k++) {
                if (step[k]) {
                    left[k] = step[k] > 0 ? 8 - (cell[k] & 7) : (cell[k] & 7) + 1;
                    if (k == 1 && step[1] < 0 && cell[1] < 8) left[1] = cell[1] - GROUND + 1;
                    exit[k] = next[k] + (float)(left[k] - 1) * delta[k];
                }
            }
            axis = smallest(exit);
            t = exit[axis];
            for (int k = 0; k < 3; k++) {
                int n = 0;
                if (k == axis) n = left[k];
                else if (step[k] && t >= next[k]) {
                    n = (int)((t - next[k]) / delta[k]) + 1;
                    if (n > left[k] - 1) n = left[k] - 1;
                }
                if (n > 0) {
                    cell[k] += step[k] * n;
                    next[k] += delta[k] * (float)n;
                    i += stride[k] * step[k] * n;
                }
            }
        } else {
            axis = smallest(next);
            t = next[axis];
            cell[axis] += step[axis];
            next[axis] += delta[axis];
            i += stride[axis] * step[axis];
        }
        if (t > max || cell[axis] < 0 || cell[axis] >= size[axis] || (step[1] > 0 && cell[1] >= w->top)) return none;
    }
}
static inline Hit castv(const World *w, const uint8_t *b, V o, V d, float max, bool through) {
    float oo[3] = {o.x, o.y, o.z}, dd[3] = {d.x, d.y, d.z};
    Hit h = cast_ray(w, b, oo, dd, max, through);
    BodyHit k = body_ray(w, oo, dd, h.ok ? h.t : max, through);
    if (k.ok) {
        h = (Hit){true, k.t, {k.cell[0], k.cell[1], k.cell[2]}, k.axis, k.mat, true, {0}, {0}};
        memcpy(h.n, k.n, sizeof h.n);
        memcpy(h.local, k.local, sizeof h.local);
    }
    return h;
}

static float hash3(int x, int y, int z) {
    uint32_t h = (uint32_t)x * 374761393u ^ (uint32_t)y * 668265263u ^ (uint32_t)z * 1274126177u;
    h = (h ^ (h >> 13)) * 1103515245u;
    return (float)((h ^ (h >> 16)) & 1023) / 1023.0f;
}
static float noise(float x, float y) {
    float ix = floorf(x), iy = floorf(y), fx = x - ix, fy = y - iy;
    float sx = fx * fx * (3 - 2 * fx), sy = fy * fy * (3 - 2 * fy);
    int a0 = (int)ix, b0 = (int)iy;
    float a = hash3(a0, b0, 7), b = hash3(a0 + 1, b0, 7), c = hash3(a0, b0 + 1, 7), d = hash3(a0 + 1, b0 + 1, 7);
    a += (b - a) * sx;
    c += (d - c) * sx;
    return a + (c - a) * sy;
}

static V sky(V d) {
    float up = maxf(d.y, 0);
    V c = lerp(v3(214, 222, 228), v3(74, 128, 204), sqrtf(up));
    float s = maxf(dot(d, sun_dir()), 0);
    float halo = ipow(s, 12) * 0.35f + ipow(s, 180) * 0.6f;
    c = lerp(c, v3(255, 232, 180), minf(halo, 1));
    if (s > 0.9993f) c = v3(255, 250, 225);
    if (d.y > 0.02f) {
        float u = d.x / (d.y + 0.12f), v = d.z / (d.y + 0.12f);
        float n = noise(u * 1.7f, v * 1.7f) * 0.6f + noise(u * 4.3f, v * 4.3f) * 0.28f + noise(u * 11, v * 11) * 0.12f;
        float cover = clampf((n - 0.52f) * 3.2f, 0, 1) * minf(d.y * 7, 1);
        c = lerp(c, lerp(v3(250, 247, 240), v3(190, 198, 214), clampf(n - 0.65f, 0, 0.35f) * 2.5f), cover * 0.9f);
    }
    if (d.y < 0.075f && d.y > -0.02f) {
        float a = atan2f(d.z, d.x);
        float h = 0.012f + noise(a * 14, 0) * 0.028f + noise(a * 60, 3) * 0.012f;
        if (d.y < h) c = lerp(v3(118, 144, 154), c, 0.2f);
    }
    return c;
}

static inline bool band(float v, float w) { return frac1(v) < w; }

static V texture(uint8_t mat, const float p[3], const int cell[3], int axis, float detail) {
    float a = axis == 0 ? p[2] : p[0], b = axis == 1 ? p[2] : p[1];
    V base = material(mat), c = base;
    float cube = hash3(cell[0], cell[1], cell[2]) - 0.5f;
    float grain = hash3((int)floorf(a * 7), (int)floorf(b * 7), axis) - 0.5f;
    float k = 1 + (cube * 0.10f + grain * 0.14f) * detail;
    switch (mat) {
    case EARTH: {
        float r = sqrtf((p[0] - 64) * (p[0] - 64) + (p[2] - 64) * (p[2] - 64));
        float n = noise(p[0] * 0.13f, p[2] * 0.13f);
        float soil = clampf((34 + n * 16 - r) * 0.16f, 0, 1);
        V grass = lerp(v3(86, 118, 56), v3(138, 142, 74), noise(p[0] * 0.31f, p[2] * 0.31f));
        V dirt = lerp(v3(150, 126, 98), v3(118, 102, 86), noise(p[0] * 0.7f, p[2] * 0.7f));
        c = lerp(grass, dirt, soil);
        float pebble = hash3((int)floorf(p[0] * 4), (int)floorf(p[2] * 4), 3) - 0.5f;
        k = 1 + pebble * 0.22f * detail;
        break;
    }
    case BRICK:
        if (axis != 1) {
            int row = (int)floorf(b * 2);
            float shifted = a + (float)(row & 1) * 0.5f;
            float tone = hash3((int)floorf(shifted), row, cell[0] ^ cell[2]) - 0.5f;
            k = 1 + (tone * 0.28f + grain * 0.10f) * detail;
            if (band(b * 2, 0.14f) || band(shifted, 0.07f)) c = lerp(base, v3(184, 172, 158), 0.6f * detail);
        }
        break;
    case CONCRETE:
        k += (noise(a * 1.3f, b * 1.3f) - 0.5f) * 0.22f;
        if (band(a / 4, 0.015f) || band(b / 4, 0.015f)) k *= 1 - 0.25f * detail;
        break;
    case WOOD: {
        int plank = (int)floorf(a * 2);
        k = 1 + ((hash3(plank, 5, 1) - 0.5f) * 0.3f + (noise(a * 9, b * 0.8f) - 0.5f) * 0.35f) * detail;
        if (band(a * 2, 0.08f)) k *= 1 - 0.4f * detail;
        break;
    }
    case METAL:
        k = 1 + grain * 0.06f * detail + (band(a * 2, 0.4f) ? 0.14f * detail : -0.04f * detail);
        c = lerp(base, v3(138, 84, 52), clampf((noise(a * 0.9f, b * 0.9f) - 0.58f) * 3, 0, 0.7f));
        break;
    case ROOF: {
        int row = (int)floorf(p[2] * 2);
        k = 1 + (hash3((int)floorf(p[0] * 1.5f + (float)(row & 1) * 0.5f), row, 9) - 0.5f) * 0.3f * detail;
        if (band(p[2] * 2, 0.16f)) k *= 1 - 0.35f * detail;
        break;
    }
    case CHARGE: k = band(b * 3, 0.3f) ? 0.45f : 1.0f; break;
    case GRASS: {
        c = lerp(v3(88, 122, 52), v3(142, 152, 80), noise(p[0] * 0.31f, p[2] * 0.31f));
        c = lerp(c, v3(70, 104, 50), clampf((noise(p[0] * 0.08f, p[2] * 0.08f) - 0.55f) * 3, 0, 1));
        float blade = hash3((int)floorf(p[0] * 5), (int)floorf(p[2] * 5), (int)floorf(p[1] * 5)) - 0.5f;
        k = 1 + blade * 0.34f * detail;
        break;
    }
    case ASPHALT: {
        float speck = hash3((int)floorf(a * 6), (int)floorf(b * 6), 11) - 0.5f;
        k = 1 + speck * 0.26f * detail + (noise(a * 0.21f, b * 0.21f) - 0.5f) * 0.22f;
        if (fabsf(noise(a * 0.33f, b * 0.33f) - 0.5f) < 0.012f) k *= 1 - 0.34f * detail;
        break;
    }
    case MARK: k = 1 - clampf((noise(a * 1.7f, b * 1.7f) - 0.55f) * 1.6f, 0, 0.45f) * detail; break;
    case SIDEWALK: {
        float tone_ = hash3((int)floorf(a / 3), (int)floorf(b / 3), 13) - 0.5f;
        k = 1 + (tone_ * 0.14f + grain * 0.12f) * detail;
        if (band(a / 3, 0.035f) || band(b / 3, 0.035f)) k *= 1 - 0.3f * detail;
        break;
    }
    case SAND: case DIRT: k = 1 + grain * 0.3f * detail + (noise(a * 0.6f, b * 0.6f) - 0.5f) * 0.25f; break;
    case PARQUET: {
        int row = (int)floorf(b * 1.5f);
        float shifted = a / 4 + (float)(row * 3 % 7) / 7;
        k = 1 + ((hash3((int)floorf(shifted), row, 17) - 0.5f) * 0.3f + (noise(a * 0.7f, b * 11) - 0.5f) * 0.2f) * detail;
        if (band(b * 1.5f, 0.06f) || band(shifted, 0.02f)) k *= 1 - 0.34f * detail;
        break;
    }
    case TILE:
        k = (((int)floorf(a / 2) + (int)floorf(b / 2)) & 1) ? 1.07f : 0.82f;
        if (band(a / 2, 0.04f) || band(b / 2, 0.04f)) k *= 1 - 0.25f * detail;
        break;
    case CARPET: case RED: case BLUE: case GREEN: case YELLOW:
        k = 1 + (hash3((int)floorf(a * 9), (int)floorf(b * 9), 19) - 0.5f) * 0.2f * detail;
        break;
    case PLASTER: case PLASTER_Y: case PLASTER_B: case PLASTER_G:
        k = 1 + (noise(a * 2.3f, b * 2.3f) - 0.5f) * 0.09f * detail + grain * 0.04f * detail;
        if (axis != 1 && p[1] < GROUND + 0.8f) k *= 0.62f;
        if (mat == PLASTER_B && axis != 1 && band(b * 2, 0.1f)) k *= 1 - 0.22f * detail; /* сайдинг */
        break;
    case DARKWOOD:
        k = 1 + (noise(a * 9, b * 0.9f) - 0.5f) * 0.4f * detail;
        if (band(b, 0.05f)) k *= 1 - 0.3f * detail;
        break;
    case BOOKS: case GOODS: {
        static const uint8_t pal[8][3] = {{170, 58, 48}, {52, 92, 150}, {62, 124, 80}, {214, 170, 62},
                                          {230, 222, 204}, {120, 70, 130}, {60, 140, 150}, {190, 112, 60}};
        if (axis == 1) { c = mat == BOOKS ? v3(206, 194, 168) : v3(176, 148, 104); break; }
        float per = mat == BOOKS ? 3.0f : 2.0f;
        int item = (int)floorf(a * per), shelf = (int)floorf(b);
        float h = hash3(item, shelf, cell[0] + cell[2]);
        const uint8_t *q = pal[(int)(h * 7.99f)];
        c = lerp(base, v3(q[0], q[1], q[2]), detail);
        float fa = frac1(a * per), fb = frac1(b);
        k = 1;
        if (detail > 0.3f) {
            if (fa < 0.1f) k = 0.45f;
            if (mat == BOOKS) {
                if (fb > 0.78f + h * 0.2f) k = 0.3f;
                else if (fb > 0.56f && fb < 0.66f) c = v3(222, 190, 112);
            } else {
                if (fb > 0.84f) k = 0.4f;
                else if (fb > 0.3f && fb < 0.58f && fa > 0.22f && fa < 0.86f) c = v3(238, 232, 214);
            }
        }
        break;
    }
    case LEAF: {
        float n = hash3((int)floorf(p[0] * 4), (int)floorf(p[1] * 4), (int)floorf(p[2] * 4)) - 0.5f;
        c = lerp(v3(60, 108, 46), v3(120, 156, 58), hash3(cell[0], cell[1], cell[2]));
        k = 1 + n * 0.62f * detail;
        break;
    }
    case TRUNK: k = 1 + (noise((a + p[0]) * 6, b * 1.3f) - 0.5f) * 0.6f * detail; break;
    case WATER: k = 1 + (noise(a * 1.7f, b * 1.7f) - 0.5f) * 0.25f; break;
    case ROOFRED: {
        int row = (int)floorf((p[1] + p[2]) * 2);
        k = 1 + (hash3((int)floorf((p[0]) * 1.4f + (float)(row & 1) * 0.5f), row, 9) - 0.5f) * 0.3f * detail;
        if (band((p[1] + p[2]) * 2, 0.16f)) k *= 1 - 0.3f * detail;
        break;
    }
    default: k = 1 + cube * 0.08f;
    }
    return sc(c, k);
}

static bool solid_near(const World *w, const int c[3]) {
    return c[1] < GROUND || get_voxel(w, c[0], c[1], c[2]) != AIR;
}
static float corner_occlusion(const World *w, const int cell[3], const int n[3], int axis, const float p[3]) {
    int ua = (axis + 1) % 3, va = (axis + 2) % 3;
    int front[3] = {cell[0] + n[0], cell[1] + n[1], cell[2] + n[2]};
#define SOLID(du, dv) ({ int c_[3] = {front[0], front[1], front[2]}; c_[ua] += (du); c_[va] += (dv); (int)solid_near(w, c_); })
    int s0 = SOLID(-1, 0), s1 = SOLID(1, 0), s2 = SOLID(0, -1), s3 = SOLID(0, 1);
#define CORNER(a, b, du, dv) (((a) & (b)) ? 0.0f : (float)(3 - (a) - (b) - SOLID(du, dv)) / 3.0f)
    float u = clampf(p[ua] - (float)cell[ua], 0, 1), v = clampf(p[va] - (float)cell[va], 0, 1);
    float low = CORNER(s0, s2, -1, -1) * (1 - u) + CORNER(s1, s2, 1, -1) * u;
    float high = CORNER(s0, s3, -1, 1) * (1 - u) + CORNER(s1, s3, 1, 1) * u;
    return low * (1 - v) + high * v;
}
typedef struct {
    V base, sun, albedo, pos, fallback, ray;
    float lit, t;
    uint32_t key;
    bool has_ray, glow;
} Pixel;
typedef struct { V color; float count; uint32_t key; } Light;

struct Frame {
    Pixel *pix;
    float *depth;
    Light *light, *old;
    uint32_t *copy;
    int size;
    bool has_cam;
    float exposure, *bloom;
    V cam_pos, cam_f, cam_r, cam_u;
    uint32_t number;
};
Frame *frame_new(void) { return calloc(1, sizeof(Frame)); }

static float sky_open(const World *w, V p) {
    int x = (int)floorf(p.x), y = (int)floorf(p.y), z = (int)floorf(p.z);
    for (int k = 1; k < 12; k++) {
        if (y + k >= w->top) break;
        if (get_voxel(w, x, y + k, z) != AIR) return 0.55f + 0.035f * (float)k;
    }
    return 1;
}

static V secondary(const World *w, const uint8_t *blocks, V o, V d, float max, bool mirror) {
    Hit h = castv(w, blocks, o, d, max, true);
    float t = h.t;
    int mat = h.mat, axis = h.axis;
    bool found = h.ok;
    if (!found) {
        t = ((float)GROUND - o.y) / d.y;
        if (d.y < -0.001f && t > 0 && t < max) { found = true; mat = w->ground; axis = 1; }
    }
    if (!found) {
        if (mirror) return sky(d);
        float up = clampf(d.y, 0, 1);
        return lerp(v3(150, 160, 175), v3(0.56f * 215, 0.72f * 215, 1.02f * 215), sqrtf(up));
    }
    if (mat == LAMP) return v3(255, 222, 165);
    float dd[3] = {d.x, d.y, d.z}, n[3] = {0, 0, 0};
    n[axis] = dd[axis] > 0 ? -1.0f : 1.0f;
    V nv = v3(n[0], n[1], n[2]);
    V p = add(add(o, sc(d, t)), sc(nv, 0.02f));
    V sd = sun_dir();
    float ndl = maxf(dot(nv, sd), 0);
    float sun = ndl > 0 && !castv(w, blocks, p, sd, 70, true).ok ? ndl : 0;
    V m = mat == EARTH ? v3(120, 122, 80) : material((uint8_t)mat);
    float amb = (mirror ? 0.6f : 0.22f) * sky_open(w, p);
    return mul(m, add(sc(SUN_COLOR, sun * (mirror ? 1.0f : 1.7f)), sc(SKY_LIGHT, amb)));
}

static V scatter(const float n[3], int axis, float a, float b) {
    float r = sqrtf(a), s = sinf(b * 6.2831853f), c = cosf(b * 6.2831853f), d[3] = {0, 0, 0};
    d[axis] = n[axis] * sqrtf(maxf(1 - a, 0));
    d[(axis + 1) % 3] = r * c;
    d[(axis + 2) % 3] = r * s;
    return v3(d[0], d[1], d[2]);
}

static Pixel first_pass(const World *w, const uint8_t *blocks, const V *lamps, const float *zones, int nlamps, V o, V d, int sample, bool rays, bool seeded, float sa, float sb) {
    Pixel out = {0};
    Hit h = castv(w, blocks, o, d, 400, false);
    /* сквозь стекло видно то, что за ним; поверх ложится отражение */
    float through = 0;
    V mirrored = {0};
    int frame_mat = 0;
    if (h.ok && h.mat == GLASS) {
        V gp = add(o, sc(d, h.t));
        float a = h.axis == 0 ? gp.z : gp.x;
        if (band(a / 4 + 0.015f, 0.03f) || (h.axis != 1 && band(gp.y / 4 + 0.015f, 0.03f))) frame_mat = WHITE;
        else {
            float n[3] = {0, 0, 0}, dd[3] = {d.x, d.y, d.z};
            n[h.axis] = dd[h.axis] > 0 ? -1.0f : 1.0f;
            V nv = v3(n[0], n[1], n[2]);
            V r = sub(d, sc(nv, 2 * dot(d, nv)));
            float e = 1 - fabsf(dot(d, nv));
            through = 0.09f + 0.7f * e * e * e;
            mirrored = secondary(w, blocks, add(gp, sc(nv, 0.02f)), r, 110, true);
            float glint = ipow(maxf(dot(r, sun_dir()), 0), 60) * 240;
            mirrored = add(mirrored, v3(glint, glint, glint * 0.85f));
            h = castv(w, blocks, o, d, 400, true);
        }
    }
    float t = h.t;
    int mat = h.mat, axis = h.axis, cell[3] = {h.cell[0], h.cell[1], h.cell[2]};
    if (!h.ok) {
        if (d.y < -0.001f) {
            t = ((float)GROUND - o.y) / d.y;
            cell[0] = (int)floorf(o.x + d.x * t); cell[1] = GROUND - 1; cell[2] = (int)floorf(o.z + d.z * t);
            mat = w->ground;
            axis = 1;
        } else {
            out.base = sky(d);
            if (through > 0) out.base = add(sc(out.base, 1 - through), sc(mirrored, through));
            out.t = 1e9f;
            return out;
        }
    }
    if (frame_mat) mat = frame_mat;
    V pv = add(o, sc(d, t));
    float p[3] = {pv.x, pv.y, pv.z}, dd[3] = {d.x, d.y, d.z};
    int side = dd[axis] > 0 ? -1 : 1, n[3] = {0, 0, 0};
    n[axis] = side;
    float nf[3] = {(float)n[0], (float)n[1], (float)n[2]};
    V nv = v3(nf[0], nf[1], nf[2]);
    bool body = h.ok && h.body;
    if (body) {
        memcpy(nf, h.n, sizeof nf);
        nv = v3(nf[0], nf[1], nf[2]);
    }
    float detail = clampf(1 - (t - 35) / 70, 0, 1);
    V albedo = texture((uint8_t)mat, body ? h.local : p, cell, axis, detail);
    V from = add(pv, sc(nv, 0.02f));
    float ao = body ? 0.85f : 0.42f + 0.58f * corner_occlusion(w, cell, n, axis, p);
    float open = sky_open(w, from);
    V ambient = lerp(BOUNCE, SKY_LIGHT, 0.5f + 0.5f * nf[1]);
    V base = {0}, diffuse = {0}, fallback = {0};
    if (rays) {
        diffuse = albedo;
        fallback = sc(ambient, ao * open);
    } else base = sc(mul(albedo, ambient), ao * open * 1.12f);
    if (seeded && rays) {
        out.ray = sc(secondary(w, blocks, from, scatter(nf, axis, sa, sb), 48, false), 1.0f / 255.0f);
        out.has_ray = true;
    }
    V sd = sun_dir(), sun = {0};
    float ndl = maxf(dot(nv, sd), 0), lit = 0;
    if (ndl > 0) {
        sun = sc(mul(albedo, SUN_COLOR), ndl * (0.75f + 0.25f * ao));
        float r = sqrtf(((float)sample + 0.5f) / 16.0f) * SUN_RADIUS;
        float a = (float)sample * 2.399963f, s = sinf(a), c = cosf(a);
        V ray = v3(sd.x + r * c * 0.6f, sd.y + r * s, sd.z - r * c * 0.8f);
        bool clear = t > 220 || from.y >= (float)w->top || !castv(w, blocks, from, ray, 110, true).ok;
        lit = clear ? 1 : 0;
    }
    /* свет ламп: два самых сильных, каждый с тенью */
    if (mat == BURNING) {
        float f = 0.6f + 0.4f * noise(p[0] * 2 + p[2] * 2, p[1] * 3 - (float)w->rng * 1e-9f);
        base = v3(380 * f, 150 * f, 30 * f);
        sun = v3(0, 0, 0);
        diffuse = v3(0, 0, 0);
        out.glow = true;
    } else if (mat == LAMP) {
        base = v3(300, 262, 188);
        sun = v3(0, 0, 0);
        diffuse = v3(0, 0, 0);
        out.glow = true;
    } else if (nlamps) {
        float best[2] = {0, 0};
        int pick[2] = {-1, -1};
        for (int i = 0; i < nlamps; i++) {
            const float *zone = &zones[i * 4];
            if (from.x < zone[0] || from.z < zone[1] || from.x > zone[2] || from.z > zone[3]) continue;
            V v = sub(lamps[i], from);
            float d2 = dot(v, v);
            if (d2 > 900) continue;
            float facing = dot(nv, v) / sqrtf(d2 + 0.01f);
            if (facing <= 0) continue;
            float power = (0.25f + 0.75f * facing) * 1.25f / (1 + d2 / 60) * (1 - d2 / 900);
            if (power > best[0]) { best[1] = best[0]; pick[1] = pick[0]; best[0] = power; pick[0] = i; }
            else if (power > best[1]) { best[1] = power; pick[1] = i; }
        }
        for (int k = 0; k < 2; k++) {
            if (pick[k] < 0 || best[k] < 0.02f) continue;
            V v = sub(lamps[pick[k]], from);
            float dist = sqrtf(dot(v, v));
            Hit hit = castv(w, blocks, from, sc(v, 1 / dist), dist, true);
            if (hit.ok && hit.mat != LAMP && hit.t < dist - 0.7f) continue;
            base = add(base, sc(mul(albedo, v3(1.2f, 0.93f, 0.62f)), best[k] * (0.6f + 0.4f * ao)));
        }
    }
    float wet = 0;
    if (axis == 1 && (mat == EARTH || mat == ASPHALT)) {
        float puddle = noise(p[0] * 0.16f + 31, p[2] * 0.16f + 7);
        float soil = 1;
        if (mat == EARTH) {
            float r = sqrtf((p[0] - 64) * (p[0] - 64) + (p[2] - 64) * (p[2] - 64));
            soil = clampf((31 - r) * 0.2f, 0, 1);
        }
        wet = clampf((puddle - 0.63f) * 7 + (noise(p[0] * 1.1f, p[2] * 1.1f) - 0.5f) * 0.35f, 0, 1) * soil;
    }
    bool shiny = mat == METAL || mat == WATER || ((mat == TILE || mat == BLACK || mat == PARQUET) && t < 60);
    if (rays && (wet > 0 || (shiny && t < 90))) {
        V nn = nv;
        if (mat == WATER) nn = norm(add(nv, v3((noise(p[0] * 2.1f, p[2] * 2.1f) - 0.5f) * 0.16f, 0, (noise(p[2] * 2.1f, p[0] * 2.1f) - 0.5f) * 0.16f)));
        V r = sub(d, sc(nn, 2 * dot(d, nn)));
        V seen = secondary(w, blocks, from, r, 110, true);
        float e = 1 - fabsf(dot(d, nv)), edge = e * e * e;
        float mirror = mat == METAL ? 0.14f + 0.4f * edge
                     : mat == WATER ? 0.28f + 0.65f * edge
                     : mat == TILE ? 0.05f + 0.3f * edge
                     : mat == BLACK ? 0.1f + 0.4f * edge
                     : mat == PARQUET ? 0.02f + 0.22f * edge
                     : clampf((wet - 0.35f) * 2.5f, 0, 1) * (0.22f + 0.6f * edge);
        float dim = (1 - mirror) * (1 - 0.45f * wet);
        diffuse = sc(diffuse, dim);
        sun = sc(sun, dim);
        base = add(sc(base, dim), sc(seen, mirror));
    }
    if (through > 0) {
        V tint = v3(0.88f * (1 - through), 0.95f * (1 - through), 1.0f * (1 - through));
        diffuse = mul(diffuse, tint);
        sun = mul(sun, tint);
        base = add(mul(base, tint), sc(mirrored, through));
    }
    int plane = cell[axis] + (side > 0);
    out.base = base; out.sun = sun; out.lit = lit; out.albedo = diffuse; out.pos = from; out.fallback = fallback; out.t = t;
    out.key = 1 + (uint32_t)axis * 2 + (side > 0) + (uint32_t)(plane + 4096) * 8;
    if (body) out.key = 0x40000000u + (uint32_t)(cell[0] + cell[1] * 32 + cell[2] * 1024) * 8 + (uint32_t)axis;
    return out;
}

static float soft_lit(const Pixel *pix, int w, int h, int x, int y) {
    uint32_t key = pix[y * w + x].key;
    float sum = 0, n = 0;
    for (int yy = y > 2 ? y - 2 : 0; yy < y + 2 && yy < h; yy++)
        for (int xx = x > 2 ? x - 2 : 0; xx < x + 2 && xx < w; xx++) {
            const Pixel *q = &pix[yy * w + xx];
            if (q->key == key) { sum += q->lit; n += 1; }
        }
    return n > 0 ? sum / n : pix[y * w + x].lit;
}
static V gather(const Light *light, int w, int h, int x, int y, uint32_t key, V fallback) {
    V sum = {0};
    float total = 0;
    for (int yy = y > 2 ? y - 2 : 0; yy < y + 3 && yy < h; yy++)
        for (int xx = x > 2 ? x - 2 : 0; xx < x + 3 && xx < w; xx++) {
            const Light *q = &light[yy * w + xx];
            if (q->key == key && q->count > 0) { sum = add(sum, sc(q->color, q->count)); total += q->count; }
        }
    if (total == 0) return fallback;
    return lerp(fallback, sc(sum, 1 / total), minf(total / 40, 1));
}
static float tone(float v) {
    float x = maxf(v / 255.0f, 0);
    if (x > 0.8f) x = 0.8f + 0.2f * (1 - expf(-(x - 0.8f) * 5));
    float s = x * x * (3 - 2 * x);
    return (x + (s - x) * 0.18f) * 255.0f;
}

/* всё, что нужно потокам на время кадра */
typedef struct {
    const World *world;
    const Camera *cam;
    Frame *fr;
    uint8_t blocks[BX * BZ * (SY / 8)];
    uint32_t *buf;
    int w, h, pass, next_row;
    bool rays;
    V lamps[MAX_LAMPS];
    float zones[MAX_LAMPS * 4];
    int nlamps;
    float exposure;
    V f, r, u;
    float aspect;
} Job;

static float g_fov = FOV; /* тангенс половины обзора текущего кадра */
static void set_fov(const Camera *c) { g_fov = c->fov > 0 ? c->fov : FOV; }
static V pixel_ray(const Job *j, int x, int y) {
    float sx = (((float)x + 0.5f) / (float)j->w * 2 - 1) * g_fov * j->aspect;
    float sy = (1 - ((float)y + 0.5f) / (float)j->h * 2) * g_fov;
    return norm(add(add(j->f, sc(j->r, sx)), sc(j->u, sy)));
}

static void do_row(Job *j, int y) {
    int w = j->w, h = j->h;
    Frame *fr = j->fr;
    const World *world = j->world;
    V cam = v3(j->cam->pos[0], j->cam->pos[1], j->cam->pos[2]);
    for (int x = 0; x < w; x++) {
        int i = y * w + x;
        if (j->pass == 0) {
            const int turns[4][2] = {{0, 0}, {1, 1}, {1, 0}, {0, 1}};
            const int *turn = turns[fr->number % 4];
            bool seeded = (x & 1) == turn[0] && (y & 1) == turn[1];
            float a = 0, b = 0;
            if (seeded) {
                int n = (int)(fr->number / 4);
                a = hash3(x, y, n);
                b = hash3(y + 917, x, n + 53);
            }
            fr->pix[i] = first_pass(world, j->blocks, j->lamps, j->zones, j->nlamps, cam, pixel_ray(j, x, y), PATTERN[(x & 3) + (y & 3) * 4], j->rays, seeded, a, b);
        } else if (j->pass == 1) {
            const Pixel *px = &fr->pix[i];
            Light light = {{0, 0, 0}, 0, px->key};
            if (px->key) {
                if (fr->has_cam) {
                    V v = sub(px->pos, fr->cam_pos);
                    float z = dot(v, fr->cam_f);
                    if (z > 0.1f) {
                        float sx = (dot(v, fr->cam_r) / z / (g_fov * j->aspect) + 1) * 0.5f * (float)w;
                        float sy = (1 - dot(v, fr->cam_u) / z / g_fov) * 0.5f * (float)h;
                        if (sx >= 0 && sy >= 0 && (int)sx < w && (int)sy < h) {
                            const Light *was = &fr->old[(int)sy * w + (int)sx];
                            if (was->key == px->key) light = *was;
                        }
                    }
                }
                if (px->has_ray) {
                    light.count = minf(light.count + 1, 24);
                    light.color = lerp(light.color, px->ray, 1 / light.count);
                }
            }
            fr->light[i] = light;
        } else {
            const Pixel *px = &fr->pix[i];
            V c = px->base;
            float vx = (float)x / (float)w - 0.5f, vy = (float)y / (float)h - 0.5f;
            float vignette = 1 - 0.42f * (vx * vx + vy * vy);
            if (!px->key) { j->buf[i] = rgb(c.x * vignette, c.y * vignette, c.z * vignette); continue; }
            if (j->rays && !is_zero(px->albedo)) {
                V got = gather(fr->light, w, h, x, y, px->key, px->fallback);
                c = add(c, mul(px->albedo, add(sc(got, 1.05f), v3(0.05f, 0.05f, 0.05f))));
            }
            if (!is_zero(px->sun)) c = add(c, sc(px->sun, soft_lit(fr->pix, w, h, x, y)));
            for (int f = 0; f < world->nflash; f++) {
                const Flash *fl = &world->flash[f];
                V v = sub(px->pos, v3(fl->pos[0], fl->pos[1], fl->pos[2]));
                float dist = maxf(sqrtf(dot(v, v)), 0.01f);
                V toward = sc(v, -1 / dist);
                if (j->rays && dist < 60) {
                    Hit hit = castv(world, j->blocks, px->pos, toward, dist - 1, true);
                    if (hit.ok && hit.t < dist - 1) continue;
                }
                float power = fl->life * fl->life * 14 / (1 + dot(v, v) / 30);
                c = add(c, sc(v3(70, 40, 14), power));
            }
            float fog = 1 - expf(-maxf(px->t - 45, 0) / 260);
            c = lerp(c, v3(146, 168, 176), minf(fog, 0.8f));
            float e = j->exposure;
            j->buf[i] = rgb(tone(c.x * e) * vignette, tone(c.y * e) * vignette, tone(c.z * e) * vignette);
        }
    }
}
static void *worker(void *arg) {
    Job *j = arg;
    for (;;) {
        int y = __atomic_fetch_add(&j->next_row, 4, __ATOMIC_RELAXED);
        if (y >= j->h) return 0;
        for (int k = y; k < y + 4 && k < j->h; k++) do_row(j, k);
    }
}
static void run_pass(Job *j, int pass, int threads) {
    j->pass = pass;
    j->next_row = 0;
    pthread_t t[8];
    int n = 0;
    for (int i = 1; i < threads && i < 8; i++)
        if (!pthread_create(&t[n], 0, worker, j)) n++;
    worker(j);
    for (int i = 0; i < n; i++) pthread_join(t[i], 0);
}

static void smooth_edges(uint32_t *buf, const Pixel *pix, uint32_t *copy, int w, int h) {
    memcpy(copy, buf, (size_t)w * h * 4);
    for (int y = 1; y < h - 1; y++)
        for (int x = 1; x < w - 1; x++) {
            int i = y * w + x;
            uint32_t k = pix[i].key;
            if (pix[i - 1].key == k && pix[i + 1].key == k && pix[i - w].key == k && pix[i + w].key == k) continue;
            uint32_t around[4] = {copy[i - 1], copy[i + 1], copy[i - w], copy[i + w]}, out = 0xFF000000u;
            for (int sh = 0; sh < 24; sh += 8) {
                uint32_t sum = 0;
                for (int n = 0; n < 4; n++) sum += around[n] >> sh & 255;
                out |= ((sum + (copy[i] >> sh & 255) * 4) / 8) << sh;
            }
            buf[i] = out;
        }
}

/* мягкое свечение вокруг ламп */
static void bloom(uint32_t *buf, const Pixel *pix, float *b, int w, int h) {
    int bw = w / 4, bh = h / 4, any = 0;
    float *a = b, *t = b + bw * bh;
    for (int y = 0; y < bh; y++)
        for (int x = 0; x < bw; x++) {
            int n = 0;
            for (int k = 0; k < 16; k++) n += pix[(y * 4 + k / 4) * w + x * 4 + k % 4].glow;
            a[y * bw + x] = (float)n / 16;
            any += n;
        }
    if (!any) return;
    for (int pass = 0; pass < 2; pass++)
        for (int dir = 0; dir < 2; dir++) {
            for (int y = 0; y < bh; y++)
                for (int x = 0; x < bw; x++) {
                    float sum = 0;
                    for (int k = -3; k <= 3; k++) {
                        int xx = dir ? x : x + k, yy = dir ? y + k : y;
                        if (xx >= 0 && yy >= 0 && xx < bw && yy < bh) sum += a[yy * bw + xx];
                    }
                    t[y * bw + x] = sum / 7;
                }
            memcpy(a, t, (size_t)bw * bh * sizeof *a);
        }
    for (int y = 0; y < h; y++)
        for (int x = 0; x < w; x++) {
            float fx = clampf(((float)x - 1.5f) / 4, 0, (float)bw - 1.001f), fy = clampf(((float)y - 1.5f) / 4, 0, (float)bh - 1.001f);
            int ix = (int)fx, iy = (int)fy;
            float dx = fx - ix, dy = fy - iy;
            float v = (a[iy * bw + ix] * (1 - dx) + a[iy * bw + ix + 1] * dx) * (1 - dy)
                    + (a[(iy + 1) * bw + ix] * (1 - dx) + a[(iy + 1) * bw + ix + 1] * dx) * dy;
            if (v < 0.004f) continue;
            uint32_t p = buf[y * w + x];
            buf[y * w + x] = rgb((float)(p & 255) + v * 420, (float)(p >> 8 & 255) + v * 310, (float)(p >> 16 & 255) + v * 160);
        }
}

void render_point(const Camera *cam, int w, int h, uint32_t *buf, const Frame *fr, const float p[3], float size, const float c[3]) {
    set_fov(cam);
    float f[3], r[3], u[3];
    camera_basis(cam, f, r, u);
    V d = v3(p[0] - cam->pos[0], p[1] - cam->pos[1], p[2] - cam->pos[2]);
    float z = dot(v3(f[0], f[1], f[2]), d);
    if (z < 1) return;
    float scale = (float)h / (2 * g_fov * z);
    float sx = (float)w / 2 + dot(v3(r[0], r[1], r[2]), d) * scale;
    float sy = (float)h / 2 - dot(v3(u[0], u[1], u[2]), d) * scale;
    float half = clampf(size * scale / 2, 0.6f, 14);
    float dist = sqrtf(dot(d, d));
    uint32_t col = rgb(c[0] * 0.9f, c[1] * 0.9f, c[2] * 0.9f);
    int y0 = (int)(sy - half), y1 = (int)(sy + half), x0 = (int)(sx - half), x1 = (int)(sx + half);
    for (int y = y0 > 0 ? y0 : 0; y < y1 && y < h; y++)
        for (int x = x0 > 0 ? x0 : 0; x < x1 && x < w; x++)
            if (dist < fr->depth[y * w + x]) buf[y * w + x] = col;
}

static void draw_smoke(const World *world, const Camera *cam, int w, int h, uint32_t *buf, const float *depth) {
    set_fov(cam);
    float f[3], r[3], u[3];
    camera_basis(cam, f, r, u);
    struct { float z, x, y; const Puff *s; } list[MAX_SMOKE], tmp;
    int n = 0;
    for (int i = 0; i < world->nsmoke; i++) {
        const Puff *s = &world->smoke[i];
        V d = v3(s->pos[0] - cam->pos[0], s->pos[1] - cam->pos[1], s->pos[2] - cam->pos[2]);
        float z = dot(d, v3(f[0], f[1], f[2]));
        if (z <= 2) continue;
        tmp.z = z; tmp.x = dot(d, v3(r[0], r[1], r[2])); tmp.y = dot(d, v3(u[0], u[1], u[2])); tmp.s = s;
        int k = n++;
        while (k > 0 && list[k - 1].z < z) { list[k] = list[k - 1]; k--; }
        list[k] = tmp;
    }
    for (int q = 0; q < n; q++) {
        const Puff *s = list[q].s;
        float z = list[q].z, scale = (float)h / (2 * g_fov * z);
        float cx = (float)w / 2 + list[q].x * scale, cy = (float)h / 2 - list[q].y * scale;
        float rad = minf(s->radius * scale, (float)h * 0.3f);
        float age = clampf(s->life / s->max, 0, 1);
        V color = s->fire ? lerp(v3(90, 70, 66), v3(255, 190, 70), age * age) : v3(172, 158, 142);
        float strength = minf(age, 0.75f) * (s->fire ? 1.0f : 0.7f);
        int y0 = (int)(cy - rad), y1 = (int)(cy + rad) + 1, x0 = (int)(cx - rad), x1 = (int)(cx + rad) + 1;
        for (int y = y0 > 0 ? y0 : 0; y < y1 && y < h; y++)
            for (int x = x0 > 0 ? x0 : 0; x < x1 && x < w; x++) {
                float dx = ((float)x - cx) / rad, dy = ((float)y - cy) / rad, qq = 1 - dx * dx - dy * dy;
                int i = y * w + x;
                if (qq <= 0 || depth[i] < z - s->radius) continue;
                uint32_t a = (uint32_t)(qq * strength * 256);
                float shade = 1 - (dx + dy) * 0.14f;
                uint32_t col = rgb(color.x * shade, color.y * shade, color.z * shade), old = buf[i], out = 0xFF000000u;
                for (int sh = 0; sh < 24; sh += 8)
                    out |= (((old >> sh & 255) * (256 - a) + (col >> sh & 255) * a) >> 8) << sh;
                buf[i] = out;
            }
    }
}

void render(const World *world, const Camera *cam, int w, int h, uint32_t *buf, Frame *fr, int threads, bool rays) {
    int size = w * h;
    if (fr->size != size) {
        fr->pix = realloc(fr->pix, size * sizeof *fr->pix);
        fr->depth = realloc(fr->depth, size * sizeof *fr->depth);
        fr->light = realloc(fr->light, size * sizeof *fr->light);
        fr->old = realloc(fr->old, size * sizeof *fr->old);
        fr->copy = realloc(fr->copy, size * 4);
        fr->bloom = realloc(fr->bloom, size / 8 * sizeof(float) + 64);
        memset(fr->light, 0, size * sizeof *fr->light);
        memset(fr->old, 0, size * sizeof *fr->old);
        fr->size = size;
        fr->has_cam = false;
    }
    if (!rays) fr->has_cam = false;
    fr->number++;
    static float last_fov;
    float want_fov = cam->fov > 0 ? cam->fov : FOV;
    if (want_fov != last_fov) fr->has_cam = false; /* обзор сменился: прошлый кадр не подходит */
    last_fov = want_fov;
    set_fov(cam);
    static Job j;
    float f[3], r[3], u[3];
    camera_basis(cam, f, r, u);
    j.world = world; j.cam = cam; j.fr = fr; j.buf = buf; j.w = w; j.h = h; j.rays = rays;
    j.f = v3(f[0], f[1], f[2]); j.r = v3(r[0], r[1], r[2]); j.u = v3(u[0], u[1], u[2]);
    j.aspect = (float)w / (float)h;
    g_sun = norm(v3(world->sun[0], world->sun[1], world->sun[2]));
    j.nlamps = 0;
    for (int i = 0; i < world->nlamps; i++) {
        const int *l = world->lamp[i];
        if (get_voxel(world, l[0], l[1], l[2]) != LAMP) continue;
        float *zone = &j.zones[j.nlamps * 4];
        zone[0] = zone[1] = -1e6f;
        zone[2] = zone[3] = 1e6f;
        for (int r = 0; r < world->nregions; r++) {
            const Region *g = &world->region[r];
            if (l[0] >= g->x0 && l[0] <= g->x1 && l[2] >= g->z0 && l[2] <= g->z1) {
                zone[0] = (float)g->x0; zone[1] = (float)g->z0; zone[2] = (float)g->x1 + 1; zone[3] = (float)g->z1 + 1;
                break;
            }
        }
        j.lamps[j.nlamps++] = v3(l[0] + 0.5f, l[1] + 0.5f, l[2] + 0.5f);
    }
    /* в помещении «глаз» привыкает и картинка светлеет */
    float target = 1.12f;
    for (int k = 1; k < 24; k++)
        if (get_voxel(world, (int)cam->pos[0], (int)cam->pos[1] + k, (int)cam->pos[2]) != AIR) { target = 1.22f; break; }
    fr->exposure = fr->exposure > 0 ? fr->exposure + (target - fr->exposure) * 0.12f : target;
    j.exposure = fr->exposure;
    make_blocks(world, j.blocks);
    run_pass(&j, 0, threads);
    if (rays) {
        run_pass(&j, 1, threads);
        fr->has_cam = true;
        fr->cam_pos = v3(cam->pos[0], cam->pos[1], cam->pos[2]);
        fr->cam_f = j.f; fr->cam_r = j.r; fr->cam_u = j.u;
    }
    run_pass(&j, 2, threads);
    for (int i = 0; i < size; i++) fr->depth[i] = fr->pix[i].t;
    smooth_edges(buf, fr->pix, fr->copy, w, h);
    bloom(buf, fr->pix, fr->bloom, w, h);
    Light *t = fr->light; fr->light = fr->old; fr->old = t;
    V sd = sun_dir();
    for (int i = 0; i < world->ndebris; i++) {
        const Debris *d = &world->debris[i];
        Hit hit = castv(world, j.blocks, v3(d->pos[0], d->pos[1], d->pos[2]), sd, 40, true);
        float k = hit.ok && hit.t > 0.6f ? 0.55f : 1.05f;
        V m = sc(material(d->mat), k);
        float c[3] = {m.x, m.y, m.z};
        render_point(cam, w, h, buf, fr, d->pos, 0.55f, c);
    }
    draw_smoke(world, cam, w, h, buf, fr->depth);
}
