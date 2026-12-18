/* Рисует гранатомёт в руке (трассировка по функциям расстояния) и пишет gun.h.
   gcc -O3 -ffast-math make_gun.c -o /tmp/make_gun -lm && /tmp/make_gun */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
typedef struct { float x, y, z; } V;
static V v(float x, float y, float z) { return (V){x, y, z}; }
static V add(V a, V b) { return v(a.x + b.x, a.y + b.y, a.z + b.z); }
static V sub(V a, V b) { return v(a.x - b.x, a.y - b.y, a.z - b.z); }
static V mul(V a, float s) { return v(a.x * s, a.y * s, a.z * s); }
static float dot(V a, V b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static V norm(V a) { return mul(a, 1 / sqrtf(dot(a, a) + 1e-12f)); }
static V cross(V a, V b) { return v(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x); }

static V ORIGIN, RIGHT, UP, AXIS; /* оси оружия: z вдоль ствола */
static float box(V p, float cx, float cy, float cz, float hx, float hy, float hz, float r) {
    float qx = fabsf(p.x - cx) - hx + r, qy = fabsf(p.y - cy) - hy + r, qz = fabsf(p.z - cz) - hz + r;
    float ox = fmaxf(qx, 0), oy = fmaxf(qy, 0), oz = fmaxf(qz, 0);
    return sqrtf(ox * ox + oy * oy + oz * oz) + fminf(fmaxf(qx, fmaxf(qy, qz)), 0) - r;
}
static float cyl(V p, float cx, float cy, float z0, float z1, float r) {
    float a = hypotf(p.x - cx, p.y - cy) - r, b = fabsf(p.z - (z0 + z1) / 2) - (z1 - z0) / 2;
    return fminf(fmaxf(a, b), 0) + hypotf(fmaxf(a, 0), fmaxf(b, 0));
}
static float capsule(V p, V a, V b, float ra, float rb) {
    V pa = sub(p, a), ba = sub(b, a);
    float h = fminf(fmaxf(dot(pa, ba) / dot(ba, ba), 0), 1);
    V d = sub(pa, mul(ba, h));
    return sqrtf(dot(d, d)) - (ra + (rb - ra) * h);
}
enum { STEEL, DARK, OLIVE, ORANGE, GLOVE, SLEEVE, BRASS };
static float scene(V world, int *mat) {
    V q = sub(world, ORIGIN);
    V p = v(dot(q, RIGHT), dot(q, UP), dot(q, AXIS));
    float best = 1e9f;
#define PART(d, m) do { float d_ = (d); if (d_ < best) { best = d_; *mat = m; } } while (0)
    /* ствол с дульным срезом */
    float barrel = fmaxf(cyl(p, 0, 0.02f, 0.55f, 1.40f, 0.082f), -cyl(p, 0, 0.02f, 1.18f, 1.6f, 0.058f));
    PART(barrel, STEEL);
    PART(fmaxf(cyl(p, 0, 0.02f, 1.28f, 1.40f, 0.102f), -cyl(p, 0, 0.02f, 1.18f, 1.6f, 0.060f)), DARK);
    PART(fmaxf(cyl(p, 0, 0.02f, 1.22f, 1.26f, 0.096f), -cyl(p, 0, 0.02f, 1.1f, 1.6f, 0.07f)), ORANGE);
    /* барабан на шесть гранат */
    float drum = cyl(p, 0, -0.035f, 0.17f, 0.56f, 0.190f) - 0.008f;
    for (int i = 0; i < 6; i++) {
        float a = i * 1.0472f + 0.52f;
        drum = fmaxf(drum, -cyl(p, cosf(a) * 0.215f, -0.035f + sinf(a) * 0.215f, 0.22f, 0.52f, 0.062f));
    }
    PART(drum, OLIVE);
    for (int i = 0; i < 6; i++) { /* донца патронов */
        float a = i * 1.0472f;
        PART(cyl(p, cosf(a) * 0.112f, -0.035f + sinf(a) * 0.112f, 0.135f, 0.18f, 0.040f), BRASS);
    }
    PART(cyl(p, 0, -0.035f, 0.55f, 0.60f, 0.140f), DARK);
    /* рама, планка и прицел */
    PART(box(p, 0, 0.165f, 0.40f, 0.034f, 0.020f, 0.40f, 0.008f), DARK);
    for (int i = 0; i < 9; i++) PART(box(p, 0, 0.190f, 0.08f + i * 0.082f, 0.038f, 0.012f, 0.022f, 0.004f), DARK);
    PART(box(p, 0, 0.255f, 0.34f, 0.052f, 0.045f, 0.075f, 0.018f) , STEEL);
    PART(fmaxf(cyl(p, 0, 0.300f, 0.28f, 0.40f, 0.055f), -cyl(p, 0, 0.300f, 0.2f, 0.5f, 0.041f)), DARK);
    PART(box(p, 0, 0.125f, 1.20f, 0.012f, 0.040f, 0.022f, 0.004f), ORANGE);
    PART(box(p, 0, 0.05f, 0.05f, 0.075f, 0.12f, 0.11f, 0.035f), DARK);
    PART(box(p, 0, 0.05f, 0.05f, 0.079f, 0.018f, 0.09f, 0.006f), ORANGE);
    PART(box(p, 0, -0.235f, 0.04f, 0.050f, 0.20f, 0.070f, 0.03f), DARK);
    /* цевьё и передняя рукоять */
    PART(box(p, 0, -0.085f, 0.83f, 0.092f, 0.060f, 0.22f, 0.035f), OLIVE);
    for (int i = 0; i < 4; i++) PART(box(p, -0.094f, -0.085f, 0.70f + i * 0.085f, 0.008f, 0.030f, 0.022f, 0.004f), DARK);
    PART(capsule(p, v(0, -0.13f, 0.86f), v(-0.03f, -0.37f, 0.80f), 0.044f, 0.048f), DARK);
    /* рука в перчатке и рукав */
    PART(capsule(p, v(-0.085f, -0.24f, 0.86f), v(0.045f, -0.25f, 0.86f), 0.046f, 0.040f), GLOVE);
    PART(capsule(p, v(-0.085f, -0.305f, 0.835f), v(0.040f, -0.315f, 0.835f), 0.044f, 0.037f), GLOVE);
    PART(capsule(p, v(-0.090f, -0.175f, 0.87f), v(0.020f, -0.165f, 0.90f), 0.043f, 0.033f), GLOVE);
    PART(capsule(p, v(-0.105f, -0.28f, 0.83f), v(-0.20f, -0.40f, 0.62f), 0.085f, 0.095f), GLOVE);
    PART(capsule(p, v(-0.20f, -0.40f, 0.62f), v(-0.58f, -0.72f, 0.05f), 0.115f, 0.170f), SLEEVE);
    return best;
}
static V normal(V p) {
    int m;
    const float e = 0.0012f;
    V n = v(0, 0, 0);
    const V k[4] = {{1, -1, -1}, {-1, -1, 1}, {-1, 1, -1}, {1, 1, 1}};
    for (int i = 0; i < 4; i++) n = add(n, mul(k[i], scene(add(p, mul(k[i], e)), &m)));
    return norm(n);
}
static int trace(V d, float *out) {
    float t = 0.3f;
    int m = 0;
    for (int i = 0; i < 200 && t < 6; i++) {
        float h = scene(mul(d, t), &m);
        if (h < 0.0006f * t) {
            V p = mul(d, t), n = normal(p);
            const float base[7][3] = {{0.30f, 0.32f, 0.35f}, {0.11f, 0.12f, 0.14f}, {0.30f, 0.33f, 0.18f}, {0.95f, 0.45f, 0.06f},
                                      {0.20f, 0.15f, 0.11f}, {0.15f, 0.19f, 0.26f}, {0.72f, 0.55f, 0.22f}};
            float ao = 1, weight = 1;
            for (int k = 1; k <= 5; k++) {
                int mm;
                float dist = 0.022f * k, s = scene(add(p, mul(n, dist)), &mm);
                ao -= fmaxf(dist - s, 0) * weight * 3.2f;
                weight *= 0.75f;
            }
            ao = fminf(fmaxf(ao, 0.2f), 1);
            V sun = norm(v(-0.55f, 0.75f, -0.35f));
            float shadow = 1, s = 0.01f;
            for (int k = 0; k < 40 && s < 1.5f; k++) {
                int mm;
                float h2 = scene(add(p, mul(sun, s)), &mm);
                shadow = fminf(shadow, fmaxf(h2 * 14 / s, 0));
                s += fmaxf(h2, 0.008f);
            }
            float diff = fmaxf(dot(n, sun), 0) * shadow, sky = 0.5f + 0.5f * n.y;
            float rim = powf(1 - fmaxf(-dot(n, d), 0), 3);
            V half = norm(sub(sun, d));
            int metal = m == STEEL || m == DARK || m == BRASS;
            float spec = powf(fmaxf(dot(n, half), 0), metal ? 48 : 14) * (metal ? 0.9f : m == GLOVE || m == SLEEVE ? 0.06f : 0.3f) * shadow;
            float grain = 1 + 0.10f * sinf(p.x * 190) * sinf(p.y * 170) * sinf(p.z * 210) * (m == SLEEVE || m == GLOVE ? 2.2f : 0.8f);
            for (int k = 0; k < 3; k++) {
                const float light[3] = {1.55f, 1.32f, 1.05f}, ambient[3] = {0.42f, 0.55f, 0.82f};
                float c = base[m][k] * grain * (diff * light[k] + (0.25f + 0.55f * sky) * ambient[k] * ao) + spec * light[k]
                          + rim * 0.22f * ambient[k] * ao;
                c = c / (1 + c * 0.25f) * 1.15f;
                out[k] = powf(fminf(fmaxf(c, 0), 1), 0.82f);
            }
            return 1;
        }
        t += h * 0.85f;
    }
    return 0;
}

#define REF_H 720
int main(void) {
    /* казённик справа внизу, дуло смотрит чуть левее и ниже прицела */
    V rear = v(0.80f, -0.74f, 1.45f), muzzle = v(0.50f, -0.44f, 2.75f);
    ORIGIN = rear;
    AXIS = norm(sub(muzzle, rear));
    RIGHT = norm(cross(v(-0.06f, 1, 0), AXIS));
    UP = cross(AXIS, RIGHT);
    int x0 = -200, x1 = 640, y0 = 260, y1 = REF_H; /* x от середины экрана */
    int w = x1 - x0, h = y1 - y0;
    unsigned *img = calloc((size_t)w * h, 4);
    int lx = w, hx = 0, ly = h, hy = 0;
    for (int j = 0; j < h; j++)
        for (int i = 0; i < w; i++) {
            float sum[3] = {0, 0, 0}, cover = 0;
            for (int s = 0; s < 4; s++) {
                float px = x0 + i + 0.25f + 0.5f * (s & 1), py = y0 + j + 0.25f + 0.5f * (s >> 1);
                float ndx = px / (REF_H / 2.0f), ndy = 1 - py / (REF_H / 2.0f);
                V d = norm(v(ndx * 0.72f, ndy * 0.72f, 1));
                float c[3];
                if (trace(d, c)) { cover++; for (int k = 0; k < 3; k++) sum[k] += c[k]; }
            }
            if (!cover) continue;
            unsigned a = (unsigned)(cover * 63.75f), r = (unsigned)(sum[0] * 63.75f), g = (unsigned)(sum[1] * 63.75f), b = (unsigned)(sum[2] * 63.75f);
            img[j * w + i] = r | g << 8 | b << 16 | a << 24;
            if (i < lx) lx = i;
            if (i > hx) hx = i;
            if (j < ly) ly = j;
            if (j > hy) hy = j;
        }
    int cw = hx - lx + 1, ch = hy - ly + 1;
    FILE *f = fopen("gun.h", "w");
    fprintf(f, "/* сделано make_gun.c; координаты для экрана высотой 720, x от середины */\n#define GUN_W %d\n#define GUN_H %d\n#define GUN_X %d\n#define GUN_Y %d\n",
            cw, ch, x0 + lx, y0 + ly);
    fprintf(f, "static const uint32_t GUN[%d] = {\n", cw * ch);
    for (int j = 0; j < ch; j++) {
        for (int i = 0; i < cw; i++) fprintf(f, "%u,", img[(j + ly) * w + i + lx]);
        fputc('\n', f);
    }
    fprintf(f, "};\n");
    fclose(f);
    f = fopen("/tmp/gun.ppm", "wb");
    fprintf(f, "P6 %d %d 255\n", cw, ch);
    for (int j = 0; j < ch; j++)
        for (int i = 0; i < cw; i++) {
            unsigned p = img[(j + ly) * w + i + lx], a = p >> 24;
            for (int k = 0; k < 3; k++) fputc((int)(((p >> (8 * k)) & 255) + 150 * (255 - a) / 255), f);
        }
    fclose(f);
    printf("%dx%d в точке %d,%d\n", cw, ch, x0 + lx, y0 + ly);
    return 0;
}
