/* кадры и замеры видеочипового рендера на компьютере (Mesa) */
#include "core.h"
#include "gpu.h"
#include "game_internal.h"
void gpu_shot(const View *, const uint32_t *, int, int, int, int, int, int, uint8_t *);
void gpu_reset_history(void);
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec * 1e-9; }
static void write_ppm(const char *name, const uint8_t *px, int W, int H) {
    char path[128];
    snprintf(path, sizeof path, "/tmp/g_%s.ppm", name);
    FILE *f = fopen(path, "wb");
    fprintf(f, "P6 %d %d 255\n", W, H);
    for (int y = H - 1; y >= 0; y--)
        for (int x = 0; x < W; x++) fwrite(&px[(y * W + x) * 4], 1, 3, f);
    fclose(f);
}
static uint8_t big[1600 * 900 * 4];
static uint32_t layer[1600 * 900];
static void snap(Game *g, const char *name, int W, int H) {
    View v;
    memset(layer, 0, (size_t)W * H * 4);
    game_hud(g, layer, W, H);
    game_view(g, &v);
    gpu_reset_history();
    gpu_shot(&v, layer, W, H, W, H, v.blur ? 432 : 576, 16, big);
    write_ppm(name, big, W, H);
    printf("%s\n", name);
    fflush(stdout);
}
static void advance(Game *g, float sec) {
    for (int i = 0; i < (int)(sec * 30); i++) game_update(g, 1.0f / 30);
}
/* снимки всех экранов */
static int screens(void) {
    Game *g = game_new(0);
    int W = 1560, H = 720;
    advance(g, 2);
    snap(g, "s_menu", W, H);
    screens_go(g, SCR_MAPS);
    advance(g, 1.5f);
    snap(g, "s_maps", W, H);
    g->back_to = SCR_MENU;
    screens_go(g, SCR_SETTINGS);
    advance(g, 1.5f);
    snap(g, "s_settings", W, H);
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    advance(g, 1);
    snap(g, "s_play", W, H);
    screens_go(g, SCR_PAUSE);
    advance(g, 1);
    snap(g, "s_pause", W, H);
    game_load(g, 2);
    screens_go(g, SCR_PLAY);
    g->cam.pos[0] = 64; g->cam.pos[1] = 12; g->cam.pos[2] = 22;
    g->cam.pitch = 0.12f;
    advance(g, 7);
    for (int x = 40; x <= 88; x += 8) {
        float c[3] = {(float)x, 5, 50};
        blast(&g->world, c, 5);
    }
    after_damage(&g->world);
    g->nplaced = 1;
    g->placed[0][0] = 60; g->placed[0][1] = 6; g->placed[0][2] = 76;
    g->tool = DYNAMITE;
    advance(g, 1.3f);
    snap(g, "s_blast", W, H);
    g->won = true;
    g->time = 83;
    g->set.best[2] = 83;
    advance(g, 5);
    snap(g, "s_win", W, H);
    /* пятиэтажка: подрываем низ и смотрим, как заваливается */
    game_load(g, 3);
    screens_go(g, SCR_PLAY);
    g->cam = (Camera){{18, 20, 20}, 0.82f, -0.04f};
    g->time_in = 10;
    advance(g, 0.2f);
    g->time_in = 10;
    for (int x = 38; x <= 72; x += 6)
        for (int z = 52; z <= 76; z += 8) {
            float c[3] = {(float)x, 6, (float)z};
            blast(&g->world, c, 6);
        }
    after_damage(&g->world);
    advance(g, 1.1f);
    g->cam = (Camera){{18, 20, 20}, 0.82f, -0.04f};
    g->shake = 0;
    snap(g, "s_fall", W, H);
    advance(g, 1.4f);
    g->cam = (Camera){{18, 20, 20}, 0.82f, -0.04f};
    g->shake = 0;
    snap(g, "s_fall2", W, H);
    return 0;
}
static int gun(void) {
    Game *g = game_new(0);
    int W = 1560, H = 720;
    /* гранатомёт: в руках, залп и взрыв */
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->cam = (Camera){{96, 7, 30}, -0.5f, 0.06f};
    g->time_in = 10;
    g->tool = LAUNCHER;
    advance(g, 1);
    snap(g, "s_gun", W, H);
    game_use_tool(g);
    advance(g, 0.07f);
    snap(g, "s_shot", W, H);
    advance(g, 0.45f);
    snap(g, "s_boom", W, H);
    return 0;
}
static void dsticks(Game *g, float thr, float yaw, float pitch, float roll) {
    float m = g->h * 0.14f;
    g->moving = true; g->move_start[0] = g->move_start[1] = 300; g->move_now[0] = 300 + yaw * m; g->move_now[1] = 300 - thr * m;
    g->looking = true; g->look_start[0] = g->look_start[1] = 600; g->look_now[0] = 600 + roll * m; g->look_now[1] = 600 - pitch * m;
}
static void dfly(Game *g, float sec) { for (int i = 0; i < (int)(sec * 60); i++) { g->time_in = 10; game_update(g, 1.0f / 60); } }
static int drone(void) {
    Game *g = game_new(0);
    int W = 1560, H = 720;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    advance(g, 0.3f);
    snap(g, "s_foot", W, H);
    game_drone(g);
    dfly(g, 0.6f);
    snap(g, "s_d_ground", W, H);
    dsticks(g, 1, 0, 0, 0); dfly(g, 2.0f);
    dsticks(g, 0, 0, 0.5f, 0); dfly(g, 2.2f);
    dsticks(g, 0, 0, 0, 0); dfly(g, 1.0f);
    snap(g, "s_d_auto", W, H);
    game_drone_mode(g); game_drone_mode(g);
    dsticks(g, 0, 0, 0.4f, 0.8f); dfly(g, 0.5f);
    snap(g, "s_d_acro", W, H);
    game_drone_mode(g);
    dsticks(g, 0, 0, 0, 0); dfly(g, 2);
    g->world.drone.tilt = 1;
    dsticks(g, 1, 0, 0, 0); dfly(g, 1.5f);
    dsticks(g, 0, 0, 0.8f, 0); dfly(g, 1.2f);
    snap(g, "s_d_sight", W, H);
    game_drone_drop(g);
    dfly(g, 0.25f);
    snap(g, "s_d_drop", W, H);
    dfly(g, 1.2f);
    snap(g, "s_d_boom", W, H);
    g->world.drone.battery = 0.12f;
    dfly(g, 1.0f);
    snap(g, "s_d_low", W, H);
    /* FPV: широкий обзор, аналоговая картинка, кольца, помехи, переворот */
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    advance(g, 0.3f);
    game_drone(g);
    game_drone_mode(g); game_drone_mode(g);
    dsticks(g, 0.5f, 0, 0, 0); dfly(g, 2.0f);
    dsticks(g, 0, 0, 0, 0); dfly(g, 1.0f);
    snap(g, "s_f_fpv", W, H);
    game_race(g);
    {
        Body *b = &g->world.body[g->world.drone.body];
        float yaw = atan2f(g->ring_n[0][0], g->ring_n[0][2]), a = yaw + 3.14159265f, q[4] = {0, sinf(a * 0.5f), 0, cosf(a * 0.5f)};
        float p[3] = {g->ring[0][0] - g->ring_n[0][0] * 20, g->ring[0][1] - 1, g->ring[0][2] - g->ring_n[0][2] * 20};
        body_move(&g->world, g->world.drone.body, p, q);
        b->vel[0] = b->vel[1] = b->vel[2] = 0;
        g->world.drone.tilt = 2;
        dsticks(g, 0, 0, 0, 0);
        dfly(g, 0.4f);
    }
    dsticks(g, 0, 0, 0.3f, 0); dfly(g, 0.5f);
    snap(g, "s_f_race", W, H);
    g->noise_now = 0.55f; g->burst = 1;
    snap(g, "s_f_noise", W, H);
    g->burst = 0;
    g->noise_now = 0;
    game_race(g);
    {
        Body *b = &g->world.body[g->world.drone.body];
        game_drone_return(g);
        dfly(g, 0.2f);
        (void)b;
    }
    /* СЗО: панель инструментов и залп */
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->cam = (Camera){{96, GROUND + 5, 40}, 0.0f, 0.12f};
    g->time_in = 10;
    advance(g, 0.3f);
    g->tool = SALVO;
    snap(g, "s_z_hud", W, H);
    game_use_tool(g);
    advance(g, 0.9f);
    g->cam = (Camera){{96, GROUND + 5, 40}, 0.0f, 0.12f};
    g->shake = 0;
    snap(g, "s_z_fire", W, H);
    advance(g, 0.9f);
    g->cam = (Camera){{96, GROUND + 5, 40}, 0.0f, 0.12f};
    g->shake = 0;
    snap(g, "s_z_hit", W, H);
    /* шахед: тревога, подлёт и взрыв */
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->cam = (Camera){{96, GROUND + 5, 40}, 0.0f, 0.12f};
    g->time_in = 10;
    advance(g, 0.3f);
    g->tool = SHAHED;
    game_use_tool(g);
    advance(g, 0.4f);
    snap(g, "s_u_alert", W, H);
    {
        Uav *u = &g->world.uav[0];
        float tg[3];
        memcpy(tg, u->target, 12);
        for (int i = 0; i < 40 && g->uav_eta > 0.75f; i++) advance(g, 0.04f);
        float px = u->pos[0], py = u->pos[1], pz = u->pos[2], dx = u->dir[0], dz = u->dir[2];
        float cp[3] = {px - dz * 26 + dx * 8, py + 5, pz + dx * 26 + dz * 8};
        float vx = px - cp[0], vy = py - cp[1], vz = pz - cp[2], hd = sqrtf(vx * vx + vz * vz);
        g->cam = (Camera){{cp[0], cp[1], cp[2]}, atan2f(vx, vz), atan2f(vy, hd)};
        g->shake = 0;
        snap(g, "s_u_fly", W, H);
        for (int i = 0; i < 80 && u->on; i++) advance(g, 0.04f);
        advance(g, 0.35f);
        float bx = tg[0] - 38 * sinf(0.0f), bz = tg[2] - 38;
        g->cam = (Camera){{bx, tg[1] + 6, bz}, atan2f(tg[0] - bx, tg[2] - bz), -0.1f};
        g->shake = 0;
        snap(g, "s_u_boom", W, H);
    }
    /* солдаты: вблизи, и стрельба по шахеду; вид с борта; новые кварталы сверху */
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    {
        const Bot *b0 = &g->world.bot[0];
        g->cam = (Camera){{b0->pos[0] + 16, GROUND + 7, b0->pos[2] + 2}, -1.5708f, -0.08f};
        advance(g, 0.3f);
        g->cam = (Camera){{b0->pos[0] + 16, GROUND + 7, b0->pos[2] + 2}, -1.5708f, -0.08f};
        snap(g, "s_b_bot", W, H);
    }
    g->cam = (Camera){{96, GROUND + 5, 40}, 0.0f, 0.12f};
    g->tool = SHAHED;
    game_use_tool(g);
    for (int i = 0; i < 40 && g->uav_eta > 1.6f; i++) advance(g, 0.04f);
    snap(g, "s_u_view", W, H);
    g->uav_view = false;
    {
        int found = -1;
        for (int i = 0; i < 70 && g->world.uav[0].on && found < 0; i++) {
            advance(g, 0.04f);
            for (int k = 0; k < MAX_BOTS; k++)
                if (g->world.bot[k].on && g->world.bot[k].target >= 0 && g->world.bot[k].burst > 0) found = k;
        }
        printf("стреляет солдат %d\n", found);
        if (found >= 0) {
            const Bot *b1 = &g->world.bot[found];
            float fx = sinf(b1->yaw), fz = cosf(b1->yaw);
            float cp[3] = {b1->pos[0] - fx * 14 + fz * 10, GROUND + 8, b1->pos[2] - fz * 14 - fx * 10};
            float vx = b1->pos[0] + fx * 6 - cp[0], vz = b1->pos[2] + fz * 6 - cp[2];
            g->cam = (Camera){{cp[0], cp[1], cp[2]}, atan2f(vx, vz), -0.12f};
            g->shake = 0;
            snap(g, "s_b_fire", W, H);
        }
    }
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    g->cam = (Camera){{330, 62, 150}, 1.25f, -0.42f};
    advance(g, 0.3f);
    g->cam = (Camera){{330, 62, 150}, 1.25f, -0.42f};
    snap(g, "s_c_east", W, H);
    g->cam = (Camera){{230, 60, 280}, 0.35f, -0.4f};
    snap(g, "s_c_west", W, H);
    return 0;
}
static int city(void) {
    Game *g = game_new(0);
    int W = 1200, H = 600;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    /* дальше и дальше на восток и юг: каждый сдвиг строит новые кварталы */
    const float route[6][2] = {{430, 190}, {430, 190}, {430, 190}, {430, 300}, {430, 300}, {430, 300}};
    for (int i = 0; i < 6; i++) {
        g->cam.pos[0] = route[i][0]; g->cam.pos[1] = GROUND + 5; g->cam.pos[2] = route[i][1];
        advance(g, 0.2f);
        printf("окно (%d,%d)\n", g->world.ox, g->world.oz);
        if (i == 2 || i == 5) {
            g->cam = (Camera){{g->cam.pos[0] - 30, 55, g->cam.pos[2] - 60}, 0.45f, -0.4f};
            snap(g, i == 2 ? "s_x_a" : "s_x_b", W, H);
            g->cam = (Camera){{g->cam.pos[0] + 20, 40, g->cam.pos[2] + 120}, 3.5f, -0.25f};
            snap(g, i == 2 ? "s_x_c" : "s_x_d", W, H);
        }
    }
    return 0;
}
/* край окна: дымка на границе города, четыре стороны света из центра окна */
static int fogview(void) {
    Game *g = game_new(0);
    int W = 1200, H = 520;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    advance(g, 4.0f);
    printf("окно (%d,%d) туман %.0f %.0f %.0f %.0f\n", g->world.ox, g->world.oz, g->world.fog[0], g->world.fog[1], g->world.fog[2], g->world.fog[3]);
    for (int k = 0; k < 4; k++) {
        g->cam = (Camera){{200, 62, 192}, k * 1.5708f, -0.10f};
        char name[16];
        snprintf(name, sizeof name, "s_f_%d", k);
        snap(g, name, W, H);
    }
    return 0;
}
/* вид от третьего лица: фигурка на улице, в ходьбе и в прыжке */
static int tpsview(void) {
    Game *g = game_new(0);
    int W = 1200, H = 520;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    advance(g, 2.0f);
    g->tps = true;
    advance(g, 3.0f);
    printf("окно (%d,%d) поз %.1f %.1f %.1f дистанция %.1f\n", g->world.ox, g->world.oz, g->cam.pos[0], g->cam.pos[1], g->cam.pos[2], g->tp_dist);
    for (int k = 0; k < 4; k++) {
        g->cam.yaw = k * 1.5708f + 0.4f;
        g->cam.pitch = -0.22f;
        g->walk_phase = k * 1.3f; g->walk_amp = k == 0 ? 0 : 0.9f;
        advance(g, 0.6f);
        char name[16];
        snprintf(name, sizeof name, "s_t_%d", k);
        snap(g, name, W, H);
    }
    return 0;
}
/* все виды машин в ряд и сами солдаты в разных позах */
static int vehview(void) {
    Game *g = game_new(0);
    int W = 1400, H = 560;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    World *w = &g->world;
    bots_clear(w);
    for (int z = 4; z < 80; z++)
        for (int x = 8; x < 220; x++) {
            for (int y = GROUND; y < GROUND + 24; y++) w->v[IDX(x, y, z)] = AIR;
            w->v[IDX(x, GROUND - 1, z)] = ASPHALT;
        }
    for (int t = 0; t < VT_COUNT; t++) {
        int i = car_register_type(w, 14 + (t % 8) * 18, 6 + (t / 8) * 24, VTYPES[t].paint, 1, t);
        if (i >= 0) car_place(w, i);
    }
    w->dirty = true;
    g->time_in = 10;
    for (int k = 0; k < 2; k++) {
        g->cam = (Camera){{14 + (k ? 2.0f : 3.5f) * 18, GROUND + (k ? 8.0f : 14.0f), k ? 56 : 68}, 3.1416f, k ? -0.2f : -0.28f};
        advance(g, 0.4f);
        char name[16];
        snprintf(name, sizeof name, "s_v_%d", k);
        snap(g, name, W, H);
    }
    g->veh_open = true;
    advance(g, 0.2f);
    snap(g, "s_v_menu", W, H);
    /* солдаты: ряд из поз перед камерой */
    return 0;
}
/* скоростная трасса: вид с обочины и сверху, машины в потоке */
static int hwyview(void) {
    Game *g = game_new(0);
    int W = 1200, H = 560;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    advance(g, 0.5f);
    game_travel(g);
    advance(g, 4.0f);
    for (int k = 0; k < 3; k++) {
        g->cam.yaw = k == 0 ? 1.5708f : k == 1 ? 1.5708f + 0.9f : 0.0f;
        g->cam.pitch = k == 2 ? -0.25f : -0.08f;
        if (k == 2) { g->cam.pos[1] = GROUND + 70; g->cam.pitch = -1.45f; g->cam.pos[2] += 38; g->cam.yaw = 1.5708f; }
        advance(g, 0.6f);
        char name[16];
        snprintf(name, sizeof name, "s_h_%d", k);
        snap(g, name, W, H);
    }
    printf("машин %d, окно (%d,%d), поз %.1f %.1f %.1f\n", traffic_count(&g->world), g->world.ox, g->world.oz, g->cam.pos[0], g->cam.pos[1], g->cam.pos[2]);
    return 0;
}
/* самокат и скутер глазами водителя */
static int scootview(void) {
    Game *g = game_new(0);
    int W = 1200, H = 560;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    for (int k = 0; k < 2; k++) {
        if (g->driving) game_car(g);
        g->cam = (Camera){{96 + 30 * k, GROUND + 5, 60}, 0.0f, 0.0f};
        advance(g, 0.5f);
        game_spawn_vehicle(g, k ? VT_MOPED : VT_SCOOTER);
        advance(g, 1.0f);
        g->moving = true; g->move_start[0] = g->move_now[0] = 300; g->move_start[1] = 300; g->move_now[1] = 300 - g->h * 0.14f;
        advance(g, 1.2f);
        char name[16];
        snprintf(name, sizeof name, "s_sc_%d", k);
        snap(g, name, W, H);
        g->moving = false;
    }
    return 0;
}
/* улицы нового города и старого: ширина дорог и движение */
static int roadview(void) {
    Game *g = game_new(0);
    int W = 1200, H = 560;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    advance(g, 0.5f);
    /* новый квартал: перекрёсток в ряду кусков 5, столбце -3 */
    game_teleport(g, -3 * CH + 40, 5 * CH + 11, 1.5708f);
    advance(g, 8.0f);
    for (int k = 0; k < 2; k++) {
        g->cam.pos[1] = k ? GROUND + 40 : GROUND + EYE + 0.3f;
        g->cam.pitch = k ? -1.2f : -0.05f;
        g->cam.yaw = 1.5708f;
        advance(g, 0.5f);
        char name[16];
        snprintf(name, sizeof name, "s_r_%d", k);
        snap(g, name, W, H);
    }
    printf("машин %d\n", traffic_count(&g->world));
    /* старый городок */
    game_teleport(g, 96, 100, 0.0f);
    advance(g, 1.0f);
    g->cam.pos[1] = GROUND + 40; g->cam.pitch = -1.2f;
    advance(g, 0.5f);
    snap(g, "s_r_2", W, H);
    return 0;
}
/* сколько стоит сдвиг окна: кадры на маленьком разрешении, чтобы видеть только загрузку мира */
#include <time.h>
static double ms_now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000.0 + t.tv_nsec / 1e6; }
static int shifttime(void) {
    Game *g = game_new(0);
    int W = 160, H = 90;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    advance(g, 1.0f);
    double worst_u = 0, worst_r = 0, sum_r = 0;
    int shifts = 0, frames = 0;
    for (int i = 0; i < 160; i++) {
        int ox = g->world.ox, oz = g->world.oz;
        g->cam.pos[0] += 7; g->cam.pos[1] = GROUND + 6;
        double t0 = ms_now();
        game_update(g, 1.0f / 30);
        double t1 = ms_now();
        View v;
        memset(layer, 0, (size_t)W * H * 4);
        game_view(g, &v);
        gpu_shot(&v, layer, W, H, W, H, 90, 16, big);
        double t2 = ms_now();
        bool shifted = ox != g->world.ox || oz != g->world.oz;
        if (shifted) {
            shifts++;
            printf("сдвиг: обновление %.1f мс, кадр %.1f мс\n", t1 - t0, t2 - t1);
        } else if (i > 3) { sum_r += t2 - t1; frames++; }
        if (t1 - t0 > worst_u) worst_u = t1 - t0;
        if (t2 - t1 > worst_r) worst_r = t2 - t1;
    }
    printf("сдвигов %d, обычный кадр %.1f мс, худшее обновление %.1f мс, худший кадр %.1f мс\n", shifts, frames ? sum_r / frames : 0, worst_u, worst_r);
    return 0;
}
/* текстура по кругу: после сдвигов картинка такая же, как при полной перезаписи мира */
static double pixdiff(const uint32_t *a, const uint32_t *b, int n) {
    double s = 0;
    for (int i = 0; i < n; i++)
        for (int k = 0; k < 3; k++) s += abs((int)((a[i] >> (8 * k)) & 255) - (int)((b[i] >> (8 * k)) & 255));
    return s / n / 3;
}
static int wrapcheck(void) {
    Game *g = game_new(0);
    int W = 480, H = 270, fails = 0;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->w = W; g->h = H;
    g->time_in = 10;
    static uint32_t A1[480 * 270], A2[480 * 270], B[480 * 270];
    const float route[8][2] = {{140, 150}, {300, 150}, {420, 150}, {420, 280}, {420, 330}, {300, 330}, {150, 330}, {150, 150}};
    for (int i = 0; i < 8; i++) {
        g->cam.pos[0] = route[i][0]; g->cam.pos[1] = GROUND + 6; g->cam.pos[2] = route[i][1];
        advance(g, 0.3f);
        for (int k = 0; k < 2; k++) {
            g->cam = (Camera){{g->cam.pos[0], 52, g->cam.pos[2]}, k * 3.1f + 0.5f, -0.3f};
            View v;
            game_view(g, &v);
            v.cam = g->cam; v.figure = false;
            memset(layer, 0, (size_t)W * H * 4);
            gpu_reset_history();
            gpu_shot(&v, layer, W, H, W, H, 270, 16, A1);
            gpu_reset_history();
            gpu_shot(&v, layer, W, H, W, H, 270, 16, A2);
            gpu_force_upload();
            gpu_reset_history();
            gpu_shot(&v, layer, W, H, W, H, 270, 16, B);
            double noise = pixdiff(A1, A2, W * H), real = pixdiff(A1, B, W * H);
            printf("окно (%d,%d) вид %d: шум %.2f, отличие от полной записи %.2f\n", g->world.ox, g->world.oz, k, noise, real);
            if (real > noise * 1.6 + 0.5) { fails++; char nm[16]; snprintf(nm, sizeof nm, "s_w_%d_%d", i, k); write_ppm(nm, A1, W, H); }
        }
        g->cam.pos[1] = GROUND + 6;
    }
    printf("проверка текстуры по кругу: %s\n", fails ? "ЕСТЬ РАЗЛИЧИЯ" : "картинки совпадают");
    return fails != 0;
}
static int drive(void) {
    Game *g = game_new(0);
    int W = 1560, H = 720;
    game_load(g, 0);
    screens_go(g, SCR_PLAY);
    g->time_in = 10;
    advance(g, 0.3f);
    snap(g, "s_near", W, H);
    game_car(g);
    Car *c = &g->world.car[g->driving - 1];
    Btn b[24];
    int n = screens_layout(g, b);
    for (int k = 0; k < n; k++) printf("кнопка %d: %.0f %.0f %.0fx%.0f\n", k, b[k].x, b[k].y, b[k].w, b[k].h);
    advance(g, 0.5f);
    for (int i = 0; i < 30; i++) { c->gas = 1; world_step(&g->world, 1.0f / 30); }
    g->time_in = 10;
    advance(g, 0.1f);
    snap(g, "s_drive", W, H);
    return 0;
}
/* картинки карт для меню */
static int thumbs(void) {
    Game *g = game_new(0);
    const struct { float p[3], yaw, pitch; } view[4] = {
        {{52, 80, 2}, 0.76f, -0.56f}, {{30, 24, 26}, 0.73f, 0.14f}, {{22, 26, 18}, 0.82f, -0.1f}, {{20, 30, 8}, 0.74f, -0.06f}};
    FILE *f = fopen("thumbs.h", "w");
    fprintf(f, "#define THUMB_W 320\n#define THUMB_H 180\nstatic const uint16_t THUMBS[4][320 * 180] = {\n");
    for (int l = 0; l < 4; l++) {
        game_load(g, l);
        View v;
        game_view(g, &v);
        v.cam = (Camera){{view[l].p[0], view[l].p[1], view[l].p[2]}, view[l].yaw, view[l].pitch};
        v.blur = false;
        memset(layer, 0, 640 * 360 * 4);
        gpu_reset_history();
        gpu_shot(&v, layer, 640, 360, 640, 360, 360, 24, big);
        char name[32];
        snprintf(name, sizeof name, "thumb%d", l);
        write_ppm(name, big, 640, 360);
        fprintf(f, "{");
        for (int y = 0; y < 180; y++)
            for (int x = 0; x < 320; x++) {
                int c[3] = {0, 0, 0};
                for (int j = 0; j < 2; j++)
                    for (int i = 0; i < 2; i++)
                        for (int k = 0; k < 3; k++) c[k] += big[(((359 - (y * 2 + j)) * 640 + x * 2 + i)) * 4 + k];
                fprintf(f, "%d,", (c[0] / 32) << 11 | (c[1] / 16) << 5 | (c[2] / 32));
            }
        fprintf(f, "},\n");
    }
    fprintf(f, "};\n");
    fclose(f);
    return 0;
}
int main(int argc, char **argv) {
    int bad = gpu_init();
    if (bad) { printf("gpu_init: %d\n", bad); return 1; }
    if (argc > 1 && !__builtin_strcmp(argv[1], "screens")) return screens();
    if (argc > 1 && !__builtin_strcmp(argv[1], "gun")) return gun();
    if (argc > 1 && !__builtin_strcmp(argv[1], "drive")) return drive();
    if (argc > 1 && !__builtin_strcmp(argv[1], "city")) return city();
    if (argc > 1 && !__builtin_strcmp(argv[1], "fog")) return fogview();
    if (argc > 1 && !__builtin_strcmp(argv[1], "tps")) return tpsview();
    if (argc > 1 && !__builtin_strcmp(argv[1], "veh")) return vehview();
    if (argc > 1 && !__builtin_strcmp(argv[1], "hwy")) return hwyview();
    if (argc > 1 && !__builtin_strcmp(argv[1], "roads")) return roadview();
    if (argc > 1 && !__builtin_strcmp(argv[1], "scoot")) return scootview();
    if (argc > 1 && !__builtin_strcmp(argv[1], "wrapcheck")) return wrapcheck();
    if (argc > 1 && !__builtin_strcmp(argv[1], "shifttime")) return shifttime();
    if (argc > 1 && !__builtin_strcmp(argv[1], "drone")) return drone();
    if (argc > 1 && !__builtin_strcmp(argv[1], "thumbs")) return thumbs();
    World *w = calloc(1, sizeof *w);
    world_reset(w);
    build_town(w);
    prune(w);
    seal(w);
    const struct { const char *name; float p[3], yaw, pitch; } shots[] = {
        {"street", {96, 7, 22}, 0.0f, 0.04f},       {"aerial", {150, 58, 6}, -0.66f, -0.52f},
        {"cafe_out", {87, 14, 68}, 1.57f, 0.1f},    {"shop_out", {104, 10, 34}, -0.72f, 0.08f},
        {"shop_in", {80, 8, 57}, -2.15f, -0.08f},   {"cafe_in", {111.5f, 8.5f, 69}, 1.62f, -0.16f},
        {"living", {58, 8, 112}, -0.62f, -0.14f},   {"library", {130, 9, 111.5f}, -0.28f, -0.1f},
        {"park", {110, 13, 8}, 0.72f, -0.16f},      {"kitchen", {65, 8.5f, 112}, 0.42f, -0.2f},
        {"bedroom", {65, 19, 112}, 0.5f, -0.24f},   {"boom", {104, 10, 34}, -0.72f, 0.08f},
        {"fall", {104, 14, 94}, -0.95f, -0.02f},     {"rubble", {100, 18, 96}, -0.95f, -0.18f},
        {"big", {30, 96, -14}, 0.72f, -0.56f},       {"gas", {284, 16, 66}, -2.4f, -0.2f},
        {"school", {276, 30, 112}, 0.9f, -0.22f},    {"fire", {290, 20, 76}, 2.25f, -0.08f},
        {"flats", {278, 34, 92}, -0.84f, -0.28f},    {"build", {180, 34, 148}, 1.07f, -0.12f},
        {"factory", {98, 36, 204}, -0.8f, -0.3f},    {"cinema", {150, 16, 208}, -0.1f, 0.0f},
        {"class", {322, 9, 120}, 1.25f, -0.14f},     {"flat", {216, 8, 144}, -2.5f, -0.12f},
        {"dam", {92, 30, 138}, -0.93f, -0.32f},      {"tower", {62, 20, 62}, -2.3f, 0.06f},
        {"pool", {116, 17, 146}, 0.8f, -0.42f},      {"under", {123, 3.6f, 164}, 0.85f, 0.08f},
        {"car", {97, 13, 57}, -3.0f, -0.3f},         {"hydrant", {104, 15, 26}, -0.82f, -0.24f},
        {"crash", {101, 26, 52}, -0.2f, -0.72f},       {"wreck", {99, 20, 62}, -2.93f, -0.45f},
        {"flood", {76, 26, 224}, -2.45f, -0.38f},
    };
    int W = 960, H = 432, frames = 24;
    static uint8_t px[1600 * 900 * 4];
    static uint32_t hud[1600 * 900];
    for (int i = 0; i < (int)(sizeof shots / sizeof *shots); i++) {
        if (argc > 1) {
            bool found = false;
            for (int a = 1; a < argc; a++) found |= !__builtin_strcmp(argv[a], shots[i].name);
            if (!found) continue;
        }
        View v = {w, {{shots[i].p[0], shots[i].p[1], shots[i].p[2]}, shots[i].yaw, shots[i].pitch}, true, 0, {{0}}};
        gpu_reset_history();
        if (i == 0) game_hud(game_new(0), hud, W, H); else __builtin_memset(hud, 0, sizeof hud);
        if (!__builtin_strcmp(shots[i].name, "boom")) {
            float at[3] = {83.5f, 8, 46};
            blast(w, at, 8);
            after_damage(w);
            for (int k = 0; k < 9; k++) world_step(w, 1.0f / 60);
        }
        if (!__builtin_strcmp(shots[i].name, "fall")) {
            for (int x = 46; x <= 78; x += 6)
                for (int z = 110; z <= 138; z += 9) { float c[3] = {x, 5, z}; if (x > 52) blast(w, c, 6); }
            after_damage(w);
            for (int k = 0; k < 40; k++) world_step(w, 1.0f / 60);
        }
        if (!__builtin_strcmp(shots[i].name, "rubble")) {
            for (int k = 0; k < 60 * 7; k++) world_step(w, 1.0f / 60);
        }
        if (!__builtin_strcmp(shots[i].name, "hydrant")) {
            float at[3] = {88.5f, 3.5f, 44.5f};
            blast(w, at, 2.5f);
            after_damage(w);
            for (int k = 0; k < 60 * 3; k++) world_step(w, 1.0f / 60);
        }
        if (!__builtin_strcmp(shots[i].name, "flood")) {
            for (int x = 30; x <= 50; x += 4) { float c[3] = {x, 5, 190}; blast(w, c, 4.5f); }
            after_damage(w);
            for (int k = 0; k < 60 * 6; k++) world_step(w, 1.0f / 60);
        }
        int mine = 0;
        for (int k = 0; k < w->ncar; k++)
            if (w->car[k].x == 90 && w->car[k].z == 27) mine = k;
        if (!__builtin_strcmp(shots[i].name, "crash") && car_wake(w, mine)) {
            for (int x = 86; x <= 102; x++)
                for (int y = 2; y < 12; y++) w->v[IDX(x, y, 66)] = BRICK;
            w->car[mine].driven = true;
            for (int k = 0; k < 112; k++) { w->car[mine].gas = 1; world_step(w, 1.0f / 60); }
            float at[3]; car_center(w, mine, at); printf("car %.1f %.1f %.1f hp %.0f\n", at[0], at[1], at[2], w->car[mine].hp);
        }
        if (!__builtin_strcmp(shots[i].name, "wreck") && car_wake(w, mine)) {
            w->car[mine].hp = 0;
            for (int k = 0; k < 75; k++) world_step(w, 1.0f / 60);
        }
        v.under = water_at(w, v.cam.pos);
        double a = now();
        gpu_shot(&v, hud, W, H, W, H, H, frames, px);
        printf("%s: %.0f мс на кадр\n", shots[i].name, (now() - a) * 1000 / frames);
        char path[128];
        snprintf(path, sizeof path, "/tmp/g_%s.ppm", shots[i].name);
        FILE *f = fopen(path, "wb");
        fprintf(f, "P6 %d %d 255\n", W, H);
        for (int y = H - 1; y >= 0; y--)
            for (int x = 0; x < W; x++) fwrite(&px[(y * W + x) * 4], 1, 3, f);
        fclose(f);
        fflush(stdout);
    }
    return 0;
}
