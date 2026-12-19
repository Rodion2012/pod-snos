/* Воксельный мир: постройки, взрывы, опора и обрушение. */
#include "core.h"

float rng_f(World *w) {
    return (float)(rng_next(w) >> 8) / 16777216.0f;
}
uint32_t rng_next(World *w) {
    uint32_t x = w->rng;
    x ^= x << 13; x ^= x >> 17; x ^= x << 5;
    return w->rng = x;
}
static void coords(int i, int *x, int *y, int *z) {
    *x = i % SX; *y = i / (SX * SZ); *z = i / SX % SZ;
}
void world_reset(World *w) {
    stream_end();
    phys_reset(w);
    water_reset(w);
    w->ncar = 0;
    memset(&w->drone, 0, sizeof w->drone);
    memset(w->uav, 0, sizeof w->uav);
    memset(w->bot, 0, sizeof w->bot);
    w->uav_shot = w->bots_lost = w->bots_shots = 0;
    memset(w->v, AIR, VOL);
    memset(w->v, EARTH, SX * SZ * GROUND);
    w->ndebris = w->nsmoke = w->nflash = w->nburn = w->nevent = w->npending = 0;
    w->burn_tick = w->settle_wait = 0; w->burnt = false;
    w->rng = 0x9E3779B9u; w->top = GROUND;
    w->initial_high = 0; w->dirty = false;
    w->nregions = w->nlamps = 0; w->ground = EARTH;
    w->stream = false; w->ox = w->oz = 0;
    w->fog_on = false;
    w->sun[0] = -0.80f; w->sun[1] = 0.50f; w->sun[2] = -0.33f;
}
void set_voxel(World *w, int x, int y, int z, uint8_t m) {
    if (inside(x, y, z) && y >= GROUND) {
        w->v[IDX(x, y, z)] = m;
        if (m != AIR && y + 1 > w->top) w->top = y + 1;
    }
}
void fill(World *w, int x0, int y0, int z0, int x1, int y1, int z1, uint8_t m) {
    for (int y = y0; y <= y1; y++)
        for (int z = z0; z <= z1; z++)
            for (int x = x0; x <= x1; x++) set_voxel(w, x, y, z, m);
}
int count_high(const World *w) {
    int n = 0;
    int end = SX * SZ * (w->top < SY ? w->top : SY); /* выше ничего не строили */
    for (int i = SX * SZ * LINE; i < end; i++) n += w->v[i] != AIR;
    return n;
}
float demolished(const World *w) {
    if (!w->initial_high) return 0;
    return clampf(1.0f - (float)count_high(w) / (float)w->initial_high, 0, 1);
}
/* проходит слои постройки сверху вниз; возвращает наибольшую нагрузку и самый нижний слой сверх limit */
static float layer_loads(const World *w, const Region *g0, float limit, int *weak) {
    Region c = *g0; /* область у края окна может выходить за него */
    const Region *g = &c;
    if (c.x0 < 0) c.x0 = 0;
    if (c.z0 < 0) c.z0 = 0;
    if (c.x1 > SX - 1) c.x1 = SX - 1;
    if (c.z1 > SZ - 1) c.z1 = SZ - 1;
    if (c.x0 > c.x1 || c.z0 > c.z1) return 0;
    int above = 0;
    float worst = 0;
    int top = w->top < SY ? w->top : SY;
    for (int y = top - 1; y >= GROUND; y--) {
        int n = 0;
        for (int z = g->z0; z <= g->z1; z++)
            for (int i = IDX(g->x0, y, z); i <= IDX(g->x1, y, z); i++) n += w->v[i] != AIR;
        if (n > 0 && above > 150) {
            float load = (float)above / (float)n;
            if (load > worst) worst = load;
            if (load > limit && weak) *weak = y;
        }
        above += n;
    }
    return worst;
}
void region_seal(World *w, int r) {
    float limit = layer_loads(w, &w->region[r], 1e30f, 0) * 2.0f;
    w->region[r].limit = limit > 60.0f ? limit : 60.0f;
}
void seal(World *w) {
    w->initial_high = count_high(w);
    if (!w->nregions) w->region[w->nregions++] = (Region){0, 0, SX - 1, SZ - 1, 0};
    for (int r = 0; r < w->nregions; r++) {
        float limit = layer_loads(w, &w->region[r], 1e30f, 0) * 2.0f;
        w->region[r].limit = limit > 60.0f ? limit : 60.0f;
    }
}
/* убирает всё, что ни на что не опирается; возвращает число убранных (кроме листвы) */
int prune(World *w) {
    static uint8_t seen[VOL];
    static int stack[VOL];
    memset(seen, 0, VOL);
    int sp = 0, removed = 0, base = SX * SZ * (GROUND - 1);
    for (int i = base; i < base + SX * SZ; i++) { seen[i] = 1; stack[sp++] = i; }
    while (sp) {
        int i = stack[--sp];
        int x = i % SX, y = i / (SX * SZ), z = i / SX % SZ;
        const int nb[6] = {x > 0 ? i - 1 : -1, x < SX - 1 ? i + 1 : -1, z > 0 ? i - SX : -1, z < SZ - 1 ? i + SX : -1,
                           y > 0 ? i - SX * SZ : -1, y < SY - 1 ? i + SX * SZ : -1};
        for (int k = 0; k < 6; k++)
            if (nb[k] >= 0 && !seen[nb[k]] && w->v[nb[k]] != AIR) { seen[nb[k]] = 1; stack[sp++] = nb[k]; }
    }
    for (int i = SX * SZ * GROUND; i < VOL; i++)
        if (w->v[i] != AIR && !seen[i]) {
            removed += w->v[i] != LEAF;
            w->v[i] = AIR;
        }
    return removed;
}
/* осевший обломок становится кубиком щебня: развалины не исчезают, а остаются кучами, как в Teardown */
static int rubble_budget;
static bool rubble_settle(World *w, Debris *d) {
    if (rubble_budget <= 0 || d->mat == WATER || d->mat == LEAF || d->mat == BURNING || d->mat == LAMPGLASS || d->mat == AIR) return false;
    if (rng_next(w) % 2) return false;
    int x = (int)d->pos[0], y = (int)d->pos[1], z = (int)d->pos[2];
    if (!inside(x, y, z) || y < GROUND || y > GROUND + 40 || w->v[IDX(x, y, z)] != AIR) return false;
    bool under = y == GROUND || (y > 0 && w->v[IDX(x, y - 1, z)] != AIR && w->v[IDX(x, y - 1, z)] != WATER);
    if (!under) return false;
    float p[3] = {x + 0.5f, y + 0.5f, z + 0.5f};
    if (water_at(w, p)) return false;
    set_voxel(w, x, y, z, d->mat);
    w->dirty = true;
    rubble_budget--;
    return true;
}
void spawn_debris(World *w, const float p[3], uint8_t m, const float from[3], float power) {
    if (w->ndebris >= MAX_DEBRIS) return;
    float d[3] = {p[0] - from[0], p[1] - from[1], p[2] - from[2]};
    float l = sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
    if (l < 0.5f) l = 0.5f;
    Debris *b = &w->debris[w->ndebris++];
    for (int k = 0; k < 3; k++) {
        float a = 0.4f + rng_f(w);
        float c = (rng_f(w) - 0.5f) * 6.0f;
        b->vel[k] = d[k] / l * power * a + c;
        b->pos[k] = p[k];
    }
    b->vel[1] += 5.0f;
    b->mat = m == BURNING ? DARKWOOD : m;
    b->life = 1.2f + rng_f(w) * 2.2f;
}
static void cell_debris(World *w, int i, uint8_t m, const float from[3], float power) {
    int x, y, z;
    coords(i, &x, &y, &z);
    float p[3] = {x + 0.5f, y + 0.5f, z + 0.5f};
    spawn_debris(w, p, m, from, power);
}
void puff(World *w, const float at[3], float spread, float radius, bool fire) {
    if (w->nsmoke >= MAX_SMOKE) return;
    Puff *s = &w->smoke[w->nsmoke++];
    for (int k = 0; k < 3; k++) s->pos[k] = at[k] + (rng_f(w) - 0.5f) * spread;
    s->vel[0] = (rng_f(w) - 0.5f) * 5.0f;
    s->vel[1] = 1.0f + rng_f(w) * 3.0f;
    s->vel[2] = (rng_f(w) - 0.5f) * 5.0f;
    s->max = fire ? 0.5f + rng_f(w) * 0.6f : 1.0f + rng_f(w) * 1.6f;
    s->radius = radius * (0.6f + rng_f(w) * 0.7f);
    s->life = s->max;
    s->fire = fire;
}

bool flammable(uint8_t m) {
    return m == WOOD || m == DARKWOOD || m == PARQUET || m == BOOKS || m == GOODS || m == CARPET || m == LEAF || m == TRUNK || m == ROOF;
}
void ignite(World *w, int i) {
    if (w->nburn >= MAX_BURN || !flammable(w->v[i])) return;
    uint8_t m = w->v[i];
    float life = m == LEAF ? 1.0f : m == CARPET || m == BOOKS || m == GOODS ? 2.5f : 4.5f;
    w->burn[w->nburn++] = (Burn){i, 0, life * (0.7f + rng_f(w) * 0.8f), m};
    w->v[i] = BURNING;
}
/* бочка с топливом: взрыв с маленькой задержкой, чтобы шла цепная реакция */
static void queue_barrel(World *w, int i) {
    int x, y, z;
    coords(i, &x, &y, &z);
    for (int k = 0; k < w->npending; k++) {
        float dx = w->pending[k].pos[0] - x, dy = w->pending[k].pos[1] - y, dz = w->pending[k].pos[2] - z;
        if (dx * dx + dy * dy + dz * dz < 25) return;
    }
    if (w->npending < 16) w->pending[w->npending++] = (Pending){{x + 0.5f, y + 0.5f, z + 0.5f}, 0.1f + rng_f(w) * 0.15f};
}
/* кубик разрушен ударом: осколки, звук взрыва бочки */
void break_voxel(World *w, int i) {
    uint8_t m = w->v[i];
    if (m == AIR) return;
    if (m == BARREL) queue_barrel(w, i);
    int x, y, z;
    coords(i, &x, &y, &z);
    w->v[i] = AIR;
    if (rng_next(w) % 100 < 30) {
        float from[3] = {(float)x, y + 2.0f, (float)z};
        cell_debris(w, i, m, from, 6.0f);
    }
}
static void crush_weak_layers(World *w) {
    for (int r = 0; r < w->nregions; r++) {
        Region cr = w->region[r];
        const Region *g = &cr;
        if (cr.x0 < 0) cr.x0 = 0;
        if (cr.z0 < 0) cr.z0 = 0;
        if (cr.x1 > SX - 1) cr.x1 = SX - 1;
        if (cr.z1 > SZ - 1) cr.z1 = SZ - 1;
        if (cr.x0 > cr.x1 || cr.z0 > cr.z1) continue;
        int weak = -1;
        layer_loads(w, &w->region[r], w->region[r].limit, &weak);
        if (weak < 0) continue;
        for (int z = g->z0; z <= g->z1; z++)
            for (int i = IDX(g->x0, weak, z); i <= IDX(g->x1, weak, z); i++) {
                uint8_t m = w->v[i];
                if (m == AIR) continue;
                w->v[i] = AIR;
                int x, y, zz;
                coords(i, &x, &y, &zz);
                float from[3] = {(float)x, (float)weak - 1.0f, (float)zz};
                if (rng_next(w) % 3 == 0) cell_debris(w, i, m, from, 4.0f);
            }
        w->dirty = true;
    }
    if (w->dirty) settle_loose(w);
}
static void settle(World *w) {
    w->dirty = false;
    settle_loose(w);
}
int blast(World *w, const float c[3], float r) {
    int removed = 0, big = (int)ceilf(r * 1.9f);
    int cx = (int)c[0], cy = (int)c[1], cz = (int)c[2];
    int y0 = cy - big > GROUND ? cy - big : GROUND, y1 = cy + big < SY - 1 ? cy + big : SY - 1;
    uint8_t hit = 0;
    drone_blast(w, c, r);
    bot_blast(w, c, r);
    car_blast(w, c, r); /* припаркованные машины становятся живыми и разлетаются */
    for (int y = y0; y <= y1; y++)
        for (int z = cz - big; z <= cz + big; z++)
            for (int x = cx - big; x <= cx + big; x++) {
                if (!inside(x, y, z)) continue;
                int i = IDX(x, y, z);
                uint8_t m = w->v[i];
                if (m == AIR) continue;
                float k = m == GLASS || m == LAMP ? 1.45f : m == WOOD || (m >= DARKWOOD && m <= GOODS) ? 1.2f
                          : m == CONCRETE ? 0.85f : m == METAL ? 0.72f : 1.0f;
                float dx = x + 0.5f - c[0], dy = y + 0.5f - c[1], dz = z + 0.5f - c[2];
                float dist = sqrtf(dx * dx + dy * dy + dz * dz);
                if (dist <= r * k) {
                    if (m == BARREL) queue_barrel(w, i);
                    w->v[i] = AIR;
                    hit = m;
                    removed++;
                    if (rng_next(w) % 4 == 0) cell_debris(w, i, m, c, r * 3.0f);
                } else if (r > 4.0f) {
                    /* вокруг взрыва — огонь, бочки детонируют */
                    if (dist <= r * 1.5f && m == BARREL) queue_barrel(w, i);
                    else if (dist <= r * 1.75f && flammable(m) && rng_next(w) % 100 < 9) ignite(w, i);
                }
            }
    if (r > 4.0f) {
        /* ударная волна: стёкла и плафоны в радиусе втрое больше воронки бьются, чем дальше, тем реже */
        int reach = (int)ceilf(r * 3.4f);
        int wy0 = cy - reach > GROUND ? cy - reach : GROUND, wy1 = cy + reach < SY - 1 ? cy + reach : SY - 1;
        for (int y = wy0; y <= wy1; y++)
            for (int z = cz - reach; z <= cz + reach; z++)
                for (int x = cx - reach; x <= cx + reach; x++) {
                    if (!inside(x, y, z)) continue;
                    int i = IDX(x, y, z);
                    uint8_t m = w->v[i];
                    if (m != GLASS && m != LAMPGLASS) continue;
                    float dx = x + 0.5f - c[0], dy = y + 0.5f - c[1], dz = z + 0.5f - c[2];
                    float t = sqrtf(dx * dx + dy * dy + dz * dz) / (r * 3.4f);
                    if (t >= 1.0f || rng_f(w) < t * t) continue;
                    w->v[i] = AIR;
                    removed++;
                    if (rng_next(w) % 3 == 0) cell_debris(w, i, m, c, r * 1.4f);
                }
    }
    if (removed) {
        phys_wake(w, c, r + 3);
        settle(w);
    }
    phys_blast(w, c, r); /* после отделения, чтобы новые куски тоже разлетелись */
    water_splash(w, c, r);
    if (r > 4.0f) {
        bool near = false;
        for (int f = 0; f < w->nflash; f++) {
            float d = 0;
            for (int k = 0; k < 3; k++) d += (w->flash[f].pos[k] - c[k]) * (w->flash[f].pos[k] - c[k]);
            if (d < 196.0f) near = true;
        }
        if (!near && w->nflash < 3) w->flash[w->nflash++] = (Flash){{c[0], c[1], c[2]}, 0.45f};
        for (int n = 0; n < 26; n++) puff(w, c, r * 0.9f, r * 0.35f, n < 10);
        emit(w, EV_BLAST, c, clampf(r / 7.0f, 0.5f, 1), hit);
    }
    if (removed) {
        if (r <= 4.0f) {
            puff(w, c, 1.0f, 0.8f, false);
            emit(w, EV_BREAK, c, 0.5f, hit);
        }
    }
    return removed;
}
void after_damage(World *w) { crush_weak_layers(w); }

static void burn_step(World *w) {
    const float tick = 0.25f;
    int keep = 0, n = w->nburn;
    for (int q = 0; q < n; q++) {
        Burn b = w->burn[q];
        if (w->v[b.i] != BURNING) continue; /* выбило взрывом */
        b.time += tick;
        int x, y, z;
        coords(b.i, &x, &y, &z);
        if (b.time > 0.5f && rng_next(w) % 100 < (b.was == LEAF ? 38u : 12u)) {
            const int nb[7][3] = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}, {0, 2, 0}};
            const int *d = nb[rng_next(w) % 7];
            if (inside(x + d[0], y + d[1], z + d[2])) {
                int j = IDX(x + d[0], y + d[1], z + d[2]);
                if (w->v[j] == BARREL) queue_barrel(w, j);
                else if (flammable(w->v[j])) ignite(w, j);
            }
        }
        float p[3] = {x + 0.5f, y + 1.2f, z + 0.5f};
        if (rng_next(w) % 100 < 7) puff(w, p, 0.6f, 0.7f, true);
        else if (rng_next(w) % 100 < 3) puff(w, p, 1.0f, 1.3f, false);
        if (b.time >= b.life) {
            w->v[b.i] = AIR;
            w->burnt = true;
            continue;
        }
        w->burn[keep++] = b;
    }
    /* новые очаги, добавленные во время обхода */
    for (int q = n; q < w->nburn; q++) w->burn[keep++] = w->burn[q];
    w->nburn = keep;
    if (w->nburn) {
        const Burn *b = &w->burn[rng_next(w) % (unsigned)w->nburn];
        int x, y, z;
        coords(b->i, &x, &y, &z);
        float p[3] = {(float)x, (float)y, (float)z};
        emit(w, EV_IGNITE, p, clampf(w->nburn / 60.0f, 0.2f, 1), 0);
    }
}

float world_step(World *w, float dt) {
    rubble_budget = 6;
    /* отложенные взрывы бочек */
    for (int q = 0; q < w->npending; q++) {
        w->pending[q].delay -= dt;
        if (w->pending[q].delay > 0) continue;
        float c[3];
        memcpy(c, w->pending[q].pos, 12);
        w->pending[q--] = w->pending[--w->npending];
        for (int y = (int)c[1] - 4; y <= (int)c[1] + 4; y++)
            for (int z = (int)c[2] - 2; z <= (int)c[2] + 2; z++)
                for (int x = (int)c[0] - 2; x <= (int)c[0] + 2; x++)
                    if (inside(x, y, z) && w->v[IDX(x, y, z)] == BARREL) w->v[IDX(x, y, z)] = AIR;
        blast(w, c, 7.0f);
        crush_weak_layers(w);
    }
    float shake = 0;
    for (int f = 0; f < w->nflash; f++)
        if (w->flash[f].life > 0.4f) shake = 0.8f;
    float hit = phys_step(w, dt);
    if (hit > shake) shake = hit;
    w->burn_tick += dt;
    if (w->burn_tick >= 0.25f) {
        w->burn_tick = 0;
        burn_step(w);
    }
    w->settle_wait += dt;
    if ((w->dirty || w->burnt) && w->settle_wait > 0.3f) {
        w->settle_wait = 0;
        w->burnt = false;
        settle(w);
        crush_weak_layers(w);
    }
    int m = 0;
    for (int i = 0; i < w->nsmoke; i++) {
        Puff s = w->smoke[i];
        s.life -= dt;
        for (int k = 0; k < 3; k++) { s.pos[k] += s.vel[k] * dt; s.vel[k] *= 1.0f - 1.4f * dt; }
        s.vel[1] += 1.6f * dt;
        s.radius += dt * 1.8f;
        if (s.life > 0) w->smoke[m++] = s;
    }
    w->nsmoke = m;
    m = 0;
    for (int i = 0; i < w->nflash; i++) {
        w->flash[i].life -= dt;
        if (w->flash[i].life > 0) w->flash[m++] = w->flash[i];
    }
    w->nflash = m;
    m = 0;
    for (int i = 0; i < w->ndebris; i++) {
        Debris d = w->debris[i];
        d.life -= dt;
        d.vel[1] -= 30.0f * dt;
        float n[3];
        for (int k = 0; k < 3; k++) n[k] = d.pos[k] + d.vel[k] * dt;
        int x = (int)n[0], y = (int)n[1], z = (int)n[2];
        if (water_at(w, n)) {
            if (d.mat == WATER) continue; /* капля вернулась в воду */
            for (int k = 0; k < 3; k++) d.vel[k] *= 1.0f - 5.0f * dt;
            d.vel[1] += 36.0f * dt; /* мелочь всплывает */
            d.life += dt * 0.7f;
        }
        bool hit = n[1] < GROUND || (inside(x, y, z) && w->v[IDX(x, y, z)] != AIR);
        if (hit) {
            d.vel[0] *= 0.6f; d.vel[1] *= -0.3f; d.vel[2] *= 0.6f;
            if (d.vel[0] * d.vel[0] + d.vel[1] * d.vel[1] + d.vel[2] * d.vel[2] < 16.0f && rubble_settle(w, &d)) continue;
        } else memcpy(d.pos, n, sizeof n);
        if (d.life > 0) w->debris[m++] = d;
        else if (rng_next(w) % 4 == 0) rubble_settle(w, &d); /* срок вышел: часть обломков остаётся щебнем */
    }
    w->ndebris = m;
    water_step(w, dt);
    car_update(w, dt);
    drone_update(w, dt);
    uav_update(w, dt);
    bots_update(w, dt);
    return shake;
}
