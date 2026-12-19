/* Дрон: квадрокоптер из кубиков с тремя режимами полёта, возвратом домой, батареей и связью. */
#include "core.h"
/* на телефоне нет math.h: недостающие функции выражаем через те, что есть в sys.h */
static inline float d_min(float a, float b) { return a < b ? a : b; }
static inline float d_max(float a, float b) { return a > b ? a : b; }
static inline float d_tan(float x) { return sinf(x) / cosf(x); }
static inline float d_acos(float c) { return atan2f(sqrtf(d_max(0, 1 - c * c)), c); }
static inline float d_asin(float x) { return atan2f(x, sqrtf(d_max(0, 1 - x * x))); }

#define GRAV 32.0f /* как в phys.c */
#define TMAX_G 2.8f /* тяга в «же» при полном заряде */

static inline float dot(const float *a, const float *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
static inline void cross(const float *a, const float *b, float *o) {
    o[0] = a[1] * b[2] - a[2] * b[1];
    o[1] = a[2] * b[0] - a[0] * b[2];
    o[2] = a[0] * b[1] - a[1] * b[0];
}
static float smooth(float a, float b, float x) {
    float t = clampf((x - a) / (b - a), 0, 1);
    return t * t * (3 - 2 * t);
}

/* профиль чувствительности: 0 мягко, 1 средне (по умолчанию), 2 резко; в Drone хранится со сдвигом, чтобы нулевая память давала «средне» */
int drone_rates(const Drone *d) { return d->rates ? (d->rates - 1) % 3 : 1; }
const char *drone_rates_name(const Drone *d) {
    static const char *const names[3] = {"МЯГКО", "СРЕДНЕ", "РЕЗКО"};
    return names[drone_rates(d)];
}

const char *drone_mode_name(int mode) {
    static const char *const names[DM_MODES] = {"АВТО", "СТАБ", "FPV"};
    return names[mode % DM_MODES];
}

static const int TILT_DEG[6] = {-45, -20, 0, 15, 30, 45};
int drone_tilt_deg(int index) { return TILT_DEG[index % 6]; }

/* крестовина 5×5: лучи по осям, лопасти на концах, нос — красный (вперёд это -z) */
static void model(uint8_t out[DRONE_D * DRONE_H * DRONE_W]) {
#define M(x, y, z) out[(x) + (y) * DRONE_W + (z) * DRONE_W * DRONE_H]
    memset(out, AIR, DRONE_W * DRONE_H * DRONE_D);
    for (int i = 0; i < 5; i++) { M(i, 0, 2) = BLACK; M(2, 0, i) = BLACK; }
    M(2, 0, 2) = METAL;
    M(2, 1, 2) = YELLOW;
    M(0, 1, 2) = WHITE; M(4, 1, 2) = WHITE; M(2, 1, 4) = WHITE;
    M(2, 1, 0) = RED;
#undef M
}

static Body *body_of(World *w) {
    Drone *d = &w->drone;
    if (!d->on) return 0;
    Body *b = &w->body[d->body];
    if (!b->used || !b->drone) {
        d->on = d->armed = d->controlled = false;
        return 0;
    }
    return b;
}
static const Body *body_of_const(const World *w) { return body_of((World *)w); }

bool drone_center(const World *w, float out[3]) {
    const Body *b = body_of_const(w);
    if (!b) return false;
    memcpy(out, b->pos, 12);
    return true;
}

bool drone_free(const World *w, const float pos[3]) {
    for (int z = (int)floorf(pos[2] - 3); z <= (int)floorf(pos[2] + 3); z++)
        for (int y = (int)floorf(pos[1] - 0.9f); y <= (int)floorf(pos[1] + 1.4f); y++)
            for (int x = (int)floorf(pos[0] - 3); x <= (int)floorf(pos[0] + 3); x++)
                if (!inside(x, y, z) || w->v[IDX(x, y, z)] != AIR) return false;
    return true;
}

bool drone_spawn(World *w, const float pos[3], float yaw) {
    Drone *d = &w->drone;
    if (d->on && d->body >= 0 && d->body < MAX_BODIES && w->body[d->body].used && w->body[d->body].drone) body_free(w, d->body);
    static uint8_t vox[DRONE_W * DRONE_H * DRONE_D];
    model(vox);
    float a = yaw + 3.14159265f, q[4] = {0, sinf(a * 0.5f), 0, cosf(a * 0.5f)}, origin[3] = {pos[0] - 2.5f, pos[1] - 1, pos[2] - 2.5f};
    int i = body_spawn(w, vox, DRONE_W, DRONE_H, DRONE_D, origin, q, 0);
    w->body[i].drone = true;
    body_move(w, i, pos, q);
    uint8_t mode = d->mode, tilt = d->tilt;
    int rates = d->rates;
    memset(d, 0, sizeof *d);
    d->rates = rates;
    d->on = true;
    d->body = i;
    d->hp = 100;
    d->battery = 1;
    d->signal = 1;
    d->mode = mode;
    d->tilt = tilt ? tilt : 2;
    d->heading = yaw;
    memcpy(d->home, pos, 12);
    return true;
}

void drone_arm(World *w, bool on) {
    Drone *d = &w->drone;
    Body *b = body_of(w);
    if (!b) return;
    d->armed = on;
    d->holding = d->holding_y = false;
    d->idle = 0;
    d->landed = false;
    d->thrust = 0;
    if (on) { b->asleep = false; b->still = 0; }
}

static void destroy(World *w, int reason);
bool drone_self_destruct(World *w) {
    Drone *d = &w->drone;
    if (!d->on || !d->armed || !body_of(w)) return false;
    destroy(w, DR_SELF);
    return true;
}

void drone_return(World *w, bool on, bool forced) {
    Drone *d = &w->drone;
    Body *b = body_of(w);
    if (!b || !d->armed) return;
    if (!on) {
        if (d->forced) return;
        d->rth = false;
        d->holding = d->holding_y = false;
        return;
    }
    if (d->rth) { d->forced |= forced; return; }
    d->rth = true;
    d->forced = forced;
    d->phase = 0;
    d->rth_alt = 0; /* пересчитается в update */
}

void drone_attitude(const World *w, float *roll, float *pitch) {
    const Body *b = body_of_const(w);
    *roll = *pitch = 0;
    if (!b) return;
    *pitch = d_asin(clampf(-b->rot[5], -1, 1));
    *roll = d_asin(clampf(-b->rot[3], -1, 1));
}

/* камера на носу: в акро жёстко привязана к корпусу, в остальных режимах стабилизирована по горизонту */
void drone_camera(const World *w, Camera *cam) {
    const Drone *d = &w->drone;
    const Body *b = body_of_const(w);
    if (!b) return;
    float a = (float)TILT_DEG[d->tilt % 6] * 0.0174533f;
    float up[3] = {b->rot[1], b->rot[4], b->rot[7]}, fwd[3] = {-b->rot[2], -b->rot[5], -b->rot[8]}, right[3] = {b->rot[0], b->rot[3], b->rot[6]};
    if (d->mode == DM_ACRO && d->controlled) {
        cam->full = true;
        for (int k = 0; k < 3; k++) {
            cam->f[k] = fwd[k] * cosf(a) + up[k] * sinf(a);
            cam->u[k] = up[k] * cosf(a) - fwd[k] * sinf(a);
            cam->r[k] = right[k];
            cam->pos[k] = b->pos[k] + fwd[k] * 3.2f + up[k] * 0.9f;
        }
        return;
    }
    cam->full = false;
    float pitch = d_asin(clampf(fwd[1], -1, 1)), roll = d_asin(clampf(right[1], -1, 1));
    cam->yaw = d->heading;
    cam->pitch = clampf(a + pitch * 0.3f, -1.4f, 1.4f);
    cam->roll = roll * 0.3f;
    float h[3] = {sinf(d->heading), 0, cosf(d->heading)};
    for (int k = 0; k < 3; k++) cam->pos[k] = b->pos[k] + h[k] * 3.2f;
    cam->pos[1] = b->pos[1] + 0.9f;
}

/* ---------- полёт ---------- */
static int top_at(const World *w, int x, int z) {
    if (x < 0 || z < 0 || x >= SX || z >= SZ) return GROUND;
    for (int y = (w->top < SY ? w->top : SY - 1); y >= GROUND; y--)
        if (w->v[IDX(x, y, z)] != AIR) return y + 1;
    return GROUND;
}
/* какой высоты стоит самое высокое по пути домой */
static float safe_altitude(const World *w, const float from[3], const float to[3]) {
    float dx = to[0] - from[0], dz = to[2] - from[2], len = sqrtf(dx * dx + dz * dz);
    int n = 2 + (int)(len / 3);
    int best = GROUND;
    for (int i = 0; i <= n; i++) {
        float t = (float)i / n;
        for (int ox = -2; ox <= 2; ox += 2)
            for (int oz = -2; oz <= 2; oz += 2) {
                int h = top_at(w, (int)(from[0] + dx * t) + ox, (int)(from[2] + dz * t) + oz);
                if (h > best) best = h;
            }
    }
    return clampf((float)best + 7, 12, 58);
}

/* автопилот: скорость по горизонтали, вертикальная скорость, скорость рыскания */
static void autopilot(const World *w, Drone *d, const Body *b, float vdes[2], float *vz, float *yaw_rate) {
    float dx = d->home[0] - b->pos[0], dz = d->home[2] - b->pos[2], dist = sqrtf(dx * dx + dz * dz);
    vdes[0] = vdes[1] = *vz = *yaw_rate = 0;
    if (d->unstick > 0) { /* отходим от препятствия, продолжая лезть вверх */
        vdes[0] = d->esc[0] * 8;
        vdes[1] = d->esc[1] * 8;
        *vz = d->unstick > 1.0f ? -4.0f : (d->phase == 2 ? 3.0f : 6.0f); /* сначала вниз и в сторону, потом вверх */
        return;
    }
    if (d->phase == 0) {
        *vz = clampf(1.5f * (d->rth_alt - b->pos[1]), 1, 11);
    } else if (d->phase == 1) {
        float speed = clampf(3 + dist * 0.9f, 0, 24);
        if (dist > 0.01f) { vdes[0] = dx / dist * speed; vdes[1] = dz / dist * speed; }
        *vz = clampf(2.5f * (d->rth_alt - b->pos[1]), -6, 9);
        /* впереди стена — сначала вверх */
        float dir[3] = {vdes[0], 0, vdes[1]}, len = sqrtf(dir[0] * dir[0] + dir[2] * dir[2]);
        if (len > 1) {
            for (int k = 0; k < 3; k++) dir[k] /= len;
            Hit h = cast_ray(w, 0, b->pos, dir, 16, true);
            if (h.ok) { *vz = 10; vdes[0] *= 0.25f; vdes[1] *= 0.25f; }
        }
        float want = atan2f(dx, dz), turn = want - d->heading;
        turn -= 6.2831853f * floorf(turn / 6.2831853f + 0.5f);
        *yaw_rate = clampf(turn * 2.0f, -2.2f, 2.2f);
    } else {
        float k = 1.6f;
        vdes[0] = clampf(dx * k, -7, 7);
        vdes[1] = clampf(dz * k, -7, 7);
        float ground = (float)top_at(w, (int)b->pos[0], (int)b->pos[2]), high = b->pos[1] - 1 - ground;
        *vz = -clampf(1.8f + high * 0.7f, 1.8f, 9) * (dist < 6 ? 1.0f : 0.3f);
    }
}

void drone_forces(World *w, float dt) {
    Drone *d = &w->drone;
    Body *b = body_of(w);
    if (!b || !d->armed) return;
    b->asleep = false;
    b->still = 0;
    float up[3] = {b->rot[1], b->rot[4], b->rot[7]}, fwd[3] = {-b->rot[2], -b->rot[5], -b->rot[8]}, right[3] = {b->rot[0], b->rot[3], b->rot[6]};
    float horizontal = sqrtf(fwd[0] * fwd[0] + fwd[2] * fwd[2]);
    if (horizontal > 0.4f) d->heading = atan2f(fwd[0], fwd[2]);
    float speed = sqrtf(dot(b->vel, b->vel)), drag = 0.55f + 0.011f * speed;
    if (d->hp <= 0 || d->battery <= 0) return; /* моторы молчат */
    float sag = d->battery > 0.08f ? 1.0f : d->battery / 0.08f, tmax = GRAV * TMAX_G * sag;
    bool acro = d->mode == DM_ACRO && d->controlled && !d->rth;
    bool manual = d->controlled && !d->rth;
    float pitch = manual ? d->pitch : 0, roll = manual ? d->roll : 0, yaw = manual ? d->yaw : 0, thr = manual ? d->thr : 0;
    float wdes[3] = {0, 0, 0}, T = 0;
    if (acro) {
        static const float RATE[3] = {6.0f, 8.5f, 12.0f}, YAW[3] = {3.6f, 5.0f, 7.0f};
        const float R = RATE[drone_rates(d)], RY = YAW[drone_rates(d)];
        for (int k = 0; k < 3; k++) wdes[k] = right[k] * pitch * R - fwd[k] * roll * R + up[k] * yaw * RY;
        T = thr >= 0 ? GRAV * (1 + 1.7f * thr) : GRAV * (1 + thr);
    } else {
        float hf[2] = {sinf(d->heading), cosf(d->heading)}, hr[2] = {cosf(d->heading), -sinf(d->heading)};
        float vdes[2] = {0, 0}, vz = 0, rate = yaw * (d->mode == DM_STAB ? 2.8f : 2.4f), want[3];
        bool stab = d->mode == DM_STAB && manual;
        bool sticks_h = fabsf(pitch) + fabsf(roll) > 0.04f, sticks_v = fabsf(thr) > 0.04f;
        if (d->rth) {
            autopilot(w, d, b, vdes, &vz, &rate);
        } else {
            if (!sticks_v) { /* высота держится сама */
                if (!d->holding_y && fabsf(b->vel[1]) < 1.5f) { d->holding_y = true; d->hold[1] = b->pos[1]; }
                vz = d->holding_y ? clampf(3.0f * (d->hold[1] - b->pos[1]), -6, 6) : 0;
            } else {
                d->holding_y = false;
                vz = thr > 0 ? thr * (stab ? 14.0f : 12.0f) : thr * (stab ? 12.0f : 10.0f);
            }
            if (!stab) {
                if (sticks_h) {
                    d->holding = false;
                    vdes[0] = 26 * (pitch * hf[0] + roll * hr[0]);
                    vdes[1] = 26 * (pitch * hf[1] + roll * hr[1]);
                } else {
                    float hs = sqrtf(b->vel[0] * b->vel[0] + b->vel[2] * b->vel[2]);
                    if (!d->holding && hs < 2.0f) { d->holding = true; d->hold[0] = b->pos[0]; d->hold[2] = b->pos[2]; }
                    if (d->holding) {
                        vdes[0] = clampf(1.8f * (d->hold[0] - b->pos[0]), -8, 8);
                        vdes[1] = clampf(1.8f * (d->hold[2] - b->pos[2]), -8, 8);
                    }
                }
            }
        }
        float av = clampf(4.5f * (vz - b->vel[1]), -GRAV * 0.9f, GRAV * 1.6f);
        if (stab) {
            const float tm = 0.87f;
            want[0] = hf[0] * d_tan(pitch * tm) + hr[0] * d_tan(roll * tm);
            want[1] = 1;
            want[2] = hf[1] * d_tan(pitch * tm) + hr[1] * d_tan(roll * tm);
            T = (GRAV + av + drag * b->vel[1]) / d_max(up[1], 0.35f);
        } else {
            float ah[2] = {2.2f * (vdes[0] - b->vel[0]) + drag * b->vel[0], 2.2f * (vdes[1] - b->vel[2]) + drag * b->vel[2]};
            float len = sqrtf(ah[0] * ah[0] + ah[1] * ah[1]), cap = GRAV * 0.84f;
            if (len > cap) { ah[0] *= cap / len; ah[1] *= cap / len; }
            want[0] = ah[0]; want[1] = GRAV + av + drag * b->vel[1]; want[2] = ah[1];
            if (want[1] < 4) want[1] = 4;
            T = want[1] / d_max(up[1], 0.35f);
        }
        float wl = sqrtf(dot(want, want));
        for (int k = 0; k < 3; k++) want[k] /= wl;
        float axis[3], c = clampf(dot(up, want), -1, 1), angle = d_acos(c);
        cross(up, want, axis);
        float al = sqrtf(dot(axis, axis));
        if (al > 1e-4f) {
            float rate_tilt = d_min(angle * 11.0f, 9.0f);
            for (int k = 0; k < 3; k++) wdes[k] = axis[k] / al * rate_tilt;
        } else if (c < 0) { /* вверх ногами: переворачиваем вокруг продольной оси */
            for (int k = 0; k < 3; k++) wdes[k] = fwd[k] * 6;
        }
        wdes[1] += rate;
    }
    if (d->flip > 0) { /* «черепаха»: моторы тянут крыло вверх, дрон перекатывается через него на колёса */
        d->flip -= dt;
        if (up[1] > 0.55f) d->flip = 0;
        for (int k = 0; k < 3; k++) wdes[k] = fwd[k] * 8.5f * d->flip_dir;
        T = up[1] > 0 ? GRAV * 1.15f : 0;
    }
    T = clampf(T, 0, tmax);
    float dw[3], mag;
    for (int k = 0; k < 3; k++) dw[k] = wdes[k] - b->ang[k];
    mag = sqrtf(dot(dw, dw));
    float amax = (acro ? 150.0f : 90.0f) * dt;
    if (mag > amax) for (int k = 0; k < 3; k++) dw[k] *= amax / mag;
    for (int k = 0; k < 3; k++) {
        b->ang[k] += dw[k];
        b->vel[k] += up[k] * T * dt;
    }
    float keep = expf(-drag * dt);
    for (int k = 0; k < 3; k++) b->vel[k] *= keep;
    /* границы карты и потолок */
    if (b->pos[0] < 4) b->vel[0] = d_max(b->vel[0], 0);
    if (b->pos[0] > SX - 4) b->vel[0] = d_min(b->vel[0], 0);
    if (b->pos[2] < 4) b->vel[2] = d_max(b->vel[2], 0);
    if (b->pos[2] > SZ - 4) b->vel[2] = d_min(b->vel[2], 0);
    if (b->pos[1] > SY - 4) b->vel[1] = d_min(b->vel[1], 0);
    d->thrust += (T / (GRAV * TMAX_G) - d->thrust) * clampf(dt * 12, 0, 1);
}

/* ---------- повреждения ---------- */
void drone_hit(World *w, const float at[3], float speed) {
    Drone *d = &w->drone;
    if (!d->on || d->age < 0.3f || speed < 8) return;
    float before = d->hp;
    d->hp -= (speed - 8) * 3.4f;
    if (speed > 11) { /* окно пробивается */
        int cx = (int)floorf(at[0]), cy = (int)floorf(at[1]), cz = (int)floorf(at[2]);
        for (int z = cz - 1; z <= cz + 1; z++)
            for (int y = cy - 1; y <= cy + 1; y++)
                for (int x = cx - 1; x <= cx + 1; x++) {
                    if (!inside(x, y, z)) continue;
                    uint8_t m = w->v[IDX(x, y, z)];
                    if (m == GLASS || m == LAMPGLASS) {
                        break_voxel(w, IDX(x, y, z));
                        w->dirty = true;
                        d->hp += 2;
                    }
                }
    }
    if (before - d->hp > 1) {
        float from[3] = {at[0], at[1] - 1, at[2]};
        spawn_debris(w, at, METAL, from, 1.2f);
        if (d->hp <= 0) d->reason = DR_CRASH;
    }
}

void drone_blast(World *w, const float c[3], float r) {
    Drone *d = &w->drone;
    Body *b = body_of(w);
    if (!b) return;
    float dist = 0;
    for (int k = 0; k < 3; k++) dist += (b->pos[k] - c[k]) * (b->pos[k] - c[k]);
    dist = sqrtf(dist);
    float reach = r * 1.5f + 2;
    if (dist > reach) return;
    d->hp -= 140 * (1 - dist / reach);
    if (d->hp <= 0) d->reason = DR_BLAST;
}

static void destroy(World *w, int reason) {
    Drone *d = &w->drone;
    Body *b = body_of(w);
    if (!b) return;
    for (int z = 0; z < b->d; z++)
        for (int y = 0; y < b->h; y++)
            for (int x = 0; x < b->w; x++) {
                uint8_t m = b->vox[x + y * b->w + z * b->w * b->h];
                if (m == AIR) continue;
                float l[3] = {x + 0.5f - b->com[0], y + 0.5f - b->com[1], z + 0.5f - b->com[2]}, p[3], at[3];
                for (int r = 0; r < 3; r++) p[r] = b->rot[r * 3] * l[0] + b->rot[r * 3 + 1] * l[1] + b->rot[r * 3 + 2] * l[2];
                for (int k = 0; k < 3; k++) at[k] = b->pos[k] + p[k];
                float from[3] = {b->pos[0] - b->vel[0] * 0.1f, b->pos[1] - 0.5f, b->pos[2] - b->vel[2] * 0.1f};
                spawn_debris(w, at, m, from, 1.6f + (float)(rng_next(w) % 100) * 0.02f);
            }
    float pos[3];
    memcpy(pos, b->pos, 12);
    emit(w, EV_IMPACT, pos, 0.9f, METAL);
    puff(w, pos, 2.0f, 0.9f, true);
    puff(w, pos, 3.0f, 1.2f, false);
    body_free(w, d->body);
    d->on = d->armed = d->controlled = d->rth = false;
    d->broke = true;
    d->reason = reason;
}

/* ---------- раз в кадр ---------- */
void drone_update(World *w, float dt) {
    Drone *d = &w->drone;
    Body *b = body_of(w);
    if (!b) return;
    d->age += dt;
    if (d->hp <= 0) { destroy(w, d->reason ? d->reason : DR_CRASH); return; }
    if (b->wet > 0.3f && d->armed) { destroy(w, DR_WATER); return; }
    if (b->wet > 0.6f) { destroy(w, DR_WATER); return; }
    if (!d->armed) return;
    float speed = sqrtf(dot(b->vel, b->vel));
    /* батарея: висение тянет меньше, чем рывки */
    bool resting = b->contacts && speed < 1 && d->thrust < 0.25f;
    d->battery -= dt * (resting ? 0.0012f : 0.0035f + 0.0035f * clampf(d->thrust, 0, 1));
    if (d->battery < 0) d->battery = 0;
    /* связь: расстояние и стены между пилотом и дроном */
    d->check -= dt;
    if (d->check <= 0) {
        d->check = 0.15f;
        float dir[3] = {b->pos[0] - d->pilot[0], b->pos[1] - d->pilot[1], b->pos[2] - d->pilot[2]};
        float dist = sqrtf(dot(dir, dir)), target = 1 - smooth(DRONE_RANGE * 0.5f, DRONE_RANGE, dist);
        if (dist > 3) {
            for (int k = 0; k < 3; k++) dir[k] /= dist;
            Hit h = cast_ray(w, 0, d->pilot, dir, dist - 2, true);
            if (h.ok) target *= 0.55f;
        }
        d->signal += (target - d->signal) * 0.4f;
    }
    if (d->signal < 0.08f) d->low_signal += dt;
    else d->low_signal = 0;
    if (d->controlled && !d->rth) {
        if (d->battery < 0.17f && d->battery > 0) { d->failsafe = 1; drone_return(w, true, true); }
        else if (d->low_signal > 1.5f) { d->failsafe = 2; drone_return(w, true, true); }
    }
    if (!d->controlled && !d->rth && d->battery < 0.17f && d->battery > 0) { d->failsafe = 1; drone_return(w, true, true); }
    /* ручное управление отменяет добровольный возврат */
    if (d->rth && !d->forced && d->controlled && (fabsf(d->pitch) > 0.5f || fabsf(d->roll) > 0.5f)) drone_return(w, false, false);
    if (d->rth) {
        d->check = d->check < 0.15f ? d->check : 0.15f;
        d->unstick -= dt;
        if (d->phase < 2 && speed < 1.0f && d->thrust > 0.5f) d->idle += dt;
        else if (d->phase == 2 && speed < 0.6f && d->thrust > 0.55f && !b->contacts) d->idle += dt;
        else d->idle = 0;
        if (speed > 3) d->esc_n = 0;
        if (d->idle > 0.7f && d->unstick <= 0) { /* упёрлись: выбираем самую свободную сторону, лучше в сторону дома */
            d->idle = 0;
            d->unstick = 1.6f;
            float tx = d->home[0] - b->pos[0], tz = d->home[2] - b->pos[2], tl = sqrtf(tx * tx + tz * tz) + 0.01f, best = -1;
            for (int a = 0; a < 8; a++) {
                float dir[3] = {sinf(a * 0.7854f), 0, cosf(a * 0.7854f)};
                Hit h = cast_ray(w, 0, b->pos, dir, 7, true);
                float room = (h.ok ? h.t : 7) + 1.2f * (dir[0] * tx + dir[2] * tz) / tl;
                if (room > best) { best = room; d->esc_i = a; }
            }
            /* зацепились крылом за что-то, чего луч из центра не видит: каждую следующую попытку меняем сторону */
            if (d->esc_n >= 5) { d->forced = false; d->jam = true; d->esc_n = 0; } /* не выбраться самому: отдаём управление */
            if (d->esc_n++ > 0) d->esc_i = (d->esc_i + 3 * d->esc_n) & 7;
            d->esc[0] = sinf(d->esc_i * 0.7854f);
            d->esc[1] = cosf(d->esc_i * 0.7854f);
        }
        float dx = d->home[0] - b->pos[0], dz = d->home[2] - b->pos[2], dist = sqrtf(dx * dx + dz * dz);
        if (d->phase < 2) {
            float alt = safe_altitude(w, b->pos, d->home);
            d->rth_alt = d->phase == 0 && d->rth_alt > alt ? d->rth_alt : alt;
            if (b->pos[1] < GROUND + 6 && dist < 6) d->rth_alt = b->pos[1] + 1; /* уже дома, просто садимся */
        }
        if (d->phase == 0 && (b->pos[1] > d->rth_alt - 1.5f || dist < 6)) d->phase = dist < 6 ? 2 : 1;
        if (d->phase == 1 && dist < 2.5f) d->phase = 2;
        if (d->phase == 2 && b->contacts && speed < 2.5f) d->still += dt;
        else d->still = 0;
        if (d->phase == 2 && d->still > 0.4f) {
            d->rth = d->forced = false;
            d->landed = true;
            drone_arm(w, false);
            d->landed = true;
            return;
        }
    }
    /* лопасти поднимают пыль у земли */
    d->dust -= dt;
    if (d->dust <= 0 && d->thrust > 0.2f && w->nsmoke < MAX_SMOKE - 30) {
        int gx = (int)b->pos[0], gz = (int)b->pos[2], ground = top_at(w, gx, gz);
        if (b->pos[1] - ground < 5 && b->pos[1] > ground) {
            d->dust = 0.16f;
            float at[3] = {b->pos[0], (float)ground + 0.3f, b->pos[2]};
            puff(w, at, 2.4f, 0.55f, false);
        }
    }
}

/* лежит вверх ногами на земле и не может взлететь сам */
bool drone_upside_down(const World *w) {
    const Drone *d = &w->drone;
    const Body *b = body_of_const(w);
    if (!d->on || !d->armed || !b || d->hp <= 0 || d->battery <= 0) return false;
    float speed = sqrtf(dot(b->vel, b->vel));
    return b->rot[4] < 0.2f && b->contacts && speed < 2.5f;
}

/* режим «черепаха»: моторы на миг крутятся в обратную сторону и дрон переворачивается через крыло */
void drone_flip(World *w) {
    Body *b = body_of(w);
    if (!b || !drone_upside_down(w)) return;
    /* вращаем вокруг продольной оси в сторону, куда он лежит ниже */
    Drone *d = &w->drone;
    d->flip = 0.9f;
    d->flip_dir = b->rot[3] >= 0 ? -1.0f : 1.0f;
    b->vel[1] += 4;
    b->asleep = false;
    b->still = 0;
}

/* ---------- дрон-камикадзе ---------- */
#define UAV_W 11
#define UAV_H 3
#define UAV_D 11
/* треугольное крыло 11×11, нос вперёд (-z), на концах короткие шайбы, сзади мотор */
static void uav_model(uint8_t out[UAV_D * UAV_H * UAV_W]) {
#define U(x, y, z) out[(x) + (y) * UAV_W + (z) * UAV_W * UAV_H]
    memset(out, AIR, UAV_W * UAV_H * UAV_D);
    for (int z = 0; z < UAV_D; z++) {
        int half = z / 2;
        for (int x = 5 - half; x <= 5 + half; x++) U(x, 1, z) = WHITE;
        if (z < UAV_D - 1) U(5, 1, z) = METAL;
    }
    for (int z = 3; z < 10; z++) U(5, 2, z) = METAL;
    for (int z = 8; z < UAV_D; z++) { U(0 + 0, 0, z) = WHITE; U(UAV_W - 1, 0, z) = WHITE; }
    U(5, 1, 0) = BLACK;
    U(5, 0, UAV_D - 1) = BLACK; U(5, 1, UAV_D - 1) = BLACK; U(5, 2, UAV_D - 1) = BLACK;
#undef U
}

static void uav_pose(const float dir[3], float q[4]) {
    float yaw = atan2f(dir[0], dir[2]) + 3.14159265f, pitch = d_asin(clampf(dir[1], -1, 1));
    float sy = sinf(yaw * 0.5f), cy = cosf(yaw * 0.5f), sx = sinf(pitch * 0.5f), cx = cosf(pitch * 0.5f);
    q[0] = cy * sx;
    q[1] = sy * cx;
    q[2] = -sy * sx;
    q[3] = cy * cx;
}

/* away — куда от цели отложить точку старта по горизонтали (не обязательно единичный вектор) */
bool uav_launch(World *w, const float target[3], const float away[2]) {
    Uav *u = 0;
    for (int i = 0; i < MAX_UAV; i++)
        if (!w->uav[i].on) { u = &w->uav[i]; break; }
    if (!u) return false;
    float ax0 = away[0], az0 = away[1], len = sqrtf(ax0 * ax0 + az0 * az0);
    if (len < 1e-3f) { ax0 = 0; az0 = 1; len = 1; }
    ax0 /= len;
    az0 /= len;
    /* заход с нужной стороны, но не из-за края карты: если места мало, поворачиваем направление, пока не найдётся длинный разгон */
    float dist = 0, ax = ax0, az = az0;
    for (int k = 0; k < 13 && dist < 110; k++) {
        float turn = ((k + 1) / 2) * 0.5236f * (k & 1 ? 1.0f : -1.0f), ca = cosf(turn), sa = sinf(turn);
        float cx = ax0 * ca - az0 * sa, cz = ax0 * sa + az0 * ca, dd = 150;
        if (cx > 0.01f) dd = d_min(dd, (SX - 6 - target[0]) / cx);
        if (cx < -0.01f) dd = d_min(dd, (6 - target[0]) / cx);
        if (cz > 0.01f) dd = d_min(dd, (SZ - 6 - target[2]) / cz);
        if (cz < -0.01f) dd = d_min(dd, (6 - target[2]) / cz);
        if (dd > dist) { dist = dd; ax = cx; az = cz; }
    }
    if (dist < 40) return false;
    float rise = d_min(dist * 0.22f, d_max(SY - 6 - target[1], 0));
    float p[3] = {target[0] + ax * dist, target[1] + rise, target[2] + az * dist}, dir[3] = {target[0] - p[0], target[1] - p[1], target[2] - p[2]};
    float dl = sqrtf(dot(dir, dir));
    for (int k = 0; k < 3; k++) dir[k] /= dl;
    static uint8_t vox[UAV_W * UAV_H * UAV_D];
    uav_model(vox);
    float q[4];
    uav_pose(dir, q);
    float origin[3] = {p[0] - UAV_W / 2.0f, p[1] - UAV_H / 2.0f, p[2] - UAV_D / 2.0f};
    int i = body_spawn(w, vox, UAV_W, UAV_H, UAV_D, origin, q, 0);
    if (i < 0) return false;
    w->body[i].uav = true;
    body_move(w, i, p, q);
    memset(u, 0, sizeof *u);
    u->on = true;
    u->hp = 3;
    u->body = i;
    memcpy(u->pos, p, 12);
    memcpy(u->dir, dir, 12);
    memcpy(u->target, target, 12);
    return true;
}

static void uav_explode(World *w, Uav *u, const float at[3]) {
    blast(w, at, 9.5f);
    float deeper[3] = {at[0] + u->dir[0] * 2.5f, at[1] + u->dir[1] * 2.5f, at[2] + u->dir[2] * 2.5f};
    blast(w, deeper, 6.5f);
    puff(w, at, 4.0f, 1.6f, true);
    puff(w, at, 5.0f, 2.2f, false);
    after_damage(w);
    w->uav_boom++;
    if (w->body[u->body].used) body_free(w, u->body);
    u->on = false;
}

void uav_update(World *w, float dt) {
    for (int i = 0; i < MAX_UAV; i++) {
        Uav *u = &w->uav[i];
        if (!u->on) continue;
        if (u->body < 0 || u->body >= MAX_BODIES || !w->body[u->body].used || !w->body[u->body].uav) { u->on = false; continue; }
        u->age += dt;
        int steps = 1 + (int)(UAV_SPEED * dt / 0.9f);
        float h = dt / (float)steps;
        for (int s = 0; s < steps && u->on; s++) {
            float stride = UAV_SPEED * h;
            Hit hit = cast_ray(w, 0, u->pos, u->dir, stride + 3.4f, false);
            if (hit.ok) {
                float at[3] = {u->pos[0] + u->dir[0] * hit.t, u->pos[1] + u->dir[1] * hit.t, u->pos[2] + u->dir[2] * hit.t};
                uav_explode(w, u, at);
                break;
            }
            for (int k = 0; k < 3; k++) u->pos[k] += u->dir[k] * stride;
            if (u->pos[1] < GROUND + 0.8f) {
                float at[3] = {u->pos[0] + u->dir[0] * 2, GROUND + 0.8f, u->pos[2] + u->dir[2] * 2};
                uav_explode(w, u, at);
                break;
            }
        }
        if (!u->on) continue;
        bool outside = u->pos[0] < -30 || u->pos[2] < -30 || u->pos[0] > SX + 30 || u->pos[2] > SZ + 30 || u->age > 14;
        if (outside) {
            body_free(w, u->body);
            u->on = false;
            continue;
        }
        float q[4];
        uav_pose(u->dir, q);
        body_move(w, u->body, u->pos, q);
    }
}

int uav_nearest(const World *w, const float from[3], float *dist, float *eta) {
    int best = -1;
    float bd = 1e9f;
    for (int i = 0; i < MAX_UAV; i++) {
        const Uav *u = &w->uav[i];
        if (!u->on) continue;
        float d2 = 0;
        for (int k = 0; k < 3; k++) d2 += (u->pos[k] - from[k]) * (u->pos[k] - from[k]);
        if (d2 < bd) { bd = d2; best = i; }
    }
    if (best >= 0) {
        const Uav *u = &w->uav[best];
        float rem = 0;
        for (int k = 0; k < 3; k++) rem += (u->target[k] - u->pos[k]) * (u->target[k] - u->pos[k]);
        if (dist) *dist = sqrtf(bd);
        if (eta) *eta = sqrtf(rem) / UAV_SPEED;
    }
    return best;
}

/* ---------- солдаты ПВО ---------- */
#define BOT_W 5
#define BOT_H 12
#define BOT_D 8
#define BOT_RANGE 170.0f
#define BOT_MAG 30
#define BOT_CX 2.5f /* где у фигурки середина стопы в сетке */
#define BOT_CZ 4.0f
enum { GAIT_IDLE, GAIT_WALK, GAIT_RUN };
static inline float wrap_pi(float a) {
    while (a > 3.14159265f) a -= 6.2831853f;
    while (a < -3.14159265f) a += 6.2831853f;
    return a;
}
static inline int iround(float v) { return (int)(v >= 0 ? v + 0.5f : v - 0.5f); }

/* поза одним числом: шаг 0..2, фаза шага 0..7, присед 0..2, прицел 0..4 (0 — оружие внизу), отдача, перезарядка, указывает рукой вверх */
static uint32_t pose_key(int gait, int ph, int crouch, int aim, int recoil, int reload, int point) {
    return (uint32_t)gait | (uint32_t)ph << 2 | (uint32_t)crouch << 5 | (uint32_t)aim << 7 | (uint32_t)recoil << 10 | (uint32_t)reload << 11 | (uint32_t)point << 12;
}
/* кадр анимации: фигурка из кубиков, лицом к -z; ноги шагают, руки качаются, винтовка поднимается к цели */
static void bot_frame(uint8_t *out, uint32_t key) {
    int gait = key & 3, ph = key >> 2 & 7, cr = key >> 5 & 3, aim = key >> 7 & 7, recoil = key >> 10 & 1, reload = key >> 11 & 1, point = key >> 12 & 1;
    memset(out, AIR, BOT_W * BOT_H * BOT_D);
#define P(px, py, pz, m) do { int X_ = (px), Y_ = (py), Z_ = (pz); if (X_ >= 0 && X_ < BOT_W && Y_ >= 0 && Y_ < BOT_H && Z_ >= 0 && Z_ < BOT_D) out[X_ + Y_ * BOT_W + Z_ * BOT_W * BOT_H] = (m); } while (0)
    int hip = 4 - cr, A = gait == GAIT_RUN ? 2 : gait == GAIT_WALK ? 1 : 0;
    if (cr && A) A = 1;
    float ang = (float)ph * 0.7853982f, s0 = sinf(ang), c0 = cosf(ang);
    int lean = gait == GAIT_RUN && !aim && !cr ? 1 : 0;
    for (int leg = 0; leg < 2; leg++) {
        int x = leg ? 3 : 1;
        float s = leg ? -s0 : s0, c = leg ? -c0 : c0;
        int f = iround(s * (float)A), lift = A && c > 0.45f ? 1 : 0;
        for (int z = 3; z <= 4; z++) {
            for (int y = lift; y < hip; y++) {
                int sh = iround((float)f * (float)(hip - y) / (float)hip);
                P(x, y, z + sh, y == lift ? BLACK : GREEN);
            }
            if (cr) P(x, hip - 1, 2, GREEN); /* колено вперёд */
        }
    }
    for (int x = 1; x <= 3; x++)
        for (int z = 3; z <= 4; z++) {
            P(x, hip, z, BLACK); /* ремень */
            for (int y = hip + 1; y <= hip + 3; y++) P(x, y, z - (y >= hip + 2 ? lean : 0), GREEN);
        }
    P(2, hip + 2, 2 - lean, METAL); /* бронежилет */
    P(2, hip + 3, 2 - lean, METAL);
    for (int x = 1; x <= 3; x++) { /* голова: лицо, тёмное стекло, каска с козырьком */
        P(x, hip + 4, 3 - lean, PLASTER_Y);
        P(x, hip + 4, 4 - lean, PLASTER_Y);
        P(x, hip + 5, 3 - lean, BLACK);
        P(x, hip + 5, 4 - lean, GREEN);
        P(x, hip + 6, 3 - lean, GREEN);
        P(x, hip + 6, 4 - lean, GREEN);
        P(x, hip + 6, 2 - lean, GREEN);
    }
    /* правая рука держит оружие, левая — качается, поддерживает ствол или указывает вверх */
    for (int y = hip + 1; y <= hip + 3; y++)
        for (int z = 3; z <= 4; z++) P(4, y, z - (y >= hip + 2 ? lean : 0), GREEN);
    if (point) {
        P(0, hip + 3, 3, GREEN); P(0, hip + 3, 4, GREEN);
        P(0, hip + 4, 3, GREEN); P(0, hip + 5, 3, GREEN); P(0, hip + 6, 2, GREEN); P(0, hip + 7, 2, PLASTER_Y);
    } else {
        int g = gait && !aim && !reload ? iround(-s0 * (float)(A >= 2 ? 2 : 1)) : 0;
        for (int z = 3; z <= 4; z++) {
            P(0, hip + 3, z - lean, GREEN);
            P(0, hip + 2, z - lean + g / 2, GREEN);
            P(0, hip + 1, z - lean + g, GREEN);
        }
        if (!aim && !reload) P(0, hip, 3 - lean + g, PLASTER_Y);
    }
    if (reload) { /* винтовка внизу перед грудью, рука тянется к магазину */
        for (int z = 0; z <= 2; z++) P(3, hip + 1, z, BLACK);
        bool out_mag = ph >= 2 && ph <= 4;
        if (!out_mag) P(3, hip, 1, BLACK);
        P(4, hip + 1, 2, GREEN);
        P(1, hip + 1, 2, GREEN);
        P(2, out_mag ? hip : hip + 1, 1, PLASTER_Y);
    } else if (aim) { /* винтовка у плеча, ствол поднят к цели */
        static const float R[4] = {0, 0.35f, 0.8f, 1.4f};
        float r = R[(aim - 1) & 3];
        int ry = hip + 3;
        for (int zi = 2; zi >= 0; zi--) {
            int rise = iround(r * (float)(3 - zi));
            P(3, ry + rise, zi, recoil && zi == 0 ? YELLOW : BLACK);
        }
        P(4, ry, 2, GREEN);
        P(1, hip + 2, 2, GREEN);
        P(2, ry - 1, 1, PLASTER_Y);
    } else { /* оружие внизу: ствол вперёд, приклад сзади */
        for (int z = 0; z <= 6; z++) P(4, hip, z, z == 0 && recoil ? YELLOW : BLACK);
        P(4, hip + 1, 2, GREEN);
        P(4, hip + 1, 1, GREEN);
    }
#undef P
}

static bool bot_spot_free(const World *w, int x, int z) {
    for (int dz = -4; dz <= 3; dz++)
        for (int dx = -2; dx <= 2; dx++) {
            if (!inside(x + dx, GROUND, z + dz) || get_voxel(w, x + dx, GROUND - 1, z + dz) == AIR) return false;
            for (int y = GROUND; y < GROUND + BOT_H; y += 2)
                if (get_voxel(w, x + dx, y, z + dz) != AIR) return false;
        }
    return true;
}

/* поставить тело: ноги на земле, центр масс пересчитан в мир с учётом поворота */
static void bot_pose(World *w, Bot *b, float bob) {
    Body *bd = &w->body[b->body];
    float a = b->yaw + 3.14159265f, c = cosf(a), s = sinf(a), q[4] = {0, sinf(a * 0.5f), 0, cosf(a * 0.5f)};
    float lx = bd->com[0] - BOT_CX, lz = bd->com[2] - BOT_CZ;
    float p[3] = {b->pos[0] + lx * c + lz * s, b->pos[1] + bd->com[1] + bob, b->pos[2] - lx * s + lz * c};
    body_move(w, b->body, p, q);
}

void bots_spawn(World *w, const int spots[][2], int n) {
    static uint8_t vox[BOT_W * BOT_H * BOT_D];
    bot_frame(vox, pose_key(GAIT_IDLE, 0, 0, 0, 0, 0, 0));
    for (int i = 0; i < n; i++) {
        Bot *b = 0;
        for (int k = 0; k < MAX_BOTS; k++)
            if (!w->bot[k].on) { b = &w->bot[k]; break; }
        if (!b) return;
        int fx = -1, fz = -1;
        for (int r = 0; r <= 10 && fx < 0; r++)
            for (int dz = -r; dz <= r && fx < 0; dz++)
                for (int dx = -r; dx <= r; dx++)
                    if ((dx == -r || dx == r || dz == -r || dz == r) && bot_spot_free(w, spots[i][0] + dx, spots[i][1] + dz)) { fx = spots[i][0] + dx; fz = spots[i][1] + dz; break; }
        if (fx < 0) continue;
        float q[4] = {0, 0, 0, 1}, origin[3] = {(float)fx - BOT_CX, (float)GROUND, (float)fz - BOT_CZ};
        int bi = body_spawn(w, vox, BOT_W, BOT_H, BOT_D, origin, q, 0);
        if (bi < 0) continue;
        w->body[bi].bot = true;
        memset(b, 0, sizeof *b);
        b->on = true;
        b->body = bi;
        b->hp = 1;
        b->pos[0] = (float)fx;
        b->pos[1] = (float)GROUND;
        b->pos[2] = (float)fz;
        memcpy(b->home, b->pos, 12);
        b->target = -1;
        b->dir[0] = i & 1 ? 1.0f : 0.0f;
        b->dir[1] = i & 1 ? 0.0f : 1.0f;
        if (i & 2) { b->dir[0] = -b->dir[0]; b->dir[1] = -b->dir[1]; }
        b->yaw = atan2f(b->dir[0], b->dir[1]);
        b->skill = 0.7f + 0.3f * rng_f(w);
        b->ammo = BOT_MAG;
        b->rest = 0.5f + 3.0f * rng_f(w);
        b->phase = rng_f(w);
        b->leash = 13;
        b->go[0] = b->pos[0];
        b->go[1] = b->pos[2];
        b->pose = 0xFFFFFFFFu;
        bot_pose(w, b, 0);
    }
}

int bots_alive(const World *w) {
    int n = 0;
    for (int i = 0; i < MAX_BOTS; i++) n += w->bot[i].on;
    return n;
}

static void bot_die(World *w, Bot *b, const float from[3]) {
    Body *bd = &w->body[b->body];
    for (int z = 0; z < bd->d; z++)
        for (int y = 0; y < bd->h; y++)
            for (int x = 0; x < bd->w; x++) {
                uint8_t m = bd->vox[x + y * bd->w + z * bd->w * bd->h];
                if (m == AIR) continue;
                float l[3] = {x + 0.5f - bd->com[0], y + 0.5f - bd->com[1], z + 0.5f - bd->com[2]}, p[3], at[3];
                for (int r = 0; r < 3; r++) p[r] = bd->rot[r * 3] * l[0] + bd->rot[r * 3 + 1] * l[1] + bd->rot[r * 3 + 2] * l[2];
                for (int k = 0; k < 3; k++) at[k] = bd->pos[k] + p[k];
                spawn_debris(w, at, m, from, 1.2f + (float)(rng_next(w) % 100) * 0.03f);
            }
    float c[3];
    memcpy(c, bd->pos, 12);
    puff(w, c, 1.5f, 0.8f, false);
    body_free(w, b->body);
    b->on = false;
    w->bots_lost++;
}

void bot_blast(World *w, const float c[3], float r) {
    for (int i = 0; i < MAX_BOTS; i++) {
        Bot *b = &w->bot[i];
        if (!b->on) continue;
        float dx = b->pos[0] - c[0], dy = b->pos[1] + 5 - c[1], dz = b->pos[2] - c[2], d = sqrtf(dx * dx + dy * dy + dz * dz);
        if (d < r * 1.3f + 2.5f) bot_die(w, b, c);
        else if (d < r * 3.0f + 8) { /* уцелел, но пригнулся: ждёт, пока уляжется */
            if (b->scare < 1.6f) b->scare = 1.6f;
            w->alarm = w->alarm > 6 ? w->alarm : 6;
        }
    }
}

static void uav_hit(World *w, int i) {
    Uav *u = &w->uav[i];
    if (!u->on) return;
    u->hp -= 1;
    puff(w, u->pos, 1.0f, 0.4f, true);
    if (u->hp > 0) return;
    /* сбит в воздухе: взрыв боевой части поменьше, обломки летят дальше по ходу */
    float at[3];
    memcpy(at, u->pos, 12);
    blast(w, at, 4.5f);
    puff(w, at, 3.0f, 1.3f, true);
    puff(w, at, 3.5f, 1.8f, false);
    emit(w, EV_BLAST, at, 0.8f, 0);
    after_damage(w);
    if (w->body[u->body].used) body_free(w, u->body);
    u->on = false;
    w->uav_shot++;
}

/* трассер: несколько коротких вспышек вдоль линии огня */
static void tracer(World *w, const float from[3], const float to[3]) {
    if (w->nsmoke > MAX_SMOKE - 24) return;
    for (int k = 1; k <= 4; k++) {
        float t = (float)k / 5, p[3];
        for (int a = 0; a < 3; a++) p[a] = from[a] + (to[a] - from[a]) * t;
        int before = w->nsmoke;
        puff(w, p, 0.1f, 0.25f, true);
        if (w->nsmoke > before) {
            w->smoke[before].life = w->smoke[before].max = 0.1f;
            w->smoke[before].vel[0] = w->smoke[before].vel[1] = w->smoke[before].vel[2] = 0;
        }
    }
}

static bool bot_sees(const World *w, const float from[3], const float to[3]) {
    float d[3] = {to[0] - from[0], to[1] - from[1], to[2] - from[2]}, l = sqrtf(dot(d, d));
    if (l < 1) return true;
    for (int k = 0; k < 3; k++) d[k] /= l;
    Hit h = cast_ray(w, 0, from, d, l - 1.5f, true);
    return !h.ok;
}

/* идём к точке, обходя препятствия; true, если сдвинулись. Поворачиваемся по ходу, пока не станем лицом к пути */
static bool bot_go(World *w, Bot *b, float gx, float gz, float speed, float dt) {
    float dx = gx - b->pos[0], dz = gz - b->pos[2], d = sqrtf(dx * dx + dz * dz);
    if (d < 0.7f) return false;
    float want = atan2f(dx, dz), step = d_min(speed * dt, d);
    static const float OFF[7] = {0, 0.45f, -0.45f, 0.9f, -0.9f, 1.4f, -1.4f};
    for (int k = 0; k < 7; k++) {
        float a = want + OFF[k], nx = b->pos[0] + sinf(a) * step, nz = b->pos[2] + cosf(a) * step;
        if (!bot_spot_free(w, (int)floorf(nx + sinf(a) * 1.5f), (int)floorf(nz + cosf(a) * 1.5f))) continue;
        float turn = wrap_pi(a - b->yaw), rate = (speed > 6 ? 11.0f : 7.0f) * dt;
        b->yaw += turn > rate ? rate : turn < -rate ? -rate : turn;
        if (fabsf(turn) < 0.9f) { b->pos[0] = nx; b->pos[2] = nz; return true; }
        return false;
    }
    return false;
}
static void bot_turn(Bot *b, float want, float rate, float dt) {
    float turn = wrap_pi(want - b->yaw), step = rate * dt;
    b->yaw += turn > step ? step : turn < -step ? -step : turn;
}
/* укрытие от взрыва: место подальше, лучше с препятствием между нами и точкой удара */
static bool bot_cover_spot(const World *w, const Bot *b, const float from[3], float out[2]) {
    float best = -1e9f;
    bool ok = false;
    for (int k = 0; k < 12; k++) {
        float a = b->yaw + (float)k * 0.5236f, r = 14.0f + (float)(k % 3) * 6.0f, x = b->pos[0] + sinf(a) * r, z = b->pos[2] + cosf(a) * r;
        if (!bot_spot_free(w, (int)x, (int)z)) continue;
        float eye[3] = {x, GROUND + 4.0f, z}, dx = x - from[0], dz = z - from[2], sc = sqrtf(dx * dx + dz * dz) - r * 0.4f;
        if (!bot_sees(w, eye, from)) sc += 25;
        if (sc > best) { best = sc; out[0] = x; out[1] = z; ok = true; }
    }
    return ok;
}
/* позиция для стрельбы: открытое небо над головой и не рядом с другими */
static void bot_pick_post(World *w, Bot *b) {
    float best = -1e9f;
    b->go[0] = b->pos[0];
    b->go[1] = b->pos[2];
    for (int k = 0; k < 10; k++) {
        float a = (float)k * 0.6283f + 0.3f * rng_f(w), r = 4.0f + 12.0f * rng_f(w), x = b->home[0] + sinf(a) * r, z = b->home[2] + cosf(a) * r;
        if (!bot_spot_free(w, (int)x, (int)z)) continue;
        float sky = 0;
        for (int q = 0; q < 6; q++) {
            float ya = (float)q * 1.0472f, dir[3] = {sinf(ya) * 0.5f, 0.87f, cosf(ya) * 0.5f}, o[3] = {x, GROUND + 8.0f, z};
            Hit h = cast_ray(w, 0, o, dir, 60, true);
            sky += h.ok ? 0.0f : 1.0f;
        }
        float crowd = 0;
        for (int j = 0; j < MAX_BOTS; j++) {
            const Bot *o = &w->bot[j];
            if (!o->on || o == b) continue;
            float dx = o->go[0] - x, dz = o->go[1] - z, d = sqrtf(dx * dx + dz * dz);
            if (d < 9) crowd += 9 - d;
        }
        /* стена рядом с боку даёт укрытие: стоять у стены лучше, чем посреди площади */
        int walls = 0;
        for (int q = 0; q < 4; q++) {
            float qa = (float)q * 1.5708f, wx = x + sinf(qa) * 3.0f, wz = z + cosf(qa) * 3.0f;
            if (get_voxel(w, (int)wx, GROUND + 3, (int)wz) != AIR) walls++;
        }
        if (walls > 2) walls = 2;
        float sc = sky * 3 - crowd - r * 0.15f + (float)walls * 1.3f;
        if (sc > best) { best = sc; b->go[0] = x; b->go[1] = z; }
    }
}

void bots_update(World *w, float dt) {
    Drone *dr = &w->drone;
    struct { bool on; float pos[3], vel[3], eta; } th[MAX_UAV + 1];
    memset(th, 0, sizeof th);
    int focus[MAX_UAV + 1] = {0};
    for (int k = 0; k < MAX_UAV; k++) {
        const Uav *u = &w->uav[k];
        if (!u->on) continue;
        th[k].on = true;
        memcpy(th[k].pos, u->pos, 12);
        for (int a = 0; a < 3; a++) th[k].vel[a] = u->dir[a] * UAV_SPEED;
        float rem = 0;
        for (int a = 0; a < 3; a++) rem += (u->target[a] - u->pos[a]) * (u->target[a] - u->pos[a]);
        th[k].eta = sqrtf(rem) / UAV_SPEED;
        if (w->alarm < 4) w->alarm = 4;
        memcpy(w->threat, u->pos, 12);
    }
    Body *dbody = dr->on && dr->armed ? body_of(w) : 0;
    if (dbody) {
        th[MAX_UAV].on = true;
        memcpy(th[MAX_UAV].pos, dbody->pos, 12);
        memcpy(th[MAX_UAV].vel, dbody->vel, 12);
        th[MAX_UAV].eta = 99;
    }
    int lead_target = -1; /* командир (первый живой солдат в ENGAGE) называет цель, остальные стараются бить туда же */
    for (int i = 0; i < MAX_BOTS; i++)
        if (w->bot[i].on && w->bot[i].state == BS_ENGAGE && w->bot[i].target >= 0 && w->bot[i].target <= MAX_UAV) {
            focus[w->bot[i].target]++;
            if (lead_target < 0) lead_target = w->bot[i].target;
        }
    if (w->alarm > 0) w->alarm -= dt;
    for (int i = 0; i < MAX_BOTS; i++) {
        Bot *b = &w->bot[i];
        if (!b->on) continue;
        if (b->body < 0 || b->body >= MAX_BODIES || !w->body[b->body].used || !w->body[b->body].bot) { b->on = false; continue; }
        float eye[3] = {b->pos[0], b->pos[1] + 9 - (b->crouched ? 3.0f : 0.0f), b->pos[2]};
        /* опора: пол пропал под ногами — падаем и пропадаем */
        if (get_voxel(w, (int)b->pos[0], GROUND - 1, (int)b->pos[2]) == AIR) {
            b->pos[1] -= 30 * dt;
            if (b->pos[1] < 0) { float from[3] = {b->pos[0], b->pos[1] + 3, b->pos[2]}; bot_die(w, b, from); continue; }
            bot_pose(w, b, 0);
            continue;
        }
        b->scare -= dt;
        b->recoil -= dt;
        b->point -= dt;
        if (b->reload > 0) {
            b->reload -= dt;
            if (b->reload <= 0) b->ammo = BOT_MAG;
        }
        /* угроза падает рядом: бежим прочь, пока есть время */
        if (b->state != BS_COVER)
            for (int k = 0; k < MAX_UAV; k++) {
                if (!th[k].on || th[k].eta > 3.4f || th[k].eta < 0.25f) continue;
                const Uav *u = &w->uav[k];
                float dx = u->target[0] - b->pos[0], dy = u->target[1] - b->pos[1], dz = u->target[2] - b->pos[2];
                if (sqrtf(dx * dx + dy * dy + dz * dz) < 24 && bot_cover_spot(w, b, u->target, b->go)) {
                    b->state = BS_COVER;
                    b->scare = th[k].eta + 2.0f;
                    break;
                }
            }
        /* глазами: выбор цели не каждый кадр */
        b->seen -= dt;
        if (b->seen <= 0 && b->state != BS_COVER) {
            b->seen = 0.12f;
            int best_k = -1;
            float best = -1;
            for (int k = 0; k <= MAX_UAV; k++) {
                if (!th[k].on) continue;
                float d = sqrtf((th[k].pos[0] - eye[0]) * (th[k].pos[0] - eye[0]) + (th[k].pos[1] - eye[1]) * (th[k].pos[1] - eye[1]) + (th[k].pos[2] - eye[2]) * (th[k].pos[2] - eye[2]));
                float lim = k == MAX_UAV ? 120.0f : BOT_RANGE;
                if (d > lim || !bot_sees(w, eye, th[k].pos)) continue;
                float sc = 1.0f / (1.0f + d / 60.0f) + (k < MAX_UAV ? 1.5f / (0.6f + th[k].eta) : 0) + 0.35f * (float)(focus[k] - (b->target == k && b->state == BS_ENGAGE ? 1 : 0)) + (b->target == k ? 0.25f : 0) + (k == lead_target && b->state != BS_ENGAGE ? 0.5f : 0);
                if (sc > best) { best = sc; best_k = k; }
            }
            if (best_k >= 0) {
                if (b->target != best_k) b->track = 0;
                if (b->state != BS_ENGAGE) { /* первый заметивший кричит: соседи тут же смотрят туда и встают по местам */
                    for (int j = 0; j < MAX_BOTS; j++) {
                        Bot *o = &w->bot[j];
                        if (!o->on || o == b || o->state == BS_ENGAGE || o->state == BS_COVER) continue;
                        float ex = o->pos[0] - b->pos[0], ez = o->pos[2] - b->pos[2];
                        if (ex * ex + ez * ez > 60.0f * 60.0f) continue;
                        o->seen = 0;
                        if (o->state == BS_PATROL) { o->state = BS_POST; bot_pick_post(w, o); }
                    }
                }
                b->target = best_k;
                b->lost = 0;
                b->state = BS_ENGAGE;
                if (w->alarm < 10) w->alarm = 10;
                memcpy(w->threat, th[best_k].pos, 12);
                if (b->point <= 0 && rng_f(w) < 0.1f) b->point = 1.0f;
            } else {
                b->target = -1;
                b->lost += 0.12f;
                if (b->state == BS_ENGAGE && b->lost > 2.5f) b->state = w->alarm > 0 ? BS_POST : BS_PATROL;
            }
        }
        if (b->state == BS_COVER && b->scare <= 0) b->state = w->alarm > 0 ? BS_POST : BS_PATROL;
        if (b->state == BS_PATROL && w->alarm > 0) { b->state = BS_POST; bot_pick_post(w, b); }
        if (b->state == BS_POST && w->alarm <= 0) b->state = BS_PATROL;
        b->leash = b->state == BS_PATROL ? 13.0f : 38.0f;
        bool moving = false, run = false, shoot = false;
        int aim = 0;
        if (b->state == BS_COVER) { /* прячемся: бежим, потом приседаем */
            run = true;
            moving = bot_go(w, b, b->go[0], b->go[1], 10.5f, dt);
            if (!moving) run = false;
            b->crouched = !moving;
        } else if (b->state == BS_ENGAGE && b->target >= 0) {
            const float *tp = th[b->target].pos;
            if (!th[b->target].on) { b->target = -1; goto done; }
            float dx = tp[0] - eye[0], dy = tp[1] - eye[1], dz = tp[2] - eye[2], dist = sqrtf(dx * dx + dy * dy + dz * dz), hd = sqrtf(dx * dx + dz * dz);
            bool uav = b->target < MAX_UAV;
            float lim = uav ? BOT_RANGE : 120.0f;
            /* далеко — подтягиваемся, близко и стоим — садимся на колено для устойчивости */
            if (dist > lim * 0.8f && fabsf(b->pos[0] - b->home[0]) < b->leash && fabsf(b->pos[2] - b->home[2]) < b->leash) {
                run = true;
                moving = bot_go(w, b, tp[0], tp[2], 9.0f, dt);
            }
            b->crouched = !moving && (dist > 60 || b->reload > 0) && b->scare <= 0; /* перезаряжаемся пригнувшись */
            float want = atan2f(dx, dz);
            if (!moving) bot_turn(b, want, 7.0f * b->skill + 1.5f, dt);
            float el = atan2f(dy, hd + 0.01f);
            aim = el < 0.18f ? 1 : el < 0.55f ? 2 : el < 0.95f ? 3 : 4;
            float turn = fabsf(wrap_pi(want - b->yaw));
            if (b->reload <= 0 && b->ammo <= 0) b->reload = 1.9f / b->skill; /* магазин пуст: перезаряжаем под огнём */
            b->track += dt / 1.6f;
            if (b->track > 1) b->track = 1;
            b->fire_wait -= dt;
            if (b->reload <= 0 && b->fire_wait <= 0 && turn < 0.4f && !moving) {
                shoot = true;
                if (b->burst <= 0) { /* новая очередь: слышно издалека */
                    b->burst = b->skill > 0.9f ? 4 : 3;
                    float mz[3] = {eye[0], eye[1] - 2, eye[2]};
                    emit(w, EV_SHOT, mz, 0.9f, 0);
                    w->bots_shots++;
                }
                b->burst -= 1;
                b->ammo -= 1;
                b->recoil = 0.07f;
                b->fire_wait = b->burst > 0 ? 0.11f : 0.45f + 0.3f * (1 - b->skill);
                float aimp[3], muzzle[3] = {eye[0] + dx / dist * 3, eye[1] - 3 + dy / dist * 3, eye[2] + dz / dist * 3};
                float lead = uav ? 0.18f : 0.1f, sp = uav ? 1.0f : 1.0f;
                for (int k = 0; k < 3; k++) aimp[k] = tp[k] + th[b->target].vel[k] * sp * lead;
                tracer(w, muzzle, aimp);
                /* поперечная скорость цели трудно вести; опыт слежения и устойчивая стойка помогают */
                float vx = th[b->target].vel[0], vy = th[b->target].vel[1], vz = th[b->target].vel[2], ux = dx / dist, uy = dy / dist, uz = dz / dist;
                float along = vx * ux + vy * uy + vz * uz, cx = vx - along * ux, cy = vy - along * uy, cz = vz - along * uz;
                float cross_rate = sqrtf(cx * cx + cy * cy + cz * cz) / (dist + 8.0f);
                float stance = b->crouched ? 1.25f : 1.0f;
                float p;
                if (uav) p = (0.02f + 0.1f * (1 - dist / BOT_RANGE)) * b->skill * (0.8f + 0.5f * b->track) * stance;
                else {
                    float speed = sqrtf(vx * vx + vy * vy + vz * vz);
                    p = 1.6f * (0.02f + 0.07f * (1 - dist / 120)) / (1 + speed * 0.05f) * b->skill * (0.8f + 0.4f * b->track) * stance;
                }
                (void)cross_rate;
                if (rng_f(w) < p) {
                    if (b->skill < 1.1f) b->skill += 0.01f; /* попал — пристрелялся */
                    if (uav) uav_hit(w, b->target);
                    else if (dr->on) {
                        dr->hp -= 6;
                        puff(w, w->body[dr->body].pos, 0.8f, 0.3f, true);
                        if (dr->hp <= 0) dr->reason = DR_SHOT;
                    }
                }
            }
        } else if (b->state == BS_POST) { /* тревога: занять позицию и смотреть в сторону угрозы */
            if (b->reload <= 0 && b->ammo < BOT_MAG / 2) b->reload = 1.9f / b->skill;
            float gx = b->go[0], gz = b->go[1];
            if (fabsf(gx - b->pos[0]) + fabsf(gz - b->pos[2]) > 1.5f) {
                run = true;
                moving = bot_go(w, b, gx, gz, 9.0f, dt);
                if (!moving) { b->walk += dt; if (b->walk > 1.5f) { b->walk = 0; bot_pick_post(w, b); } }
            }
            if (!moving) {
                float want = atan2f(w->threat[0] - b->pos[0], w->threat[2] - b->pos[2]);
                b->look += dt;
                bot_turn(b, want + 0.5f * sinf(b->look * 0.9f + (float)i), 4.0f, dt);
                aim = 0;
            }
            b->crouched = false;
        } else { /* спокойный обход: от точки к точке с остановками */
            b->crouched = false;
            if (b->ammo < BOT_MAG && b->reload <= 0 && b->rest > 0.2f) b->reload = 1.9f / b->skill;
            if (b->rest > 0) {
                b->rest -= dt;
                b->look += dt;
                bot_turn(b, atan2f(b->dir[0], b->dir[1]) + 0.9f * sinf(b->look * 0.6f + (float)i * 2.0f), 2.0f, dt);
                if (b->rest <= 0) b->walk = 0;
            } else {
                moving = bot_go(w, b, b->go[0], b->go[1], 4.2f, dt);
                b->walk += moving ? 0.0f : dt;
                if (!moving && b->walk > 0.4f) b->rest = -1;
                if (fabsf(b->go[0] - b->pos[0]) + fabsf(b->go[1] - b->pos[2]) < 1.5f || b->rest < 0) {
                    b->rest = 1.5f + 4.0f * rng_f(w);
                    if (rng_f(w) < 0.25f) b->point = 0.9f;
                    for (int tries = 0; tries < 8; tries++) { /* следующая точка в пределах поста */
                        float tx = b->home[0] + (rng_f(w) * 2 - 1) * 12, tz = b->home[2] + (rng_f(w) * 2 - 1) * 12;
                        if (bot_spot_free(w, (int)tx, (int)tz)) { b->go[0] = tx; b->go[1] = tz; break; }
                    }
                    b->dir[0] = b->go[0] - b->pos[0];
                    b->dir[1] = b->go[1] - b->pos[2];
                    float dl = sqrtf(b->dir[0] * b->dir[0] + b->dir[1] * b->dir[1]);
                    if (dl > 0.1f) { b->dir[0] /= dl; b->dir[1] /= dl; } else { b->dir[0] = 0; b->dir[1] = 1; }
                }
            }
        }
    done:;
        /* шаг: фаза растёт со скоростью, чтобы ноги не скользили по земле */
        int gait = !moving ? GAIT_IDLE : run ? GAIT_RUN : GAIT_WALK;
        float cycle = gait == GAIT_RUN ? 7.0f : 5.0f, speed_now = gait == GAIT_RUN ? 9.5f : 4.2f;
        int before = (int)(b->phase * 8) & 7;
        if (moving) b->phase += speed_now * dt / cycle;
        b->phase -= floorf(b->phase);
        int ph = (int)(b->phase * 8) & 7;
        if (moving && ph != before && (ph == 0 || ph == 4)) emit(w, EV_FOOT, b->pos, 0.3f, 0);
        int crouch = b->crouched ? 2 : (b->scare > 0 && !moving ? 1 : 0);
        if (b->state == BS_COVER && moving) crouch = 0;
        int reload = b->reload > 0 && !shoot ? 1 : 0;
        uint32_t key = pose_key(gait, ph, crouch, reload ? 0 : aim, b->recoil > 0 && aim ? 1 : 0, reload, b->point > 0 && !aim && !reload ? 1 : 0);
        if (key != b->pose) {
            static uint8_t frame[BOT_W * BOT_H * BOT_D];
            bot_frame(frame, key);
            body_set_voxels(w, b->body, frame);
            b->pose = key;
        }
        float bob = gait == GAIT_RUN ? 0.3f * fabsf(sinf(b->phase * 6.2831853f * 2)) : gait == GAIT_WALK ? 0.15f * fabsf(sinf(b->phase * 6.2831853f * 2)) : 0;
        bot_pose(w, b, bob);
    }
}

void bots_clear(World *w) {
    for (int i = 0; i < MAX_BOTS; i++)
        if (w->bot[i].on) {
            if (w->body[w->bot[i].body].used) body_free(w, w->bot[i].body);
            w->bot[i].on = false;
        }
}
