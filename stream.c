/* Подгрузка мира: окно SX×SZ в памяти движется по большому городу. Мир нарезан на куски 128×128.
   Кусок, который окно покидает, сжимается и ложится в хранилище вместе с постройками (области, лампы,
   гидранты, припаркованные машины); кусок, в который окно входит, берётся оттуда или строится заново. */
#include "core.h"
#include "sys.h"


#define WCX (SX / CH)
#define WCZ (SZ / CH)
#define NCX (CHUNK_X1 - CHUNK_X0)
#define NCZ (CHUNK_Z1 - CHUNK_Z0)

typedef struct { int x, z; uint8_t paint, heading, type; } CarRec;
typedef struct {
    bool have;
    int top, len;
    uint8_t *rle;       /* пары: материал, длина (2 байта) — слои от GROUND до top */
    int nreg, nlamp, nsrc, ncar;
    Region *reg;        /* координаты считаются от угла куска */
    int (*lamp)[3];
    Source *src;
    CarRec *car;
    int nbot;
    int (*bot)[2];      /* солдаты, стоявшие в куске */
} Chunk;
static Chunk store[NCX * NCZ];
static size_t stored_bytes;

static Chunk *chunk_at(int gcx, int gcz) {
    if (gcx < CHUNK_X0 || gcx >= CHUNK_X1 || gcz < CHUNK_Z0 || gcz >= CHUNK_Z1) return 0;
    return &store[(gcz - CHUNK_Z0) * NCX + (gcx - CHUNK_X0)];
}
static void chunk_free(Chunk *c) {
    free(c->rle); free(c->reg); free(c->lamp); free(c->src); free(c->car); free(c->bot);
    stored_bytes -= (size_t)c->len;
    memset(c, 0, sizeof *c);
}
void stream_begin(World *w) {
    stream_end();
    w->stream = true;
    w->ox = w->oz = 0;
}
void stream_end(void) {
    for (int i = 0; i < NCX * NCZ; i++) {
        free(store[i].rle); free(store[i].reg); free(store[i].lamp); free(store[i].src); free(store[i].car); free(store[i].bot);
        memset(&store[i], 0, sizeof store[i]);
    }
    stored_bytes = 0;
}
int stream_stored(void) {
    int n = 0;
    for (int i = 0; i < NCX * NCZ; i++) n += store[i].have;
    return n;
}
size_t stream_bytes(void) { return stored_bytes; }

/* ---- сжатие вокселей куска ---- */
static void evict_voxels(const World *w, Chunk *c, int bx, int bz) {
    int top = GROUND;
    for (int y = SY - 1; y >= GROUND && top == GROUND; y--)
        for (int z = 0; z < CH && top == GROUND; z++) {
            const uint8_t *row = &w->v[IDX(bx, y, bz + z)];
            for (int x = 0; x < CH; x++)
                if (row[x]) { top = y + 1; break; }
        }
    size_t cap = 4096, n = 0;
    uint8_t *out = malloc(cap);
    int cur = -1;
    unsigned run = 0;
#define PUT(m, r) do { if (n + 3 > cap) { cap *= 2; out = realloc(out, cap); } out[n++] = (uint8_t)(m); out[n++] = (uint8_t)((r) & 255); out[n++] = (uint8_t)((r) >> 8); } while (0)
    for (int y = 0; y < top; y++)
        for (int z = 0; z < CH; z++) {
            const uint8_t *row = &w->v[IDX(bx, y, bz + z)];
            for (int x = 0; x < CH; x++) {
                if (row[x] == cur && run < 65535) { run++; continue; }
                if (run) PUT(cur, run);
                cur = row[x];
                run = 1;
            }
        }
    if (run) PUT(cur, run);
#undef PUT
    c->rle = realloc(out, n ? n : 1);
    c->len = (int)n;
    c->top = top;
    stored_bytes += n;
}
static void clear_chunk(World *w, int bx, int bz) {
    for (int y = 0; y < SY; y++)
        for (int z = 0; z < CH; z++) memset(&w->v[IDX(bx, y, bz + z)], y < GROUND ? EARTH : AIR, CH);
}
static void load_voxels(World *w, const Chunk *c, int bx, int bz) {
    clear_chunk(w, bx, bz);
    long pos = 0, total = (long)c->top * CH * CH;
    for (int k = 0; k + 2 < c->len && pos < total; k += 3) {
        uint8_t m = c->rle[k];
        long run = c->rle[k + 1] | (c->rle[k + 2] << 8);
        while (run > 0 && pos < total) {
            int x = (int)(pos % CH), z = (int)(pos / CH % CH), y = (int)(pos / (CH * CH));
            long n = CH - x < run ? CH - x : run;
            if (pos + n > total) n = total - pos;
            memset(&w->v[IDX(bx + x, y, bz + z)], m, (size_t)n);
            pos += n;
            run -= n;
        }
    }
}

/* ---- сдвиг массива окна: new(x, z) = old(x + sx, z + sz) ----
   По x двигаем слой целиком одним куском: в освобождённых столбцах окажется чужое, но туда тут же загружается новый кусок.
   Для воды такие столбцы и строки обнуляем сами. */
static void shift_array(uint8_t *a, int sx, int sz, bool zero) {
    for (int y = 0; y < SY; y++) {
        uint8_t *L = a + (size_t)y * SX * SZ;
        if (sz > 0) {
            memmove(L, L + (size_t)sz * SX, (size_t)(SZ - sz) * SX);
            if (zero) memset(L + (size_t)(SZ - sz) * SX, 0, (size_t)sz * SX);
        } else if (sz < 0) {
            memmove(L + (size_t)(-sz) * SX, L, (size_t)(SZ + sz) * SX);
            if (zero) memset(L, 0, (size_t)(-sz) * SX);
        }
        if (sx > 0) {
            memmove(L, L + sx, (size_t)SX * SZ - (size_t)sx);
            if (zero) for (int z = 0; z < SZ; z++) memset(L + (size_t)z * SX + SX - sx, 0, (size_t)sx);
        } else if (sx < 0) {
            memmove(L - sx, L, (size_t)SX * SZ + (size_t)sx);
            if (zero) for (int z = 0; z < SZ; z++) memset(L + (size_t)z * SX, 0, (size_t)(-sx));
        }
    }
}

static bool in_chunk(int x, int z, int ci, int cj) {
    return x >= ci * CH && x < (ci + 1) * CH && z >= cj * CH && z < (cj + 1) * CH;
}

/* кусок покидает окно: всё, что к нему привязано, уходит в хранилище */
static void evict(World *w, int ci, int cj) {
    int gcx = w->ox / CH + ci, gcz = w->oz / CH + cj;
    Chunk *c = chunk_at(gcx, gcz);
    if (!c) return;
    int bx = ci * CH, bz = cj * CH;
    if (c->have) chunk_free(c);
    evict_voxels(w, c, bx, bz);
    c->have = true;
    /* области */
    int n = 0, keep = 0;
    for (int r = 0; r < w->nregions; r++) n += in_chunk((w->region[r].x0 + w->region[r].x1) / 2, (w->region[r].z0 + w->region[r].z1) / 2, ci, cj);
    c->reg = malloc(sizeof(Region) * (size_t)(n ? n : 1));
    for (int r = 0; r < w->nregions; r++) {
        Region g = w->region[r];
        if (in_chunk((g.x0 + g.x1) / 2, (g.z0 + g.z1) / 2, ci, cj)) {
            g.x0 -= bx; g.x1 -= bx; g.z0 -= bz; g.z1 -= bz;
            c->reg[c->nreg++] = g;
        } else w->region[keep++] = g;
    }
    w->nregions = keep;
    /* лампы */
    n = 0;
    for (int l = 0; l < w->nlamps; l++) n += in_chunk(w->lamp[l][0], w->lamp[l][2], ci, cj);
    c->lamp = malloc(sizeof(int[3]) * (size_t)(n ? n : 1));
    keep = 0;
    for (int l = 0; l < w->nlamps; l++) {
        int *p = w->lamp[l];
        if (in_chunk(p[0], p[2], ci, cj)) {
            c->lamp[c->nlamp][0] = p[0] - bx; c->lamp[c->nlamp][1] = p[1]; c->lamp[c->nlamp][2] = p[2] - bz;
            c->nlamp++;
        } else { w->lamp[keep][0] = p[0]; w->lamp[keep][1] = p[1]; w->lamp[keep][2] = p[2]; keep++; }
    }
    w->nlamps = keep;
    /* гидранты */
    n = 0;
    for (int s = 0; s < w->nsource; s++) n += in_chunk(w->source[s].x, w->source[s].z, ci, cj);
    c->src = malloc(sizeof(Source) * (size_t)(n ? n : 1));
    keep = 0;
    for (int s = 0; s < w->nsource; s++) {
        Source q = w->source[s];
        if (in_chunk(q.x, q.z, ci, cj)) {
            q.x -= bx; q.z -= bz;
            c->src[c->nsrc++] = q;
        } else w->source[keep++] = q;
    }
    w->nsource = keep;
    /* солдаты ПВО: запоминаем, где стояли; в окне их не остаётся */
    c->bot = malloc(sizeof(int[2]) * MAX_BOTS);
    for (int k = 0; k < MAX_BOTS; k++) {
        Bot *b = &w->bot[k];
        if (!b->on || !in_chunk((int)b->pos[0], (int)b->pos[2], ci, cj)) continue;
        c->bot[c->nbot][0] = (int)b->pos[0] - bx; c->bot[c->nbot][1] = (int)b->pos[2] - bz;
        c->nbot++;
        if (w->body[b->body].used) body_free(w, b->body);
        b->on = false;
    }
    /* припаркованные машины: их кубики уже в слое куска; живые и разбитые просто пропадают */
    n = 0;
    for (int k = 0; k < w->ncar; k++) n += w->car[k].state == CAR_PARKED && in_chunk(w->car[k].x, w->car[k].z, ci, cj);
    c->car = malloc(sizeof(CarRec) * (size_t)(n ? n : 1));
    for (int k = 0; k < w->ncar; k++) {
        Car *q = &w->car[k];
        if (q->state == CAR_NONE || !in_chunk(q->x, q->z, ci, cj)) continue;
        if (q->state == CAR_PARKED) c->car[c->ncar++] = (CarRec){q->x - bx, q->z - bz, q->paint, q->heading, q->type};
        else if (q->driven) continue; /* за рулём игрок: машина остаётся */
        else if (q->body >= 0 && w->body[q->body].used) body_free(w, q->body);
        q->state = CAR_NONE;
    }
}

static void load(World *w, int ci, int cj) {
    int gcx = w->ox / CH + ci, gcz = w->oz / CH + cj, bx = ci * CH, bz = cj * CH;
    Chunk *c = chunk_at(gcx, gcz);
    if (!c || !c->have) {
        clear_chunk(w, bx, bz);
        gen_chunk(w, gcx, gcz, bx, bz);
        return;
    }
    load_voxels(w, c, bx, bz);
    for (int r = 0; r < c->nreg && w->nregions < MAX_REGIONS; r++) {
        Region g = c->reg[r];
        g.x0 += bx; g.x1 += bx; g.z0 += bz; g.z1 += bz;
        w->region[w->nregions++] = g;
    }
    for (int l = 0; l < c->nlamp && w->nlamps < MAX_LAMPS; l++) {
        w->lamp[w->nlamps][0] = c->lamp[l][0] + bx; w->lamp[w->nlamps][1] = c->lamp[l][1]; w->lamp[w->nlamps][2] = c->lamp[l][2] + bz;
        w->nlamps++;
    }
    for (int s = 0; s < c->nsrc && w->nsource < MAX_SOURCES; s++) {
        Source q = c->src[s];
        q.x += bx; q.z += bz;
        w->source[w->nsource++] = q;
    }
    if (c->nbot) {
        int spots[MAX_BOTS][2];
        for (int k = 0; k < c->nbot; k++) { spots[k][0] = c->bot[k][0] + bx; spots[k][1] = c->bot[k][1] + bz; }
        bots_spawn(w, spots, c->nbot);
    }
    for (int k = 0; k < c->ncar; k++) car_register_type(w, c->car[k].x + bx, c->car[k].z + bz, c->car[k].paint, c->car[k].heading, c->car[k].type);
    chunk_free(c); /* дальше кусок живёт в окне; при выходе запишется заново */
}

/* ---- перевод координат всех сущностей ---- */
void world_translate(World *w, int dx, int dz) {
    const float fx = (float)dx, fz = (float)dz;
    for (int i = 0; i < MAX_BODIES; i++) {
        Body *b = &w->body[i];
        if (!b->used) continue;
        b->pos[0] -= fx; b->pos[2] -= fz;
        b->lo[0] -= fx; b->lo[2] -= fz; b->hi[0] -= fx; b->hi[2] -= fz;
        if (b->pos[0] < -6 || b->pos[0] > SX + 6 || b->pos[2] < -6 || b->pos[2] > SZ + 6) {
            if (b->car > 0 && b->car <= w->ncar && !w->car[b->car - 1].driven) w->car[b->car - 1].state = CAR_NONE;
            body_free(w, i);
        }
    }
    for (int k = 0; k < w->ncar; k++) { w->car[k].x -= dx; w->car[k].z -= dz; }
    int keep = 0;
    for (int i = 0; i < w->ndebris; i++) {
        Debris d = w->debris[i];
        d.pos[0] -= fx; d.pos[2] -= fz;
        if (d.pos[0] >= 0 && d.pos[0] < SX && d.pos[2] >= 0 && d.pos[2] < SZ) w->debris[keep++] = d;
    }
    w->ndebris = keep;
    keep = 0;
    for (int i = 0; i < w->nsmoke; i++) {
        Puff p = w->smoke[i];
        p.pos[0] -= fx; p.pos[2] -= fz;
        if (p.pos[0] >= 0 && p.pos[0] < SX && p.pos[2] >= 0 && p.pos[2] < SZ) w->smoke[keep++] = p;
    }
    w->nsmoke = keep;
    keep = 0;
    for (int i = 0; i < w->nflash; i++) {
        Flash f = w->flash[i];
        f.pos[0] -= fx; f.pos[2] -= fz;
        w->flash[keep++] = f;
    }
    w->nflash = keep;
    for (int i = 0; i < w->npending; i++) { w->pending[i].pos[0] -= fx; w->pending[i].pos[2] -= fz; }
    w->nevent = 0;
    for (int l = 0; l < w->nlamps; l++) { w->lamp[l][0] -= dx; w->lamp[l][2] -= dz; }
    for (int r = 0; r < w->nregions; r++) { w->region[r].x0 -= dx; w->region[r].x1 -= dx; w->region[r].z0 -= dz; w->region[r].z1 -= dz; }
    for (int s = 0; s < w->nsource; s++) { w->source[s].x -= dx; w->source[s].z -= dz; }
    /* огонь: номера клеток */
    keep = 0;
    for (int q = 0; q < w->nburn; q++) {
        Burn b = w->burn[q];
        int x = b.i % SX - dx, y = b.i / (SX * SZ), z = b.i / SX % SZ - dz;
        if (!inside(x, y, z)) continue;
        b.i = IDX(x, y, z);
        w->burn[keep++] = b;
    }
    w->nburn = keep;
    /* дрон, шахеды, солдаты */
    Drone *d = &w->drone;
    d->pilot[0] -= fx; d->pilot[2] -= fz; d->home[0] -= fx; d->home[2] -= fz; d->hold[0] -= fx; d->hold[2] -= fz;
    if (d->on && !w->body[d->body].used) { d->on = d->armed = d->controlled = false; }
    for (int k = 0; k < MAX_UAV; k++) {
        Uav *u = &w->uav[k];
        if (!u->on) continue;
        u->pos[0] -= fx; u->pos[2] -= fz; u->target[0] -= fx; u->target[2] -= fz;
        if (!w->body[u->body].used) u->on = false;
    }
    w->threat[0] -= fx; w->threat[2] -= fz;
    for (int k = 0; k < MAX_BOTS; k++) {
        Bot *b = &w->bot[k];
        if (!b->on) continue;
        b->pos[0] -= fx; b->pos[2] -= fz; b->home[0] -= fx; b->home[2] -= fz; b->go[0] -= fx; b->go[1] -= fz;
        if (!w->body[b->body].used) b->on = false;
    }
}

bool stream_shift(World *w, int dcx, int dcz) {
    if (!w->stream || (!dcx && !dcz)) return false;
    /* 1. кто уходит */
    for (int j = 0; j < WCZ; j++)
        for (int i = 0; i < WCX; i++) {
            int ni = i - dcx, nj = j - dcz;
            if (ni < 0 || ni >= WCX || nj < 0 || nj >= WCZ) evict(w, i, j);
        }
    /* 2. сдвиг данных */
    int sx = dcx * CH, sz = dcz * CH;
    shift_array(w->v, sx, sz, false);
    if (w->nwet) {
        shift_array(w->water, sx, sz, true);
        water_rebuild(w);
    }
    /* 3. сущности */
    world_translate(w, sx, sz);
    w->ox += sx;
    w->oz += sz;
    /* 4. кто приходит */
    for (int j = 0; j < WCZ; j++)
        for (int i = 0; i < WCX; i++) {
            int oi = i + dcx, oj = j + dcz;
            if (oi < 0 || oi >= WCX || oj < 0 || oj >= WCZ) load(w, i, j);
        }
    int top = GROUND;
    for (int y = SY - 1; y >= GROUND && top == GROUND; y--) {
        const uint8_t *L = &w->v[(size_t)y * SX * SZ];
        for (size_t k = 0; k < (size_t)SX * SZ; k++)
            if (L[k]) { top = y + 1; break; }
    }
    w->top = top;
    return true;
}
