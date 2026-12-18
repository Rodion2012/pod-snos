/* Вода: клеточный поток по воксельному миру. В пустой клетке лежит от 0 до 8 долей воды;
   она падает вниз, растекается по бокам, затапливает комнаты и тушит огонь. */
#include "core.h"

#define TICK (1.0f / 30)
#define LAYER (SX * SZ)

void water_reset(World *w) {
    memset(w->water, 0, VOL);
    memset(w->listed, 0, sizeof w->listed);
    w->nwet = w->nsource = 0;
    w->water_wait = 0;
    w->water_tick = 0;
}
void water_rebuild(World *w) {
    memset(w->listed, 0, sizeof w->listed);
    w->nwet = 0;
    for (int i = 0; i < VOL && w->nwet < MAX_WET; i++)
        if (w->water[i]) {
            w->listed[i >> 3] |= (uint8_t)(1 << (i & 7));
            w->wet[w->nwet++] = i;
        }
}
static inline void add(World *w, int i, int amount) {
    if (!(w->listed[i >> 3] & (1 << (i & 7)))) {
        if (w->nwet >= MAX_WET) return;
        w->listed[i >> 3] |= (uint8_t)(1 << (i & 7));
        w->wet[w->nwet++] = i;
    }
    int v = w->water[i] + amount;
    w->water[i] = (uint8_t)(v > WATER_FULL ? WATER_FULL : v);
}
void water_put(World *w, int x, int y, int z, int level) {
    if (!inside(x, y, z) || y < GROUND || level <= 0 || w->v[IDX(x, y, z)] != AIR) return;
    int i = IDX(x, y, z);
    add(w, i, level - w->water[i]);
    if (y + 1 > w->top) w->top = y + 1;
}
void water_box(World *w, int x0, int y0, int z0, int x1, int y1, int z1) {
    for (int y = y0; y <= y1; y++)
        for (int z = z0; z <= z1; z++)
            for (int x = x0; x <= x1; x++) water_put(w, x, y, z, WATER_FULL);
}
void water_source(World *w, int x, int y, int z, int amount) {
    if (w->nsource < MAX_SOURCES) w->source[w->nsource++] = (Source){x, y, z, amount, false, 0};
}

/* гидранты: выбитый бьёт вверх столбом, который падает и растекается */
static void sources(World *w) {
    for (int s = 0; s < w->nsource; s++) {
        Source *q = &w->source[s];
        if (!q->on) {
            if (w->v[IDX(q->x, q->y, q->z)] != AIR) continue;
            q->on = true;
        }
        if (q->left <= 0) continue;
        for (int k = 2; k <= 5 && q->left > 0; k++) {
            int x = q->x + (int)(rng_next(w) % 3) - 1, z = q->z + (int)(rng_next(w) % 3) - 1, y = q->y + k;
            if (!inside(x, y, z) || w->v[IDX(x, y, z)] != AIR) continue;
            int room = WATER_FULL - w->water[IDX(x, y, z)];
            water_put(w, x, y, z, WATER_FULL);
            q->left -= room;
        }
        float at[3] = {q->x + 0.5f, q->y + 1.0f, q->z + 0.5f};
        if (rng_next(w) % 3 == 0 && w->ndebris < MAX_DEBRIS - 100) {
            float from[3] = {at[0], at[1] - 3, at[2]};
            spawn_debris(w, at, WATER, from, 9.0f);
        }
    }
}

static void extinguish(World *w) {
    int keep = 0;
    for (int q = 0; q < w->nburn; q++) {
        Burn b = w->burn[q];
        int i = b.i, x = i % SX, y = i / LAYER, z = i / SX % SZ;
        bool wet = (x > 0 && w->water[i - 1]) || (x < SX - 1 && w->water[i + 1]) || (z > 0 && w->water[i - SX])
                   || (z < SZ - 1 && w->water[i + SX]) || (y < SY - 1 && w->water[i + LAYER]) || (y > 0 && w->water[i - LAYER]);
        if (wet && w->v[i] == BURNING) {
            w->v[i] = b.was;
            if (rng_next(w) % 4 == 0) {
                float p[3] = {x + 0.5f, y + 1.5f, z + 0.5f};
                puff(w, p, 0.8f, 0.9f, false);
            }
            continue;
        }
        w->burn[keep++] = b;
    }
    w->nburn = keep;
}

static void tick(World *w) {
    w->water_tick++;
    sources(w);
    int n = w->nwet; /* появившиеся в этот такт потекут в следующий */
    static const int side[4][2] = {{1, 0}, {0, 1}, {-1, 0}, {0, -1}};
    for (int k = 0; k < n; k++) {
        /* то с начала, то с конца, чтобы не текло в одну сторону */
        int i = w->wet[w->water_tick & 1 ? k : n - 1 - k], level = w->water[i];
        if (!level) continue;
        int x = i % SX, y = i / LAYER, z = i / SX % SZ;
        if (w->v[i] != AIR) { /* сюда встала стена или обломок: воду выдавило вверх */
            if (y < SY - 1 && w->v[i + LAYER] == AIR) add(w, i + LAYER, level);
            w->water[i] = 0;
            continue;
        }
        if (y > GROUND && w->v[i - LAYER] == AIR && w->water[i - LAYER] < WATER_FULL) {
            int move = WATER_FULL - w->water[i - LAYER];
            if (move > level) move = level;
            add(w, i - LAYER, move);
            level -= move;
        }
        unsigned turn = rng_next(w);
        for (int d = 0; d < 4 && level > 0; d++) {
            const int *s = side[(d + turn) & 3];
            int nx = x + s[0], nz = z + s[1];
            if (nx < 0 || nz < 0 || nx >= SX || nz >= SZ) { /* утекла за край карты */
                if (turn & 16) level--;
                continue;
            }
            int j = i + s[0] + s[1] * SX;
            if (w->v[j] != AIR) continue;
            int diff = level - w->water[j];
            if (diff >= 2) {
                int move = diff / 2;
                add(w, j, move);
                level -= move;
            } else if (!w->water[j] && y > GROUND && w->v[j - LAYER] == AIR && w->water[j - LAYER] < WATER_FULL) {
                add(w, j, level); /* перелив через край */
                level = 0;
            } else if (diff == 1) { /* дальше ниже — пропускаем долю туда, иначе вода лежит ступенькой */
                int fx = nx + s[0], fz = nz + s[1];
                if (fx >= 0 && fz >= 0 && fx < SX && fz < SZ) {
                    int f = j + s[0] + s[1] * SX;
                    if (w->v[f] == AIR && w->water[f] + 2 <= level) {
                        add(w, j, 1);
                        level--;
                    }
                }
            }
        }
        /* тонкая плёнка уходит в землю и высыхает */
        if (level == 1 && (y == GROUND || w->v[i - LAYER] != AIR) && rng_next(w) % (y == GROUND ? 130 : 260) == 0) level = 0;
        w->water[i] = (uint8_t)level;
    }
    int keep = 0;
    for (int k = 0; k < w->nwet; k++) {
        int i = w->wet[k];
        if (w->water[i]) w->wet[keep++] = i;
        else w->listed[i >> 3] &= (uint8_t)~(1 << (i & 7));
    }
    w->nwet = keep;
    if (w->nburn) extinguish(w);
}

void water_step(World *w, float dt) {
    w->water_wait += dt;
    for (int n = 0; w->water_wait >= TICK && n < 2; n++) {
        w->water_wait -= TICK;
        if (w->nwet || w->nsource) tick(w);
    }
    if (w->water_wait > TICK) w->water_wait = TICK;
}

bool water_at(const World *w, const float p[3]) {
    int x = (int)floorf(p[0]), y = (int)floorf(p[1]), z = (int)floorf(p[2]);
    if (!inside(x, y, z)) return false;
    int level = w->water[IDX(x, y, z)];
    return level && w->v[IDX(x, y, z)] == AIR && (level >= WATER_FULL - 1 || p[1] - y <= level / (float)WATER_FULL);
}

/* куда тянет течение: в сторону, где воды на том же уровне меньше */
void water_flow(const World *w, const float p[3], float out[2]) {
    out[0] = out[1] = 0;
    int x = (int)floorf(p[0]), y = (int)floorf(p[1]), z = (int)floorf(p[2]);
    if (!inside(x, y, z)) return;
    int here = w->water[IDX(x, y, z)];
    if (!here) return;
    for (int axis = 0; axis < 2; axis++)
        for (int s = -1; s <= 1; s += 2) {
            int nx = x + (axis ? 0 : s * 2), nz = z + (axis ? s * 2 : 0);
            if (nx < 0 || nz < 0 || nx >= SX || nz >= SZ) continue;
            int i = IDX(nx, y, nz);
            if (w->v[i] == AIR && w->water[i] < here) out[axis] += s * (here - w->water[i]) / (float)WATER_FULL;
        }
}

/* взрыв в воде: часть воды разлетается брызгами */
void water_splash(World *w, const float c[3], float r) {
    if (!w->nwet) return;
    int big = (int)ceilf(r), cx = (int)c[0], cy = (int)c[1], cz = (int)c[2], spray = 0;
    for (int y = cy - big; y <= cy + big; y++)
        for (int z = cz - big; z <= cz + big; z++)
            for (int x = cx - big; x <= cx + big; x++) {
                if (!inside(x, y, z) || y < GROUND || !w->water[IDX(x, y, z)]) continue;
                float dx = x + 0.5f - c[0], dy = y + 0.5f - c[1], dz = z + 0.5f - c[2];
                if (dx * dx + dy * dy + dz * dz > r * r) continue;
                w->water[IDX(x, y, z)] /= 2;
                if (rng_next(w) % 5 == 0 && spray < 140) {
                    float at[3] = {x + 0.5f, y + 1.0f, z + 0.5f};
                    spawn_debris(w, at, WATER, c, r * 3.5f);
                    spray++;
                }
            }
    if (spray > 8) {
        for (int n = 0; n < 6; n++) puff(w, c, r, r * 0.3f, false);
        emit(w, EV_SPLASH, c, clampf(spray / 60.0f, 0.3f, 1), WATER);
    }
}
