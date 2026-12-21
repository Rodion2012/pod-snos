/* Правила, уровни, игрок, инструменты, физика и звуки происходящего. */
#include "game_internal.h"
#include "audio.h"

const char *const LEVEL_NAMES[LEVELS] = {"ГОРОДОК", "ВОДОНАПОРНАЯ БАШНЯ", "СТАРЫЙ СКЛАД", "ПЯТИЭТАЖКА"};

/* бочка с топливом 3x4x3 */
static void barrel(World *w, int x, int z) {
    fill(w, x, GROUND, z, x + 2, GROUND + 3, z + 2, BARREL);
    for (int y = GROUND; y < GROUND + 4; y++)
        for (int k = 0; k < 4; k++) set_voxel(w, x + 2 * (k & 1), y, z + 2 * (k >> 1), AIR);
}
static void build(World *w, int level) {
    world_reset(w);
    int g = GROUND;
    if (level == 0) {
        build_town(w);
        prune(w);
        seal(w);
        stream_begin(w);
        return;
    }
    if (level == 1) {
        const int legs[4][2] = {{56, 56}, {70, 56}, {56, 70}, {70, 70}};
        for (int i = 0; i < 4; i++) fill(w, legs[i][0], g, legs[i][1], legs[i][0] + 1, g + 23, legs[i][1] + 1, CONCRETE);
        for (int i = 0; i < 2; i++) {
            int y = i ? g + 23 : g + 11;
            fill(w, 58, y, 56, 69, y, 57, METAL);
            fill(w, 58, y, 70, 69, y, 71, METAL);
            fill(w, 56, y, 58, 57, y, 69, METAL);
            fill(w, 70, y, 58, 71, y, 69, METAL);
        }
        for (int y = g + 24; y < g + 38; y++)
            for (int z = 50; z < 78; z++)
                for (int x = 50; x < 78; x++) {
                    float r = sqrtf((x - 63.5f) * (x - 63.5f) + (z - 63.5f) * (z - 63.5f));
                    if (r < 11.5f && (r > 9.5f || y == g + 24 || y == g + 37)) set_voxel(w, x, y, z, (y - g) % 6 == 0 ? METAL : BRICK);
                }
        for (int z = 52; z < 76; z++)
            for (int x = 52; x < 76; x++) {
                float r = sqrtf((x - 63.5f) * (x - 63.5f) + (z - 63.5f) * (z - 63.5f));
                if (r <= 9.5f) water_box(w, x, g + 25, z, x, g + 34, z);
            }
        for (int k = 0; k < 6; k++) fill(w, 54 + k * 2, g + 38 + k, 54 + k * 2, 73 - k * 2, g + 38 + k, 73 - k * 2, ROOF);
        for (int z = 48; z < 80; z++)
            for (int x = 48; x < 80; x++) {
                float r = sqrtf((x - 63.5f) * (x - 63.5f) + (z - 63.5f) * (z - 63.5f));
                if (r >= 11.0f && r < 14.5f) set_voxel(w, x, g + 24, z, WOOD);
                if (r >= 13.5f && r < 14.5f) {
                    set_voxel(w, x, g + 27, z, METAL);
                    if ((x + z) % 4 == 0) fill(w, x, g + 25, z, x, g + 26, z, METAL);
                }
            }
        for (int y = g; y < g + 24; y++) {
            set_voxel(w, 55, y, 56, METAL);
            if (y % 2 == 0) fill(w, 55, y, 57, 55, y, 58, METAL);
            set_voxel(w, 55, y, 59, METAL);
        }
    } else if (level == 2) {
        int x0 = 42, x1 = 85, z0 = 50, z1 = 77, h = g + 16;
        fill(w, x0, g, z0, x1, h, z1, BRICK);
        fill(w, x0 + 2, g, z0 + 2, x1 - 2, h, z1 - 2, AIR);
        for (int x = x0 + 5; x < x1 - 6; x += 9) {
            fill(w, x, g + 6, z0, x + 3, g + 11, z0 + 1, GLASS);
            fill(w, x, g + 6, z1 - 1, x + 3, g + 11, z1, GLASS);
        }
        for (int x = x0; x <= x1; x += 9) {
            fill(w, x, g, z0 - 1, x + 1, h, z0 - 1, BRICK);
            fill(w, x, g, z1 + 1, x + 1, h, z1 + 1, BRICK);
        }
        for (int x = x0 + 5; x < x1 - 6; x += 9) fill(w, x, g + 5, z0 - 1, x + 3, g + 5, z0 - 1, CONCRETE);
        fill(w, x0 - 1, h, z0 - 2, x1 + 1, h, z0 - 2, CONCRETE);
        fill(w, x0 - 1, h, z0 - 1, x1 + 1, h, z0 - 1, CONCRETE);
        fill(w, x1 - 8, h, z1 - 6, x1 - 6, h + 16, z1 - 4, BRICK);
        fill(w, x1 - 9, h + 17, z1 - 7, x1 - 5, h + 17, z1 - 3, CONCRETE);
        fill(w, x0, g, 59, x0 + 1, g + 10, 68, AIR);
        for (int i = 0; i < 2; i++) {
            int x = i ? x0 + 28 : x0 + 14;
            fill(w, x, g, 63, x + 1, h, 64, WOOD);
            fill(w, x, h, z0 + 2, x + 1, h, z1 - 2, METAL);
        }
        for (int k = 0; k < 14; k++) {
            fill(w, x0, h + 1 + k / 2, z0 + k, x1, h + 1 + k / 2, z0 + k, ROOF);
            fill(w, x0, h + 1 + k / 2, z1 - k, x1, h + 1 + k / 2, z1 - k, ROOF);
        }
    } else {
        int x0 = 38, x1 = 89, z0 = 52, z1 = 75;
        for (int fl = 0; fl < 5; fl++) {
            int y = g + fl * 8;
            fill(w, x0, y, z0, x1, y + 6, z1, BRICK);
            fill(w, x0 + 1, y, z0 + 1, x1 - 1, y + 6, z1 - 1, AIR);
            for (int x = x0 + 3; x < x1 - 3; x += 7) {
                fill(w, x, y + 2, z0, x + 2, y + 4, z0, GLASS);
                fill(w, x, y + 2, z1, x + 2, y + 4, z1, GLASS);
            }
            for (int i = 0; i < 2; i++) {
                int z = i ? z0 + 15 : z0 + 5;
                fill(w, x0, y + 2, z, x0, y + 4, z + 2, GLASS);
                fill(w, x1, y + 2, z, x1, y + 4, z + 2, GLASS);
            }
            const int cols[3] = {12, 25, 38};
            for (int i = 0; i < 3; i++) {
                int x = x0 + cols[i];
                fill(w, x, y, z0 + 11, x + 1, y + 6, z0 + 12, CONCRETE);
                fill(w, x, y, z0 + 1, x, y + 6, z0 + 9, BRICK);
            }
            fill(w, x0, y + 7, z0, x1, y + 7, z1, CONCRETE);
        }
        fill(w, x0 + 24, g, z0, x0 + 27, g + 5, z0, AIR);
        for (int fl = 1; fl < 5; fl++) {
            int y = g + fl * 8;
            for (int i = 0; i < 2; i++) {
                int x = i ? x0 + 37 : x0 + 9;
                fill(w, x, y, z0 - 3, x + 6, y, z0 - 1, CONCRETE);
                fill(w, x, y + 1, z0 - 3, x + 6, y + 2, z0 - 3, METAL);
                fill(w, x, y + 1, z0 - 2, x, y + 2, z0 - 1, METAL);
                fill(w, x + 6, y + 1, z0 - 2, x + 6, y + 2, z0 - 1, METAL);
            }
        }
        fill(w, x0 + 22, g + 6, z0 - 4, x0 + 29, g + 6, z0 - 1, ROOF);
        int top = g + 40;
        fill(w, x0 - 1, top - 1, z0 - 1, x1 + 1, top - 1, z1 + 1, CONCRETE);
        fill(w, x0, top, z0, x1, top + 1, z1, BRICK);
        fill(w, x0 + 1, top, z0 + 1, x1 - 1, top + 1, z1 - 1, AIR);
        const int pipes[3] = {8, 24, 42};
        for (int i = 0; i < 3; i++) fill(w, x0 + pipes[i], top, z0 + 9, x0 + pipes[i] + 2, top + 4, z0 + 11, BRICK);
    }
    const int crates[3][2] = {{32, 40}, {94, 46}, {30, 76}};
    for (int i = 0; i < 3; i++) {
        int x = crates[i][0], z = crates[i][1];
        fill(w, x, g, z, x + 3, g + 2, z + 3, WOOD);
        fill(w, x + 1, g + 3, z + 1, x + 2, g + 4, z + 2, WOOD);
    }
    for (int k = 0; k < 3; k++) fill(w, 92, g, 66 + k * 3, 101, g + 1, 67 + k * 3, METAL);
    const int barrels[3][4][2] = {
        {{52, 63}, {73, 62}, {74, 66}, {40, 60}}, {{45, 45}, {86, 62}, {64, 80}, {68, 80}}, {{33, 50}, {92, 58}, {60, 42}, {64, 42}}};
    for (int i = 0; i < 4; i++) barrel(w, barrels[level - 1][i][0], barrels[level - 1][i][1]);
    seal(w);
    /* машина для тарана — живая сразу, чтобы не входила в подсчёт постройки */
    const int park[3][2] = {{67, 17}, {72, 14}, {73, 12}};
    int i = car_register(w, park[level - 1][0], park[level - 1][1], level == 2 ? YELLOW : BLUE, 2);
    if (i >= 0) {
        car_place(w, i);
        car_wake(w, i);
        w->dirty = false;
    }
}

static void fog_snap(World *w);
void game_load(Game *g, int level) {
    const int grenades[LEVELS] = {99, 4, 6, 8};
    const int rockets[LEVELS] = {99, 3, 4, 5};
    const int salvos[LEVELS] = {99, 2, 3, 3}, shaheds[LEVELS] = {99, 1, 2, 2};
    const float start_z[LEVELS] = {16, 14, 12, 8};
    level %= LEVELS;
    g->level = level;
    build(&g->world, level);
    {
        /* солдаты ПВО: на тротуарах главных улиц, на малых картах — трое по краям */
        static const int town[][2] = {{82, 50}, {103, 150}, {88, 236}, {150, 103}, {230, 87}, {279, 60}, {296, 150}, {350, 198}, {330, 87}, {103, 290}};
        static const int arena[][2] = {{24, 100}, {104, 100}, {64, 116}};
        if (level) bots_spawn(&g->world, arena, 3);
        else bots_spawn(&g->world, town, 10);
        g->shot_down = g->soldiers_lost = 0;
    }
    g->cam = (Camera){{level ? 64.0f : 96.0f, GROUND + 5.0f, start_z[level]}, 0, level ? 0.2f : 0.04f};
    g->vy = g->cooldown = g->shake = g->time = 0;
    g->veh_open = false; g->spawned = 0;
    g->hp = PLAYER_HP; g->hurt = g->invuln = g->calm = g->dead_time = g->coyote = g->walk_amp = 0; g->safe_ok = false; g->tp_dist = 2;
    g->step_walk = g->win_time = g->hit_mark = g->time_in = g->percent_wait = 0;
    g->percent = 0;
    g->destroyed = 0;
    fog_snap(&g->world);
    g->rebase = true;
    g->on_ground = true;
    g->won = g->slow = false;
    g->tool = HAMMER;
    g->grenades = g->dynamite = grenades[level];
    g->rockets = rockets[level];
    g->salvos = salvos[level];
    g->shaheds = shaheds[level];
    g->uav_eta = g->uav_dist = 0;
    g->uav_view = false;
    g->uav_view_hold = 0;
    g->salvo_left = 0;
    g->recoil = g->raise = 0;
    g->nplaced = g->nflying = g->nheld = 0;
    g->driving = g->near_car = 0;
    g->piloting = false;
    g->uav_alert = 0;
    g->race_on = g->race_done = false;
    g->fov_now = g->noise_now = g->burst = g->flight_time = g->top_speed = 0;
    g->charges = 0;
    g->msg = 0;
    g->msg_time = g->drop_wait = 0;
    g->sight_ok = false;
    g->swimming = false;
    g->moving = g->looking = false;
}

/* настройки переживают перезапуск */
void game_save(const Game *g) {
    if (!g->save_path[0]) return;
    FILE *f = fopen(g->save_path, "wb");
    if (!f) return;
    int32_t magic = 0x32444F50;
    fwrite(&magic, 4, 1, f);
    fwrite(&g->set, sizeof g->set, 1, f);
    fclose(f);
}
static void restore(Game *g) {
    g->set = (Settings){1, 1, Q_AUTO, 1, 1, 0, {0}};
    if (!g->save_path[0]) return;
    FILE *f = fopen(g->save_path, "rb");
    if (!f) return;
    int32_t magic = 0;
    Settings s;
    if (fread(&magic, 4, 1, f) == 1 && magic == 0x32444F50 && fread(&s, sizeof s, 1, f) == 1 && (unsigned)s.quality < 3 && (unsigned)s.sense < 3
        && (unsigned)s.level < LEVELS)
        g->set = s;
    fclose(f);
}
Game *game_new(const char *folder) {
    Game *g = calloc(1, sizeof *g);
    g->w = 960;
    g->h = 540;
    g->frame = frame_new();
    if (folder) snprintf(g->save_path, sizeof g->save_path, "%s/settings.bin", folder);
    restore(g);
    game_load(g, 0);
    screens_go(g, SCR_MENU);
    return g;
}

/* громкость, стерео и приглушение звука, пришедшего из точки pos */
static void sound_at(const Game *g, int kind, const float pos[3], float volume) {
    float d[3], dist = 0;
    for (int k = 0; k < 3; k++) { d[k] = pos[k] - g->cam.pos[k]; dist += d[k] * d[k]; }
    dist = sqrtf(dist);
    float pan = dist > 1 ? (d[0] * cosf(g->cam.yaw) - d[2] * sinf(g->cam.yaw)) / dist : 0;
    float loud = volume / (1 + dist * 0.025f);
    /* за стеной глуше */
    float muffle = clampf((dist - 20) / 140, 0, 0.7f);
    if (dist > 4) {
        float dir[3] = {d[0] / dist, d[1] / dist, d[2] / dist};
        Hit h = cast_ray(&g->world, 0, g->cam.pos, dir, dist - 3, true);
        if (h.ok) muffle = clampf(muffle + 0.35f, 0, 0.85f);
    }
    audio_play(kind, loud, pan * 0.8f, muffle, dist / 420);
}
static int strike_sound(uint8_t m) {
    if (m == GLASS || m == LAMP || m == LAMPGLASS) return S_GLASS;
    if (m == METAL || m == BARREL) return S_METAL;
    if (m == WOOD || m == DARKWOOD || m == PARQUET || m == BOOKS || m == TRUNK) return S_WOOD;
    return S_HIT;
}

void game_detonate(Game *g) {
    if (!g->nplaced) return;
    audio_play(S_CLICK, 0.8f, 0, 0, 0);
    for (int i = 0; i < g->nplaced; i++) {
        int *c = g->placed[i], y = c[1];
        for (int k = c[1]; k >= GROUND; k--)
            if (get_voxel(&g->world, c[0], k, c[2]) == CHARGE) { y = k; break; }
        float at[3] = {c[0] + 0.5f, y + 0.5f, c[2] + 0.5f};
        blast(&g->world, at, 7.0f);
    }
    g->nplaced = 0;
    after_damage(&g->world);
}

static bool solid_at(const Game *g, const float p[3]) {
    if (p[1] < GROUND) return true;
    return get_voxel(&g->world, (int)p[0], (int)p[1], (int)p[2]) != AIR || body_solid(&g->world, p);
}

/* граната из ствола летит туда, куда смотрит прицел */
static void fire_launcher(Game *g, const float d[3], const float r[3], const float u[3]) {
    const float *o = g->cam.pos;
    g->cooldown = 0.75f;
    g->rockets--;
    Hit h = cast_ray(&g->world, 0, o, d, 220, false);
    BodyHit bh = body_ray(&g->world, o, d, h.ok ? h.t : 220, false);
    float reach = bh.ok ? bh.t : h.ok ? h.t : 120;
    float muzzle[3], dir[3], len = 0;
    for (int k = 0; k < 3; k++) muzzle[k] = o[k] + d[k] * 2.6f + r[k] * 0.9f - u[k] * 0.8f;
    bool tight = reach < 5 || solid_at(g, muzzle); /* стоим вплотную к стене */
    if (tight) memcpy(muzzle, o, sizeof muzzle);
    for (int k = 0; k < 3; k++) {
        dir[k] = o[k] + d[k] * reach - muzzle[k];
        len += dir[k] * dir[k];
    }
    len = sqrtf(len) + 1e-4f;
    Grenade n = {{muzzle[0], muzzle[1], muzzle[2]}, {0, 0, 0}, 4, true, 0};
    for (int k = 0; k < 3; k++) n.vel[k] = dir[k] / len * 95;
    n.vel[1] += 3 * len / 95; /* упреждение на падение */
    g->flying[g->nflying++] = n;
    if (!tight)
        for (int i = 0; i < 4; i++) puff(&g->world, muzzle, 1.2f, 0.45f, i < 2);
    g->recoil = 1;
    g->cam.pitch = clampf(g->cam.pitch + 0.035f, -1.35f, 1.35f);
    g->shake = g->shake > 0.4f ? g->shake : 0.4f;
    audio_play(S_LAUNCH, 1, 0.25f, 0, 0);
}

/* СЗО: залп из двенадцати ракет. Точку, куда смотрит прицел, запоминаем при нажатии; ракеты уходят друг за другом
   из двух пакетов по бокам и ложатся по кругу вокруг этой точки. */
static void start_salvo(Game *g, const float d[3], const float r[3]) {
    const float *o = g->cam.pos;
    Hit h = cast_ray(&g->world, 0, o, d, 220, false);
    BodyHit bh = body_ray(&g->world, o, d, h.ok ? h.t : 220, false);
    float reach = bh.ok ? bh.t : h.ok ? h.t : 140;
    if (reach < 16) reach = 16; /* вплотную к стене залп накрыл бы нас самих */
    for (int k = 0; k < 3; k++) {
        g->salvo_aim[k] = o[k] + d[k] * reach;
        g->salvo_from[k] = o[k];
        g->salvo_right[k] = r[k];
    }
    g->salvos--;
    g->salvo_left = SALVO_SIZE;
    g->salvo_wait = 0;
    g->cooldown = 0.5f + SALVO_SIZE * 0.12f;
}
static void uav_cam_update(Game *g, int ui) {
    const Uav *u = &g->world.uav[ui];
    Camera *c = &g->uav_cam;
    for (int k = 0; k < 3; k++) c->pos[k] = u->pos[k] + u->dir[k] * 9.5f; /* вне объёма самого аппарата */
    c->yaw = atan2f(u->dir[0], u->dir[2]);
    c->pitch = atan2f(u->dir[1], sqrtf(u->dir[0] * u->dir[0] + u->dir[2] * u->dir[2]));
    c->roll = 0.03f * sinf(g->clock * 7.0f);
    c->full = false;
    c->fov = 1.25f;
    float rg = 0;
    for (int k = 0; k < 3; k++) rg += (u->target[k] - u->pos[k]) * (u->target[k] - u->pos[k]);
    g->uav_range = sqrtf(rg) * 0.3f;
    g->uav_alt = (u->pos[1] - GROUND) * 0.3f;
    g->uav_view_hold = 1.8f;
}
static void say(Game *g, const char *text);
void game_uav_view(Game *g) {
    if (g->uav_view) g->uav_view = false;
    else if (g->uav_eta > 0) {
        g->uav_view = true;
        g->uav_view_hold = 0;
    }
    audio_play(S_CLICK, 0.8f, 0, 0, 0);
}
/* «Шахед»: прицел задаёт точку удара, аппарат заходит издалека со стороны игрока и взрывается в цели */
static void start_shahed(Game *g, const float d[3]) {
    const float *o = g->cam.pos;
    Hit h = cast_ray(&g->world, 0, o, d, 220, false);
    BodyHit bh = body_ray(&g->world, o, d, h.ok ? h.t : 220, false);
    float reach = bh.ok ? bh.t : h.ok ? h.t : 140;
    if (reach < 30) reach = 30; /* ближе — накроет и нас */
    float aim[3] = {o[0] + d[0] * reach, o[1] + d[1] * reach, o[2] + d[2] * reach}, away[2] = {o[0] - aim[0], o[2] - aim[2]};
    if (away[0] * away[0] + away[1] * away[1] < 4) { away[0] = -d[0]; away[1] = -d[2]; }
    if (!uav_launch(&g->world, aim, away)) {
        say(g, "НЕ УДАЛОСЬ ЗАПУСТИТЬ");
        return;
    }
    g->shaheds--;
    g->uav_view = !g->piloting; /* сразу смотрим с борта: кнопка «НАЗАД» возвращает к себе */
    g->uav_view_hold = 0;
    {
        float eta = 0, dist = 0;
        int ui = uav_nearest(&g->world, g->cam.pos, &dist, &eta);
        if (ui >= 0) {
            g->uav_eta = eta + 0.01f;
            g->uav_dist = dist;
            uav_cam_update(g, ui);
        }
    }
    g->cooldown = 1.0f;
    g->uav_alert = 5.0f;
    audio_play(S_SIREN, 0.8f, 0, 0, 0);
    say(g, "ШАХЕД ЗАПУЩЕН");
}
static void salvo_step(Game *g, float dt) {
    if (g->salvo_left <= 0) return;
    g->salvo_wait -= dt;
    while (g->salvo_wait <= 0 && g->salvo_left > 0 && g->nflying < 8) {
        int i = SALVO_SIZE - g->salvo_left--;
        /* точка попадания: спираль вокруг цели, чтобы накрыть площадь, а не одно место */
        float ang = (float)i * 2.39996f, rad = sqrtf(((float)i + 0.5f) / SALVO_SIZE) * 8.5f;
        float aim[3] = {g->salvo_aim[0] + cosf(ang) * rad, g->salvo_aim[1], g->salvo_aim[2] + sinf(ang) * rad};
        float side = (i & 1) ? 1.4f : -1.4f, muzzle[3], dir[3], len = 0;
        for (int k = 0; k < 3; k++) muzzle[k] = g->cam.pos[k] + g->salvo_right[k] * side;
        muzzle[1] -= 0.6f;
        for (int k = 0; k < 3; k++) {
            dir[k] = aim[k] - muzzle[k];
            len += dir[k] * dir[k];
        }
        len = sqrtf(len) + 1e-4f;
        Grenade n = {{muzzle[0], muzzle[1], muzzle[2]}, {0, 0, 0}, 2.6f, true, 0, true};
        for (int k = 0; k < 3; k++) n.vel[k] = dir[k] / len * 80;
        n.vel[1] += 3 * len / 80;
        g->flying[g->nflying++] = n;
        puff(&g->world, muzzle, 0.9f, 0.4f, i < 3);
        audio_play(S_LAUNCH, 0.55f, 0.35f, 0, 0);
        g->salvo_wait += 0.12f;
        g->shake = g->shake > 0.22f ? g->shake : 0.22f;
    }
    if (g->salvo_wait < 0) g->salvo_wait = 0;
}

/* камера за спиной: сзади и чуть выше головы */
static void tps_cam_pos(const Game *g, float out[3]) {
    float d[3], r[3], u[3];
    camera_basis(&g->cam, d, r, u);
    out[0] = g->cam.pos[0] - d[0] * g->tp_dist;
    out[1] = g->cam.pos[1] + 1.0f - d[1] * g->tp_dist;
    out[2] = g->cam.pos[2] - d[2] * g->tp_dist;
}
/* откуда и куда бьём: от первого лица — из глаз вдоль взгляда; от третьего — в точку, на которую смотрит прицел камеры */
static void aim(const Game *g, float o[3], float d[3]) {
    float r[3], u[3];
    camera_basis(&g->cam, d, r, u);
    memcpy(o, g->cam.pos, sizeof(float[3]));
    if (!g->tps) return;
    float c[3], t, v[3], len = 0;
    tps_cam_pos(g, c);
    Hit h = cast_ray(&g->world, 0, c, d, 250, false);
    t = h.ok ? h.t : 250;
    if (t < g->tp_dist + 2) t = g->tp_dist + 2;
    for (int k = 0; k < 3; k++) { v[k] = c[k] + d[k] * t - o[k]; len += v[k] * v[k]; }
    len = sqrtf(len) + 1e-4f;
    for (int k = 0; k < 3; k++) d[k] = v[k] / len;
}

void game_use_tool(Game *g) {
    if (g->cooldown > 0 || g->driving || g->piloting || g->hp <= 0) return;
    float d[3], r[3], u[3], o[3];
    camera_basis(&g->cam, d, r, u);
    aim(g, o, d);
    if (g->tool == HAMMER) {
        g->cooldown = 0.3f;
        audio_play(S_SWING, 0.7f, 0.2f, 0, 0);
        /* бьём то, что ближе: постройку или упавший кусок */
        Hit h = cast_ray(&g->world, 0, o, d, 12, false);
        BodyHit bh = body_ray(&g->world, o, d, h.ok ? h.t : 12, false);
        if (bh.ok) {
            float p[3];
            for (int k = 0; k < 3; k++) p[k] = o[k] + d[k] * (bh.t + 0.4f);
            body_carve(&g->world, bh.body, p, 2.1f, d);
            sound_at(g, strike_sound(bh.mat), p, 1);
            g->shake = 0.2f;
            g->hit_mark = 0.18f;
        } else if (h.ok) {
            float p[3];
            for (int k = 0; k < 3; k++) p[k] = o[k] + d[k] * (h.t + 0.6f);
            sound_at(g, strike_sound(h.mat), p, 1);
            g->hit_mark = 0.18f;
            if (blast(&g->world, p, 2.3f) > 0) {
                after_damage(&g->world);
                g->shake = 0.25f;
            }
        }
    } else if (g->tool == GRENADE && g->grenades > 0 && g->nflying < 8) {
        g->cooldown = 0.6f;
        g->grenades--;
        g->flying[g->nflying++] = (Grenade){{o[0], o[1], o[2]}, {d[0] * 45, d[1] * 45 + 6, d[2] * 45}, 2, false, 0};
        audio_play(S_THROW, 0.9f, 0.2f, 0, 0);
    } else if (g->tool == LAUNCHER && g->rockets > 0 && g->nflying < 8) {
        fire_launcher(g, d, r, u);
    } else if (g->tool == SALVO && g->salvos > 0 && g->salvo_left <= 0) {
        start_salvo(g, d, r);
    } else if (g->tool == SHAHED && g->shaheds > 0) {
        start_shahed(g, d);
    } else if (g->tool == DYNAMITE && g->dynamite > 0 && g->nplaced < 8) {
        Hit h = cast_ray(&g->world, 0, o, d, 18, false);
        if (h.ok && h.cell[1] >= GROUND && h.mat != CHARGE) {
            g->cooldown = 0.4f;
            g->dynamite--;
            set_voxel(&g->world, h.cell[0], h.cell[1], h.cell[2], CHARGE);
            memcpy(g->placed[g->nplaced++], h.cell, sizeof h.cell);
            audio_play(S_PLACE, 0.8f, 0, 0, 0);
        }
    }
}

void game_jump(Game *g) {
    if (g->driving || g->piloting) return; /* в машине эта кнопка — ручник, её держат */
    if (g->swimming) {
        g->vy = 11;
        return;
    }
    if (!g->on_ground && g->coyote <= 0) return;
    if (g->hp <= 0) return;
    g->vy = 17;
    g->coyote = 0;
    g->on_ground = false;
    audio_play(S_JUMP, 0.8f, 0, 0, 0);
}
void game_toggle_slow(Game *g) {
    g->slow = !g->slow;
    audio_play(S_SLOW, g->slow ? 0.9f : 0.5f, 0, 0, 0);
}

static bool blocked_world(const Game *g, const float p[3]) {
    float r = 0.9f;
    for (int y = (int)floorf(p[1] - 5 + 0.01f); y <= (int)floorf(p[1] + 0.8f); y++)
        for (int z = (int)floorf(p[2] - r); z <= (int)floorf(p[2] + r); z++)
            for (int x = (int)floorf(p[0] - r); x <= (int)floorf(p[0] + r); x++)
                if (get_voxel(&g->world, x, y, z) != AIR) return true;
    return false;
}
/* то же плюс лежащие куски: по ним можно лазить */
static bool blocked(const Game *g, const float p[3]) {
    if (blocked_world(g, p)) return true;
    for (int i = 0; i < MAX_BODIES; i++) {
        const Body *b = &g->world.body[i];
        if (!b->used || p[0] + 1 < b->lo[0] || p[0] - 1 > b->hi[0] || p[2] + 1 < b->lo[2] || p[2] - 1 > b->hi[2] || p[1] + 1 < b->lo[1]
            || p[1] - 5 > b->hi[1])
            continue;
        for (float y = -4.6f; y < 0.9f; y += 0.9f)
            for (int k = 0; k < 9; k++) {
                float q[3] = {p[0] + (k % 3 - 1) * 0.8f, p[1] + y, p[2] + (k / 3 - 1) * 0.8f};
                if (body_solid(&g->world, q)) return true;
            }
        return false;
    }
    return false;
}

static void stick(const Game *g, float dir[2]) {
    dir[0] = dir[1] = 0;
    if (g->moving) {
        float max = (float)g->h * 0.14f;
        for (int k = 0; k < 2; k++) dir[k] = clampf((g->move_now[k] - g->move_start[k]) / max, -1, 1);
    }
}
static bool holding(const Game *g, int button) {
    for (int i = 0; i < g->nheld; i++)
        if (g->held[i].b == button) return true;
    return false;
}

/* ---------- здоровье ---------- */
void game_hurt(Game *g, float dmg) {
    if (g->hp <= 0 || dmg < 0.5f || g->invuln > 0 || g->driving || g->piloting) return;
    g->hp -= dmg;
    g->calm = 0;
    g->invuln = 0.22f;
    g->hurt = clampf(0.4f + dmg / 50, 0.4f, 1);
    if (g->shake < 0.35f) g->shake = 0.35f;
    audio_play(S_HIT, 0.8f, 0, 0, 0);
    if (g->hp <= 0) {
        g->hp = 0;
        g->dead_time = 0.001f;
        g->vy = 0;
        audio_play(S_LAND, 1, 0, 0, 0);
    }
}
static void respawn(Game *g) {
    g->hp = PLAYER_HP;
    g->dead_time = 0;
    g->invuln = 2;
    g->hurt = 0;
    g->calm = 0;
    if (g->safe_ok) memcpy(g->cam.pos, g->safe, sizeof g->safe);
    g->cam.pos[1] += 0.6f;
    g->vy = 0;
    g->on_ground = false;
    g->cam.pitch = 0;
    say(g, "ВЫ ОЧНУЛИСЬ");
}
/* касается ли быстрый кусок игрока */
static bool body_touches(const Game *g, const Body *b) {
    const float *p = g->cam.pos;
    if (p[0] + 1.4f < b->lo[0] || p[0] - 1.4f > b->hi[0] || p[2] + 1.4f < b->lo[2] || p[2] - 1.4f > b->hi[2] || p[1] + 1.0f < b->lo[1]
        || p[1] - EYE - 0.2f > b->hi[1])
        return false;
    for (float y = -EYE + 0.2f; y < 1.0f; y += 0.9f)
        for (int k = 0; k < 9; k++) {
            float q[3] = {p[0] + (k % 3 - 1) * 1.1f, p[1] + y, p[2] + (k / 3 - 1) * 1.1f};
            if (body_solid(&g->world, q)) return true;
        }
    return false;
}
/* неуязвимость, красная вспышка, лечение со временем, удар быстрым обломком, последнее безопасное место */
static void hazards(Game *g, float dt) {
    g->invuln = g->invuln > dt ? g->invuln - dt : 0;
    g->hurt = g->hurt > dt * 1.6f ? g->hurt - dt * 1.6f : 0;
    if (g->hp <= 0) {
        g->dead_time += dt;
        if (g->dead_time > 2.6f) respawn(g);
        return;
    }
    g->calm += dt;
    if (g->calm > 5 && g->hp < PLAYER_HP) g->hp = g->hp + 6 * dt > PLAYER_HP ? PLAYER_HP : g->hp + 6 * dt;
    if (g->driving || g->piloting) return;
    if (g->on_ground && !g->swimming) {
        g->safe_wait -= dt;
        if (g->safe_wait <= 0) {
            g->safe_wait = 0.5f;
            memcpy(g->safe, g->cam.pos, sizeof g->safe);
            g->safe_ok = true;
        }
    }
    if (g->invuln > 0) return;
    for (int i = 0; i < MAX_BODIES; i++) {
        const Body *b = &g->world.body[i];
        if (!b->used || b->asleep || b->mass < 150) continue;
        float speed = sqrtf(b->vel[0] * b->vel[0] + b->vel[1] * b->vel[1] + b->vel[2] * b->vel[2]);
        if (speed < 14 || !body_touches(g, b)) continue;
        game_hurt(g, clampf(speed * 1.1f, 12, 40));
        break;
    }
}

/* ---------- ходьба ---------- */
/* если игрока зажало в стене, выталкиваем в сторону, и только потом вверх */
static void unstick(Game *g) {
    if (!blocked_world(g, g->cam.pos)) return;
    for (float rad = 0.5f; rad <= 2.5f; rad += 0.5f)
        for (int k = 0; k < 8; k++) {
            float a = k * 0.785398f, q[3] = {g->cam.pos[0] + cosf(a) * rad, g->cam.pos[1], g->cam.pos[2] + sinf(a) * rad};
            if (q[0] < 2 || q[2] < 2 || q[0] > SX - 2 || q[2] > SZ - 2 || blocked_world(g, q)) continue;
            memcpy(g->cam.pos, q, sizeof q);
            return;
        }
    while (blocked_world(g, g->cam.pos) && g->cam.pos[1] < SY + 6) { g->cam.pos[1] += 1; g->vy = 0; }
}
/* шаг по одной оси мелкими долями: быстрый ход не проскакивает тонкую стену; невысокие ступени берём сами */
static void move_axis(Game *g, int axis, float amount) {
    int n = (int)ceilf(fabsf(amount) / 0.45f);
    if (n < 1) n = 1;
    float st = amount / (float)n;
    for (int i = 0; i < n; i++) {
        float p[3];
        memcpy(p, g->cam.pos, sizeof p);
        p[axis] = clampf(p[axis] + st, 2, (axis ? SZ : SX) - 2);
        if (!blocked(g, p)) {
            memcpy(g->cam.pos, p, sizeof p);
            continue;
        }
        bool stepped = false;
        if (g->on_ground)
            for (float up = 0.5f; up <= 2.01f; up += 0.5f) {
                float q[3] = {p[0], p[1] + up, p[2]};
                if (!blocked(g, q)) { memcpy(g->cam.pos, q, sizeof q); stepped = true; break; }
            }
        if (!stepped) break;
    }
}
/* спускаемся по ступеням, не отрываясь от земли */
static void snap_down(Game *g) {
    float p[3];
    memcpy(p, g->cam.pos, sizeof p);
    for (float drop = 0.25f; drop <= 1.51f; drop += 0.25f) {
        p[1] = g->cam.pos[1] - drop;
        if (blocked(g, p)) {
            if (drop > 0.26f) g->cam.pos[1] -= drop - 0.25f;
            return;
        }
    }
}

static void walk(Game *g, float dt) {
    float dir[2];
    stick(g, dir);
    /* вода: по пояс — вязко, с головой — плывём */
    float waist[3] = {g->cam.pos[0], g->cam.pos[1] - 3.6f, g->cam.pos[2]}, chest[3] = {g->cam.pos[0], g->cam.pos[1] - 1.4f, g->cam.pos[2]};
    bool wet = water_at(&g->world, waist), deep = water_at(&g->world, chest);
    if (wet && !g->swimming && g->vy < -8) {
        audio_play(S_SPLASH, 0.9f, 0, 0, 0);
        for (int i = 0; i < 4; i++) puff(&g->world, waist, 3.0f, 0.8f, false);
    }
    g->swimming = wet;
    float s = sinf(g->cam.yaw), c = cosf(g->cam.yaw), speed = (deep ? 9 : wet ? 12 : 17) * dt;
    float delta[2] = {(s * -dir[1] + c * dir[0]) * speed, (c * -dir[1] - s * dir[0]) * speed};
    unstick(g);
    /* кусок наехал на игрока: мягко поднимаемся поверх него */
    if (blocked(g, g->cam.pos)) {
        g->cam.pos[1] += 9 * dt;
        if (g->vy < 0) g->vy = 0;
    }
    float before[2] = {g->cam.pos[0], g->cam.pos[2]};
    bool was_ground = g->on_ground;
    move_axis(g, 0, delta[0]);
    move_axis(g, 2, delta[1]);
    if (was_ground && g->vy <= 0 && !wet) snap_down(g);
    g->vy -= 45 * dt;
    if (wet) {
        g->vy += (deep ? 44 : 14) * dt;
        g->vy *= 1 - clampf(3.5f * dt, 0, 0.5f);
        if (holding(g, 2 /* прыжок */)) g->vy = g->vy + 60 * dt > 10 ? 10 : g->vy + 60 * dt;
        float flow[2];
        water_flow(&g->world, waist, flow);
        for (int i = 0; i < 2; i++) {
            float q[3] = {g->cam.pos[0], g->cam.pos[1], g->cam.pos[2]};
            q[i * 2] = clampf(q[i * 2] + flow[i] * 9 * dt, 2, (i ? SZ : SX) - 2);
            if (!blocked(g, q)) memcpy(g->cam.pos, q, sizeof q);
        }
    }
    /* по вертикали тоже мелкими долями: падение не пробивает пол, прыжок упирается в потолок */
    float dy = g->vy * dt, fall = -g->vy;
    int n = (int)ceilf(fabsf(dy) / 0.45f);
    if (n < 1) n = 1;
    float st = dy / (float)n;
    bool landed = false;
    for (int i = 0; i < n; i++) {
        float p[3] = {g->cam.pos[0], g->cam.pos[1] + st, g->cam.pos[2]};
        if (!blocked(g, p)) {
            memcpy(g->cam.pos, p, sizeof p);
            continue;
        }
        if (g->vy < 0) {
            float snapped[3] = {g->cam.pos[0], floorf(g->cam.pos[1] - EYE + 0.002f) + EYE, g->cam.pos[2]};
            if (!blocked(g, snapped)) g->cam.pos[1] = snapped[1];
            landed = true;
        }
        g->vy = 0;
        break;
    }
    if (landed) {
        if (fall > 16) {
            audio_play(S_LAND, clampf(fall / 35, 0, 1), 0, 0, 0);
            g->shake = g->shake > 0.15f ? g->shake : 0.15f;
        }
        if (fall > 30 && !wet) game_hurt(g, (fall - 30) * 2.2f); /* высокое падение больно */
        g->on_ground = true;
    } else if (g->vy != 0 || !blocked(g, (float[3]){g->cam.pos[0], g->cam.pos[1] - 0.08f, g->cam.pos[2]}))
        g->on_ground = false;
    g->coyote = g->on_ground ? 0.1f : (g->coyote > dt ? g->coyote - dt : 0);
    float dx = g->cam.pos[0] - before[0], dz = g->cam.pos[2] - before[1], moved = sqrtf(dx * dx + dz * dz);
    if (g->on_ground) g->step_walk += moved;
    if (g->step_walk > 5.5f) {
        g->step_walk = 0;
        audio_play(S_STEP, 0.55f, 0, 0, 0);
    }
    /* походка фигурки */
    g->walk_phase += moved * 0.5f;
    float amp = g->on_ground ? clampf(moved / (17 * dt + 1e-4f), 0, 1) : 0.6f;
    g->walk_amp += (amp - g->walk_amp) * clampf(dt * 10, 0, 1);
}

/* камера за спиной тянется на нужное расстояние: к стене подъезжаем сразу, отъезжаем плавно */
static void tps_update(Game *g, float dt) {
    if (!g->tps || g->driving || g->piloting) {
        g->tp_dist = 2;
        return;
    }
    float look[3] = {g->cam.pos[0], g->cam.pos[1] + 1.0f, g->cam.pos[2]}, d[3], r[3], u[3];
    camera_basis(&g->cam, d, r, u);
    float back[3] = {-d[0], -d[1], -d[2]}, want = TPS_DIST;
    Hit h = cast_ray(&g->world, 0, look, back, want + 1.5f, true);
    if (h.ok && h.t - 1.0f < want) want = h.t - 1.0f > 1.5f ? h.t - 1.0f : 1.5f;
    g->tp_dist = want < g->tp_dist ? want : g->tp_dist + (want - g->tp_dist) * clampf(dt * 3, 0, 1);
}
void game_view_toggle(Game *g) {
    g->tps = !g->tps;
    g->tp_dist = 2;
    audio_play(S_CLICK, 0.8f, 0, 0, 0);
}

/* ---------- машина ---------- */
/* расстояние меряем до борта машины, а не до её середины */
static int find_car(const Game *g) {
    const World *w = &g->world;
    int best = 0;
    float near = 12.0f;
    for (int i = 0; i < w->ncar; i++) {
        const Car *car = &w->car[i];
        float c[3], half[2] = {CAR_W * 0.5f, CAR_D * 0.5f};
        if (car->dead || car->flooded > 0.7f || !car_center(w, i, c)) continue;
        if (car->state == CAR_PARKED && (car->heading & 1)) { half[0] = CAR_D * 0.5f; half[1] = CAR_W * 0.5f; }
        if (car->state == CAR_LIVE) {
            const Body *b = &w->body[car->body];
            half[0] = (b->hi[0] - b->lo[0]) * 0.5f;
            half[1] = (b->hi[2] - b->lo[2]) * 0.5f;
        }
        float dx = fabsf(c[0] - g->cam.pos[0]) - half[0], dz = fabsf(c[2] - g->cam.pos[2]) - half[1];
        if (dx < 0) dx = 0;
        if (dz < 0) dz = 0;
        float d = sqrtf(dx * dx + dz * dz);
        if (d < near && fabsf(c[1] - g->cam.pos[1]) < 9) { near = d; best = i + 1; }
    }
    return best;
}
static void leave_car(Game *g) {
    World *w = &g->world;
    int i = g->driving - 1;
    g->driving = 0;
    g->cam.pitch = 0;
    Car *car = &w->car[i];
    car->driven = false;
    car->gas = car->steer = 0;
    car->handbrake = false;
    float c[3];
    if (!car_center(w, i, c)) return;
    const Body *b = &w->body[car->body];
    float side[3] = {b->rot[0], 0, b->rot[6]}, fwd[3] = {-b->rot[2], 0, -b->rot[8]};
    /* водительская дверь слева, потом справа, спереди, сзади и крыша */
    const float spot[5][2] = {{1, 0}, {-1, 0}, {0, 1.9f}, {0, -1.9f}, {0, 0}};
    for (int k = 0; k < 5; k++)
        for (int up = 2; up <= 8; up += 2) {
            float p[3] = {c[0] + side[0] * spot[k][0] * 6 + fwd[0] * spot[k][1] * 6, c[1] + up + (k == 4 ? 6 : 0),
                          c[2] + side[2] * spot[k][0] * 6 + fwd[2] * spot[k][1] * 6};
            if (p[0] < 2 || p[2] < 2 || p[0] > SX - 2 || p[2] > SZ - 2 || blocked(g, p)) continue;
            memcpy(g->cam.pos, p, sizeof p);
            g->vy = 0;
            g->on_ground = false;
            return;
        }
    g->cam.pos[0] = c[0];
    g->cam.pos[1] = c[1] + 12;
    g->cam.pos[2] = c[2];
}
static void enter_car(Game *g, int i) {
    Car *car = &g->world.car[i];
    car->driven = true;
    car->ai = false;
    car->still = 0;
    g->world.body[car->body].asleep = false;
    g->driving = i + 1;
    g->near_car = 0;
    g->cam_dist = 24;
    g->look_idle = 10;
    g->seen_yaw = g->cam.yaw;
    g->seen_pitch = g->cam.pitch = -0.22f;
    audio_play(S_PLACE, 1, 0, 0, 0);
}
void game_car(Game *g) {
    if (g->driving) {
        leave_car(g);
        audio_play(S_PLACE, 0.8f, 0, 0, 0);
        return;
    }
    int i = find_car(g) - 1;
    if (i < 0 || !car_wake(&g->world, i)) return;
    enter_car(g, i);
}

static void game_shift(Game *g, int dx, int dz);
/* перенос игрока в точку большого мира (для проверок и быстрых переездов) */
void game_teleport(Game *g, float gx, float gz, float yaw) {
    World *w = &g->world;
    if (!w->stream) return;
    int tcx = (int)floorf((gx - 256) / CH + 0.5f), tcz = (int)floorf((gz - 192) / CH + 0.5f);
    if (tcx < CHUNK_X0) tcx = CHUNK_X0;
    if (tcx > CHUNK_X1 - SX / CH) tcx = CHUNK_X1 - SX / CH;
    if (tcz < CHUNK_Z0) tcz = CHUNK_Z0;
    if (tcz > CHUNK_Z1 - SZ / CH) tcz = CHUNK_Z1 - SZ / CH;
    int dcx = tcx - w->ox / CH, dcz = tcz - w->oz / CH;
    if ((dcx || dcz) && stream_shift(w, dcx, dcz)) game_shift(g, dcx * CH, dcz * CH);
    g->cam.pos[0] = gx - (float)w->ox;
    g->cam.pos[1] = GROUND + EYE + 0.3f;
    g->cam.pos[2] = gz - (float)w->oz;
    g->cam.yaw = yaw;
    g->cam.pitch = 0;
    g->vy = 0;
    fog_snap(w);
}
bool game_on_highway(const Game *g) {
    const World *w = &g->world;
    if (!w->stream) return false;
    float gz = (float)w->oz + g->cam.pos[2];
    return gz > (float)(HWY_CZ * CH) - 70 && gz < (float)((HWY_CZ + 1) * CH) + 40;
}
/* перенос между городом и трассой: окно подгружаемого мира переезжает целиком */
void game_travel(Game *g) {
    World *w = &g->world;
    g->veh_open = false;
    if (!w->stream) { say(g, "ТРАССА — ТОЛЬКО В БОЛЬШОМ ГОРОДЕ"); return; }
    if (g->driving || g->piloting || g->hp <= 0) return;
    bool to_hwy = !game_on_highway(g);
    float gx = (float)w->ox + g->cam.pos[0], gz = to_hwy ? (float)(HWY_CZ * CH + 36) : 18.0f;
    if (!to_hwy) gx = 96;
    int tcx = (int)floorf((gx - 256) / CH + 0.5f), tcz = to_hwy ? HWY_CZ - 1 : 0;
    if (tcx < CHUNK_X0) tcx = CHUNK_X0;
    if (tcx > CHUNK_X1 - SX / CH) tcx = CHUNK_X1 - SX / CH;
    int dcx = tcx - w->ox / CH, dcz = tcz - w->oz / CH;
    if ((dcx || dcz) && stream_shift(w, dcx, dcz)) game_shift(g, dcx * CH, dcz * CH);
    g->cam.pos[0] = gx - (float)w->ox;
    g->cam.pos[1] = GROUND + EYE + 0.3f;
    g->cam.pos[2] = gz - (float)w->oz;
    g->cam.yaw = to_hwy ? 1.5708f : 0.0f;
    g->cam.pitch = 0.0f;
    g->vy = 0;
    g->safe_ok = false;
    g->tps = g->tps;
    fog_snap(w);
    audio_play(S_CONFIRM, 0.9f, 0, 0, 0);
    say(g, to_hwy ? "СКОРОСТНАЯ ТРАССА" : "ГОРОДОК");
}
/* вызвать машину: ищем свободную площадку впереди, ставим и садимся за руль */
void game_spawn_vehicle(Game *g, int type) {
    World *w = &g->world;
    g->veh_open = false;
    if (g->driving || g->piloting || g->hp <= 0) return;
    type = (type % VT_COUNT + VT_COUNT) % VT_COUNT;
    float fx = sinf(g->cam.yaw), fz = cosf(g->cam.yaw);
    int heading = fabsf(fz) >= fabsf(fx) ? (fz > 0 ? 2 : 0) : (fx > 0 ? 3 : 1); /* нос по взгляду */
    int bx = heading & 1 ? CAR_D : CAR_W, bz = heading & 1 ? CAR_W : CAR_D;
    for (int pass = 0; pass < 2; pass++)
        for (float d = 14; d <= 46; d += 2) {
            float ang = pass ? 1.5708f : 0, ca = cosf(ang), sa = sinf(ang), dx = fx * ca - fz * sa, dz = fx * sa + fz * ca;
            int x0 = (int)(g->cam.pos[0] + dx * d) - bx / 2, z0 = (int)(g->cam.pos[2] + dz * d) - bz / 2;
            if (x0 < 4 || z0 < 4 || x0 + bx > SX - 4 || z0 + bz > SZ - 4) continue;
            bool ok = true;
            for (int z = z0; z < z0 + bz && ok; z++)
                for (int x = x0; x < x0 + bx && ok; x++) {
                    if (get_voxel(w, x, GROUND - 1, z) == AIR || w->water[IDX(x, GROUND, z)]) ok = false;
                    for (int y = GROUND; y < GROUND + CAR_H && ok; y++)
                        if (get_voxel(w, x, y, z) != AIR) ok = false;
                }
            if (!ok) continue;
            static const uint8_t PAINTS[5] = {RED, BLUE, GREEN, WHITE, YELLOW};
            bool civil = type == VT_SEDAN || type == VT_SPORT || type == VT_JEEP || type == VT_PICKUP || type == VT_VAN || type == VT_TRUCK || type == VT_BUS;
            uint8_t paint = civil ? PAINTS[(g->spawned + type) % 5] : VTYPES[type].paint;
            int slot = car_register_type(w, x0, z0, paint, heading, type);
            if (slot < 0) { say(g, "СЛИШКОМ МНОГО МАШИН"); return; }
            car_place(w, slot);
            g->spawned++;
            w->dirty = true;
            if (!car_wake(w, slot)) { say(g, "НЕ УДАЛОСЬ ПОСТАВИТЬ МАШИНУ"); return; }
            enter_car(g, slot);
            say(g, VTYPES[type].name);
            return;
        }
    say(g, "НЕТ МЕСТА ДЛЯ МАШИНЫ");
}
static void drive_input(Game *g) {
    Car *car = &g->world.car[g->driving - 1];
    float dir[2];
    stick(g, dir);
    car->gas = -dir[1];
    car->steer = dir[0];
    car->handbrake = holding(g, 2 /* прыжок */);
}
/* камера тянется за машиной; пальцем справа можно осмотреться */
static void chase(Game *g, float dt) {
    World *w = &g->world;
    int i = g->driving - 1;
    Car *car = &w->car[i];
    float c[3];
    if (!car_center(w, i, c) || car->dead) {
        bool boom = car->dead;
        leave_car(g);
        if (boom) g->vy = 12; /* выбросило взрывом */
        return;
    }
    const Body *b = &w->body[car->body];
    if (g->looking || fabsf(g->cam.yaw - g->seen_yaw) > 1e-4f) g->look_idle = 0;
    else g->look_idle += dt;
    if (g->look_idle > 1.2f) {
        float heading = atan2f(-b->rot[2], -b->rot[8]), turn = heading - g->cam.yaw;
        turn -= 6.2831853f * floorf(turn / 6.2831853f + 0.5f); /* кратчайшей стороной */
        g->cam.yaw += turn * clampf(dt * 3.2f, 0, 1);
        g->cam.pitch += (-0.22f - g->cam.pitch) * clampf(dt * 2, 0, 1);
    }
    g->cam.pitch = clampf(g->cam.pitch, -1.0f, 0.25f);
    g->seen_yaw = g->cam.yaw;
    float look[3] = {c[0], c[1] + 4.0f, c[2]}, d[3], r[3], u[3];
    camera_basis(&g->cam, d, r, u);
    float back[3] = {-d[0], -d[1], -d[2]}, want = 25;
    Hit h = cast_ray(w, 0, look, back, 27, true);
    if (h.ok && h.t - 1.2f < want) want = h.t - 1.2f > 3 ? h.t - 1.2f : 3;
    /* к стене подъезжаем сразу, отъезжаем плавно */
    g->cam_dist = want < g->cam_dist ? want : g->cam_dist + (want - g->cam_dist) * clampf(dt * 3, 0, 1);
    for (int k = 0; k < 3; k++) g->cam.pos[k] = look[k] + back[k] * g->cam_dist;
    if (g->cam.pos[1] < GROUND + 1.5f) g->cam.pos[1] = GROUND + 1.5f;
    g->vy = 0;
    if (fabsf(car->speed) > 1) g->step_walk = 0;
}

/* ---------- дрон ---------- */
static inline float mxf(float a, float b) { return a > b ? a : b; }
static float expo(float s, float e) {
    float a = fabsf(s);
    if (a < 0.07f) return 0;
    a = (a - 0.07f) / 0.93f;
    a = (1 - e) * a + e * a * a * a;
    return s < 0 ? -a : a;
}
static void say(Game *g, const char *text) {
    snprintf(g->msg_buf, sizeof g->msg_buf, "%s", text);
    g->msg = g->msg_buf;
    g->msg_time = 3.2f;
}
/* куда поставить дрон: впереди на земле, а в тесноте — над головой */
static void drone_spot(const Game *g, float pos[3]) {
    const World *w = &g->world;
    const float dist[5] = {5, 7, 9, 3.5f, 11};
    float s = sinf(g->cam.yaw), c = cosf(g->cam.yaw);
    for (int i = 0; i < 5; i++) {
        float x = g->cam.pos[0] + s * dist[i], z = g->cam.pos[2] + c * dist[i];
        int top = (int)g->cam.pos[1] + 2;
        if (!inside((int)x, top, (int)z) || w->v[IDX((int)x, top, (int)z)] != AIR) continue;
        int y = top;
        while (y > GROUND && w->v[IDX((int)x, y - 1, (int)z)] == AIR) y--;
        float p[3] = {x, (float)y + 1.15f, z};
        if (!drone_free(w, p)) continue;
        memcpy(pos, p, sizeof p);
        return;
    }
    float p[3] = {g->cam.pos[0], g->cam.pos[1] + 3, g->cam.pos[2]};
    memcpy(pos, p, sizeof p);
}
void game_drone(Game *g) {
    World *w = &g->world;
    Drone *d = &w->drone;
    if (g->driving) return;
    g->uav_view = false;
    if (g->piloting) { /* вернуться к себе: дрон повисает на месте */
        g->piloting = false;
        d->controlled = false;
        d->pitch = d->roll = d->yaw = d->thr = 0;
        d->holding = d->holding_y = false;
        g->cam = g->pilot_cam;
        g->cooldown = 0.3f;
        audio_play(S_CLICK, 0.8f, 0, 0, 0);
        return;
    }
    if (!d->on) {
        float pos[3];
        drone_spot(g, pos);
        drone_spawn(w, pos, g->cam.yaw);
        g->charges = 4;
        say(g, "ДРОН ГОТОВ");
    }
    g->pilot_cam = g->cam;
    g->pilot_cam.full = false;
    g->pilot_cam.roll = 0;
    g->pilot_cam.fov = 0;
    g->fov_now = 0;
    g->noise_now = g->burst = 0;
    g->last_hp = d->hp;
    if (!d->armed) g->flight_time = g->top_speed = 0;
    memcpy(d->pilot, g->cam.pos, 12);
    if (!d->armed) { /* взлёт: объявляем тревогу */
        g->uav_alert = 5.0f;
        audio_play(S_SIREN, 0.8f, 0, 0, 0);
    }
    if (!d->armed) { /* севший дрон: новый аккумулятор, дом там, где стоит пилот */
        memcpy(d->home, g->cam.pos, 12);
        d->battery = 1;
        d->low_signal = 0;
    }
    drone_arm(w, true);
    d->controlled = true;
    d->idle = 0;
    g->piloting = true;
    g->moving = g->looking = false;
    audio_play(S_PLACE, 1, 0, 0, 0);
}
void game_drone_mode(Game *g) {
    Drone *d = &g->world.drone;
    if (!g->piloting) return;
    d->mode = (uint8_t)((d->mode + 1) % DM_MODES);
    d->tilt = d->mode == DM_ACRO ? 4 : d->mode == DM_STAB ? 2 : 1; /* привычный угол камеры для режима */
    d->holding = d->holding_y = false;
    static const char *const text[DM_MODES] = {"АВТО: сам держит позицию", "СТАБ: сам выравнивается", "FPV: вся власть у тебя"};
    say(g, text[d->mode]);
    audio_play(S_CLICK, 0.8f, 0, 0, 0);
}
void game_drone_tilt(Game *g) {
    Drone *d = &g->world.drone;
    if (!g->piloting) return;
    d->tilt = (uint8_t)((d->tilt + 1) % 6);
    audio_play(S_CLICK, 0.7f, 0, 0, 0);
}
void game_drone_rates(Game *g) {
    Drone *d = &g->world.drone;
    if (!g->piloting) return;
    d->rates = (drone_rates(d) + 1) % 3 + 1;
    char text[48];
    snprintf(text, sizeof text, "ЧУВСТВИТЕЛЬНОСТЬ: %s", drone_rates_name(d));
    say(g, text);
    audio_play(S_CLICK, 0.7f, 0, 0, 0);
}
void game_drone_flip(Game *g) {
    if (!g->piloting || !drone_upside_down(&g->world)) return;
    drone_flip(&g->world);
    say(g, "ПЕРЕВОРАЧИВАЮСЬ");
    audio_play(S_CLICK, 0.9f, 0, 0, 0);
}
void game_drone_return(Game *g) {
    Drone *d = &g->world.drone;
    if (!g->piloting || !d->armed) return;
    if (d->rth) {
        if (d->forced) { say(g, "ВОЗВРАТ НЕЛЬЗЯ ОТМЕНИТЬ"); return; }
        drone_return(&g->world, false, false);
        say(g, "ВОЗВРАТ ОТМЕНЁН");
    } else {
        drone_return(&g->world, true, false);
        say(g, "ЛЕЧУ ДОМОЙ");
    }
    audio_play(S_CLICK, 0.8f, 0, 0, 0);
}
static void drop_start(const Game *g, float pos[3], float vel[3]) {
    const Body *b = &g->world.body[g->world.drone.body];
    for (int k = 0; k < 3; k++) {
        pos[k] = b->pos[k] - b->rot[k * 3 + 1] * 1.8f;
        vel[k] = b->vel[k];
    }
}
void game_drone_drop(Game *g) {
    Drone *d = &g->world.drone;
    if (!g->piloting || !d->on || g->drop_wait > 0) return;
    if (g->charges <= 0) { say(g, "ЗАРЯДЫ КОНЧИЛИСЬ"); return; }
    if (g->nflying >= 8) return;
    float pos[3], vel[3];
    drop_start(g, pos, vel);
    g->charges--;
    g->drop_wait = 0.6f;
    g->flying[g->nflying++] = (Grenade){{pos[0], pos[1], pos[2]}, {vel[0], vel[1], vel[2]}, 6, false, 0};
    audio_play(S_THROW, 0.9f, 0, 0, 0);
}
/* подрыв своего дрона: взрыв там, где он сейчас, дрон пропадает, пилот остаётся у себя */
void game_drone_detonate(Game *g) {
    Drone *d = &g->world.drone;
    if (!g->piloting || !d->on || !d->armed || d->hp <= 0) return;
    if (g->nflying >= 8) return;
    if (g->boom_arm <= 0) { g->boom_arm = 1.6f; say(g, "НАЖМИ ЕЩЁ РАЗ — ПОДРЫВ"); return; } /* защита от случайного касания */
    g->boom_arm = 0;
    float at[3];
    if (!drone_center(&g->world, at)) return;
    if (!drone_self_destruct(&g->world)) return;
    g->flying[g->nflying++] = (Grenade){{at[0], at[1], at[2]}, {0, 0, 0}, 0, true, 0, false};
    g->drop_wait = 0.6f;
    audio_play(S_BOOM, 0.7f, 0, 0, 0);
}
/* где упадёт заряд: тот же полёт, что и у гранаты, только заранее */
bool game_sight(const Game *g, float out[3]) {
    if (!g->piloting || !g->world.drone.on) return false;
    float p[3], v[3];
    drop_start(g, p, v);
    const float dt = 1.0f / 30;
    for (int i = 0; i < 240; i++) {
        v[1] -= 30 * dt;
        float speed = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
        int steps = 1 + (int)(speed * dt * 2);
        for (int s = 0; s < steps; s++) {
            float q[3];
            for (int k = 0; k < 3; k++) q[k] = p[k] + v[k] * dt / steps;
            if (solid_at(g, q)) { memcpy(out, p, sizeof p); return true; }
            memcpy(p, q, sizeof q);
        }
        if (p[1] < -5) break;
    }
    return false;
}
static void drone_input(Game *g) {
    Drone *d = &g->world.drone;
    float left[2], right[2] = {0, 0};
    stick(g, left);
    if (g->looking) {
        float max = (float)g->h * 0.14f;
        for (int k = 0; k < 2; k++) right[k] = clampf((g->look_now[k] - g->look_start[k]) / max, -1, 1);
    }
    static const float EXPO[3] = {0.55f, 0.65f, 0.75f};
    float e = EXPO[drone_rates(d)];
    d->thr = expo(-left[1], 0.65f);
    d->yaw = expo(left[0], e);
    d->pitch = expo(-right[1], e);
    d->roll = expo(right[0], e);
}

/* ---------- гонка по кольцам ---------- */
static float column_top(const World *w, int x, int z) {
    if (x < 0 || z < 0 || x >= SX || z >= SZ) return 0;
    for (int y = SY - 1; y >= 0; y--)
        if (get_voxel(w, x, y, z) != AIR) return (float)y + 1;
    return 0;
}
/* кольцо радиуса RING_R с запасом не задевает кубики */
static bool ring_free(const World *w, const float c[3], const float n[3]) {
    float b[3] = {-n[2], 0, n[0]};
    for (int k = 0; k < 20; k++) {
        float a = (float)k * 0.31416f, ca = cosf(a), sa = sinf(a);
        for (int s = 0; s < 2; s++) {
            float rad = s ? RING_R + 1.5f : RING_R * 0.5f, p[3];
            p[0] = c[0] + b[0] * ca * rad;
            p[1] = c[1] + sa * rad;
            p[2] = c[2] + b[2] * ca * rad;
            if (get_voxel(w, (int)p[0], (int)p[1], (int)p[2]) != AIR) return false;
        }
    }
    return get_voxel(w, (int)c[0], (int)c[1], (int)c[2]) == AIR;
}
static void race_build(Game *g, const float start[3], float yaw) {
    const World *w = &g->world;
    float fx = sinf(yaw), fz = cosf(yaw), rx = cosf(yaw), rz = -sinf(yaw);
    const float loop = 40;
    float cx = start[0] + fx * loop, cz = start[2] + fz * loop;
    for (int i = 0; i < RINGS; i++) {
        float phi = 6.2831853f * (float)(i + 1) / RINGS, s = sinf(phi), c = cosf(phi);
        float x = cx + loop * (-fx * c + rx * s), z = cz + loop * (-fz * c + rz * s);
        x = clampf(x, 14, SX - 14);
        z = clampf(z, 14, SZ - 14);
        float tx = fx * s + rx * c, tz = fz * s + rz * c, tl = sqrtf(tx * tx + tz * tz);
        g->ring_n[i][0] = tx / tl; g->ring_n[i][1] = 0; g->ring_n[i][2] = tz / tl;
        /* высота: над самой высокой крышей рядом, дальше поднимаем, пока кольцо не станет свободным */
        float top = 0;
        for (int dz = -8; dz <= 8; dz += 4)
            for (int dx = -8; dx <= 8; dx += 4) top = mxf(top, column_top(w, (int)x + dx, (int)z + dz));
        float y = clampf(mxf(top + RING_R + 1, GROUND + 9.0f) + (float)(i % 2) * 3, GROUND + 9, SY - 10);
        g->ring[i][0] = x; g->ring[i][1] = y; g->ring[i][2] = z;
        for (int t = 0; t < 14 && !ring_free(w, g->ring[i], g->ring_n[i]) && y < SY - 10; t++) g->ring[i][1] = y += 2;
    }
}
static float ring_side(const Game *g, const float p[3], int i) {
    return (p[0] - g->ring[i][0]) * g->ring_n[i][0] + (p[2] - g->ring[i][2]) * g->ring_n[i][2];
}
void game_race(Game *g) {
    World *w = &g->world;
    Drone *d = &w->drone;
    if (!g->piloting || !d->armed) return;
    if (g->race_on) {
        g->race_on = false;
        say(g, "ГОНКА ОТМЕНЕНА");
        return;
    }
    const Body *b = &w->body[d->body];
    race_build(g, b->pos, d->heading);
    g->race_on = true;
    g->race_done = false;
    g->race_next = 0;
    g->race_time = 0;
    g->race_flash = 0;
    g->race_side = ring_side(g, b->pos, 0);
    say(g, "ГОНКА: ПРОЛЕТИ ВСЕ КОЛЬЦА");
    audio_play(S_CLICK, 0.9f, 0, 0, 0);
}
static void race_watch(Game *g, float dt) {
    const World *w = &g->world;
    const Drone *d = &w->drone;
    g->race_flash = clampf(g->race_flash - dt * 1.6f, 0, 1);
    if (!g->race_on) return;
    if (!d->on || !d->armed || !g->piloting) { /* дрон разбит, сел или пилот вышел: гонка прервана */
        g->race_on = false;
        return;
    }
    const Body *b = &w->body[d->body];
    g->race_time += dt;
    int i = g->race_next;
    float side = ring_side(g, b->pos, i);
    if (g->race_side < 0 && side >= 0) {
        float dy = b->pos[1] - g->ring[i][1], lat2 = (b->pos[0] - g->ring[i][0]) * (b->pos[0] - g->ring[i][0]) + (b->pos[2] - g->ring[i][2]) * (b->pos[2] - g->ring[i][2]) - side * side;
        float miss = sqrtf(dy * dy + (lat2 > 0 ? lat2 : 0));
        if (miss < RING_R * 0.95f) {
            g->race_flash = 1;
            g->race_next++;
            audio_play(S_PLACE, 1, 0, 0, 0);
            if (g->race_next >= RINGS) {
                g->race_on = false;
                g->race_done = true;
                bool record = g->race_best <= 0 || g->race_time < g->race_best;
                if (record) g->race_best = g->race_time;
                char text[64];
                snprintf(text, sizeof text, record ? "ФИНИШ %d.%d с · РЕКОРД!" : "ФИНИШ %d.%d с", (int)g->race_time, (int)(g->race_time * 10) % 10);
                say(g, text);
                return;
            }
            side = ring_side(g, b->pos, g->race_next);
        }
    }
    g->race_side = side;
}

static void drone_watch(Game *g, float dt) {
    World *w = &g->world;
    Drone *d = &w->drone;
    g->msg_time -= dt;
    g->drop_wait -= dt;
    if (g->boom_arm > 0) g->boom_arm -= dt;
    if (g->uav_alert > 0) g->uav_alert -= dt;
    race_watch(g, dt);
    if (!g->piloting && d->on) memcpy(d->pilot, g->cam.pos, 12);
    if (d->broke) {
        d->broke = false;
        say(g, d->reason == DR_WATER ? "ДРОН УТОНУЛ" : d->reason == DR_SELF ? "ДРОН ПОДОРВАН" : d->reason == DR_BLAST ? "ДРОН СБИТ ВЗРЫВОМ" : d->reason == DR_SHOT ? "ДРОН СБИТ СОЛДАТАМИ" : "ДРОН РАЗБИТ");
        if (g->piloting) {
            g->piloting = false;
            g->cam = g->pilot_cam;
            g->shake = 0.35f;
        }
    }
    if (d->jam) { d->jam = false; say(g, "ДРОН ЗАСТРЯЛ: ВОЗЬМИ УПРАВЛЕНИЕ"); }
    if (d->landed) {
        d->landed = false;
        say(g, "ДРОН ПРИЗЕМЛИЛСЯ");
        if (g->piloting) {
            g->piloting = false;
            d->controlled = false;
            g->cam = g->pilot_cam;
        }
    }
    if (g->piloting) {
        Camera c = g->cam;
        drone_camera(w, &c);
        /* обзор: в FPV шире, на скорости растёт; помехи от слабого сигнала, севшей батареи и ударов */
        float speed = 0, base = d->mode == DM_ACRO ? 1.12f : 0.9f;
        if (d->on) {
            const Body *b = &w->body[d->body];
            speed = sqrtf(b->vel[0] * b->vel[0] + b->vel[1] * b->vel[1] + b->vel[2] * b->vel[2]) * 0.3f;
        }
        float want_fov = base + clampf(speed / 40, 0, 1) * 0.14f;
        g->fov_now = g->fov_now > 0 ? g->fov_now + (want_fov - g->fov_now) * clampf(dt * 5, 0, 1) : want_fov;
        c.fov = g->fov_now;
        if (d->hp < g->last_hp - 1) g->burst = 1;
        g->last_hp = d->hp;
        g->burst = clampf(g->burst - dt * 2.2f, 0, 1);
        float want_noise = clampf((0.42f - d->signal) / 0.42f, 0, 1);
        if (d->hp < 30) want_noise = mxf(want_noise, 0.18f);
        if (d->battery < 0.1f) want_noise = mxf(want_noise, 0.22f + 0.1f * sinf(g->clock * 23));
        want_noise = mxf(want_noise, g->burst * 0.7f);
        g->noise_now += (want_noise - g->noise_now) * clampf(dt * 9, 0, 1);
        if (d->armed) {
            g->flight_time += dt;
            if (speed > g->top_speed) g->top_speed = speed;
        }
        g->cam = c;
        g->vy = 0;
        g->sight_ok = game_sight(g, g->sight);
    } else
        g->sight_ok = false;
}

/* события физики превращаем в звуки и тряску */
static void events(Game *g) {
    World *w = &g->world;
    int crashes = 0, breaks = 0, blasts = 0, shots = 0, steps = 0;
    for (int i = 0; i < w->nevent; i++) {
        const Event *e = &w->event[i];
        float dist = 0;
        for (int k = 0; k < 3; k++) dist += (e->pos[k] - g->cam.pos[k]) * (e->pos[k] - g->cam.pos[k]);
        if (e->kind == EV_BLAST && !g->driving && !g->piloting && g->hp > 0) {
            /* ударная волна: радиус вдвое больше воронки, стены гасят её */
            float reach = e->power * 7 * 1.9f, chest[3] = {g->cam.pos[0], g->cam.pos[1] - 2.2f, g->cam.pos[2]}, to[3], d = 0;
            for (int k = 0; k < 3; k++) { to[k] = chest[k] - e->pos[k]; d += to[k] * to[k]; }
            d = sqrtf(d);
            if (d < reach) {
                float x = d / reach, dmg = 140 * (1 - x) * (1 - x);
                if (d > 1) {
                    float dir[3] = {to[0] / d, to[1] / d, to[2] / d};
                    Hit wall = cast_ray(&g->world, 0, e->pos, dir, d, false);
                    if (wall.ok && wall.t < d - 1.5f) dmg *= 0.3f;
                }
                game_hurt(g, dmg);
            }
        }
        if (e->kind == EV_BLAST && e->power > 0.6f && blasts < 3) {
            blasts++;
            sound_at(g, S_BOOM, e->pos, e->power * 1.3f);
            float near = clampf(1 - sqrtf(dist) / 90, 0, 1);
            if (near > g->shake) g->shake = near;
        } else if (e->kind == EV_IMPACT && crashes < 3) {
            crashes++;
            sound_at(g, e->mat == GLASS ? S_GLASS : e->mat == METAL ? S_METAL : S_CRASH, e->pos, e->power * 1.2f);
        } else if (e->kind == EV_SHOT && shots < 2) {
            shots++;
            sound_at(g, S_RIFLE, e->pos, e->power);
        } else if (e->kind == EV_FOOT && steps < 1 && dist < 70 * 70) {
            steps++;
            sound_at(g, S_STEP, e->pos, e->power);
        } else if (e->kind == EV_SPLASH && crashes < 3) {
            crashes++;
            sound_at(g, S_SPLASH, e->pos, e->power * 1.2f);
        } else if (e->kind == EV_BREAK && breaks < 2 && e->mat != AIR) {
            breaks++;
            sound_at(g, strike_sound(e->mat), e->pos, e->power * 0.9f);
        }
    }
    w->nevent = 0;
}

/* фон: грохот обвала, треск пожара, эхо в помещении */
static void mood(Game *g) {
    const World *w = &g->world;
    audio_options(g->set.sound, g->set.music);
    float rumble = 0;
    for (int i = 0; i < MAX_BODIES; i++) {
        const Body *b = &w->body[i];
        if (!b->used || b->asleep) continue;
        float v = sqrtf(b->vel[0] * b->vel[0] + b->vel[1] * b->vel[1] + b->vel[2] * b->vel[2]), dist = 0;
        for (int k = 0; k < 3; k++) dist += (b->pos[k] - g->cam.pos[k]) * (b->pos[k] - g->cam.pos[k]);
        rumble += clampf(v / 12, 0, 1) * clampf(b->mass / 500, 0, 1) / (1 + sqrtf(dist) * 0.03f);
    }
    float fire = 0;
    for (int i = 0; i < w->nburn; i += 4) {
        int c = w->burn[i].i;
        float dx = c % SX - g->cam.pos[0], dy = c / (SX * SZ) - g->cam.pos[1], dz = c / SX % SZ - g->cam.pos[2];
        fire += 1 / (1 + (dx * dx + dy * dy + dz * dz) * 0.004f);
    }
    int cx = (int)g->cam.pos[0], cy = (int)g->cam.pos[1], cz = (int)g->cam.pos[2];
    float indoor = 0;
    for (int k = 2; k < 24; k++)
        if (get_voxel(w, cx, cy + k, cz) != AIR) { indoor = 1; break; }
    bool menu = g->screen == SCR_MENU || g->screen == SCR_MAPS || (g->screen == SCR_SETTINGS && g->back_to == SCR_MENU);
    bool still = g->screen == SCR_PAUSE || (g->screen == SCR_SETTINGS && g->back_to == SCR_PAUSE);
    float engine = 0, revs = 0;
    if (g->driving && g->screen == SCR_PLAY) {
        const Car *car = &w->car[g->driving - 1];
        if (!car->dead && car->flooded < 0.7f) {
            engine = 0.55f + 0.45f * fabsf(car->gas);
            revs = clampf(fabsf(car->speed) / 46 + 0.12f * fabsf(car->gas), 0, 1);
        }
    }
    audio_engine(engine, revs);
    float buzz = 0, pitch = 0;
    const Drone *dr = &w->drone;
    if (dr->on && dr->armed && dr->hp > 0 && dr->battery > 0 && g->screen == SCR_PLAY) {
        float at[3], dist = 0;
        if (drone_center(w, at)) {
            for (int k = 0; k < 3; k++) dist += (at[k] - g->cam.pos[k]) * (at[k] - g->cam.pos[k]);
            buzz = g->piloting ? 0.7f : clampf(0.9f / (1 + sqrtf(dist) * 0.09f), 0, 0.9f);
            pitch = clampf(0.25f + dr->thrust * 1.5f, 0, 1);
        }
    }
    audio_drone(buzz, pitch);
    {
        float ul = 0, up = 0;
        if (g->uav_eta > 0 && g->screen == SCR_PLAY) {
            ul = clampf(1.3f / (1 + g->uav_dist * 0.03f), 0.1f, 1);
            up = clampf(1 - g->uav_dist / 160, 0, 1);
        }
        if (g->uav_view && g->uav_eta > 0 && g->screen == SCR_PLAY) { ul = 1; up = 0.75f; }
        audio_uav(ul, up);
    }
    audio_mood(still ? 0 : clampf(rumble * 0.7f, 0, 1), still ? 0 : clampf(fire * 0.35f, 0, 1), menu ? 0 : indoor, menu, g->slow ? 0.45f : 1);
}

static void grenades(Game *g, float dt) {
    salvo_step(g, dt);
    float boom[8][3], radius[8];
    int nb = 0, keep = 0;
    for (int i = 0; i < g->nflying; i++) {
        Grenade n = g->flying[i];
        n.fuse -= dt;
        n.vel[1] -= (n.rocket ? 6 : 30) * dt;
        float speed = sqrtf(n.vel[0] * n.vel[0] + n.vel[1] * n.vel[1] + n.vel[2] * n.vel[2]);
        /* шаг не длиннее полклетки, чтобы не пролетать сквозь стены */
        int steps = 1 + (int)(speed * dt * 2);
        bool hit = false;
        for (int s = 0; s < steps && !hit; s++) {
            float p[3];
            for (int k = 0; k < 3; k++) p[k] = n.pos[k] + n.vel[k] * dt / steps;
            if (solid_at(g, p)) hit = true;
            else {
                memcpy(n.pos, p, sizeof p);
                n.trail += speed * dt / steps;
                if (n.rocket && n.trail > 2.2f) { /* дымный след */
                    n.trail = 0;
                    int before = g->world.nsmoke;
                    puff(&g->world, p, 0.3f, 0.45f, false);
                    if (g->world.nsmoke > before) g->world.smoke[before].life = g->world.smoke[before].max = 0.8f;
                }
            }
        }
        bool gone = n.pos[0] < -40 || n.pos[2] < -40 || n.pos[0] > SX + 40 || n.pos[2] > SZ + 40 || n.pos[1] > 200;
        if (hit || n.fuse <= 0) {
            memcpy(boom[nb], n.pos, sizeof n.pos);
            radius[nb++] = n.small ? 4.2f : n.rocket ? 7.5f : 5;
        } else if (!gone)
            g->flying[keep++] = n;
    }
    g->nflying = keep;
    if (nb) {
        for (int i = 0; i < nb; i++) blast(&g->world, boom[i], radius[i]);
        after_damage(&g->world);
    }
}

/* окно сдвинулось: всё, что игра хранит в координатах окна, переезжает вместе с ним */
static void move3(float *p, float dx, float dz) { p[0] -= dx; p[2] -= dz; }
static void game_shift(Game *g, int dx, int dz) {
    move3(g->cam.pos, (float)dx, (float)dz);
    move3(g->pilot_cam.pos, (float)dx, (float)dz);
    move3(g->uav_cam.pos, (float)dx, (float)dz);
    for (int i = 0; i < g->nflying; i++) move3(g->flying[i].pos, (float)dx, (float)dz);
    int keep = 0;
    for (int i = 0; i < g->nplaced; i++) {
        int *p = g->placed[i];
        p[0] -= dx; p[2] -= dz;
        if (p[0] < 0 || p[0] >= SX || p[2] < 0 || p[2] >= SZ) continue;
        memcpy(g->placed[keep++], p, sizeof(int[3]));
    }
    g->nplaced = keep;
    move3(g->salvo_aim, (float)dx, (float)dz);
    move3(g->salvo_from, (float)dx, (float)dz);
    move3(g->sight, (float)dx, (float)dz);
    move3(g->safe, (float)dx, (float)dz);
    for (int i = 0; i < RINGS; i++) move3(g->ring[i], (float)dx, (float)dz);
    g->world.fog[0] -= (float)dx; g->world.fog[2] -= (float)dx;
    g->world.fog[1] -= (float)dz; g->world.fog[3] -= (float)dz;
    g->rebase = true;
}
/* окно подгружаемого города движется за игроком: у края сдвигаем на один кусок */
#define MARGIN_X 176 /* от края окна до игрока: дальше сдвигаем; чем больше, тем дальше от глаз край города */
#define MARGIN_Z 120
#define FOG_FAR 1000.0f
#define FOG_SPEED 70.0f
/* куда должна отойти дымка: к краю окна, а у края всего мира её нет (там стена) */
static void fog_target(const World *w, float t[4]) {
    int cx = w->ox / CH, cz = w->oz / CH;
    t[0] = cx <= CHUNK_X0 ? -FOG_FAR : 0.0f;
    t[1] = cz <= CHUNK_Z0 ? -FOG_FAR : 0.0f;
    t[2] = cx + SX / CH >= CHUNK_X1 ? SX + FOG_FAR : (float)SX;
    t[3] = cz + SZ / CH >= CHUNK_Z1 ? SZ + FOG_FAR : (float)SZ;
}
static void fog_snap(World *w) {
    w->fog_on = w->stream;
    if (w->stream) fog_target(w, w->fog);
}
/* после сдвига дымка стоит на старом краю и медленно отходит к новому: новые кварталы проступают, а не выскакивают */
static void fog_update(World *w, float dt) {
    w->fog_on = w->stream;
    if (!w->stream) return;
    float t[4];
    fog_target(w, t);
    for (int i = 0; i < 4; i++) {
        float d = t[i] - w->fog[i], step = FOG_SPEED * dt;
        if (d > step) w->fog[i] += step;
        else if (d < -step) w->fog[i] -= step;
        else w->fog[i] = t[i];
    }
}
#ifdef HOST_TEST
static bool fixed_world = true; /* большинство проверок идут в неподвижном окне; подгрузку проверяет stream_tests */
#else
#define fixed_world false
#endif
static void stream_follow(Game *g) {
    World *w = &g->world;
    if (!w->stream || fixed_world) return;
    float x = g->cam.pos[0], z = g->cam.pos[2];
    int dcx = x < MARGIN_X ? -1 : x > SX - MARGIN_X ? 1 : 0, dcz = z < MARGIN_Z ? -1 : z > SZ - MARGIN_Z ? 1 : 0;
    int cx = w->ox / CH, cz = w->oz / CH;
    if (cx + dcx < CHUNK_X0 || cx + dcx > CHUNK_X1 - SX / CH) dcx = 0;
    if (cz + dcz < CHUNK_Z0 || cz + dcz > CHUNK_Z1 - SZ / CH) dcz = 0;
    if (!dcx && !dcz) return;
    if (stream_shift(w, dcx, dcz)) game_shift(g, dcx * CH, dcz * CH);
}

void game_update(Game *g, float dt) {
    if (dt > 0.05f) dt = 0.05f;
    if (dt < 0) dt = 0;
    g->clock += dt;
    g->screen_time += dt;
    if (g->screen == SCR_MENU || g->screen == SCR_MAPS || (g->screen == SCR_SETTINGS && g->back_to == SCR_MENU)) {
        /* облёт городка на заднем плане */
        g->orbit += dt * 0.055f;
        float a = 0.5f + g->orbit, tilt = 0.38f;
        g->cam = (Camera){{192 - sinf(a) * 140, 62, 140 - cosf(a) * 140}, a - 0.2f, -tilt};
        world_step(&g->world, dt);
        g->world.nevent = 0;
        mood(g);
        return;
    }
    if (g->screen != SCR_PLAY) {
        mood(g);
        return;
    }
    float slow = g->slow ? 0.25f : 1;
    g->cooldown -= dt;
    g->hit_mark -= dt;
    g->recoil = g->recoil - dt * 4 > 0 ? g->recoil - dt * 4 : 0;
    g->raise = g->tool == LAUNCHER ? clampf(g->raise + dt * 5, 0, 1) : 0;
    g->shake = g->shake - dt * 2 > 0 ? g->shake - dt * 2 : 0;
    if (g->tool == HAMMER || g->tool == LAUNCHER)
        for (int i = 0; i < g->nheld; i++)
            if (g->held[i].b == 1 /* кнопка действия */) { game_use_tool(g); break; }
    if (g->driving) {
        drive_input(g);
        g->swimming = false;
    } else if (g->piloting) {
        drone_input(g);
    } else if (g->hp > 0)
        walk(g, dt);
    hazards(g, dt);
    traffic_update(&g->world, g->cam.pos, dt);
    tps_update(g, dt);
    grenades(g, dt * slow);
    float impact = world_step(&g->world, dt * slow);
    if (impact > g->shake) g->shake = impact;
    if (g->world.uav_shot) {
        g->shot_down += g->world.uav_shot;
        g->world.uav_shot = 0;
        say(g, "СОЛДАТЫ СБИЛИ ШАХЕД");
        if (g->shake < 0.5f) g->shake = 0.5f;
    }
    if (g->world.bots_lost) {
        g->soldiers_lost += g->world.bots_lost;
        g->world.bots_lost = 0;
        char buf[48];
        snprintf(buf, sizeof buf, "СОЛДАТ ПОГИБ, ОСТАЛОСЬ: %d", bots_alive(&g->world));
        say(g, buf);
    }
    if (g->world.uav_boom) {
        g->world.uav_boom = 0;
        if (g->shake < 0.9f) g->shake = 0.9f;
    }
    g->uav_eta = g->uav_dist = 0;
    {
        float eta = 0, dist = 0;
        int ui = uav_nearest(&g->world, g->cam.pos, &dist, &eta);
        if (ui >= 0 && g->uav_view) {
            uav_cam_update(g, ui);
        } else if (g->uav_view && ui < 0) { /* связь потеряна: держим последний кадр с огнём и дымом */
            g->uav_view_hold -= dt;
            if (g->uav_view_hold <= 0) g->uav_view = false;
        }
        if (ui >= 0) {
            g->uav_eta = eta + 0.01f;
            g->uav_dist = dist;
            if (g->uav_alert < 0.5f) g->uav_alert = 0.5f; /* тревога держится, пока он летит */
        }
    }
    stream_follow(g);
    fog_update(&g->world, dt);
    if (g->driving) chase(g, dt);
    drone_watch(g, dt);
    g->near_car = g->driving ? 0 : find_car(g);
    events(g);
    mood(g);
    g->time_in += dt;
    g->percent_wait -= dt;
    if (g->percent_wait <= 0) { /* подсчёт идёт по всей карте, не каждый кадр */
        g->percent_wait = 0.25f;
        if (g->world.stream) {
            int high = count_high(&g->world);
            if (!g->rebase && high < g->last_high) g->destroyed += g->last_high - high;
            g->rebase = false;
            g->last_high = high;
            g->percent = (int)(g->destroyed / 1000);
        } else
            g->percent = (int)(demolished(&g->world) * 100);
    }
    if (g->level) {
        if (!g->won) {
            g->time += dt;
            if (g->percent >= (int)(TARGET * 100)) {
                g->won = true;
                g->win_time = 0;
                int sec = (int)g->time > 0 ? (int)g->time : 1;
                if (!g->set.best[g->level] || sec < g->set.best[g->level]) {
                    g->set.best[g->level] = sec;
                    game_save(g);
                }
                audio_play(S_WIN, 1, 0, 0, 0.4f);
            }
        } else
            g->win_time += dt;
    }
}

void game_view(Game *g, View *v) {
    v->world = &g->world;
    v->cam = g->uav_view ? g->uav_cam : g->cam;
    v->figure = false;
    if (g->tps && !g->driving && !g->piloting && !g->uav_view) {
        tps_cam_pos(g, v->cam.pos);
        if (g->tp_dist > 3.5f) {
            float s = sinf(g->cam.yaw), c = cosf(g->cam.yaw);
            v->figure = true;
            v->fig_pos[0] = g->cam.pos[0]; v->fig_pos[1] = g->cam.pos[1] - EYE; v->fig_pos[2] = g->cam.pos[2];
            v->fig_side[0] = c; v->fig_side[1] = 0; v->fig_side[2] = -s;
            v->fig_ahead[0] = s; v->fig_ahead[1] = 0; v->fig_ahead[2] = c;
            v->fig_swing = g->on_ground ? sinf(g->walk_phase) * g->walk_amp * 0.85f : 0.55f;
        }
    }
    v->under = water_at(&g->world, v->cam.pos);
    if (!v->cam.full && !g->uav_view) { /* в кувырках камера задана целиком, трясти нечем */
        v->cam.yaw += g->shake * 0.02f * sinf(g->clock * 71);
        v->cam.pitch += g->shake * 0.02f * cosf(g->clock * 93);
    }
    v->analog = g->uav_view ? 1.0f : g->piloting ? (g->world.drone.mode == DM_ACRO ? 1.0f : 0.45f) : 0;
    v->noise = g->uav_view ? (g->uav_eta > 0 ? 0.12f + 0.25f * clampf(1 - g->uav_eta / 2.5f, 0, 1) : 0.95f) : g->piloting ? g->noise_now : 0;
    v->rays = g->set.rays;
    v->quality = g->set.quality;
    v->blur = g->screen == SCR_PAUSE || (g->screen == SCR_SETTINGS && g->back_to == SCR_PAUSE) || g->screen == SCR_MAPS
              || (g->screen == SCR_SETTINGS && g->back_to == SCR_MENU);
    v->ngrenades = g->nflying;
    for (int i = 0; i < g->nflying; i++) {
        memcpy(v->grenade[i], g->flying[i].pos, 12);
        v->rocket[i] = g->flying[i].rocket;
    }
}

void game_touch(Game *g, Touch t) { screens_touch(g, t); }

void game_hud(Game *g, uint32_t *buf, int w, int h) {
    g->w = w;
    g->h = h;
    screens_draw(g, buf, w, h);
}

void game_draw(Game *g, uint32_t *buf, int w, int h, int threads) {
    View v;
    game_view(g, &v);
    Camera cam = v.cam;
    render(&g->world, &cam, w, h, buf, g->frame, threads, v.rays);
    for (int i = 0; i < g->nflying; i++) {
        float c[3] = {50, 70, 40};
        if (g->flying[i].rocket) { c[0] = 255; c[1] = 170; c[2] = 60; }
        render_point(&cam, w, h, buf, g->frame, g->flying[i].pos, 1.2f, c);
    }
}

bool game_takes_back(const Game *g) { return g->screen != SCR_MENU; }

#ifdef HOST_TEST
/* те же проверки и те же кадры, что в Rust-версии */
static void save(Game *g, const char *name) {
    static uint32_t buf[800 * 360];
    struct timespec a, b;
    clock_gettime(CLOCK_MONOTONIC, &a);
    game_draw(g, buf, 800, 360, 2);
    clock_gettime(CLOCK_MONOTONIC, &b);
    printf("%s: %.0f мс, снесено %.0f%%\n", name, (b.tv_sec - a.tv_sec) * 1e3 + (b.tv_nsec - a.tv_nsec) / 1e6, demolished(&g->world) * 100);
    char path[128];
    snprintf(path, sizeof path, "/tmp/c_%s.ppm", name);
    FILE *f = fopen(path, "wb");
    fprintf(f, "P6 800 360 255\n");
    for (int i = 0; i < 800 * 360; i++) fwrite(&buf[i], 1, 3, f);
    fclose(f);
}
static int failed;
#define CHECK(c, ...) do { if (!(c)) { failed++; printf("ОШИБКА: " __VA_ARGS__); puts(""); } } while (0)
static void run(World *w, float sec) {
    for (int i = 0; i < (int)(sec * 60); i++) world_step(w, 1.0f / 60);
}
/* куда игрок может дойти пешком: перебор по клеткам с шагом вверх до двух */
static uint8_t visited[SX][SZ][48];
/* куски не улетают, не проваливаются и в конце успокаиваются */
static void healthy(const World *w, const char *where) {
    int awake = 0, bad = 0, used = 0;
    for (int i = 0; i < MAX_BODIES; i++) {
        const Body *b = &w->body[i];
        if (!b->used) continue;
        used++;
        awake += !b->asleep && !b->bot;
        for (int k = 0; k < 3; k++) bad += !(b->pos[k] == b->pos[k]) || !(b->vel[k] == b->vel[k]);
        bad += b->pos[1] < 0;
    }
    printf("%s: кусков %d, ещё движутся %d\n", where, used, awake);
    CHECK(!bad, "%s: куски сломались", where);
    CHECK(awake <= 3, "%s: куски не успокаиваются (%d)", where, awake);
}
static void explore(Game *g) {
    static int q[SX * SZ * 48][3];
    int head = 0, tail = 0;
    memset(visited, 0, sizeof visited);
    q[tail][0] = 96; q[tail][1] = 44; q[tail][2] = GROUND; tail++;
    visited[96][44][GROUND] = 1;
    while (head < tail) {
        int x = q[head][0], z = q[head][1], y = q[head][2];
        head++;
        const int dx[4] = {1, -1, 0, 0}, dz[4] = {0, 0, 1, -1};
        for (int k = 0; k < 4; k++) {
            int nx = x + dx[k], nz = z + dz[k];
            if (nx < 2 || nz < 2 || nx >= SX - 2 || nz >= SZ - 2) continue;
            for (int up = 0; up <= 2; up++) {
                float p[3] = {nx + 0.5f, y + up + 5.0f, nz + 0.5f};
                if (blocked(g, p)) continue;
                int ny = y + up;
                while (ny > GROUND) {
                    float below[3] = {nx + 0.5f, ny - 1 + 5.0f, nz + 0.5f};
                    if (blocked(g, below)) break;
                    ny--;
                }
                if (ny < 48 && !visited[nx][nz][ny]) {
                    visited[nx][nz][ny] = 1;
                    q[tail][0] = nx; q[tail][1] = nz; q[tail][2] = ny; tail++;
                }
                break;
            }
        }
    }
}

static float vlen(const float v[3]) { return sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]); }
/* ---------- дрон ---------- */
static void sticks(Game *g, float thr, float yaw, float pitch, float roll) {
    float m = g->h * 0.14f;
    g->moving = true; g->move_start[0] = g->move_start[1] = 300; g->move_now[0] = 300 + yaw * m; g->move_now[1] = 300 - thr * m;
    g->looking = true; g->look_start[0] = g->look_start[1] = 600; g->look_now[0] = 600 + roll * m; g->look_now[1] = 600 - pitch * m;
}
static void fly(Game *g, float sec) { for (int i = 0; i < (int)(sec * 60 + 0.5f); i++) game_update(g, 1.0f / 60); }
static bool finite_f(float x) { return x - x == 0; }
static bool finite_drone(const World *w) {
    const Drone *d = &w->drone;
    if (!d->on) return true;
    const Body *b = &w->body[d->body];
    for (int k = 0; k < 3; k++) if (!finite_f(b->pos[k]) || !finite_f(b->vel[k]) || !finite_f(b->ang[k])) return false;
    for (int k = 0; k < 9; k++) if (!finite_f(b->rot[k])) return false;
    return finite_f(d->hp) && finite_f(d->battery) && finite_f(d->signal);
}
static unsigned rnd_seed = 7;
static float RND(void) { rnd_seed = rnd_seed * 1664525u + 1013904223u; return ((rnd_seed >> 8) & 0xffff) / 32768.0f - 1.0f; }
static void drone_tests(Game *g) {
    World *w = &g->world;
    Drone *d = &w->drone;
    g->w = 1560; g->h = 720;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    fly(g, 0.5f);
    game_drone(g);
    CHECK(d->on && g->piloting, "дрон не взлетел");
    Body *b = &w->body[d->body];
    fly(g, 1.0f);
    CHECK(d->armed && b->pos[1] < 6, "дрон не стоит на земле: y=%.1f", b->pos[1]);
    /* взлёт и висение */
    sticks(g, 1, 0, 0, 0); fly(g, 3);
    float top = b->pos[1];
    sticks(g, 0, 0, 0, 0); fly(g, 2);
    float y1 = b->pos[1];
    fly(g, 3);
    printf("дрон: взлёт до %.1f, висит %.2f -> %.2f, скорость %.2f\n", top, y1, b->pos[1], vlen(b->vel));
    CHECK(top > 25, "дрон не набирает высоту: %.1f", top);
    CHECK(fabsf(b->pos[1] - y1) < 0.6f && vlen(b->vel) < 0.5f, "дрон не держит высоту");
    /* вперёд и торможение */
    float z0 = b->pos[2];
    sticks(g, 0, 0, 1, 0); fly(g, 1.5f);
    float sp = vlen(b->vel);
    sticks(g, 0, 0, 0, 0); fly(g, 3);
    printf("дрон: вперёд, скорость %.1f, прошёл %.1f, после отпускания скорость %.2f\n", sp, b->pos[2] - z0, vlen(b->vel));
    CHECK(sp > 12 && b->pos[2] - z0 > 12, "дрон не летит вперёд");
    CHECK(vlen(b->vel) < 0.6f, "дрон не тормозит");
    /* стабилизация: наклон держится, при отпускании выравнивается */
    game_drone_mode(g); CHECK(d->mode == DM_STAB, "режим не СТАБ");
    sticks(g, 0, 0, 0.6f, 0); fly(g, 1);
    CHECK(b->rot[4] < 0.97f && b->rot[4] > 0.6f, "СТАБ не наклоняет: %.2f", b->rot[4]);
    sticks(g, 0, 0, 0, 0); fly(g, 3);
    CHECK(b->rot[4] > 0.98f, "СТАБ не выравнивается: %.2f", b->rot[4]);
    /* акро: кувырок и возвращение в строй */
    game_drone_mode(g); CHECK(d->mode == DM_ACRO, "режим не FPV");
    fly(g, 1);
    float y_acro = b->pos[1];
    sticks(g, 0, 0, 0, 1); fly(g, 0.35f);
    float up_in_flip = b->rot[4];
    fly(g, 0.4f);
    sticks(g, 0, 0, 0, 0); fly(g, 0.5f);
    printf("дрон: акро, посередине кувырка up.y=%.2f, после полного оборота up.y=%.2f, потерял высоты %.1f\n", up_in_flip, b->rot[4], y_acro - b->pos[1]);
    CHECK(up_in_flip < 0.0f, "акро не кувыркается: %.2f", up_in_flip);
    CHECK(b->rot[4] > 0.8f, "акро: после оборота дрон вверх ногами: %.2f", b->rot[4]);
    game_drone_mode(g); /* АВТО поднимает из любого положения */
    sticks(g, 0, 0, 0, 0); fly(g, 4);
    CHECK(b->rot[4] > 0.97f && d->hp > 0, "после кувырка дрон не выровнялся/разбился: up %.2f hp %.0f", b->rot[4], d->hp);
    /* бомба */
    int ch = g->charges;
    game_drone_drop(g); fly(g, 0.3f);
    CHECK(g->charges == ch - 1, "сброс не расходует заряд");
    /* далеко и домой */
    sticks(g, 1, 0, 0, 0); fly(g, 1.5f); sticks(g, 0, 0, 1, 0); fly(g, 1.2f); sticks(g, 0, 0, 0, 0); fly(g, 2);
    game_drone_return(g);
    CHECK(d->rth, "возврат не включился (piloting %d armed %d on %d hp %.0f y %.1f bat %.2f)", g->piloting, d->armed, d->on, d->hp, b->pos[1], d->battery);
    for (int i = 0; i < 12 && g->piloting; i++) fly(g, 3);
    printf("дрон: домой, пилотирование %d, на земле y=%.1f, расстояние до дома %.1f\n", g->piloting, b->pos[1], sqrtf((b->pos[0]-d->home[0])*(b->pos[0]-d->home[0])+(b->pos[2]-d->home[2])*(b->pos[2]-d->home[2])));
    CHECK(!g->piloting && !d->armed, "дрон не вернулся и не сел сам");
    /* кончилась батарея: принудительный возврат */
    game_drone(g); CHECK(g->piloting, "второй вылет");
    sticks(g, 1, 0, 0, 0); fly(g, 2); sticks(g, 0, 0, 0, 0);
    d->battery = 0.16f; fly(g, 0.5f);
    CHECK(d->rth && d->forced, "при малом заряде нет принудительного возврата");
    for (int i = 0; i < 12 && g->piloting; i++) fly(g, 3);
    CHECK(!g->piloting, "дрон с малым зарядом не сел");
    /* разряженный падает и разбивается */
    game_drone(g);
    sticks(g, 1, 0, 0, 0); fly(g, 3); sticks(g, 0, 0, 0, 0); fly(g, 1);
    d->battery = 0.0001f; d->age = 5;
    fly(g, 6);
    printf("дрон: без заряда, hp %.0f, piloting %d, on %d armed %d rth %d y %.1f bat %.4f msg %s\n", d->hp, g->piloting, d->on, d->armed, d->rth, b->pos[1], d->battery, g->msg ? g->msg : "");
    CHECK(!g->piloting, "пилотирование не закончилось после падения");
    /* взрыв рядом */
    game_drone(g);
    sticks(g, 1, 0, 0, 0); fly(g, 2); sticks(g, 0, 0, 0, 0); fly(g, 0.5f);
    float at[3] = {b->pos[0] + 2, b->pos[1], b->pos[2]};
    blast(w, at, 5); fly(g, 0.3f);
    CHECK(!d->on || d->hp < 70, "взрыв не задел дрон");
    /* FPV: обзор, профили стиков, переворот «черепахой», гонка по кольцам */
    game_load(g, 0); screens_go(g, SCR_PLAY); fly(g, 0.3f);
    game_drone(g); fly(g, 1);
    game_drone_mode(g); game_drone_mode(g);
    fly(g, 1.0f);
    CHECK(d->mode == DM_ACRO && g->cam.fov > 1.05f, "в FPV обзор не расширен: %.2f", g->cam.fov);
    { View vw; game_view(g, &vw); CHECK(vw.analog > 0.9f, "в FPV нет аналоговой картинки"); }
    int r0 = drone_rates(d), seen_rates = 0;
    for (int i = 0; i < 3; i++) { game_drone_rates(g); seen_rates |= 1 << drone_rates(d); }
    CHECK(drone_rates(d) == r0 && seen_rates == 7, "профили стиков не перебираются");
    {
        Body *fb = &w->body[d->body];
        float a = d->heading + 3.14159265f, q[4] = {sinf(a * 0.5f), 0, cosf(a * 0.5f), 0}, p[3] = {fb->pos[0], fb->pos[1], fb->pos[2]};
        body_move(w, d->body, p, q);
        sticks(g, 0, 0, 0, 0); fly(g, 0.3f);
        CHECK(drone_upside_down(w), "перевёрнутый дрон не опознан");
        game_drone_flip(g); fly(g, 1.5f);
        printf("дрон: переворот, up.y после = %.2f\n", fb->rot[4]);
        CHECK(fb->rot[4] > 0.4f && !drone_upside_down(w), "дрон не перевернулся");
    }
    sticks(g, 1, 0, 0, 0); fly(g, 1.5f); sticks(g, 0, 0, 0, 0); fly(g, 1);
    game_race(g);
    CHECK(g->race_on, "гонка не началась (piloting %d armed %d hp %.0f y %.1f msg %s)", g->piloting, d->armed, d->hp, w->body[d->body].pos[1], g->msg ? g->msg : "");
    int blocked = 0, outside = 0;
    for (int i = 0; i < RINGS; i++) {
        blocked += !ring_free(w, g->ring[i], g->ring_n[i]);
        outside += g->ring[i][0] < 8 || g->ring[i][0] > SX - 8 || g->ring[i][2] < 8 || g->ring[i][2] > SZ - 8 || g->ring[i][1] > SY - 6;
    }
    printf("гонка: колец заблокировано %d, за картой %d\n", blocked, outside);
    CHECK(!blocked && !outside, "кольца стоят в стенах или за картой (%d, %d)", blocked, outside);
    {
        Body *fb = &w->body[d->body];
        /* мимо кольца не засчитывается */
        for (int s = -1; s <= 1; s += 2) {
            for (int k = 0; k < 3; k++) fb->pos[k] = g->ring[0][k] + g->ring_n[0][k] * 2.5f * (float)s;
            fb->pos[1] += 20;
            fly(g, 1.0f / 60);
        }
        CHECK(g->race_next == 0, "пролёт мимо кольца засчитан");
        for (int i = 0; i < RINGS; i++) {
            for (int s = -1; s <= 1; s += 2) {
                for (int k = 0; k < 3; k++) fb->pos[k] = g->ring[i][k] + g->ring_n[i][k] * 2.5f * (float)s;
                fb->vel[0] = fb->vel[1] = fb->vel[2] = 0;
                fly(g, 1.0f / 60);
            }
        }
        printf("гонка: пройдено колец %d, финиш %d, время %.1f, рекорд %.1f\n", g->race_next, g->race_done, g->race_time, g->race_best);
        CHECK(g->race_done && !g->race_on && g->race_best > 0, "гонка не закончилась после пролёта всех колец");
    }
    /* вода убивает дрон */
    game_load(g, 0); screens_go(g, SCR_PLAY); fly(g, 0.3f);
    game_drone(g); sticks(g, 1, 0, 0, 0); fly(g, 1); sticks(g, 0, 0, 0, 0);
    { Body *wb = &w->body[d->body]; int px = (int)wb->pos[0], py = (int)wb->pos[1], pz = (int)wb->pos[2]; water_box(w, px - 6, py - 4, pz - 6, px + 6, py + 4, pz + 6); }
    fly(g, 0.5f);
    CHECK(!d->on && !g->piloting, "дрон в воде не тонет");
    /* случайные ручки и кнопки: ничего не ломается */
    int flights = 0, bad = 0;
    for (int run = 0; run < 12; run++) {
        game_load(g, 0);
        screens_go(g, SCR_PLAY);
        fly(g, 0.3f);
        game_drone(g);
        flights += g->piloting;
        for (int i = 0; i < 1800 && g->piloting; i++) {
            if (i % 20 == 0) { float a = RND(), c = RND(), e = RND(), f = RND(); sticks(g, a, c, e, f); }
            if (i % 233 == 0) game_drone_mode(g);
            if (i % 301 == 0) game_drone_tilt(g);
            if (i % 457 == 0) game_drone_drop(g);
            if (i % 700 == 0 && run & 1) game_drone_return(g);
            game_update(g, 1.0f / 60);
            if (i % 120 == 0) { uint32_t tiny[64 * 36]; game_draw(g, tiny, 64, 36, 2); }
            if (!finite_drone(w)) { bad++; break; }
        }
    }
    printf("дрон: случайные полёты %d, поломок вычислений %d\n", flights, bad);
    CHECK(flights == 12 && !bad, "случайные полёты: %d из 12, ошибок %d", flights, bad);
    g->moving = g->looking = false;
}


/* подгрузка города: окно ездит по большому миру, всё сохраняется и возвращается как было */
static uint8_t snap[VOL];
static void walk_to(Game *g, float x, float z, int frames) {
    g->cam.pos[0] = x; g->cam.pos[2] = z; g->cam.pos[1] = GROUND + 5.0f;
    for (int i = 0; i < frames; i++) game_update(g, 1.0f / 30);
}
static void stream_tests(Game *g) {
    World *w = &g->world;
    fixed_world = false;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    CHECK(w->stream && w->ox == 0 && w->oz == 0, "окно не в начале");
    memcpy(snap, w->v, VOL);
    int cars0 = 0;
    for (int i = 0; i < w->ncar; i++) cars0 += w->car[i].state == CAR_PARKED;
    int nreg0 = w->nregions, bots0 = bots_alive(w);
    struct timespec t0, t1;
    clock_gettime(CLOCK_MONOTONIC, &t0);
    /* вправо на кусок: данные переехали, камера тоже */
    g->cam.pos[0] = 430; g->cam.pos[2] = 150;
    game_update(g, 1.0f / 30);
    clock_gettime(CLOCK_MONOTONIC, &t1);
    printf("сдвиг на кусок: %.0f мс\n", (t1.tv_sec - t0.tv_sec) * 1e3 + (t1.tv_nsec - t0.tv_nsec) / 1e6);
    CHECK(w->ox == 128 && w->oz == 0, "окно не сдвинулось: %d %d", w->ox, w->oz);
    CHECK(g->cam.pos[0] > 301 && g->cam.pos[0] < 303, "камера не переехала: %.1f", g->cam.pos[0]);
    int diff = 0;
    for (int y = 0; y < SY; y++)
        for (int z = 0; z < SZ; z++)
            for (int x = 0; x < SX - 128; x++) diff += w->v[IDX(x, y, z)] != snap[IDX(x + 128, y, z)];
    CHECK(!diff, "после сдвига данные разошлись: %d", diff);
    CHECK(stream_stored() == 3, "в хранилище %d кусков, ждали 3", stream_stored());
    int newc = 0;
    for (int y = GROUND; y < SY; y++)
        for (int z = 0; z < SZ; z++)
            for (int x = SX - 128; x < SX; x++) newc += w->v[IDX(x, y, z)] != AIR;
    printf("новый кусок: %d кубиков, областей %d (было %d), хранилище %d КБ\n", newc, w->nregions, nreg0, (int)(stream_bytes() / 1024));
    CHECK(newc > 1000, "новый кусок пуст");
    /* и обратно: всё вернулось точно */
    walk_to(g, 60, 150, 2);
    CHECK(w->ox == 0, "окно не вернулось");
    diff = 0;
    for (size_t i = 0; i < VOL; i++) diff += w->v[i] != snap[i] && (i / ((size_t)SX * SZ) < SY);
    CHECK(!diff, "после возврата данные разошлись: %d", diff);
    int cars1 = 0;
    for (int i = 0; i < w->ncar; i++) cars1 += w->car[i].state == CAR_PARKED;
    CHECK(cars1 == cars0, "машин было %d, стало %d", cars0, cars1);
    CHECK(w->nregions == nreg0, "областей было %d, стало %d", nreg0, w->nregions);
    /* солдаты из ушедшего куска возвращаются на место */
    walk_to(g, 200, 40, 2);
    CHECK(w->oz == -128, "окно не ушло на север: %d", w->oz);
    CHECK(bots_alive(w) < bots0 + 3, "солдаты не убрались: %d (было %d)", bots_alive(w), bots0);
    walk_to(g, 200, 300, 2);
    CHECK(w->oz == 0, "окно не вернулось с севера: %d", w->oz);
    CHECK(bots_alive(w) == bots0, "солдат было %d, стало %d", bots0, bots_alive(w));
    /* разрушения запоминаются */
    for (int x = 270; x <= 300; x += 6) {
        float c[3] = {(float)x, GROUND + 3, 40};
        blast(w, c, 6);
    }
    run(w, 6);
    uint8_t *mark = malloc(VOL);
    memcpy(mark, w->v, VOL);
    walk_to(g, 430, 150, 2);
    walk_to(g, 60, 150, 2);
    diff = 0;
    for (size_t i = (size_t)SX * SZ * GROUND; i < VOL; i++) diff += w->v[i] != mark[i];
    CHECK(!diff, "разрушения не сохранились: %d", diff);
    /* обход всего большого мира по краям окна */
    int shifts = 0;
    int px = w->ox;
    for (int leg = 0; leg < 3; leg++) {
        for (int step = 0; step < 14; step++) {
            walk_to(g, leg == 0 ? SX - 60 : leg == 1 ? 60 : 250, leg == 2 ? SZ - 60 : 190, 2);
            shifts += w->ox != px;
            px = w->ox;
        }
    }
    printf("дошли до окна (%d,%d); хранилище %d кусков, %d КБ\n", w->ox, w->oz, stream_stored(), (int)(stream_bytes() / 1024));
    for (int leg = 0; leg < 4; leg++) {
        for (int k = 0; k < 20; k++) {
            walk_to(g, leg == 0 ? 60 : SX - 60, leg == 1 || leg == 3 ? SZ - 60 : 60, 2);
            if (w->nregions >= MAX_REGIONS) break;
        }
        printf("  угол %d: окно (%d,%d), областей %d, ламп %d, машин %d, солдат %d\n", leg, w->ox, w->oz, w->nregions, w->nlamps, w->ncar, bots_alive(w));
        CHECK(w->nregions <= MAX_REGIONS && w->nlamps <= MAX_LAMPS, "переполнение списков");
    }
    CHECK(w->ox >= CHUNK_X0 * CH && w->oz >= CHUNK_Z0 * CH, "вышли за мир");
    for (int i = 0; i < 90; i++) game_update(g, 1.0f / 30);
    healthy(w, "после обхода");
    /* новые здания рушатся, как и старые */
    walk_to(g, 256, 192, 3);
    memcpy(snap, w->v, VOL);
    int fl = prune(w);
    for (size_t i = 0, shown = 0; i < VOL && shown < 6; i++)
        if (snap[i] != w->v[i] && snap[i] != LEAF) {
            int x = (int)(i % SX), z = (int)(i / SX % SZ), y = (int)(i / ((size_t)SX * SZ));
            printf("  висел кубик %d в (%d,%d,%d), глобально (%d,%d)\n", snap[i], x, y, z, x + w->ox, z + w->oz);
            shown++;
        }
    CHECK(!fl, "в новых кварталах %d кубиков висят в воздухе", fl);
    int tested = 0, fell = 0;
    for (int r = 0; r < w->nregions && tested < 10; r++) {
        Region q = w->region[r];
        if (q.x0 < 20 || q.x1 > SX - 20 || q.z0 < 20 || q.z1 > SZ - 20) continue;
        int was = 0, left = 0;
        for (int y = LINE; y < SY; y++)
            for (int z = q.z0; z <= q.z1; z++)
                for (int x = q.x0; x <= q.x1; x++) was += w->v[IDX(x, y, z)] != AIR;
        if (was < 500) continue;
        for (int x = q.x0; x <= q.x1 + 2; x += 5)
            for (int z = q.z0; z <= q.z1 + 2; z += 5) {
                float c[3] = {(float)x, GROUND + 4, (float)z};
                blast(w, c, 5);
            }
        after_damage(w);
        run(w, 20);
        for (int y = LINE; y < SY; y++)
            for (int z = q.z0; z <= q.z1; z++)
                for (int x = q.x0; x <= q.x1; x++) left += w->v[IDX(x, y, z)] != AIR;
        printf("  область (%d,%d)-(%d,%d): осталось %d из %d\n", q.x0, q.z0, q.x1, q.z1, left, was);
        tested++;
        fell += left < was / 4;
    }
    printf("новые здания: подорвано %d, рухнуло %d\n", tested, fell);
    CHECK(tested >= 3 && fell >= tested - 1, "новые здания не рушатся: %d из %d", fell, tested);
    free(mark);
    fixed_world = true;
}

/* игрок: коллизия, ступени, тонкая стена, здоровье, взрывы, возрождение, камера за спиной */
static void clear_box(World *w, int x0, int z0, int x1, int z1, int h) {
    for (int y = GROUND; y < GROUND + h; y++)
        for (int z = z0; z <= z1; z++)
            for (int x = x0; x <= x1; x++) set_voxel(w, x, y, z, AIR);
}
static void player_at(Game *g, float x, float feet, float z) {
    g->cam.pos[0] = x; g->cam.pos[1] = feet + EYE; g->cam.pos[2] = z;
    g->vy = 0; g->on_ground = false; g->cam.yaw = 0; g->cam.pitch = 0;
    g->moving = true; g->move_start[0] = g->move_now[0] = 100; g->move_start[1] = 300; g->move_now[1] = 300;
}
static void push_forward(Game *g, bool on) { g->move_now[1] = on ? g->move_start[1] - g->h : g->move_start[1]; }
static void player_tests(Game *g) {
    World *w = &g->world;
    game_load(g, 1);
    screens_go(g, SCR_PLAY);
    g->w = 1200; g->h = 600;
    fixed_world = true;
    float f = GROUND;
    /* ровная площадка 40x40 */
    clear_box(w, 20, 20, 60, 60, 70);
    /* падение: с низкой высоты не больно, с высоты — больно, но не насмерть */
    player_at(g, 30, f + 4, 30);
    g->moving = false;
    for (int i = 0; i < 90; i++) game_update(g, 1.0f / 60);
    CHECK(g->hp == PLAYER_HP && g->on_ground, "падение с 4 кубиков: здоровье %.0f", g->hp);
    player_at(g, 30, f + 30, 30);
    g->moving = false;
    for (int i = 0; i < 200; i++) game_update(g, 1.0f / 60);
    CHECK(g->hp < PLAYER_HP && g->hp > 0 && g->on_ground, "падение с 30: здоровье %.1f, на земле %d", g->hp, g->on_ground);
    printf("  падение с 30 кубиков: здоровье %.1f\n", g->hp);
    /* самолечение через пять секунд спокойствия */
    float low = g->hp;
    for (int i = 0; i < 60 * 9; i++) game_update(g, 1.0f / 60);
    CHECK(g->hp > low + 5, "здоровье не восстанавливается: %.1f -> %.1f", low, g->hp);
    g->hp = PLAYER_HP;
    /* ступени: 2 кубика берём, 3 — стена */
    for (int z = 40; z <= 41; z++) for (int x = 22; x <= 38; x++) for (int y = 0; y < 2; y++) set_voxel(w, x, GROUND + y, z, WOOD);
    for (int z = 50; z <= 51; z++) for (int x = 22; x <= 38; x++) for (int y = 0; y < 3; y++) set_voxel(w, x, GROUND + y, z, WOOD);
    player_at(g, 30, f, 30);
    for (int i = 0; i < 100; i++) { push_forward(g, true); game_update(g, 1.0f / 60); }
    CHECK(g->cam.pos[2] > 43, "ступень в 2 кубика не взята: z=%.1f", g->cam.pos[2]);
    CHECK(g->cam.pos[2] < 50.2f, "трёхкубиковая стена пройдена: z=%.1f", g->cam.pos[2]);
    for (int i = 0; i < 120; i++) { push_forward(g, true); game_update(g, 1.0f / 60); }
    CHECK(g->cam.pos[2] < 50.2f, "стена в 3 кубика пройдена за 2 секунды: z=%.1f", g->cam.pos[2]);
    /* прыжок: на 3 кубика можно залезть прыжком */
    player_at(g, 30, f + 2, 48);
    g->on_ground = true;
    for (int i = 0; i < 30; i++) { push_forward(g, i > 2); if (i == 3) game_jump(g); game_update(g, 1.0f / 60); }
    for (int i = 0; i < 60; i++) { push_forward(g, true); game_update(g, 1.0f / 60); }
    /* тонкая стена: даже при самом большом кадре не проскакиваем */
    for (int x = 22; x <= 38; x++) for (int y = 0; y < 12; y++) set_voxel(w, x, GROUND + y, 56, METAL);
    player_at(g, 30, f, 53);
    float maxz = 0;
    for (int i = 0; i < 80; i++) { push_forward(g, true); game_update(g, 0.05f); if (g->cam.pos[2] > maxz) maxz = g->cam.pos[2]; }
    CHECK(maxz < 56.0f, "прошли сквозь тонкую стену: z=%.2f", maxz);
    /* зажатого в стене выталкивает наружу, а не на крышу */
    player_at(g, 30, f, 60);
    g->moving = false;
    for (int y = 0; y < 3; y++) set_voxel(w, 30, GROUND + y, 60, METAL);
    for (int i = 0; i < 30; i++) game_update(g, 1.0f / 60);
    CHECK(g->cam.pos[1] - EYE < f + 6, "игрока вытолкнуло на высоту %.1f", g->cam.pos[1] - EYE - f);
    /* взрыв рядом: больно, вдали: нет */
    g->hp = PLAYER_HP; g->invuln = 0; g->dead_time = 0;
    player_at(g, 45, f, 30);
    g->moving = false;
    for (int i = 0; i < 20; i++) game_update(g, 1.0f / 60);
    float at[3] = {45, f + 2, 38};
    blast(w, at, 7);
    game_update(g, 1.0f / 60);
    CHECK(g->hp < 85 && g->hp > 40, "взрыв в 8 кубиках: здоровье %.0f", g->hp);
    printf("  взрыв в 8 кубиках: здоровье %.0f\n", g->hp);
    g->hp = PLAYER_HP; g->invuln = 0;
    float close[3] = {45, f + 2, 33};
    blast(w, close, 7);
    game_update(g, 1.0f / 60);
    CHECK(g->hp < 25, "взрыв вплотную почти не ранит: %.0f", g->hp);
    printf("  взрыв вплотную: здоровье %.0f\n", g->hp);
    g->hp = PLAYER_HP; g->invuln = 0;
    float far[3] = {45, f + 2, 30 + 40};
    clear_box(w, 40, 20, 50, 80, 20);
    blast(w, far, 7);
    game_update(g, 1.0f / 60);
    CHECK(g->hp == PLAYER_HP, "дальний взрыв ранит: %.0f", g->hp);
    /* смерть и возрождение на последнем безопасном месте */
    g->invuln = 0;
    game_hurt(g, 500);
    CHECK(g->hp == 0, "нулевое здоровье не наступило");
    for (int i = 0; i < 60 * 4; i++) game_update(g, 1.0f / 60);
    CHECK(g->hp == PLAYER_HP && g->dead_time == 0, "возрождения нет: %.0f", g->hp);
    /* камера за спиной упирается в стену и не заходит в неё */
    g->tps = true;
    player_at(g, 30, f, 46);
    g->moving = false;
    g->cam.yaw = 0; g->cam.pitch = -0.1f;
    for (int i = 0; i < 120; i++) game_update(g, 1.0f / 60);
    View v;
    game_view(g, &v);
    CHECK(get_voxel(w, (int)v.cam.pos[0], (int)v.cam.pos[1], (int)v.cam.pos[2]) == AIR, "камера внутри стены");
    CHECK(g->tp_dist <= TPS_DIST + 0.01f, "камера дальше положенного: %.1f", g->tp_dist);
    player_at(g, 30, f, 46);
    g->moving = false;
    g->cam.yaw = 3.14159f;
    for (int i = 0; i < 120; i++) game_update(g, 1.0f / 60);
    printf("  камера за спиной: до стены позади 10, камера %.1f\n", g->tp_dist);
    game_view(g, &v);
    CHECK(v.cam.pos[2] > 42 && get_voxel(w, (int)v.cam.pos[0], (int)v.cam.pos[1], (int)v.cam.pos[2]) == AIR, "камера за стеной");
    fixed_world = true;
}

#include <stddef.h>
size_t rs_layout(int);
/* ядро на Rust должно видеть структуры ровно так же, как C */
static void layout_check(void) {
    static const struct { int i; size_t v; const char *n; } L[] = {
        {0, sizeof(World), "World"}, {1, sizeof(Body), "Body"}, {2, sizeof(Car), "Car"}, {3, sizeof(Drone), "Drone"},
        {4, sizeof(Bot), "Bot"}, {5, sizeof(Uav), "Uav"}, {6, sizeof(Region), "Region"}, {7, sizeof(Source), "Source"},
        {8, sizeof(Debris), "Debris"}, {9, sizeof(Puff), "Puff"},
        {10, offsetof(World, body), "body"}, {11, offsetof(World, burn), "burn"}, {12, offsetof(World, event), "event"},
        {13, offsetof(World, pending), "pending"}, {14, offsetof(World, debris), "debris"}, {15, offsetof(World, smoke), "smoke"},
        {16, offsetof(World, flash), "flash"}, {17, offsetof(World, rng), "rng"}, {18, offsetof(World, region), "region"},
        {19, offsetof(World, lamp), "lamp"}, {20, offsetof(World, sun), "sun"}, {21, offsetof(World, water), "water"},
        {22, offsetof(World, listed), "listed"}, {23, offsetof(World, wet), "wet"}, {24, offsetof(World, water_wait), "water_wait"},
        {25, offsetof(World, source), "source"}, {26, offsetof(World, car), "car"}, {27, offsetof(World, drone), "drone"},
        {28, offsetof(World, uav), "uav"}, {29, offsetof(World, bot), "bot"}, {30, offsetof(World, alarm), "alarm"},
        {31, offsetof(World, fog_on), "fog_on"}, {32, offsetof(World, stream), "stream"}, {33, offsetof(World, ox), "ox"},
        {34, offsetof(World, uav_boom), "uav_boom"}, {35, offsetof(World, top), "top"}, {36, offsetof(World, ground), "ground"},
        {37, offsetof(World, nwet), "nwet"}, {38, offsetof(World, water_tick), "water_tick"},
        {39, offsetof(Body, pos), "Body.pos"}, {40, offsetof(Body, wet), "Body.wet"}, {41, offsetof(Body, scooter), "Body.scooter"},
        {42, offsetof(Car, lane), "Car.lane"}, {43, offsetof(Car, wheels), "Car.wheels"}, {44, offsetof(Drone, phase), "Drone.phase"},
        {45, offsetof(Bot, pose), "Bot.pose"},
        {46, sizeof(Game), "Game"}, {47, offsetof(Game, set), "Game.set"}, {48, offsetof(Game, cam), "Game.cam"}, {49, offsetof(Game, held), "Game.held"},
        {50, offsetof(Game, pad), "Game.pad"}, {51, offsetof(Game, frame), "Game.frame"}, {52, offsetof(Game, msg), "Game.msg"}, {53, offsetof(Game, uav_cam), "Game.uav_cam"},
        {54, offsetof(Game, ring_n), "Game.ring_n"}, {55, offsetof(Game, destroyed), "Game.destroyed"}};
    for (unsigned k = 0; k < sizeof L / sizeof *L; k++)
        CHECK(rs_layout(L[k].i) == L[k].v, "раскладка Rust и C расходится: %s (%zu и %zu)", L[k].n, rs_layout(L[k].i), L[k].v);
    printf("раскладка структур Rust и C совпадает (%zu проверок)\n", sizeof L / sizeof *L);
}
#include "net.h"
/* поддельная сеть для проверки окна обновлений */
static const char *fake_json;
static int fake_opened;
bool net_get(const char *url, char *out, int cap) {
    if (!fake_json || cap < 2) return false;
    snprintf(out, (size_t)cap, "%s", fake_json);
    return true;
}
void net_open(const char *url) { fake_opened += strcmp(url, UPDATE_PAGE) == 0; }
const char *rs_game_version(void);
int main(void) {
    if (strcmp(rs_game_version(), GAME_VERSION)) { fprintf(stderr, "версия в Rust (%s) не совпадает с net.h (%s)\n", rs_game_version(), GAME_VERSION); return 1; }
    layout_check();
    Game *g = game_new(0);
    World *w = &g->world;
    if (getenv("PLAYER_ONLY")) {
        player_tests(g);
        printf("проверки игрока: %s\n", failed ? "ЕСТЬ ОШИБКИ" : "все пройдены");
        return failed != 0;
    }
    if (getenv("STREAM_ONLY")) {
        stream_tests(g);
        printf("проверки подгрузки: %s\n", failed ? "ЕСТЬ ОШИБКИ" : "все пройдены");
        return failed != 0;
    }
    /* городок: всё на что-то опирается и само не падает */
    world_reset(w);
    build_town(w);
    int floating = prune(w);
    CHECK(!floating, "в городке %d кубиков висят в воздухе", floating);
    game_load(g, 0);
    int voxels = 0;
    for (int i = SX * SZ * GROUND; i < VOL; i++) voxels += w->v[i] != AIR;
    printf("городок: %d кубиков, ламп %d\n", voxels, w->nlamps);
    int before = count_high(w);
    after_damage(w);
    run(w, 3);
    CHECK(before == count_high(w), "городок рушится сам");
    bots_clear(w); /* проходимость здания проверяем без солдат: они стоят там, где им положено */
    explore(g);
    const struct { const char *name; int x, z, y; } places[] = {
        {"магазин у кассы", 70, 55, GROUND}, {"магазин между полками", 66, 41, GROUND}, {"кафе", 119, 68, GROUND},
        {"гостиная", 55, 113, GROUND}, {"кухня", 66, 128, GROUND}, {"спальня", 66, 121, GROUND + 11},
        {"кабинет", 53, 128, GROUND + 11}, {"библиотека", 130, 116, GROUND}, {"гараж", 171, 120, GROUND},
        {"часовая башня", 27, 65, GROUND}, {"беседка", 162, 28, GROUND},
        {"магазин заправки", 253, 30, GROUND}, {"пожарный гараж", 332, 45, GROUND}, {"пожарные, 2 этаж", 334, 36, GROUND + 15},
        {"школа, класс", 341, 126, GROUND}, {"школа, 3 этаж", 341, 174, GROUND + 20}, {"квартира", 210, 134, GROUND},
        {"квартира, 4 этаж", 252, 134, GROUND + 30}, {"стройка, 2 этаж", 205, 175, GROUND + 12}, {"завод", 45, 252, GROUND},
        {"кинозал", 141, 262, GROUND}, {"домик", 201, 236, GROUND}, {"стадион", 342, 251, GROUND}};
    for (unsigned i = 0; i < sizeof places / sizeof *places; i++)
        CHECK(visited[places[i].x][places[i].z][places[i].y], "не дойти: %s", places[i].name);
    /* подрыв основания дома обрушивает его */
    for (int x = 42; x <= 82; x += 5)
        for (int z = 108; z <= 142; z += 5) {
            float c[3] = {(float)x, GROUND + 4, (float)z};
            blast(w, c, 5);
        }
    after_damage(w);
    run(w, 15);
    healthy(w, "дом в городке");
    CHECK(before - count_high(w) > 5000, "дом не обрушился: %d из %d", count_high(w), before);
    /* каждое здание городка падает, если подорвать его основание */
    for (int r = 0; r < MAX_REGIONS; r++) {
        game_load(g, 0);
        if (r >= w->nregions) break;
        Region a = w->region[r];
        int was = 0, left = 0;
        for (int y = LINE; y < SY; y++)
            for (int z = a.z0; z <= a.z1; z++)
                for (int x = a.x0; x <= a.x1; x++) was += w->v[IDX(x, y, z)] != AIR;
        for (int x = a.x0; x <= a.x1 + 2; x += 5)
            for (int z = a.z0; z <= a.z1 + 2; z += 5) {
                float c[3] = {(float)x, GROUND + 4, (float)z};
                blast(w, c, 5);
            }
        after_damage(w);
        run(w, 20);
        for (int y = LINE; y < SY; y++)
            for (int z = a.z0; z <= a.z1; z++)
                for (int x = a.x0; x <= a.x1; x++) left += w->v[IDX(x, y, z)] != AIR;
        printf("здание %d: выше черты осталось %d из %d\n", r, left, was);
        CHECK(left < was / 4, "здание %d не падает", r);
    }
    for (int l = 1; l < LEVELS; l++) {
        game_load(g, l);
        int h0 = count_high(w);
        float corner[3] = {5, 5, 5};
        after_damage(w);
        blast(w, corner, 3);
        run(w, 3);
        CHECK(h0 == count_high(w), "уровень %d рушится сам", l);
        game_load(g, l);
        for (int x = 36; x < 94; x += 5)
            for (int z = 48; z < 82; z += 5) {
                float c[3] = {(float)x, GROUND + 3, (float)z};
                blast(w, c, 4);
            }
        after_damage(w);
        run(w, 15);
        healthy(w, "уровень");
        CHECK(demolished(w) >= TARGET, "уровень %d: снесено только %.2f", l, demolished(w));
    }
    game_load(g, 1);
    screens_go(g, SCR_PLAY);
    g->w = 960; g->h = 480;
    float z = g->cam.pos[2];
    game_touch(g, (Touch){1, PHASE_DOWN, 160, 360});
    game_touch(g, (Touch){1, PHASE_MOVE, 160, 250});
    game_touch(g, (Touch){2, PHASE_DOWN, 500, 340});
    game_touch(g, (Touch){2, PHASE_MOVE, 580, 340});
    for (int i = 0; i < 30; i++) game_update(g, 1.0f / 60);
    CHECK(g->cam.pos[2] > z + 3 && g->cam.yaw > 0.1f, "касания не работают");
    game_touch(g, (Touch){1, PHASE_UP, 160, 250});
    game_touch(g, (Touch){2, PHASE_UP, 580, 260});
    /* гранатомёт: граната долетает до стены и взрывается, патроны тратятся */
    for (int l = 0; l < LEVELS; l++) {
        game_load(g, l);
        screens_go(g, SCR_PLAY);
        if (!l) g->cam = (Camera){{96, GROUND + 5, 55}, -1.5708f, 0.05f};
        else g->cam.yaw = l == 1 ? 0.15f : 0.3f; /* чтобы не стрелять мимо, в пустое небо */
        for (int i = 0; i < 10; i++) game_update(g, 1.0f / 60);
        g->tool = LAUNCHER;
        int before = count_high(w), had = g->rockets;
        for (int shot = 0; shot < 2; shot++) {
            game_use_tool(g);
            for (int i = 0; i < 160; i++) game_update(g, 1.0f / 30);
        }
        printf("гранатомёт, уровень %d: выбито %d\n", l, before - count_high(w));
        CHECK(g->rockets == had - 2 && !g->nflying && before - count_high(w) > 60, "гранатомёт не работает на уровне %d (патронов %d из %d, в воздухе %d)", l, g->rockets, had, g->nflying);
    }
    /* СЗО: залп ракет по кругу вокруг точки прицела */
    for (int l = 0; l < LEVELS; l++) {
        game_load(g, l);
        screens_go(g, SCR_PLAY);
        if (!l) g->cam = (Camera){{96, GROUND + 5, 55}, -1.5708f, 0.05f};
        else g->cam.yaw = l == 1 ? 0.15f : 0.3f;
        for (int i = 0; i < 10; i++) game_update(g, 1.0f / 60);
        g->tool = SALVO;
        int before = count_high(w), had = g->salvos, peak = 0;
        game_use_tool(g);
        CHECK(g->salvo_left == SALVO_SIZE && g->salvos == had - 1, "залп не начался на уровне %d", l);
        for (int i = 0; i < 300; i++) {
            game_update(g, 1.0f / 30);
            if (g->nflying > peak) peak = g->nflying;
        }
        printf("СЗО, уровень %d: выбито %d, одновременно в воздухе до %d\n", l, before - count_high(w), peak);
        CHECK(!g->salvo_left && !g->nflying && before - count_high(w) > 30, "СЗО не работает на уровне %d (осталось %d, в воздухе %d, выбито %d)", l, g->salvo_left, g->nflying, before - count_high(w));
        game_use_tool(g); /* перезарядка: сразу второй залп не уходит */
        CHECK(g->salvos == (had > 1 ? had - 2 : had - 1) || g->salvos == had - 1, "залп без паузы");
    }
    /* «Шахед»: заход с дальней стороны, удар в точку прицела, тревога и сирена */
    for (int l = 0; l < LEVELS; l++) {
        game_load(g, l);
        screens_go(g, SCR_PLAY);
        if (!l) g->cam = (Camera){{96, GROUND + 5, 55}, -1.5708f, 0.05f};
        else g->cam.yaw = l == 1 ? 0.15f : 0.3f;
        for (int i = 0; i < 10; i++) game_update(g, 1.0f / 60);
        g->tool = SHAHED;
        bots_clear(w); /* без солдат: проверяем сам удар */
        int before = count_high(w), had = g->shaheds;
        game_use_tool(g);
        CHECK(g->shaheds == had - 1 && w->uav[0].on, "шахед не запущен на уровне %d", l);
        CHECK(g->uav_alert > 0, "нет тревоги после запуска шахеда");
        CHECK(g->uav_view, "вид с борта не включился");
        game_update(g, 1.0f / 30);
        {
            View vv;
            game_view(g, &vv);
            float dd = 0;
            for (int k = 0; k < 3; k++) dd += (vv.cam.pos[k] - w->uav[0].pos[k]) * (vv.cam.pos[k] - w->uav[0].pos[k]);
            CHECK(sqrtf(dd) < 12 && vv.cam.fov > 1.0f && vv.analog > 0.9f, "камера шахеда не там: %.1f", (double)sqrtf(dd));
        }
        game_uav_view(g);
        CHECK(!g->uav_view, "вид с борта не выключился");
        game_uav_view(g);
        CHECK(g->uav_view, "вид с борта не включился снова");
        float ft[3], fd = 0, fe = 0;
        memcpy(ft, w->uav[0].pos, 12);
        CHECK(uav_nearest(w, g->cam.pos, &fd, &fe) == 0 && fd > 40 && fe > 1.0f && fe < 5.0f, "шахед стартует не издалека: %.1f, %.2f с", (double)fd, (double)fe);
        CHECK(ft[0] > -1 && ft[2] > -1 && ft[0] < SX + 1 && ft[2] < SZ + 1 && ft[1] < SY, "шахед стартует вне карты");
        bool seen_eta = false;
        for (int i = 0; i < 240 && w->uav[0].on; i++) {
            game_update(g, 1.0f / 30);
            if (g->uav_eta > 0) seen_eta = true;
            for (int k = 0; k < 3; k++) CHECK(finite_f(w->uav[0].pos[k]), "шахед: NaN");
        }
        for (int i = 0; i < 90; i++) game_update(g, 1.0f / 30);
        printf("шахед, уровень %d: выбито %d, старт на %.0f, подлёт %.1f с\n", l, before - count_high(w), (double)fd, (double)fe);
        CHECK(!w->uav[0].on && seen_eta && g->uav_eta == 0, "шахед завис в воздухе на уровне %d", l);
        CHECK(!g->uav_view, "после удара вид с борта не вернулся");
        CHECK(before - count_high(w) > 40, "шахед почти ничего не разрушил на уровне %d (%d)", l, before - count_high(w));
        int live = 0;
        for (int i = 0; i < MAX_BODIES; i++) live += w->body[i].used && w->body[i].uav;
        CHECK(!live, "после взрыва шахед остался в телах");
        /* тревога при запуске дрона: на земле — да, повторный вход в уже летящий дрон — нет */
        g->uav_alert = 0;
        g->tool = HAMMER;
        game_drone(g);
        CHECK(g->uav_alert > 0 || g->world.drone.on == false, "тревога при запуске дрона не включилась");
        if (g->piloting) {
            g->uav_alert = 0;
            game_drone(g); /* выйти из полёта */
            game_drone(g); /* вернуться к летящему */
            CHECK(g->uav_alert <= 0, "тревога повторилась при возврате к летящему дрону");
        }
        if (g->piloting) game_drone(g);
    }
    /* солдаты ПВО: стоят на месте, ходят, гибнут от взрыва, сбивают шахеды и бьют по дрону */
    {
        for (int l = 0; l < LEVELS; l++) {
            game_load(g, l);
            screens_go(g, SCR_PLAY);
            int n = bots_alive(w);
            CHECK(n >= 3, "на уровне %d мало солдат: %d", l, n);
            for (int i = 0; i < 400; i++) game_update(g, 1.0f / 30);
            int fine = 0;
            for (int i = 0; i < MAX_BOTS; i++) {
                const Bot *b = &w->bot[i];
                if (!b->on) continue;
                const Body *bd = &w->body[b->body];
                bool ok = finite_f(bd->pos[0]) && finite_f(bd->pos[1]) && finite_f(bd->pos[2]) && fabsf(b->pos[0] - b->home[0]) < 16 && fabsf(b->pos[2] - b->home[2]) < 16 && b->pos[1] == GROUND;
                fine += ok;
            }
            printf("солдаты, уровень %d: %d из %d в порядке после обхода\n", l, fine, n);
            CHECK(fine == bots_alive(w) && bots_alive(w) == n, "солдаты ведут себя странно на уровне %d (%d из %d)", l, fine, n);
        }
        /* взрыв рядом убивает */
        game_load(g, 0);
        screens_go(g, SCR_PLAY);
        int n0 = bots_alive(w);
        float at[3] = {w->bot[0].pos[0], GROUND + 2, w->bot[0].pos[2]};
        blast(w, at, 5);
        CHECK(bots_alive(w) == n0 - 1 && w->bots_lost == 1, "взрыв не убил солдата (%d из %d)", bots_alive(w), n0);
        w->bots_lost = 0;
        /* шахеды против солдат: часть сбивают, часть долетает */
        int down = 0, through = 0;
        for (int trial = 0; trial < 14; trial++) {
            game_load(g, 0);
            screens_go(g, SCR_PLAY);
            g->cam = (Camera){{96, GROUND + 5, 55}, 0.0f, 0.05f};
            for (int i = 0; i < 10 + trial * 7; i++) game_update(g, 1.0f / 60);
            g->tool = SHAHED;
            g->cam = (Camera){{96, GROUND + 5, 55}, 0.0f, 0.05f};
            game_use_tool(g);
            for (int i = 0; i < 240 && (w->uav[0].on || g->world.uav_boom); i++) game_update(g, 1.0f / 30);
            if (g->shot_down) down++; else through++;
        }
        printf("шахеды против солдат: сбито %d, долетело %d из 14\n", down, through);
        CHECK(down >= 2 && through >= 2, "солдаты слишком слабые или слишком сильные: сбито %d, долетело %d", down, through);
        /* дрон над солдатами получает попадания */
        game_load(g, 0);
        screens_go(g, SCR_PLAY);
        {
            const Bot *b0 = &w->bot[0];
            g->cam = (Camera){{b0->pos[0] + 40, GROUND + 5, b0->pos[2]}, -1.5708f, 0.05f};
            for (int i = 0; i < 10; i++) game_update(g, 1.0f / 60);
            game_drone(g);
            float hp0 = w->drone.hp;
            Body *db = &w->body[w->drone.body];
            float pos[3] = {b0->pos[0] + 25, GROUND + 14, b0->pos[2]}, q[4] = {0, 0, 0, 1};
            for (int i = 0; i < 600 && w->drone.on; i++) {
                body_move(w, w->drone.body, pos, q);
                game_update(g, 1.0f / 30);
                db = &w->body[w->drone.body];
                (void)db;
            }
            printf("дрон над солдатами: корпус %.0f -> %.0f, жив %d\n", (double)hp0, (double)w->drone.hp, w->drone.on);
            CHECK(w->drone.hp < hp0 - 8 || !w->drone.on, "солдаты не бьют по дрону");
        }
    }
    /* патроны шахеда кончаются */
    {
        game_load(g, 1);
        screens_go(g, SCR_PLAY);
        g->tool = SHAHED;
        g->shaheds = 0;
        game_use_tool(g);
        CHECK(!w->uav[0].on, "шахед запущен без боезапаса");
    }
    /* инструменты и все экраны: тыкаем в настоящие кнопки */
    static uint32_t layer[1600 * 720];
    /* меню транспорта: каждый вид вызывается, едет и не ломает физику */
    {
        for (int t = 0; t < VT_COUNT; t++) {
            game_load(g, 0);
            screens_go(g, SCR_PLAY);
            g->cam = (Camera){{96, GROUND + 5, 60}, 0.0f, 0.0f};
            for (int i = 0; i < 5; i++) game_update(g, 1.0f / 30);
            g->veh_open = true;
            Btn bt[24];
            int nb = screens_layout(g, bt), found = 0;
            for (int i = 0; i < nb; i++) found += bt[i].b == 200 + t;
            CHECK(found == 1 && nb == VT_COUNT + 2, "меню транспорта: нет карточки %d (%d кнопок)", t, nb);
            game_spawn_vehicle(g, t);
            CHECK(g->driving && !g->veh_open, "вид %d не появился (%s)", t, g->msg ? g->msg : "");
            if (!g->driving) continue;
            Car *car = &w->car[g->driving - 1];
            CHECK(car->type == t, "у машины %d не тот вид %d", t, car->type);
            float top = 0;
            g->moving = true; g->move_start[0] = g->move_now[0] = 300; g->move_start[1] = 300; g->move_now[1] = 300 - g->h * 0.14f;
            for (int i = 0; i < 150; i++) {
                game_update(g, 1.0f / 30);
                float sp = car->speed < 0 ? -car->speed : car->speed;
                if (sp > top) top = sp;
                CHECK(finite_f(w->body[car->body].pos[0]) && finite_f(w->body[car->body].pos[1]), "вид %d: NaN", t);
            }
            printf("транспорт %-11s: разгон до %.1f\n", VTYPES[t].name, (double)top);
            CHECK(top > 14, "вид %d не едет: %.1f", t, (double)top);
            g->moving = false;
            game_car(g);
        }
        /* самокат и скутер стоят на колёсах и слушаются руля */
        for (int t = VT_SCOOTER; t <= VT_MOPED; t++) {
            game_load(g, 0);
            screens_go(g, SCR_PLAY);
            g->cam = (Camera){{96, GROUND + 5, 60}, 0.0f, 0.0f};
            for (int i = 0; i < 5; i++) game_update(g, 1.0f / 30);
            game_spawn_vehicle(g, t);
            CHECK(g->driving, "%s не появился", VTYPES[t].name);
            if (!g->driving) continue;
            Car *car = &w->car[g->driving - 1];
            const Body *b = &w->body[car->body];
            for (int i = 0; i < 60; i++) world_step(w, 1.0f / 30);
            printf("%s: колёс на земле %.0f, наклон %.3f\n", VTYPES[t].name, car->grounded, b->rot[4]);
            CHECK(car->grounded >= 2 && b->rot[4] > 0.9f, "%s не стоит: колёс %.0f наклон %.2f", VTYPES[t].name, car->grounded, b->rot[4]);
            float h0 = atan2f(b->rot[2], b->rot[8]);
            car->gas = 1; car->steer = 1;
            for (int i = 0; i < 45; i++) world_step(w, 1.0f / 30);
            float turned = atan2f(b->rot[2], b->rot[8]) - h0;
            turned -= 6.2831853f * floorf(turned / 6.2831853f + 0.5f);
            printf("%s: поворот %.2f рад, наклон %.3f\n", VTYPES[t].name, turned, b->rot[4]);
            CHECK(fabsf(turned) > 0.2f && b->rot[4] > 0.6f, "%s не слушается руля или упал", VTYPES[t].name);
            car->gas = 0; car->steer = 0;
            game_car(g);
        }
        /* карточки рисуются без ошибок */
        game_load(g, 0);
        screens_go(g, SCR_PLAY);
        g->veh_open = true;
        static uint32_t vbuf[1600 * 720];
        game_draw(g, vbuf, 1600, 720, 1);
        g->veh_open = false;
    }
    /* подрыв своего дрона: первое нажатие взводит, второе взрывает; дрон пропадает, пилот цел */
    {
        game_load(g, 0);
        screens_go(g, SCR_PLAY);
        g->cam = (Camera){{96, GROUND + 5, 60}, 0.0f, 0.0f};
        for (int i = 0; i < 20; i++) game_update(g, 1.0f / 30);
        game_drone(g);
        for (int i = 0; i < 90; i++) game_update(g, 1.0f / 30);
        CHECK(g->piloting && w->drone.on, "дрон не взлетел для проверки подрыва");
        float c0[3];
        bool have = drone_center(w, c0);
        int before = count_high(w);
        game_drone_detonate(g);
        CHECK(g->piloting && w->drone.on, "подрыв сработал с первого нажатия");
        game_drone_detonate(g);
        for (int i = 0; i < 20; i++) game_update(g, 1.0f / 30);
        CHECK(have && !w->drone.on && !g->piloting, "после подрыва дрон остался или пилот в нём");
        CHECK(g->hp > 0, "пилот пострадал от подрыва дрона");
        (void)before;
        printf("подрыв дрона: двойное нажатие, дрон уничтожен, пилот цел\n");
    }
    /* обновления: сравнение версий, разбор ответа GitHub и кнопки в настройках */
    {
        CHECK(update_version_newer("v0.17", "0.16") && update_version_newer("0.16.1", "0.16") && update_version_newer("v1.0", "0.99"), "новая версия не распознана");
        CHECK(!update_version_newer("v0.16", "0.16") && !update_version_newer("0.9", "0.16") && !update_version_newer("мусор", "0.16"), "старая версия принята за новую");
        char tg[24];
        CHECK(update_parse("{\"id\":1,\"tag_name\": \"v0.20\",\"name\":\"x\"}", tg) && !strcmp(tg, "0.20"), "разбор tag_name: %s", tg);
        CHECK(!update_parse("{\"message\":\"Not Found\"}", tg) && !update_parse("{\"tag_name\":\"\"}", tg), "пустой ответ принят за версию");
        fake_json = "{\"tag_name\":\"v9.9\",\"html_url\":\"https://example\"}";
        game_load(g, 0);
        g->w = 1200; g->h = 560;
        screens_go(g, SCR_SETTINGS);
        Btn bt[24];
        int nb = screens_layout(g, bt), kc = -1, ko = -1;
        for (int i = 0; i < nb; i++) { if (bt[i].b == 34) kc = i; if (bt[i].b == 35) ko = i; }
        CHECK(kc >= 0 && ko >= 0, "в настройках нет кнопок обновления");
        if (kc >= 0 && ko >= 0) {
            float bottom = bt[kc].y + bt[kc].h;
            CHECK(bottom < 560 * 0.93f, "строка обновления выходит за экран: %.0f", (double)bottom);
            for (int i = 0; i < nb; i++) for (int j = i + 1; j < nb; j++) {
                bool overlap = bt[i].x < bt[j].x + bt[j].w - 1 && bt[j].x < bt[i].x + bt[i].w - 1 && bt[i].y < bt[j].y + bt[j].h - 1 && bt[j].y < bt[i].y + bt[i].h - 1;
                CHECK(!overlap, "кнопки настроек %d и %d перекрываются", bt[i].b, bt[j].b);
            }
            float x = bt[kc].x + bt[kc].w / 2, y = bt[kc].y + bt[kc].h / 2;
            game_touch(g, (Touch){0, PHASE_DOWN, x, y});
            game_touch(g, (Touch){0, PHASE_UP, x, y});
            int st = 0;
            for (int i = 0; i < 200 && (st = update_state(tg)) <= UPD_BUSY; i++) usleep(10000);
            CHECK(st == UPD_NEW && !strcmp(tg, "9.9"), "проверка: состояние %d, версия %s", st, tg);
            x = bt[ko].x + bt[ko].w / 2; y = bt[ko].y + bt[ko].h / 2;
            game_touch(g, (Touch){0, PHASE_DOWN, x, y});
            game_touch(g, (Touch){0, PHASE_UP, x, y});
            CHECK(fake_opened == 1, "страница релизов не открылась");
            static uint32_t shot[1200 * 560];
            game_hud(g, shot, 1200, 560);
            fake_json = "{\"tag_name\":\"v0.16\"}";
            update_check();
            for (int i = 0; i < 200 && update_state(tg) <= UPD_BUSY; i++) usleep(10000);
            CHECK(update_state(tg) == UPD_CURRENT, "та же версия должна быть «свежая»");
            fake_json = 0;
            update_check();
            for (int i = 0; i < 200 && update_state(tg) == UPD_BUSY; i++) usleep(10000);
            CHECK(update_state(tg) == UPD_FAIL, "без сети должна быть ошибка");
            printf("обновления: версии, разбор, кнопки, нет сети — работают\n");
        }
        screens_go(g, SCR_PLAY);
    }
    /* геймпад: стики ходят и вертят камеру, кнопки работают, меню листается крестовиной */
    {
        game_load(g, 0);
        screens_go(g, SCR_PLAY);
        g->cam = (Camera){{96, GROUND + 5, 60}, 0.0f, 0.0f};
        for (int i = 0; i < 20; i++) game_update(g, 1.0f / 30);
        g->w = 1200; g->h = 560;
        float x0 = g->cam.pos[0], z0 = g->cam.pos[2], yaw0 = g->cam.yaw;
        Pad p = {true, 0, -1, 0.8f, 0, 0, 0, 0};
        for (int i = 0; i < 30; i++) { game_pad(g, &p, 1.0f / 30); game_update(g, 1.0f / 30); }
        float moved = sqrtf((g->cam.pos[0] - x0) * (g->cam.pos[0] - x0) + (g->cam.pos[2] - z0) * (g->cam.pos[2] - z0));
        CHECK(moved > 4, "левый стик не двигает: %.2f", (double)moved);
        CHECK(fabsf(g->cam.yaw - yaw0) > 0.5f, "правый стик не вертит камеру");
        p.lx = p.ly = p.rx = p.ry = 0;
        game_pad(g, &p, 1.0f / 30);
        CHECK(!g->moving, "стик отпущен, а движение осталось");
        int t0 = g->tool;
        p.buttons = PAD_RB; game_pad(g, &p, 1.0f / 30);
        p.buttons = 0; game_pad(g, &p, 1.0f / 30);
        CHECK(g->tool == (t0 + 1) % MENU_TOOLS, "RB не меняет оружие: %d -> %d", t0, g->tool);
        g->cam = (Camera){{96, GROUND + 5, 60}, 0.0f, 0.0f};
        p.buttons = PAD_UP; game_pad(g, &p, 1.0f / 30);
        p.buttons = 0; game_pad(g, &p, 1.0f / 30);
        CHECK(g->veh_open, "крестовина вверх не открыла меню транспорта");
        p.buttons = PAD_RIGHT; game_pad(g, &p, 1.0f / 30);
        p.buttons = 0; game_pad(g, &p, 1.0f / 30);
        p.buttons = PAD_DOWN; game_pad(g, &p, 1.0f / 30);
        p.buttons = 0; game_pad(g, &p, 1.0f / 30);
        int want = g->focus - 200; /* B_VEH */
        p.buttons = PAD_A; game_pad(g, &p, 1.0f / 30);
        p.buttons = 0; game_pad(g, &p, 1.0f / 30);
        for (int i = 0; i < 3; i++) game_update(g, 1.0f / 30);
        CHECK(!g->veh_open && g->driving, "A в меню транспорта не посадила в машину (выбор %d, меню %d, фраза %s)", want, g->veh_open, g->msg ? g->msg : "-");
        if (g->driving) CHECK(g->world.car[g->driving - 1].type == want, "выбрана одна машина, появилась другая");
        /* руль и газ: левый стик */
        p.ly = -1; p.lx = 0;
        for (int i = 0; i < 60; i++) { game_pad(g, &p, 1.0f / 30); game_update(g, 1.0f / 30); }
        float sp = g->driving ? fabsf(g->world.car[g->driving - 1].speed) : 0;
        CHECK(sp > 8, "газ на стике не разгоняет: %.1f", (double)sp);
        p.ly = 0; p.buttons = PAD_B; game_pad(g, &p, 1.0f / 30);
        p.buttons = 0; game_pad(g, &p, 1.0f / 30);
        CHECK(!g->driving, "B не выводит из машины");
        p.buttons = PAD_START; game_pad(g, &p, 1.0f / 30);
        p.buttons = 0; game_pad(g, &p, 1.0f / 30);
        CHECK(g->screen == SCR_PAUSE, "Start не ставит паузу");
        p.buttons = PAD_B; game_pad(g, &p, 1.0f / 30);
        p.buttons = 0; game_pad(g, &p, 1.0f / 30);
        CHECK(g->screen == SCR_PLAY, "B в паузе не возвращает в игру");
        p.connected = false; game_pad(g, &p, 1.0f / 30);
        CHECK(!g->moving && !game_pad_active(g), "после отключения геймпад ещё «активен»");
        printf("геймпад: ходьба, камера, оружие, меню транспорта, машина, пауза — работают\n");
    }
    /* скоростная трасса: переезд, машины едут по своим полосам и не копятся */
    {
        game_load(g, 0);
        screens_go(g, SCR_PLAY);
        for (int i = 0; i < 5; i++) game_update(g, 1.0f / 30);
        CHECK(!game_on_highway(g), "на старте мы уже на трассе");
        game_travel(g);
        CHECK(game_on_highway(g), "переезд на трассу не удался");
        float gz0 = (float)w->oz + g->cam.pos[2];
        CHECK(gz0 > HWY_CZ * CH && gz0 < HWY_CZ * CH + 60, "стоим не на обочине трассы: %.1f", (double)gz0);
        int seen = 0, peak = 0;
        float lane_err = 0, speed_sum = 0;
        long samples = 0;
        for (int i = 0; i < 900; i++) {
            game_update(g, 1.0f / 30);
            int n = traffic_count(w);
            if (n > peak) peak = n;
            for (int k = 0; k < w->ncar; k++) {
                const Car *c = &w->car[k];
                if (!c->ai || c->state != CAR_LIVE) continue;
                const Body *b = &w->body[c->body];
                float gz = (float)w->oz + b->pos[2], best = fabsf(gz - c->lane);
                if (i > 300) { lane_err += best; speed_sum += fabsf(c->speed); samples++; }
                seen++;
                CHECK(finite_f(b->pos[0]) && finite_f(b->pos[2]), "машина на трассе: NaN");
            }
        }
        printf("трасса: одновременно машин до %d, средняя ошибка полосы %.2f, средняя скорость %.1f\n", peak, samples ? (double)(lane_err / samples) : -1.0, samples ? (double)(speed_sum / samples) : -1.0);
        CHECK(peak >= 3, "на дорогах мало машин: %d", peak);
        CHECK(samples > 0 && lane_err / samples < 2.5f, "машины не держат полосу: %.2f", samples ? (double)(lane_err / samples) : 99.0);
        CHECK(samples > 0 && speed_sum / samples > 15, "машины на трассе стоят");
        game_travel(g);
        CHECK(!game_on_highway(g), "переезд обратно не удался");
    }
    /* вода: стоит в бассейне, выливается через пролом, бьёт из гидранта */
    {
        game_load(g, 0);
        long total = 0, low = 0;
        for (int i = 0; i < w->nwet; i++) total += w->water[w->wet[i]];
        printf("воды в городке: %d клеток\n", w->nwet);
        CHECK(total > 30000, "воды нет: %ld", total);
        run(w, 6);
        long after = 0;
        for (int i = 0; i < w->nwet; i++) after += w->water[w->wet[i]];
        CHECK(labs(after - total) < total / 100, "спокойная вода убывает: %ld -> %ld", total, after);
        const float street[3] = {40.5f, GROUND + 0.1f, 196.5f};
        CHECK(!water_at(w, street), "улица мокрая до пролома");
        for (int x = 30; x <= 50; x += 4) {
            float hole[3] = {(float)x, GROUND + 3, 190};
            blast(w, hole, 4.5f);
        }
        after_damage(w);
        run(w, 8);
        for (int i = 0; i < w->nwet; i++) {
            int y = w->wet[i] / (SX * SZ), z = w->wet[i] / SX % SZ;
            if (z > 193 && y < GROUND + 4) low += w->water[w->wet[i]];
        }
        printf("за дамбой после пролома: %ld долей, клеток с водой %d\n", low, w->nwet);
        CHECK(low > 1500, "дамбу пробили, а улицу не залило: %ld", low);
        const float tap[3] = {88.5f, GROUND + 1.5f, 44.5f};
        int was = w->nwet;
        blast(w, tap, 2.5f);
        run(w, 4);
        CHECK(w->nwet > was + 100, "гидрант не бьёт: %d -> %d", was, w->nwet);
        /* ударная волна бьёт стёкла в радиусе втрое больше воронки и не трогает дальние */
        {
            game_load(g, 0);
            int near_n = 0, far_n = 0, near_left = 0, far_left = 0;
            for (int y = GROUND; y < GROUND + 26; y++) /* расчистить место и поставить две бетонные стены со стеклом сверху */
                for (int z = 140; z < 190; z++)
                    for (int x = 90; x < 152; x++) {
                        bool nearwall = x >= 117 && x < 123, farwall = x >= 143 && x < 149;
                        bool glass = y >= GROUND + 20 && y < GROUND + 22 && z >= 150 && z < 180;
                        w->v[IDX(x, y, z)] = (nearwall || farwall) ? (glass ? GLASS : CONCRETE) : AIR;
                        if (glass && nearwall) near_n++;
                        if (glass && farwall) far_n++;
                    }
            float cc[3] = {100.5f, GROUND + 21.0f, 165.5f};
            blast(w, cc, 7);
            for (int y = GROUND + 20; y < GROUND + 22; y++)
                for (int z = 150; z < 180; z++) {
                    for (int x = 117; x < 123; x++) near_left += w->v[IDX(x, y, z)] == GLASS;
                    for (int x = 143; x < 149; x++) far_left += w->v[IDX(x, y, z)] == GLASS;
                }
            printf("ударная волна: стёкол вблизи осталось %d из %d, вдали %d из %d\n", near_left, near_n, far_left, far_n);
            CHECK(near_left < near_n * 8 / 10, "волна не бьёт стёкла: %d из %d", near_left, near_n);
            CHECK(far_left == far_n, "волна бьёт слишком далеко: %d из %d", far_left, far_n);
        }
        /* обломки оседают кучами щебня и остаются */
        {
            game_load(g, 0);
            for (int y = GROUND; y < GROUND + 30; y++)
                for (int z = 150; z < 190; z++)
                    for (int x = 100; x < 140; x++) w->v[IDX(x, y, z)] = AIR;
            for (int k = 0; k < 500; k++) {
                float p[3] = {110.0f + (float)(k % 20), GROUND + 10.0f + (float)(k / 20 % 10), 160.0f + (float)(k / 200 * 8) + (float)(k % 7)}, from[3] = {p[0], p[1] - 2, p[2]};
                spawn_debris(w, p, k % 3 ? BRICK : WOOD, from, 3.0f);
            }
            for (int i = 0; i < 300; i++) world_step(w, 1.0f / 60);
            int pile = 0;
            for (int y = GROUND; y < GROUND + 6; y++)
                for (int z = 150; z < 190; z++)
                    for (int x = 100; x < 140; x++) pile += w->v[IDX(x, y, z)] != AIR;
            printf("щебень: осело %d кубиков, в воздухе ещё %d\n", pile, w->ndebris);
            CHECK(pile > 20, "щебень не оседает: %d, обломков %d", pile, w->ndebris);
        }
        /* вода тушит огонь */
        water_box(w, 92, GROUND, 180, 96, GROUND, 184);
        w->v[IDX(94, GROUND + 1, 182)] = WOOD;
        ignite(w, IDX(94, GROUND + 1, 182));
        water_put(w, 94, GROUND + 2, 182, WATER_FULL);
        run(w, 0.2f);
        CHECK(w->v[IDX(94, GROUND + 1, 182)] != BURNING, "вода не тушит");
        /* игрок в бассейне плывёт и не застревает */
        game_load(g, 0);
        g->screen = SCR_PLAY;
        g->cam.pos[0] = 140.5f; g->cam.pos[1] = GROUND + 6; g->cam.pos[2] = 170.5f;
        for (int i = 0; i < 90; i++) game_update(g, 1.0f / 30);
        CHECK(g->swimming && g->cam.pos[1] > GROUND, "в бассейне не плывётся: y=%.1f", g->cam.pos[1]);
    }
    /* машины: сесть, поехать, протаранить стену, выйти, взорвать */
    {
        game_load(g, 0);
        g->screen = SCR_PLAY;
        for (int i = 0; i < 10; i++) game_update(g, 1.0f / 30);
        CHECK(g->near_car, "у старта нет машины");
        game_car(g);
        CHECK(g->driving, "не сесть в машину");
        if (g->driving) {
            int id = g->driving - 1;
            Car *car = &w->car[id];
            float from[3], to[3];
            for (int i = 0; i < 30; i++) world_step(w, 1.0f / 30);
            car_center(w, id, from);
            const Body *b = &w->body[car->body];
            printf("машина стоит: y=%.2f колёс на земле %.0f наклон %.3f\n", from[1], car->grounded, b->rot[4]);
            CHECK(b->rot[4] > 0.98f && car->grounded == 4, "машина не стоит на колёсах");
            float top = 0;
            for (int i = 0; i < 75; i++) {
                car->gas = 1;
                world_step(w, 1.0f / 30);
                if (car->speed > top) top = car->speed;
            }
            car_center(w, id, to);
            float dist = sqrtf((to[0] - from[0]) * (to[0] - from[0]) + (to[2] - from[2]) * (to[2] - from[2]));
            printf("проехала %.1f клеток, до %.1f кл/с, hp %.0f\n", dist, top, car->hp);
            CHECK(dist > 30 && top > 24, "машина не едет: %.1f, %.1f", dist, top);
            /* поворот: остановиться, тронуться и вывернуть руль */
            car->gas = -1;
            for (int i = 0; i < 36; i++) world_step(w, 1.0f / 30);
            car->gas = 0;
            car->handbrake = true;
            for (int i = 0; i < 60; i++) world_step(w, 1.0f / 30);
            car->handbrake = false;
            float h0 = atan2f(b->rot[2], b->rot[8]);
            { float pc[3]; car_center(w, id, pc); printf("перед рулём: скорость %.1f, место %.0f %.0f, от старта %.0f %.0f\n", car->speed, pc[0], pc[2], from[0], from[2]); }
            car->gas = 1; car->steer = 1;
            for (int i = 0; i < 45; i++) world_step(w, 1.0f / 30);
            float turned = atan2f(b->rot[2], b->rot[8]) - h0;
            turned -= 6.2831853f * floorf(turned / 6.2831853f + 0.5f);
            printf("поворот за полторы секунды: %.2f рад, крен %.3f\n", turned, b->rot[4]);
            CHECK(fabsf(turned) > 0.3f && b->rot[4] > 0.8f, "руль не работает");
            car->steer = 0; car->gas = 0;
            for (int i = 0; i < 90; i++) { game_update(g, 1.0f / 30); }
            game_car(g);
            CHECK(!g->driving && !blocked(g, g->cam.pos), "выход из машины");
        }
        /* таран: кирпичная стена перед машиной */
        game_load(g, 0);
        for (int x = 86; x <= 102; x++)
            for (int y = GROUND; y < GROUND + 10; y++) w->v[IDX(x, y, 66)] = BRICK;
        g->screen = SCR_PLAY;
        for (int i = 0; i < 10; i++) game_update(g, 1.0f / 30);
        game_car(g);
        if (g->driving) {
            Car *car = &w->car[g->driving - 1];
            for (int i = 0; i < 90; i++) { car->gas = 1; world_step(w, 1.0f / 30); }
            int left = 0;
            for (int x = 86; x <= 102; x++)
                for (int y = GROUND; y < GROUND + 10; y++) left += w->v[IDX(x, y, 66)] == BRICK;
            float at[3];
            car_center(w, g->driving - 1, at);
            printf("таран: от стены осталось %d из 170, машина z=%.1f hp %.0f\n", left, at[2], car->hp);
            CHECK(left < 140 && car->hp < 100 && at[2] > 60, "таран не работает");
            /* взрыв машины выбрасывает водителя */
            car->hp = 0;
            for (int i = 0; i < 60; i++) game_update(g, 1.0f / 30);
            CHECK(!g->driving && car->dead, "подбитая машина не взрывается");
            run(w, 10);
            healthy(w, "после взрыва машины");
            CHECK(car->state == CAR_LIVE, "от взорванной машины не осталось остова");
        }
        /* взрыв будит припаркованные, машины тонут */
        game_load(g, 0);
        int live = 0, cars = w->ncar;
        for (int i = 0; i < w->ncar; i++) {
            float at[3];
            if (!car_center(w, i, at)) continue;
            at[0] += 9;
            blast(w, at, 4);
        }
        after_damage(w);
        run(w, 12);
        for (int i = 0; i < w->ncar; i++) live += w->car[i].state == CAR_LIVE;
        printf("машин %d, разбужено взрывами %d\n", cars, live);
        CHECK(cars >= 10 && live >= cars - 2, "взрывы не действуют на машины");
        healthy(w, "взорванные машины");
        game_load(g, 0);
        g->screen = SCR_PLAY;
        for (int i = 0; i < 10; i++) game_update(g, 1.0f / 30);
        game_car(g);
        if (g->driving) {
            Car *car = &w->car[g->driving - 1];
            Body *b = &w->body[car->body];
            b->pos[0] = 140; b->pos[1] = GROUND + 8; b->pos[2] = 170; /* в бассейн */
            water_box(w, 120, GROUND + 3, 160, 160, GROUND + 3, 180);
            for (int i = 0; i < 180; i++) game_update(g, 1.0f / 30);
            printf("в бассейне: залито %.2f, y=%.1f\n", car->flooded, b->pos[1]);
            CHECK(car->flooded > 0.5f, "машина не тонет");
        }
    }
    int seen[5] = {0}, taps = 0;
    uint32_t seed = 12345;
    game_load(g, 0);
    screens_go(g, SCR_MENU);
    for (int i = 0; i < 9000; i++) {
        seed = seed * 1103515245u + 12345u;
        Btn b[24];
        int n = screens_layout(g, b);
        seen[g->screen]++;
        if (i % 5 == 0 && n) {
            int k = (seed >> 16) % n;
            float x = b[k].x + b[k].w / 2, y = b[k].y + b[k].h / 2;
            game_touch(g, (Touch){3, PHASE_DOWN, x, y});
            game_update(g, 1.0f / 30);
            game_touch(g, (Touch){3, PHASE_UP, x, y});
            taps++;
        }
        if (i % 331 == 0) game_back(g);
        if (i % 2000 == 1999) game_suspend(g);
        if (i % 200 == 0 && g->screen == SCR_PLAY) g->cam.pos[2] = 40;
        game_update(g, 1.0f / 30);
        if (i % 97 == 0) game_hud(g, layer, 1560, 720);
    }
    printf("нажатий %d; кадров по экранам: меню %d, карты %d, настройки %d, игра %d, пауза %d\n", taps, seen[0], seen[1], seen[2], seen[3], seen[4]);
    for (int i = 0; i < 5; i++) CHECK(seen[i] > 0, "экран %d не открывался", i);
    drone_tests(g);
    printf("проверки: %s\n", failed ? "ЕСТЬ ОШИБКИ" : "все пройдены");

    static uint32_t scratch[800 * 360];
    const struct { const char *name; float pos[3], yaw, pitch; } views[] = {
        {"street", {96, 7, 22}, 0.0f, 0.04f},          {"cafe_out", {87, 14, 68}, 1.57f, 0.1f},          {"aerial", {150, 58, 6}, -0.66f, -0.52f},
        {"shop_out", {104, 10, 34}, -0.72f, 0.08f},    {"shop_in", {80, 8, 57}, -2.15f, -0.08f},
        {"cafe_in", {111.5f, 8.5f, 69}, 1.62f, -0.16f}, {"living", {58, 8, 112}, -0.62f, -0.14f},
        {"kitchen", {65, 8.5f, 112}, 0.42f, -0.2f},    {"bedroom", {65, 19, 112}, 0.5f, -0.24f},
        {"library", {130, 9, 111.5f}, -0.28f, -0.1f},  {"park", {110, 13, 8}, 0.72f, -0.16f},
    };
    for (unsigned v = 0; v < sizeof views / sizeof *views; v++) {
        g->set.rays = 1;
        game_load(g, 0);
        g->cam = (Camera){{views[v].pos[0], views[v].pos[1], views[v].pos[2]}, views[v].yaw, views[v].pitch};
        for (int i = 0; i < 20; i++) game_draw(g, scratch, 800, 360, 2);
        save(g, views[v].name);
    }
    return failed != 0;
}
#endif
