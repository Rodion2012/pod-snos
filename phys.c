/* Твёрдые тела из кубиков: вращение, столкновения, раскалывание. */
#include "core.h"

#define GRAVITY 32.0f
#define STEP (1.0f / 120.0f)
#define RADIUS 0.45f /* каждая точка тела — маленький шар */
#define MAX_POINTS 140
#define MAX_CONTACTS 2600
#define ITERATIONS 8

typedef struct { int16_t x, y, z; uint8_t m; } Cell;
typedef struct { float O[3], R[9], q[4], pos[3], vel[3], ang[3]; int gen; } Parent;

static inline float dot3(const float *a, const float *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
static inline void cross3(const float *a, const float *b, float *o) {
    float x = a[1] * b[2] - a[2] * b[1], y = a[2] * b[0] - a[0] * b[2], z = a[0] * b[1] - a[1] * b[0];
    o[0] = x; o[1] = y; o[2] = z;
}
static inline void mv(const float *m, const float *v, float *o) {
    float x = m[0] * v[0] + m[1] * v[1] + m[2] * v[2], y = m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
          z = m[6] * v[0] + m[7] * v[1] + m[8] * v[2];
    o[0] = x; o[1] = y; o[2] = z;
}
static inline void mtv(const float *m, const float *v, float *o) {
    float x = m[0] * v[0] + m[3] * v[1] + m[6] * v[2], y = m[1] * v[0] + m[4] * v[1] + m[7] * v[2],
          z = m[2] * v[0] + m[5] * v[1] + m[8] * v[2];
    o[0] = x; o[1] = y; o[2] = z;
}
static void quat_matrix(const float *q, float *m) {
    float x = q[0], y = q[1], z = q[2], w = q[3];
    m[0] = 1 - 2 * (y * y + z * z); m[1] = 2 * (x * y - z * w); m[2] = 2 * (x * z + y * w);
    m[3] = 2 * (x * y + z * w); m[4] = 1 - 2 * (x * x + z * z); m[5] = 2 * (y * z - x * w);
    m[6] = 2 * (x * z - y * w); m[7] = 2 * (y * z + x * w); m[8] = 1 - 2 * (x * x + y * y);
}

static float density(uint8_t m) {
    switch (m) {
    case METAL: return 3.0f;
    case CONCRETE: return 2.4f;
    case BRICK: case TILE: case SIDEWALK: return 2.0f;
    case GLASS: return 1.4f;
    case WOOD: case DARKWOOD: case PARQUET: case TRUNK: return 0.8f;
    case LEAF: case CARPET: return 0.25f;
    default: return 1.0f;
    }
}
/* с какой скорости удара материал трескается */
static float toughness(uint8_t m) {
    switch (m) {
    case GLASS: case LAMP: case LAMPGLASS: return 6;
    case BRICK: case TILE: return 14;
    case CONCRETE: return 18;
    case WOOD: case DARKWOOD: case TRUNK: return 22;
    case METAL: return 42;
    default: return 16;
    }
}

void emit(World *w, int kind, const float pos[3], float power, uint8_t mat) {
    if (w->nevent >= MAX_EVENTS) return;
    Event *e = &w->event[w->nevent++];
    e->kind = (uint8_t)kind;
    e->mat = mat;
    e->power = power;
    memcpy(e->pos, pos, 12);
}

static void free_body(World *w, Body *b) {
    free(b->vox);
    free(b->pts);
    b->vox = 0;
    b->pts = 0;
    b->used = false;
}
void phys_reset(World *w) {
    for (int i = 0; i < MAX_BODIES; i++)
        if (w->body[i].used) free_body(w, &w->body[i]);
}

static void update_pose(Body *b) {
    quat_matrix(b->q, b->rot);
    /* обратный тензор инерции в мире: R I⁻¹ Rᵀ */
    float t[9];
    for (int r = 0; r < 3; r++)
        for (int c = 0; c < 3; c++)
            t[r * 3 + c] = b->rot[r * 3] * b->inv_local[c] + b->rot[r * 3 + 1] * b->inv_local[3 + c] + b->rot[r * 3 + 2] * b->inv_local[6 + c];
    for (int r = 0; r < 3; r++)
        for (int c = 0; c < 3; c++)
            b->inv_world[r * 3 + c] = t[r * 3] * b->rot[c * 3] + t[r * 3 + 1] * b->rot[c * 3 + 1] + t[r * 3 + 2] * b->rot[c * 3 + 2];
    float half[3] = {b->w * 0.5f, b->h * 0.5f, b->d * 0.5f}, mid[3], c[3];
    for (int k = 0; k < 3; k++) mid[k] = half[k] - b->com[k];
    mv(b->rot, mid, c);
    for (int k = 0; k < 3; k++) {
        float e = fabsf(b->rot[k * 3]) * half[0] + fabsf(b->rot[k * 3 + 1]) * half[1] + fabsf(b->rot[k * 3 + 2]) * half[2];
        b->lo[k] = b->pos[k] + c[k] - e;
        b->hi[k] = b->pos[k] + c[k] + e;
    }
}

static inline uint8_t body_voxel(const Body *b, int x, int y, int z) {
    if (x < 0 || y < 0 || z < 0 || x >= b->w || y >= b->h || z >= b->d) return AIR;
    return b->vox[x + y * b->w + z * b->w * b->h];
}

/* масса, инерция и точки столкновений по сетке */
static void measure(World *w, Body *b) {
    float m = 0, c[3] = {0};
    int n = 0;
    for (int z = 0; z < b->d; z++)
        for (int y = 0; y < b->h; y++)
            for (int x = 0; x < b->w; x++) {
                uint8_t v = body_voxel(b, x, y, z);
                if (v == AIR) continue;
                float k = density(v);
                m += k;
                c[0] += k * (x + 0.5f); c[1] += k * (y + 0.5f); c[2] += k * (z + 0.5f);
                n++;
            }
    b->count = n;
    b->mass = m > 0.1f ? m : 0.1f;
    b->inv_mass = 1.0f / b->mass;
    for (int k = 0; k < 3; k++) b->com[k] = c[k] / b->mass;
    float I[6] = {0}; /* xx yy zz xy xz yz */
    /* поверхностные клетки: по числу открытых сторон — углы важнее всего */
    static int16_t list[4][SLOT * SLOT * SLOT][3];
    int count[4] = {0};
    for (int z = 0; z < b->d; z++)
        for (int y = 0; y < b->h; y++)
            for (int x = 0; x < b->w; x++) {
                uint8_t v = body_voxel(b, x, y, z);
                if (v == AIR) continue;
                float k = density(v), r[3] = {x + 0.5f - b->com[0], y + 0.5f - b->com[1], z + 0.5f - b->com[2]};
                I[0] += k * (r[1] * r[1] + r[2] * r[2] + 1.0f / 6);
                I[1] += k * (r[0] * r[0] + r[2] * r[2] + 1.0f / 6);
                I[2] += k * (r[0] * r[0] + r[1] * r[1] + 1.0f / 6);
                I[3] -= k * r[0] * r[1];
                I[4] -= k * r[0] * r[2];
                I[5] -= k * r[1] * r[2];
                int open = (body_voxel(b, x - 1, y, z) == AIR || body_voxel(b, x + 1, y, z) == AIR)
                         + (body_voxel(b, x, y - 1, z) == AIR || body_voxel(b, x, y + 1, z) == AIR)
                         + (body_voxel(b, x, y, z - 1) == AIR || body_voxel(b, x, y, z + 1) == AIR);
                if (!open || (b->car && y < 2)) continue;
                int16_t *p = list[open][count[open]++];
                p[0] = (int16_t)x; p[1] = (int16_t)y; p[2] = (int16_t)z;
            }
    float a = I[0], e = I[1], f = I[2], d = I[3], g = I[4], h = I[5];
    float A = e * f - h * h, B = g * h - d * f, C = d * h - g * e;
    float det = a * A + d * B + g * C;
    if (det < 1e-4f) det = 1e-4f;
    float inv[9] = {A, B, C, B, a * f - g * g, d * g - a * h, C, d * g - a * h, a * e - d * d};
    for (int i = 0; i < 9; i++) b->inv_local[i] = inv[i] / det;
    free(b->pts);
    b->pts = malloc(MAX_POINTS * 3 * sizeof(float));
    b->npts = 0;
    for (int open = 3; open >= 1; open--) {
        int room = MAX_POINTS - b->npts;
        if (room <= 0 || !count[open]) continue;
        int take = count[open] < room ? count[open] : room;
        for (int i = 0; i < take; i++) {
            const int16_t *p = list[open][(int)((long)i * count[open] / take)];
            float *o = &b->pts[b->npts++ * 3];
            for (int k = 0; k < 3; k++) o[k] = p[k] + 0.5f - b->com[k];
        }
    }
    b->version = ++w->version;
}

/* свободное место: если всё занято, самый мелкий лежащий кусок становится частью мира */
static void bake(World *w, Body *b) {
    for (int z = 0; z < b->d; z++)
        for (int y = 0; y < b->h; y++)
            for (int x = 0; x < b->w; x++) {
                uint8_t v = body_voxel(b, x, y, z);
                if (v == AIR) continue;
                float l[3] = {x + 0.5f - b->com[0], y + 0.5f - b->com[1], z + 0.5f - b->com[2]}, p[3];
                mv(b->rot, l, p);
                int cx = (int)floorf(p[0] + b->pos[0]), cy = (int)floorf(p[1] + b->pos[1]), cz = (int)floorf(p[2] + b->pos[2]);
                if (inside(cx, cy, cz) && cy >= GROUND && w->v[IDX(cx, cy, cz)] == AIR) set_voxel(w, cx, cy, cz, v);
            }
    free_body(w, b);
}
static Body *alloc_body(World *w) {
    for (int i = 0; i < MAX_BODIES; i++)
        if (!w->body[i].used) return &w->body[i];
    Body *best = 0;
    for (int i = 0; i < MAX_BODIES; i++) {
        Body *b = &w->body[i];
        if (b->car || b->drone || b->uav || b->bot) continue;
        if (!best || (b->asleep && !best->asleep) || (b->asleep == best->asleep && b->count < best->count)) best = b;
    }
    bake(w, best);
    return best;
}

static void crumbs(World *w, const Cell *c, int n, const Parent *p) {
    for (int i = 0; i < n; i++) {
        float l[3] = {c[i].x + 0.5f, c[i].y + 0.5f, c[i].z + 0.5f}, at[3];
        mv(p->R, l, at);
        for (int k = 0; k < 3; k++) at[k] += p->O[k];
        float from[3] = {at[0], at[1] - 1, at[2]};
        spawn_debris(w, at, c[i].m, from, 2.0f);
    }
}

static void make_body(World *w, const Cell *c, int n, const int lo[3], const int size[3], const Parent *p, int depth) {
    Body *b = alloc_body(w);
    memset(b, 0, sizeof *b);
    b->used = true;
    b->gen = p->gen;
    b->w = size[0]; b->h = size[1]; b->d = size[2];
    b->vox = calloc((size_t)b->w * b->h * b->d, 1);
    for (int i = 0; i < n; i++) b->vox[(c[i].x - lo[0]) + (c[i].y - lo[1]) * b->w + (c[i].z - lo[2]) * b->w * b->h] = c[i].m;
    measure(w, b);
    float l[3], at[3], r[3], sp[3];
    for (int k = 0; k < 3; k++) l[k] = lo[k] + b->com[k];
    mv(p->R, l, at);
    for (int k = 0; k < 3; k++) b->pos[k] = p->O[k] + at[k];
    memcpy(b->q, p->q, sizeof b->q);
    for (int k = 0; k < 3; k++) r[k] = b->pos[k] - p->pos[k];
    cross3(p->ang, r, sp);
    for (int k = 0; k < 3; k++) {
        b->vel[k] = p->vel[k] + sp[k];
        b->ang[k] = p->ang[k] + (rng_f(w) - 0.5f) * 0.25f;
    }
    update_pose(b);
}

int body_spawn(World *w, const uint8_t *vox, int sw, int sh, int sd, const float origin[3], const float q[4], int car) {
    Body *b = alloc_body(w);
    memset(b, 0, sizeof *b);
    b->used = true;
    b->car = car;
    b->gen = 9;
    b->w = sw; b->h = sh; b->d = sd;
    b->vox = malloc((size_t)sw * sh * sd);
    memcpy(b->vox, vox, (size_t)sw * sh * sd);
    measure(w, b);
    memcpy(b->q, q, sizeof b->q);
    quat_matrix(b->q, b->rot);
    float at[3];
    mv(b->rot, b->com, at);
    for (int k = 0; k < 3; k++) b->pos[k] = origin[k] + at[k];
    update_pose(b);
    return (int)(b - w->body);
}
void body_move(World *w, int index, const float pos[3], const float q[4]) {
    Body *b = &w->body[index];
    memcpy(b->pos, pos, 12);
    memcpy(b->q, q, 16);
    memset(b->vel, 0, 12);
    memset(b->ang, 0, 12);
    update_pose(b);
}
void body_free(World *w, int index) { free_body(w, &w->body[index]); }
void body_set_voxels(World *w, int index, const uint8_t *vox) {
    Body *b = &w->body[index];
    if (!b->used) return;
    memcpy(b->vox, vox, (size_t)b->w * b->h * b->d);
    b->version = ++w->version;
}
void body_reshape(World *w, int index) {
    Body *b = &w->body[index];
    float old[3], move[3], at[3];
    memcpy(old, b->com, sizeof old);
    measure(w, b);
    for (int k = 0; k < 3; k++) move[k] = b->com[k] - old[k];
    quat_matrix(b->q, b->rot);
    mv(b->rot, move, at);
    for (int k = 0; k < 3; k++) b->pos[k] += at[k];
    update_pose(b);
}

/* режет набор клеток на связные куски, крупные — на обломки по соседним «семенам» */
static void pieces(World *w, Cell *c, int n, const Parent *p, int depth) {
    if (n <= 0) return;
    int lo[3] = {32767, 32767, 32767}, hi[3] = {-32768, -32768, -32768};
    for (int i = 0; i < n; i++) {
        int v[3] = {c[i].x, c[i].y, c[i].z};
        for (int k = 0; k < 3; k++) {
            if (v[k] < lo[k]) lo[k] = v[k];
            if (v[k] > hi[k]) hi[k] = v[k];
        }
    }
    int sx = hi[0] - lo[0] + 1, sy = hi[1] - lo[1] + 1, sz = hi[2] - lo[2] + 1;
    long vol = (long)sx * sy * sz;
    int *grid = malloc((size_t)vol * sizeof *grid), *stack = malloc((size_t)n * sizeof *stack), *found = malloc((size_t)n * sizeof *found);
    memset(grid, 0, (size_t)vol * sizeof *grid);
    for (int i = 0; i < n; i++) grid[(c[i].x - lo[0]) + (long)(c[i].y - lo[1]) * sx + (long)(c[i].z - lo[2]) * sx * sy] = i + 1;
    uint8_t *seen = calloc((size_t)n, 1);
    Cell *part = malloc((size_t)n * sizeof *part);
    for (int start = 0; start < n; start++) {
        if (seen[start]) continue;
        int sp = 0, count = 0;
        stack[sp++] = start;
        seen[start] = 1;
        while (sp) {
            int i = stack[--sp];
            found[count++] = i;
            const int nb[6][3] = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};
            for (int k = 0; k < 6; k++) {
                int x = c[i].x - lo[0] + nb[k][0], y = c[i].y - lo[1] + nb[k][1], z = c[i].z - lo[2] + nb[k][2];
                if (x < 0 || y < 0 || z < 0 || x >= sx || y >= sy || z >= sz) continue;
                int j = grid[x + (long)y * sx + (long)z * sx * sy] - 1;
                if (j >= 0 && !seen[j]) { seen[j] = 1; stack[sp++] = j; }
            }
        }
        int plo[3] = {32767, 32767, 32767}, phi[3] = {-32768, -32768, -32768}, leaves = 0;
        for (int q = 0; q < count; q++) {
            part[q] = c[found[q]];
            leaves += part[q].m == LEAF;
            int v[3] = {part[q].x, part[q].y, part[q].z};
            for (int k = 0; k < 3; k++) {
                if (v[k] < plo[k]) plo[k] = v[k];
                if (v[k] > phi[k]) phi[k] = v[k];
            }
        }
        int size[3] = {phi[0] - plo[0] + 1, phi[1] - plo[1] + 1, phi[2] - plo[2] + 1};
        if (count < 24 || (leaves == count && count < 60)) crumbs(w, part, count, p);
        else if (size[0] <= SLOT && size[1] <= SLOT && size[2] <= SLOT && (count <= 3600 || depth > 3))
            make_body(w, part, count, plo, size, p, depth);
        else {
            /* семена на неровной решётке: получаются куски произвольной формы */
            float spacing = depth == 0 ? 22.0f : 17.0f;
            float seed[64][3];
            int gx = (int)ceilf(size[0] / spacing), gy = (int)ceilf(size[1] / spacing), gz = (int)ceilf(size[2] / spacing), ns = 0;
            while (gx * gy * gz > 40) { spacing *= 1.25f; gx = (int)ceilf(size[0] / spacing); gy = (int)ceilf(size[1] / spacing); gz = (int)ceilf(size[2] / spacing); }
            if (gx * gy * gz < 2) { if (size[0] >= size[1] && size[0] >= size[2]) gx = 2; else if (size[1] >= size[2]) gy = 2; else gz = 2; }
            for (int a = 0; a < gx; a++)
                for (int b = 0; b < gy; b++)
                    for (int d = 0; d < gz; d++) {
                        seed[ns][0] = plo[0] + (a + 0.15f + 0.7f * rng_f(w)) * size[0] / gx;
                        seed[ns][1] = plo[1] + (b + 0.15f + 0.7f * rng_f(w)) * size[1] / gy;
                        seed[ns][2] = plo[2] + (d + 0.15f + 0.7f * rng_f(w)) * size[2] / gz;
                        ns++;
                    }
            uint8_t *owner = malloc((size_t)count);
            for (int q = 0; q < count; q++) {
                float best = 1e30f;
                for (int s = 0; s < ns; s++) {
                    float dx = part[q].x - seed[s][0], dy = part[q].y - seed[s][1], dz = part[q].z - seed[s][2];
                    float d2 = dx * dx + dy * dy * 1.6f + dz * dz;
                    if (d2 < best) { best = d2; owner[q] = (uint8_t)s; }
                }
            }
            Cell *sub = malloc((size_t)count * sizeof *sub);
            for (int s = 0; s < ns; s++) {
                int m = 0;
                for (int q = 0; q < count; q++)
                    if (owner[q] == s) sub[m++] = part[q];
                if (m == count) { if (depth > 6) crumbs(w, sub, m, p); else pieces(w, sub, m, p, depth + 4); }
                else pieces(w, sub, m, p, depth + 1);
            }
            free(sub);
            free(owner);
        }
    }
    free(part);
    free(seen);
    free(found);
    free(stack);
    free(grid);
}

/* всё, что потеряло опору, отделяется от мира и становится телами */
void settle_loose(World *w) {
    static uint8_t seen[VOL];
    static int stack[VOL];
    memset(seen, 0, VOL);
    int sp = 0, base = SX * SZ * GROUND;
    /* всё, что стоит на земле; саму землю обходить незачем */
    for (int i = base; i < base + SX * SZ; i++)
        if (w->v[i] != AIR) { seen[i] = 1; stack[sp++] = i; }
    memset(seen, 1, (size_t)base);
#define SPREAD                                                                            \
    while (sp) {                                                                          \
        int i = stack[--sp];                                                              \
        int x = i % SX, y = i / (SX * SZ), z = i / SX % SZ;                               \
        const int nb[6] = {x > 0 ? i - 1 : -1, x < SX - 1 ? i + 1 : -1, z > 0 ? i - SX : -1, \
                           z < SZ - 1 ? i + SX : -1, y > 0 ? i - SX * SZ : -1, y < SY - 1 ? i + SX * SZ : -1}; \
        for (int k = 0; k < 6; k++)                                                       \
            if (nb[k] >= 0 && !seen[nb[k]] && w->v[nb[k]] != AIR) { seen[nb[k]] = 1; stack[sp++] = nb[k]; FOUND(nb[k]); } \
    }
#define FOUND(n)
    SPREAD
#undef FOUND
    static Cell cells[VOL / 8];
    int n = 0;
    int top = w->top < SY ? w->top : SY;
    for (int start = SX * SZ * GROUND; start < SX * SZ * top; start++) {
        if (!(start & 7)) { /* восемь пустых клеток разом */
            uint64_t eight;
            __builtin_memcpy(&eight, &w->v[start], 8);
            if (!eight) { start += 7; continue; }
        }
        if (seen[start] || w->v[start] == AIR) continue;
        seen[start] = 1;
        stack[sp++] = start;
#define FOUND(j) do { if (n < VOL / 8) cells[n++] = (Cell){(int16_t)((j) % SX), (int16_t)((j) / (SX * SZ)), (int16_t)((j) / SX % SZ), 0}; } while (0)
        FOUND(start);
        SPREAD
#undef FOUND
    }
#undef SPREAD
    if (!n) return;
    for (int i = 0; i < n; i++) {
        int at = IDX(cells[i].x, cells[i].y, cells[i].z);
        uint8_t m = w->v[at];
        if (m == BURNING) {
            for (int k = 0; k < w->nburn; k++)
                if (w->burn[k].i == at) { m = w->burn[k].was; break; }
            if (m == BURNING) m = DARKWOOD;
        }
        cells[i].m = m;
        w->v[at] = AIR;
    }
    Parent p = {{0, 0, 0}, {1, 0, 0, 0, 1, 0, 0, 0, 1}, {0, 0, 0, 1}, {0, 0, 0}, {0, 0, 0}, {0, 0, 0}, 0};
    pieces(w, cells, n, &p, 0);
}

/* ---------- изменение тела ---------- */
static Parent parent_of(const Body *b) {
    Parent p;
    p.gen = b->gen;
    memcpy(p.R, b->rot, sizeof p.R);
    memcpy(p.q, b->q, sizeof p.q);
    memcpy(p.pos, b->pos, sizeof p.pos);
    memcpy(p.vel, b->vel, sizeof p.vel);
    memcpy(p.ang, b->ang, sizeof p.ang);
    float c[3];
    mv(b->rot, b->com, c);
    for (int k = 0; k < 3; k++) p.O[k] = b->pos[k] - c[k];
    return p;
}
static int cells_of(const Body *b, Cell *out) {
    int n = 0;
    for (int z = 0; z < b->d; z++)
        for (int y = 0; y < b->h; y++)
            for (int x = 0; x < b->w; x++) {
                uint8_t v = body_voxel(b, x, y, z);
                if (v != AIR) out[n++] = (Cell){(int16_t)x, (int16_t)y, (int16_t)z, v};
            }
    return n;
}

/* выбивает из тела шар и раскладывает остаток на куски */
void body_carve(World *w, int index, const float at[3], float r, const float push[3]) {
    Body *b = &w->body[index];
    if (!b->used) return;
    if (b->uav || b->bot) return; /* камикадзе летит по своей прямой */
    if (b->drone) { /* дрон не крошится: взрыв и удары бьют по корпусу */
        drone_blast(w, at, r);
        return;
    }
    if (b->car) {
        car_carve(w, index, at, r, push);
        return;
    }
    int removed = 0;
    float rel[3], l[3];
    for (int k = 0; k < 3; k++) rel[k] = at[k] - b->pos[k];
    mtv(b->rot, rel, l);
    for (int k = 0; k < 3; k++) l[k] += b->com[k];
    for (int z = 0; z < b->d; z++)
        for (int y = 0; y < b->h; y++)
            for (int x = 0; x < b->w; x++) {
                uint8_t *v = &b->vox[x + y * b->w + z * b->w * b->h];
                if (*v == AIR) continue;
                float dx = x + 0.5f - l[0], dy = y + 0.5f - l[1], dz = z + 0.5f - l[2];
                float k = *v == GLASS ? 1.45f : *v == METAL ? 0.75f : 1.0f;
                if (dx * dx + dy * dy + dz * dz > r * r * k * k) continue;
                float q[3] = {x + 0.5f - b->com[0], y + 0.5f - b->com[1], z + 0.5f - b->com[2]}, pw[3];
                mv(b->rot, q, pw);
                for (int i = 0; i < 3; i++) pw[i] += b->pos[i];
                if (rng_next(w) % 3 == 0) spawn_debris(w, pw, *v, at, r * 2.5f);
                if (*v == BARREL && w->npending < 16) w->pending[w->npending++] = (Pending){{pw[0], pw[1], pw[2]}, 0.12f};
                *v = AIR;
                removed++;
            }
    b->asleep = false;
    b->still = 0;
    if (push) {
        float arm[3], t[3], dw[3];
        for (int k = 0; k < 3; k++) {
            b->vel[k] += push[k] * b->inv_mass;
            arm[k] = at[k] - b->pos[k];
        }
        cross3(arm, push, t);
        mv(b->inv_world, t, dw);
        for (int k = 0; k < 3; k++) b->ang[k] += dw[k];
    }
    if (!removed) return;
    static Cell cells[SLOT * SLOT * SLOT];
    int n = cells_of(b, cells);
    Parent p = parent_of(b);
    free_body(w, b);
    pieces(w, cells, n, &p, 1);
}

/* удар расколол тело: режем его двумя случайными плоскостями через точку удара */
static void fracture(World *w, int index, const float at[3]) {
    Body *b = &w->body[index];
    static Cell cells[SLOT * SLOT * SLOT], part[SLOT * SLOT * SLOT];
    static uint8_t side[SLOT * SLOT * SLOT];
    int n = cells_of(b, cells);
    float rel[3], l[3];
    for (int k = 0; k < 3; k++) rel[k] = at[k] - b->pos[k];
    mtv(b->rot, rel, l);
    for (int k = 0; k < 3; k++) l[k] = (l[k] + b->com[k]) * 0.4f + b->com[k] * 0.6f;
    float plane[2][3];
    for (int i = 0; i < 2; i++) {
        float len;
        do {
            for (int k = 0; k < 3; k++) plane[i][k] = rng_f(w) - 0.5f;
            len = sqrtf(dot3(plane[i], plane[i]));
        } while (len < 0.15f);
        for (int k = 0; k < 3; k++) plane[i][k] /= len;
    }
    for (int q = 0; q < n; q++) {
        float d[3] = {cells[q].x + 0.5f - l[0], cells[q].y + 0.5f - l[1], cells[q].z + 0.5f - l[2]};
        float jag = (rng_f(w) - 0.5f) * 0.9f;
        side[q] = (uint8_t)((dot3(d, plane[0]) + jag > 0) | (b->count > 700 ? (dot3(d, plane[1]) + jag > 0) << 1 : 0));
    }
    Parent p = parent_of(b);
    p.gen++;
    free_body(w, b);
    for (int s = 0; s < 4; s++) {
        int m = 0;
        for (int q = 0; q < n; q++)
            if (side[q] == s) part[m++] = cells[q];
        if (!m) continue;
        /* pieces() пользуется своими буферами, part можно переиспользовать после возврата */
        pieces(w, part, m, &p, 1);
    }
}

/* ---------- запросы ---------- */
bool body_solid(const World *w, const float p[3]) {
    for (int i = 0; i < MAX_BODIES; i++) {
        const Body *b = &w->body[i];
        if (!b->used || p[0] < b->lo[0] || p[0] > b->hi[0] || p[1] < b->lo[1] || p[1] > b->hi[1] || p[2] < b->lo[2] || p[2] > b->hi[2]) continue;
        float rel[3] = {p[0] - b->pos[0], p[1] - b->pos[1], p[2] - b->pos[2]}, l[3];
        mtv(b->rot, rel, l);
        if (body_voxel(b, (int)floorf(l[0] + b->com[0]), (int)floorf(l[1] + b->com[1]), (int)floorf(l[2] + b->com[2])) != AIR) return true;
    }
    return false;
}

BodyHit body_ray(const World *w, const float o[3], const float d[3], float max, bool through_glass) {
    BodyHit best = {0};
    best.t = max;
    float inv[3];
    for (int k = 0; k < 3; k++) inv[k] = 1.0f / (fabsf(d[k]) < 1e-5f ? 1e-5f : d[k]);
    for (int i = 0; i < MAX_BODIES; i++) {
        const Body *b = &w->body[i];
        if (!b->used) continue;
        float enter = 0, leave = best.t;
        for (int k = 0; k < 3; k++) {
            float a = (b->lo[k] - o[k]) * inv[k], c = (b->hi[k] - o[k]) * inv[k];
            float n = a < c ? a : c, f = a < c ? c : a;
            if (n > enter) enter = n;
            if (f < leave) leave = f;
        }
        if (enter >= leave) continue;
        float rel[3] = {o[0] - b->pos[0], o[1] - b->pos[1], o[2] - b->pos[2]}, lo[3], ld[3];
        mtv(b->rot, rel, lo);
        for (int k = 0; k < 3; k++) lo[k] += b->com[k];
        mtv(b->rot, d, ld);
        int size[3] = {b->w, b->h, b->d}, cell[3], step[3], axis = 0;
        float li[3], next[3], delta[3], tn = 0, tf = best.t;
        for (int k = 0; k < 3; k++) {
            li[k] = 1.0f / (fabsf(ld[k]) < 1e-5f ? 1e-5f : ld[k]);
            float a = -lo[k] * li[k], c = (size[k] - lo[k]) * li[k];
            float n = a < c ? a : c, f = a < c ? c : a;
            if (n > tn) { tn = n; axis = k; }
            if (f < tf) tf = f;
        }
        if (tn >= tf) continue;
        for (int k = 0; k < 3; k++) {
            float p = lo[k] + ld[k] * (tn + 1e-3f);
            cell[k] = (int)floorf(p);
            if (cell[k] < 0) cell[k] = 0;
            if (cell[k] >= size[k]) cell[k] = size[k] - 1;
            step[k] = li[k] > 0 ? 1 : -1;
            delta[k] = fabsf(li[k]);
            next[k] = ((float)cell[k] + (li[k] > 0) - lo[k]) * li[k];
        }
        float t = tn;
        for (;;) {
            uint8_t m = body_voxel(b, cell[0], cell[1], cell[2]);
            if (m != AIR && !(through_glass && m == GLASS)) {
                best.ok = true;
                best.t = t;
                best.body = i;
                best.mat = m;
                best.axis = axis;
                float ln[3] = {0, 0, 0};
                ln[axis] = ld[axis] > 0 ? -1.0f : 1.0f;
                mv(b->rot, ln, best.n);
                for (int k = 0; k < 3; k++) {
                    best.cell[k] = cell[k];
                    best.local[k] = lo[k] + ld[k] * t;
                }
                break;
            }
            axis = next[0] < next[1] ? (next[0] < next[2] ? 0 : 2) : (next[1] < next[2] ? 1 : 2);
            t = next[axis];
            next[axis] += delta[axis];
            cell[axis] += step[axis];
            if (t >= tf || cell[axis] < 0 || cell[axis] >= size[axis]) break;
        }
    }
    return best;
}

void phys_wake(World *w, const float c[3], float r) {
    for (int i = 0; i < MAX_BODIES; i++) {
        Body *b = &w->body[i];
        if (!b->used) continue;
        float d2 = 0;
        for (int k = 0; k < 3; k++) {
            float v = c[k] < b->lo[k] ? b->lo[k] - c[k] : c[k] > b->hi[k] ? c[k] - b->hi[k] : 0;
            d2 += v * v;
        }
        if (d2 < r * r) { b->asleep = false; b->still = 0; }
    }
}

/* взрыв выбивает кубики из тел и расшвыривает их */
void phys_blast(World *w, const float c[3], float r) {
    float reach = r * 2.6f;
    uint32_t before = w->version;
    int targets[MAX_BODIES], n = 0;
    for (int i = 0; i < MAX_BODIES; i++)
        if (w->body[i].used) targets[n++] = i;
    for (int q = 0; q < n; q++) {
        Body *b = &w->body[targets[q]];
        if (!b->used || b->version > before) continue; /* кусок, только что родившийся от этого взрыва */
        float d2 = 0;
        for (int k = 0; k < 3; k++) {
            float v = c[k] < b->lo[k] ? b->lo[k] - c[k] : c[k] > b->hi[k] ? c[k] - b->hi[k] : 0;
            d2 += v * v;
        }
        if (d2 > reach * reach) continue;
        b->asleep = false;
        b->still = 0;
        if (d2 < r * r) body_carve(w, targets[q], c, r, 0);
    }
    for (int i = 0; i < MAX_BODIES; i++) {
        Body *b = &w->body[i];
        if (!b->used) continue;
        float d[3] = {b->pos[0] - c[0], b->pos[1] - c[1] + 1.5f, b->pos[2] - c[2]};
        float len = sqrtf(dot3(d, d)) + 0.01f;
        if (len > reach + 8) continue;
        float fall = 1 - len / (reach + 8);
        float dv = r * (r > 4 ? 6.5f : 2.0f) * fall / (1 + b->mass / 500);
        for (int k = 0; k < 3; k++) {
            b->vel[k] += d[k] / len * dv;
            b->ang[k] += (rng_f(w) - 0.5f) * dv * 0.35f;
        }
        b->asleep = false;
        b->still = 0;
    }
}

int bodies_awake(const World *w) {
    int n = 0;
    for (int i = 0; i < MAX_BODIES; i++) n += w->body[i].used && !w->body[i].asleep;
    return n;
}

/* ---------- столкновения ---------- */
typedef struct {
    int a, b; /* b = -1 — неподвижный мир */
    float ra[3], rb[3], n[3], t1[3], t2[3];
    float depth, jn, j1, j2, mn, m1, m2, bounce, jp, speed;
    int cell; /* клетка мира, в которую упёрлись */
    uint8_t mat;
} Contact;
static Contact contacts[MAX_CONTACTS];
static int ncontacts;

static inline bool world_solid(const World *w, int x, int y, int z) {
    if (y < GROUND) return true;
    if (!inside(x, y, z)) return false;
    return w->v[IDX(x, y, z)] != AIR;
}

/* ближайшая твёрдая клетка к шару; solid — мир (b == 0) или сетка тела */
static inline bool solid_in(const World *w, const Body *b, int x, int y, int z) {
    return b ? body_voxel(b, x, y, z) != AIR : world_solid(w, x, y, z);
}
static bool probe(const World *w, const Body *b, const float p[3], float normal[3], float *depth, int cell[3]) {
    float best = RADIUS * RADIUS;
    bool hit = false;
    int lo[3], hi[3];
    for (int k = 0; k < 3; k++) {
        lo[k] = (int)floorf(p[k] - RADIUS);
        hi[k] = (int)floorf(p[k] + RADIUS);
    }
    for (int y = lo[1]; y <= hi[1]; y++)
        for (int z = lo[2]; z <= hi[2]; z++)
            for (int x = lo[0]; x <= hi[0]; x++) {
                if (!solid_in(w, b, x, y, z)) continue;
                int c[3] = {x, y, z};
                float d[3], d2 = 0;
                for (int k = 0; k < 3; k++) {
                    d[k] = p[k] < c[k] ? p[k] - c[k] : p[k] > c[k] + 1 ? p[k] - c[k] - 1 : 0;
                    d2 += d[k] * d[k];
                }
                if (d2 >= best) continue;
                best = d2;
                hit = true;
                memcpy(cell, c, sizeof c);
                if (d2 > 1e-6f) {
                    float len = sqrtf(d2);
                    for (int k = 0; k < 3; k++) normal[k] = d[k] / len;
                    *depth = RADIUS - len;
                } else {
                    /* центр внутри: выходим через ближайшую открытую грань */
                    float near = 1e9f;
                    normal[0] = 0; normal[1] = 1; normal[2] = 0;
                    for (int k = 0; k < 3; k++)
                        for (int s = -1; s <= 1; s += 2) {
                            int nb[3] = {x, y, z};
                            nb[k] += s;
                            if (solid_in(w, b, nb[0], nb[1], nb[2])) continue;
                            float dist = s < 0 ? p[k] - c[k] : c[k] + 1 - p[k];
                            if (dist < near) {
                                near = dist;
                                normal[0] = normal[1] = normal[2] = 0;
                                normal[k] = (float)s;
                            }
                        }
                    *depth = RADIUS + (near < 1e8f ? near : 0.5f);
                }
            }
    return hit;
}

static void add_contact(int a, int b, const float point[3], const float *pa, const float *pb, const float n[3], float depth, int cell, uint8_t mat) {
    if (ncontacts >= MAX_CONTACTS) return;
    Contact *c = &contacts[ncontacts++];
    memset(c, 0, sizeof *c);
    c->a = a;
    c->b = b;
    for (int k = 0; k < 3; k++) {
        c->ra[k] = point[k] - pa[k];
        c->rb[k] = pb ? point[k] - pb[k] : 0;
        c->n[k] = n[k];
    }
    c->depth = depth;
    c->cell = cell;
    c->mat = mat;
}

static void find_contacts(World *w) {
    ncontacts = 0;
    for (int i = 0; i < MAX_BODIES; i++) {
        Body *a = &w->body[i];
        if (!a->used || a->asleep) continue;
        for (int q = 0; q < a->npts; q++) {
            float p[3], n[3], depth;
            int cell[3];
            mv(a->rot, &a->pts[q * 3], p);
            for (int k = 0; k < 3; k++) p[k] += a->pos[k];
            if (p[1] > w->top + 1) continue;
            if (probe(w, 0, p, n, &depth, cell)) {
                int at = inside(cell[0], cell[1], cell[2]) ? IDX(cell[0], cell[1], cell[2]) : -1;
                float cp[3] = {p[0] - n[0] * RADIUS, p[1] - n[1] * RADIUS, p[2] - n[2] * RADIUS};
                add_contact(i, -1, cp, a->pos, 0, n, depth, at, at >= 0 ? w->v[at] : EARTH);
            }
        }
    }
    /* тело о тело: точки одного в сетке другого, в обе стороны */
    for (int i = 0; i < MAX_BODIES; i++) {
        Body *a = &w->body[i];
        if (!a->used || a->asleep) continue; /* двигаются только бодрствующие */
        for (int j = 0; j < MAX_BODIES; j++) {
            Body *b = &w->body[j];
            if (j == i || !b->used) continue;
            if (a->lo[0] > b->hi[0] || b->lo[0] > a->hi[0] || a->lo[1] > b->hi[1] || b->lo[1] > a->hi[1] || a->lo[2] > b->hi[2] || b->lo[2] > a->hi[2]) continue;
            for (int q = 0; q < a->npts; q++) {
                float p[3], rel[3], l[3], n[3], nw[3], depth;
                int cell[3];
                mv(a->rot, &a->pts[q * 3], p);
                for (int k = 0; k < 3; k++) p[k] += a->pos[k];
                if (p[0] < b->lo[0] - RADIUS || p[0] > b->hi[0] + RADIUS || p[1] < b->lo[1] - RADIUS || p[1] > b->hi[1] + RADIUS
                    || p[2] < b->lo[2] - RADIUS || p[2] > b->hi[2] + RADIUS) continue;
                for (int k = 0; k < 3; k++) rel[k] = p[k] - b->pos[k];
                mtv(b->rot, rel, l);
                for (int k = 0; k < 3; k++) l[k] += b->com[k];
                if (!probe(w, b, l, n, &depth, cell)) continue;
                mv(b->rot, n, nw);
                float cp[3] = {p[0] - nw[0] * RADIUS, p[1] - nw[1] * RADIUS, p[2] - nw[2] * RADIUS};
                add_contact(i, j, cp, a->pos, b->pos, nw, depth, -1, body_voxel(b, cell[0], cell[1], cell[2]));
            }
        }
    }
}

static void point_velocity(const Body *b, const float r[3], float v[3]) {
    cross3(b->ang, r, v);
    for (int k = 0; k < 3; k++) v[k] += b->vel[k];
}
static void apply(Body *b, const float r[3], const float j[3], float sign) {
    float t[3], dw[3];
    cross3(r, j, t);
    mv(b->inv_world, t, dw);
    for (int k = 0; k < 3; k++) {
        b->vel[k] += sign * j[k] * b->inv_mass;
        b->ang[k] += sign * dw[k];
    }
}
static float mass_along(const Body *b, const float r[3], const float n[3]) {
    float a[3], c[3], d[3];
    cross3(r, n, a);
    mv(b->inv_world, a, c);
    cross3(c, r, d);
    return b->inv_mass + dot3(d, n);
}

typedef struct { int body; float speed, at[3]; uint8_t mat; int cell; } Impact;

static void solve(World *w, float dt, Impact *impact, int *nimpact) {
    int hardest[MAX_BODIES];
    float speed[MAX_BODIES];
    for (int i = 0; i < MAX_BODIES; i++) { hardest[i] = -1; speed[i] = 0; }
    for (int i = 0; i < ncontacts; i++) {
        Contact *c = &contacts[i];
        Body *a = &w->body[c->a], *b = c->b >= 0 ? &w->body[c->b] : 0;
        float va[3], vb[3] = {0, 0, 0};
        point_velocity(a, c->ra, va);
        if (b) point_velocity(b, c->rb, vb);
        float rel[3] = {va[0] - vb[0], va[1] - vb[1], va[2] - vb[2]};
        float vn = dot3(rel, c->n);
        /* быстрый удар будит лежащее тело */
        if (b && b->asleep && vn < -4.0f) { b->asleep = false; b->still = 0; }
        bool fixed_b = b && b->asleep;
        c->mn = 1.0f / (mass_along(a, c->ra, c->n) + (b && !fixed_b ? mass_along(b, c->rb, c->n) : 0));
        float t1[3] = {rel[0] - c->n[0] * vn, rel[1] - c->n[1] * vn, rel[2] - c->n[2] * vn};
        float len = sqrtf(dot3(t1, t1));
        if (len < 1e-4f) {
            float axis[3] = {fabsf(c->n[0]) < 0.8f ? 1.0f : 0, fabsf(c->n[0]) < 0.8f ? 0 : 1.0f, 0};
            cross3(c->n, axis, t1);
            len = sqrtf(dot3(t1, t1));
        }
        for (int k = 0; k < 3; k++) c->t1[k] = t1[k] / len;
        cross3(c->n, c->t1, c->t2);
        c->m1 = 1.0f / (mass_along(a, c->ra, c->t1) + (b && !fixed_b ? mass_along(b, c->rb, c->t1) : 0));
        c->m2 = 1.0f / (mass_along(a, c->ra, c->t2) + (b && !fixed_b ? mass_along(b, c->rb, c->t2) : 0));
        c->bounce = vn < -5.0f ? -vn * 0.18f : 0;
        c->speed = -vn;
        a->contacts++;
        if (-vn > speed[c->a]) { speed[c->a] = -vn; hardest[c->a] = i; }
    }
    for (int i = 0; i < MAX_BODIES; i++) {
        if (hardest[i] < 0 || speed[i] < 5.5f || *nimpact >= 24) continue;
        const Contact *c = &contacts[hardest[i]];
        Impact *m = &impact[(*nimpact)++];
        m->body = i;
        m->speed = speed[i];
        for (int k = 0; k < 3; k++) m->at[k] = w->body[i].pos[k] + c->ra[k];
        m->mat = c->mat;
        m->cell = c->cell;
    }
    for (int it = 0; it < ITERATIONS; it++)
        for (int i = 0; i < ncontacts; i++) {
            Contact *c = &contacts[i];
            Body *a = &w->body[c->a], *b = c->b >= 0 ? &w->body[c->b] : 0;
            bool moves = b && !b->asleep;
            float va[3], vb[3] = {0, 0, 0}, j[3];
            point_velocity(a, c->ra, va);
            if (moves) point_velocity(b, c->rb, vb);
            float vn = (va[0] - vb[0]) * c->n[0] + (va[1] - vb[1]) * c->n[1] + (va[2] - vb[2]) * c->n[2];
            float dj = (c->bounce - vn) * c->mn, old = c->jn;
            c->jn = old + dj > 0 ? old + dj : 0;
            dj = c->jn - old;
            for (int k = 0; k < 3; k++) j[k] = c->n[k] * dj;
            apply(a, c->ra, j, 1);
            if (moves) apply(b, c->rb, j, -1);
            /* трение */
            float limit = 0.65f * c->jn;
            for (int f = 0; f < 2; f++) {
                const float *t = f ? c->t2 : c->t1;
                point_velocity(a, c->ra, va);
                if (moves) point_velocity(b, c->rb, vb);
                float vt = (va[0] - vb[0]) * t[0] + (va[1] - vb[1]) * t[1] + (va[2] - vb[2]) * t[2];
                float *acc = f ? &c->j2 : &c->j1;
                float d = -vt * (f ? c->m2 : c->m1), was = *acc;
                *acc = clampf(was + d, -limit, limit);
                d = *acc - was;
                for (int k = 0; k < 3; k++) j[k] = t[k] * d;
                apply(a, c->ra, j, 1);
                if (moves) apply(b, c->rb, j, -1);
            }
        }
    /* выталкивание из проникновения отдельной «ненастоящей» скоростью: не добавляет энергии */
    for (int it = 0; it < 4; it++)
        for (int i = 0; i < ncontacts; i++) {
            Contact *c = &contacts[i];
            Body *a = &w->body[c->a], *b = c->b >= 0 ? &w->body[c->b] : 0;
            bool moves = b && !b->asleep;
            float want = (c->depth - 0.04f) * 0.25f / dt;
            if (want <= 0) continue;
            if (want > 7) want = 7;
            float va[3], vb[3] = {0, 0, 0}, t[3], dw[3];
            cross3(a->turn, c->ra, va);
            for (int k = 0; k < 3; k++) va[k] += a->push[k];
            if (moves) {
                cross3(b->turn, c->rb, vb);
                for (int k = 0; k < 3; k++) vb[k] += b->push[k];
            }
            float vn = (va[0] - vb[0]) * c->n[0] + (va[1] - vb[1]) * c->n[1] + (va[2] - vb[2]) * c->n[2];
            float dj = (want - vn) * c->mn, old = c->jp;
            c->jp = old + dj > 0 ? old + dj : 0;
            dj = c->jp - old;
            float j[3] = {c->n[0] * dj, c->n[1] * dj, c->n[2] * dj};
            cross3(c->ra, j, t);
            mv(a->inv_world, t, dw);
            for (int k = 0; k < 3; k++) { a->push[k] += j[k] * a->inv_mass; a->turn[k] += dw[k]; }
            if (moves) {
                cross3(c->rb, j, t);
                mv(b->inv_world, t, dw);
                for (int k = 0; k < 3; k++) { b->push[k] -= j[k] * b->inv_mass; b->turn[k] -= dw[k]; }
            }
        }
}

static void integrate(Body *b, float dt) {
    float wx = (b->ang[0] + b->turn[0]) * 0.5f * dt, wy = (b->ang[1] + b->turn[1]) * 0.5f * dt, wz = (b->ang[2] + b->turn[2]) * 0.5f * dt;
    float x = b->q[0], y = b->q[1], z = b->q[2], s = b->q[3];
    b->q[0] += wx * s + wy * z - wz * y;
    b->q[1] += wy * s + wz * x - wx * z;
    b->q[2] += wz * s + wx * y - wy * x;
    b->q[3] += -wx * x - wy * y - wz * z;
    float l = sqrtf(b->q[0] * b->q[0] + b->q[1] * b->q[1] + b->q[2] * b->q[2] + b->q[3] * b->q[3]);
    for (int k = 0; k < 4; k++) b->q[k] /= l;
    for (int k = 0; k < 3; k++) {
        b->pos[k] += (b->vel[k] + b->push[k]) * dt;
        b->push[k] = b->turn[k] = 0;
    }
    update_pose(b);
}

/* лежит ли тело на чём-нибудь: пробуем сдвинуть его точки чуть вниз */
static bool supported(const World *w, int index) {
    const Body *a = &w->body[index];
    for (int q = 0; q < a->npts; q++) {
        float p[3], n[3], depth;
        int cell[3];
        mv(a->rot, &a->pts[q * 3], p);
        for (int k = 0; k < 3; k++) p[k] += a->pos[k];
        p[1] -= 0.2f;
        if (probe(w, 0, p, n, &depth, cell)) return true;
        for (int j = 0; j < MAX_BODIES; j++) {
            const Body *b = &w->body[j];
            if (j == index || !b->used || p[1] < b->lo[1] - 0.5f || p[1] > b->hi[1] + 0.5f || p[0] < b->lo[0] - 0.5f
                || p[0] > b->hi[0] + 0.5f || p[2] < b->lo[2] - 0.5f || p[2] > b->hi[2] + 0.5f) continue;
            float rel[3] = {p[0] - b->pos[0], p[1] - b->pos[1], p[2] - b->pos[2]}, l[3];
            mtv(b->rot, rel, l);
            for (int k = 0; k < 3; k++) l[k] += b->com[k];
            if (probe(w, b, l, n, &depth, cell)) return true;
        }
    }
    return false;
}

/* вода выталкивает, тормозит и несёт по течению */
static void buoyancy(World *w, Body *b, float dt) {
    int under = 0;
    float arm[3] = {0};
    for (int q = 0; q < b->npts; q++) {
        float r[3], p[3];
        mv(b->rot, &b->pts[q * 3], r);
        for (int k = 0; k < 3; k++) p[k] = r[k] + b->pos[k];
        if (!water_at(w, p)) continue;
        under++;
        for (int k = 0; k < 3; k++) arm[k] += r[k];
    }
    float before = b->wet;
    b->wet = b->npts ? (float)under / (float)b->npts : 0;
    if (!under) return;
    for (int k = 0; k < 3; k++) arm[k] /= (float)under;
    float heavy = b->mass / (float)(b->count > 0 ? b->count : 1);
    float lift = b->car ? 1.55f - w->car[b->car - 1].flooded : clampf(1.15f / heavy, 0.35f, 1.6f);
    float j[3] = {0, b->mass * GRAVITY * b->wet * lift * dt, 0}, t[3], dw[3];
    b->vel[1] += j[1] * b->inv_mass;
    cross3(arm, j, t);
    mv(b->inv_world, t, dw);
    float drag = 1 - clampf(b->wet * 2.4f * dt, 0, 0.5f), flow[2];
    water_flow(w, b->pos, flow);
    for (int k = 0; k < 3; k++) {
        b->vel[k] *= drag;
        b->ang[k] = (b->ang[k] + dw[k] * 0.6f) * drag;
    }
    b->vel[0] += flow[0] * 26 * b->wet * dt;
    b->vel[2] += flow[1] * 26 * b->wet * dt;
    if (before == 0 && b->vel[1] < -7 && b->mass > 20) {
        emit(w, EV_SPLASH, b->pos, clampf(-b->vel[1] / 30, 0.3f, 1), WATER);
        for (int n = 0; n < 4; n++) puff(w, b->pos, 4.0f, 1.0f, false);
    }
}

/* возвращает силу тряски от ударов */
float phys_step(World *w, float dt) {
    static float acc;
    static Impact impact[32];
    float shake = 0;
    int any = 0;
    for (int i = 0; i < MAX_BODIES; i++) any |= w->body[i].used;
    if (!any) { acc = 0; return 0; }
    acc += dt;
    int steps = 0;
    while (acc >= STEP && steps < 5) {
        acc -= STEP;
        steps++;
        int nimpact = 0;
        for (int i = 0; i < MAX_BODIES; i++) {
            Body *b = &w->body[i];
            if (!b->used) continue;
            b->contacts = 0;
            b->age += STEP;
            if (b->asleep) continue;
            b->vel[1] -= GRAVITY * STEP;
            if (w->nwet) buoyancy(w, b, STEP);
            else b->wet = 0;
        }
        car_forces(w, STEP);
        drone_forces(w, STEP);
        find_contacts(w);
        solve(w, STEP, impact, &nimpact);
        for (int i = 0; i < MAX_BODIES; i++) {
            Body *b = &w->body[i];
            if (!b->used || b->asleep) continue;
            float v = sqrtf(dot3(b->vel, b->vel)), a = sqrtf(dot3(b->ang, b->ang));
            if (v > 55) for (int k = 0; k < 3; k++) b->vel[k] *= 55 / v;
            if (a > 9) for (int k = 0; k < 3; k++) b->ang[k] *= 9 / a;
            /* чем дольше лежит и дрожит, тем сильнее гасим */
            float damp = b->contacts > 2 && v < 2.5f && a < 1.5f ? 0.96f : 0.9995f;
            for (int k = 0; k < 3; k++) { b->vel[k] *= damp; b->ang[k] *= damp; }
            integrate(b, STEP);
            if (b->contacts && v < 1.1f && a < 0.6f) b->still += STEP;
            else b->still *= 0.9f;
            if (!b->car && !b->uav && !b->bot && !(b->drone && w->drone.armed) && (b->still > 0.5f || (b->age > 14 && v < 3.5f && b->contacts))) {
                b->asleep = true;
                memset(b->vel, 0, 12);
                memset(b->ang, 0, 12);
            }
            if (b->pos[1] < -20 || b->pos[0] < -60 || b->pos[0] > SX + 60 || b->pos[2] < -60 || b->pos[2] > SZ + 60) free_body(w, b);
        }
        /* последствия ударов: трещины, пролом перекрытий, звук и пыль */
        int fractures = 0;
        for (int q = 0; q < nimpact; q++) {
            const Impact *m = &impact[q];
            Body *b = &w->body[m->body];
            if (!b->used) continue;
            if (b->car) car_hit(w, b->car - 1, m->at, m->speed);
            if (b->drone) drone_hit(w, m->at, m->speed);
            if (!b->used) continue;
            float heavy = clampf(b->mass / 900, 0, 1);
            if (m->speed > 7 && b->age > 0.08f) {
                emit(w, EV_IMPACT, m->at, clampf(m->speed / 28, 0.1f, 1) * (0.35f + 0.65f * clampf(b->mass / 300, 0, 1)), m->mat);
                if (m->speed > 9 && m->mat != AIR) { /* брызги обломков и искры от удара */
                    float from[3] = {m->at[0], m->at[1] - 1.0f, m->at[2]};
                    int bits = 1 + (int)(heavy * 5.0f + m->speed / 12.0f);
                    for (int k = 0; k < bits; k++) spawn_debris(w, m->at, m->mat, from, 5.0f + m->speed * 0.25f);
                }
                if (m->speed > 10 && b->mass > 60) {
                    puff(w, m->at, 3.0f, 1.2f + heavy * 2, false);
                    if (heavy * m->speed / 28 > shake) shake = heavy * m->speed / 28;
                }
            }
            /* проламываем то, на что упали */
            if (b->mass > 90 && m->speed > 13 && m->cell >= SX * SZ * GROUND) {
                int cx = m->cell % SX, cy = m->cell / (SX * SZ), cz = m->cell / SX % SZ, broken = 0;
                int reach = b->mass > 500 ? 2 : 1;
                for (int y = cy - reach; y <= cy; y++)
                    for (int z = cz - reach; z <= cz + reach; z++)
                        for (int x = cx - reach; x <= cx + reach; x++) {
                            if (!inside(x, y, z) || y < GROUND) continue;
                            uint8_t v = w->v[IDX(x, y, z)];
                            if (v != AIR && m->speed > toughness(v) - 2 && rng_next(w) % 100 < 65) {
                                break_voxel(w, IDX(x, y, z));
                                broken++;
                            }
                        }
                if (broken) {
                    w->dirty = true;
                    for (int k = 0; k < 3; k++) b->vel[k] *= 0.9f;
                }
            }
            if (!b->car && !b->drone && !b->uav && !b->bot && b->count > 120 && b->gen < 2 && b->age > 0.3f && fractures < 2 && m->speed > toughness(m->mat) && m->speed * b->mass > 2600) {
                fractures++;
                emit(w, EV_BREAK, m->at, clampf(m->speed / 30, 0.3f, 1), m->mat);
                fracture(w, m->body, m->at);
            }
        }
    }
    if (acc > STEP) acc = STEP;
    /* раз в полсекунды проверяем, не выбило ли опору из-под лежащих */
    for (int i = 0; i < MAX_BODIES; i++) {
        Body *b = &w->body[i];
        if (!b->used || !b->asleep) continue;
        b->check += dt;
        if (b->check < 0.5f) continue;
        b->check = 0;
        bool held = b->car ? car_supported(w, b) || supported(w, i) : supported(w, i);
        /* лёгкое всплывает, когда подходит вода */
        if (!held || (w->nwet && water_at(w, b->pos) && b->mass < 1.3f * b->count)) { b->asleep = false; b->still = 0; }
    }
    return shake;
}
