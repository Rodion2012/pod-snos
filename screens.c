/* Меню, выбор карты, настройки, пауза, победа и кнопки во время игры. */
#include "game_internal.h"
#include "audio.h"
#include "ui.h"
#include "thumbs.h"
#include "gun.h"

#define VERSION "0.15"
#define ACCENT 0xFFB22E
#define ACCENT2 0xFF7A1A
#define INK 0x0E1116
#define PANEL 0x141A22
#define SOFT 0xB8C2D0
#define RED 0xE8432F

enum {
    B_NONE, B_USE /* = 1, на это опирается game_update */, B_JUMP, B_SLOW, B_PAUSE, B_DETONATE, B_HAMMER, B_GRENADE, B_DYNAMITE, B_LAUNCHER, B_SALVO, B_SHAHED, B_UAVCAM, B_CAR,
    B_DRONE, B_DMODE, B_DROP, B_RTH, B_GIMBAL, B_RATES, B_RACE, B_FLIP, B_VIEW,
    B_PLAY, B_MAPS, B_SETTINGS, B_RESUME, B_RESTART, B_TO_MENU, B_NEXT, B_BACK,
    B_CARD = 40, B_SET = 64 /* + строка * 8 + вариант */
};

static const char *const ROWS[5] = {"Звук", "Музыка", "Графика", "Лучи", "Камера"};
static const char *const OPTIONS[5][3] = {
    {"Выкл", "Вкл", 0}, {"Выкл", "Вкл", 0}, {"Авто", "Быстро", "Красиво"}, {"Выкл", "Вкл", 0}, {"Плавно", "Обычно", "Резко"}};

void screens_go(Game *g, int screen) {
    g->screen = screen;
    g->screen_time = 0;
    g->nheld = 0;
    g->moving = g->looking = false;
}

static bool win_panel(const Game *g) { return g->screen == SCR_PLAY && g->won && g->win_time > 3.5f; /* сначала даём досмотреть обвал */ }

static int add(Btn *out, int n, int id, float x, float y, float w, float h) {
    out[n] = (Btn){id, x, y, w, h};
    return n + 1;
}
static int circle_button(Btn *out, int n, int id, float cx, float cy, float r) { return add(out, n, id, cx - r, cy - r, r * 2, r * 2); }

/* раскладка: одна и та же для рисования и для касаний; u — сотая часть высоты */
int screens_layout(const Game *g, Btn out[24]) {
    float W = (float)g->w, u = g->h / 100.0f;
    int n = 0;
    switch (g->screen) {
    case SCR_MENU:
        n = add(out, n, B_PLAY, 9 * u, 47 * u, 62 * u, 13.5f * u);
        n = add(out, n, B_MAPS, 9 * u, 63 * u, 62 * u, 11 * u);
        n = add(out, n, B_SETTINGS, 9 * u, 77 * u, 62 * u, 11 * u);
        break;
    case SCR_MAPS: {
        n = add(out, n, B_BACK, 5 * u, 5 * u, 24 * u, 11 * u);
        float gap = 2.5f * u, cw = (W - 10 * u - gap * 3) / LEVELS;
        for (int i = 0; i < LEVELS; i++) n = add(out, n, B_CARD + i, 5 * u + i * (cw + gap), 24 * u, cw, 66 * u);
        break;
    }
    case SCR_SETTINGS: {
        float pw = 138 * u < W - 6 * u ? 138 * u : W - 6 * u, px = (W - pw) / 2;
        n = add(out, n, B_BACK, px, 4 * u, 24 * u, 11 * u);
        for (int row = 0; row < 5; row++) {
            int count = OPTIONS[row][2] ? 3 : 2;
            float x0 = px + pw * 0.34f, sw = (pw * 0.64f) / count;
            for (int k = 0; k < count; k++) n = add(out, n, B_SET + row * 8 + k, x0 + k * sw, (21.5f + row * 14.5f) * u, sw, 10 * u);
        }
        break;
    }
    case SCR_PAUSE: {
        float x = W / 2 - 34 * u;
        n = add(out, n, B_RESUME, x, 26 * u, 68 * u, 12.5f * u);
        n = add(out, n, B_RESTART, x, 41 * u, 68 * u, 10.5f * u);
        n = add(out, n, B_SETTINGS, x, 53.5f * u, 68 * u, 10.5f * u);
        n = add(out, n, B_SLOW, x, 66 * u, 68 * u, 10.5f * u);
        n = add(out, n, B_TO_MENU, x, 78.5f * u, 68 * u, 10.5f * u);
        break;
    }
    case SCR_PLAY:
        if (win_panel(g)) {
            n = add(out, n, B_NEXT, W / 2 - 34 * u, 55 * u, 68 * u, 13 * u);
            n = add(out, n, B_RESTART, W / 2 - 34 * u, 71 * u, 32.5f * u, 11 * u);
            n = add(out, n, B_TO_MENU, W / 2 + 1.5f * u, 71 * u, 32.5f * u, 11 * u);
            break;
        }
        if (g->uav_view) { /* вид с борта шахеда: только пауза, замедление и возврат к себе */
            n = circle_button(out, n, B_UAVCAM, W - 26 * u, 10 * u, 6.5f * u);
            n = circle_button(out, n, B_PAUSE, W - 10 * u, 10 * u, 6.5f * u);
            break;
        }
        if (g->piloting) {
            n = circle_button(out, n, B_DRONE, W - 26 * u, 10 * u, 6.5f * u);
            n = circle_button(out, n, B_DMODE, W - 42 * u, 10 * u, 6.5f * u);
            n = circle_button(out, n, B_PAUSE, W - 10 * u, 10 * u, 6.5f * u);
            n = circle_button(out, n, B_RTH, W - 13 * u, 29 * u, 7.2f * u);
            n = circle_button(out, n, B_GIMBAL, W - 29 * u, 29 * u, 6.5f * u);
            n = circle_button(out, n, B_DROP, W - 13 * u, 52 * u, 9.5f * u);
            n = circle_button(out, n, B_RATES, W - 45 * u, 29 * u, 6.5f * u);
            n = circle_button(out, n, B_RACE, W - 61 * u, 29 * u, 6.5f * u);
            if (drone_upside_down(&g->world)) n = circle_button(out, n, B_FLIP, W - 29 * u, 52 * u, 8.5f * u);
            break;
        }
        if (g->driving) {
            n = circle_button(out, n, B_CAR, W - 20 * u, 62 * u, 10.5f * u);
            n = circle_button(out, n, B_JUMP, W - 22 * u, 85 * u, 11 * u);
            n = circle_button(out, n, B_PAUSE, W - 10 * u, 10 * u, 6.5f * u);
            break;
        }
        n = circle_button(out, n, B_USE, W - 20 * u, 73 * u, 12.5f * u);
        n = circle_button(out, n, B_JUMP, W - 46 * u, 85 * u, 9 * u);
        if (g->near_car) n = circle_button(out, n, B_CAR, W - 43 * u, 66 * u, 9 * u);
        n = circle_button(out, n, B_PAUSE, W - 10 * u, 10 * u, 6.5f * u);
        n = circle_button(out, n, B_DRONE, W - 26 * u, 10 * u, 6.5f * u);
        n = circle_button(out, n, B_VIEW, W - 42 * u, 10 * u, 6.5f * u);
        if (g->uav_eta > 0) n = circle_button(out, n, B_UAVCAM, W - 58 * u, 10 * u, 6.5f * u);
        /* оружие по краям: три слева, три справа; пальцы лежат на краях, середина экрана свободна */
        for (int k = 0; k < TOOLS; k++) {
            bool left = k < 3;
            n = add(out, n, B_HAMMER + k, left ? 2 * u : W - 14.5f * u, (left ? 33 : 21) * u + (k % 3) * 14.2f * u, 12.5f * u, 13 * u);
        }
        if (g->nplaced) n = circle_button(out, n, B_DETONATE, W - 63 * u, 82 * u, 8.5f * u);
        break;
    }
    return n;
}

static bool hit(const Btn *b, float x, float y, float pad) {
    return x >= b->x - pad && y >= b->y - pad && x <= b->x + b->w + pad && y <= b->y + b->h + pad;
}
static bool is_held(const Game *g, int b) {
    for (int i = 0; i < g->nheld; i++)
        if (g->held[i].b == b) return true;
    return false;
}

static void start_level(Game *g, int level) {
    g->set.level = level;
    game_save(g);
    game_load(g, level);
    screens_go(g, SCR_PLAY);
}
static void to_menu(Game *g) {
    game_load(g, 0); /* на заднем плане снова целый городок */
    screens_go(g, SCR_MENU);
}

static void setting(Game *g, int row, int k) {
    int *slot[5] = {&g->set.sound, &g->set.music, &g->set.quality, &g->set.rays, &g->set.sense};
    *slot[row] = k;
    audio_options(g->set.sound, g->set.music);
    game_save(g);
}

/* кнопки меню срабатывают, когда палец отпустили на них же */
static void activate(Game *g, int b) {
    if (b >= B_SET) {
        setting(g, (b - B_SET) / 8, (b - B_SET) % 8);
        audio_play(S_CLICK, 1, 0, 0, 0);
        return;
    }
    audio_play(b == B_PLAY || b == B_RESUME || b == B_NEXT || (b >= B_CARD && b < B_SET) ? S_CONFIRM : S_CLICK, 1, 0, 0, 0);
    if (b >= B_CARD) { start_level(g, b - B_CARD); return; }
    switch (b) {
    case B_PLAY: start_level(g, g->set.level); break;
    case B_MAPS: screens_go(g, SCR_MAPS); break;
    case B_SETTINGS:
        g->back_to = g->screen;
        screens_go(g, SCR_SETTINGS);
        break;
    case B_RESUME: screens_go(g, SCR_PLAY); break;
    case B_SLOW: game_toggle_slow(g); break;
    case B_RESTART: start_level(g, g->level); break;
    case B_TO_MENU: to_menu(g); break;
    case B_NEXT: start_level(g, (g->level + 1) % LEVELS); break;
    case B_BACK: game_back(g); break;
    }
}

void game_back(Game *g) {
    switch (g->screen) {
    case SCR_PLAY: screens_go(g, SCR_PAUSE); break;
    case SCR_PAUSE: screens_go(g, SCR_PLAY); break;
    case SCR_MAPS: screens_go(g, SCR_MENU); break;
    case SCR_SETTINGS: screens_go(g, g->back_to); break;
    }
}
void game_suspend(Game *g) {
    if (g->screen == SCR_PLAY && !g->won) screens_go(g, SCR_PAUSE);
}

static void press(Game *g, int b) {
    switch (b) {
    case B_USE: game_use_tool(g); break;
    case B_JUMP: game_jump(g); break;
    case B_SLOW: game_toggle_slow(g); break;
    case B_PAUSE:
        audio_play(S_CLICK, 1, 0, 0, 0);
        screens_go(g, SCR_PAUSE);
        break;
    case B_DETONATE: game_detonate(g); break;
    case B_CAR: game_car(g); break;
    case B_DRONE: game_drone(g); break;
    case B_DMODE: game_drone_mode(g); break;
    case B_GIMBAL: game_drone_tilt(g); break;
    case B_RTH: game_drone_return(g); break;
    case B_DROP: game_drone_drop(g); break;
    case B_RATES: game_drone_rates(g); break;
    case B_UAVCAM: game_uav_view(g); break;
    case B_RACE: game_race(g); break;
    case B_FLIP: game_drone_flip(g); break;
    case B_VIEW: game_view_toggle(g); break;
    case B_HAMMER: case B_GRENADE: case B_DYNAMITE: case B_LAUNCHER: case B_SALVO: case B_SHAHED:
        g->tool = b - B_HAMMER;
        audio_play(S_CLICK, 0.8f, 0, 0, 0);
        break;
    }
}

void screens_touch(Game *g, Touch t) {
    bool playing = g->screen == SCR_PLAY && !win_panel(g);
    if (t.phase == PHASE_DOWN) {
        Btn b[24];
        int n = screens_layout(g, b), id = B_NONE;
        for (int i = n - 1; i >= 0; i--)
            if (hit(&b[i], t.x, t.y, g->h * 0.012f)) { id = b[i].b; break; }
        if (id) {
            if (g->nheld < 16) { g->held[g->nheld].id = t.id; g->held[g->nheld++].b = id; }
            if (playing) press(g, id);
        } else if (g->screen == SCR_PLAY) {
            if (t.x < (float)g->w * 0.45f && !g->moving) {
                g->moving = true;
                g->move_id = t.id;
                g->move_start[0] = g->move_now[0] = t.x;
                g->move_start[1] = g->move_now[1] = t.y;
            } else if (!g->looking) {
                g->looking = true;
                g->look_id = t.id;
                g->look_at[0] = g->look_start[0] = g->look_now[0] = t.x;
                g->look_at[1] = g->look_start[1] = g->look_now[1] = t.y;
            }
        }
    } else if (t.phase == PHASE_MOVE) {
        if (g->moving && g->move_id == t.id) { g->move_now[0] = t.x; g->move_now[1] = t.y; }
        if (g->looking && g->look_id == t.id && g->piloting) { /* у дрона справа второй стик, а не обзор */
            g->look_now[0] = t.x;
            g->look_now[1] = t.y;
        } else if (g->looking && g->look_id == t.id) {
            const float rate[3] = {0.6f, 1.0f, 1.5f};
            float h = (float)g->h * (1.0f / rate[g->set.sense]);
            g->cam.yaw += (t.x - g->look_at[0]) / h * 2.6f;
            g->cam.pitch = clampf(g->cam.pitch - (t.y - g->look_at[1]) / h * 2.2f, -1.35f, 1.35f);
            g->look_at[0] = t.x;
            g->look_at[1] = t.y;
        }
    } else {
        if (g->moving && g->move_id == t.id) g->moving = false;
        if (g->looking && g->look_id == t.id) g->looking = false;
        int n = 0, released = B_NONE;
        for (int i = 0; i < g->nheld; i++) {
            if (g->held[i].id != t.id) g->held[n++] = g->held[i];
            else released = g->held[i].b;
        }
        g->nheld = n;
        if (released && !playing) {
            Btn b[24];
            int count = screens_layout(g, b);
            for (int i = 0; i < count; i++)
                if (b[i].b == released && hit(&b[i], t.x, t.y, g->h * 0.03f)) { activate(g, released); break; }
        }
    }
}

/* ---------- рисование ---------- */
static const Btn *find(const Btn *b, int n, int id) {
    for (int i = 0; i < n; i++)
        if (b[i].b == id) return &b[i];
    return 0;
}
static float ease(float t) {
    t = clampf(t, 0, 1);
    return 1 - (1 - t) * (1 - t) * (1 - t);
}

/* обычная широкая кнопка */
static void button(Canvas c, const Game *g, const Btn *b, const char *label, bool accent, float shift, float alpha) {
    if (!b) return;
    float u = c.h / 100.0f, x = b->x + shift, r = 2.6f * u;
    bool down = is_held(g, b->b);
    if (accent) {
        ui_rect(c, x, b->y + 0.9f * u, b->w, b->h, r, 0x000000, 0x000000, 0.35f * alpha);
        ui_rect(c, x, b->y, b->w, b->h, r, down ? 0xE89A14 : 0xFFC44A, down ? 0xD9650E : ACCENT2, alpha);
        ui_frame(c, x, b->y, b->w, b->h, r, 0.35f * u, 0xFFE3A8, 0.7f * alpha);
        ui_text(c, x + b->w / 2, b->y + b->h / 2, 4.2f * u, 1, 0xFFFFFF, alpha, label);
    } else {
        ui_rect(c, x, b->y, b->w, b->h, r, down ? 0x3A475A : PANEL, down ? 0x2C3646 : INK, (down ? 0.92f : 0.68f) * alpha);
        ui_frame(c, x, b->y, b->w, b->h, r, 0.3f * u, 0xFFFFFF, 0.2f * alpha);
        ui_text(c, x + b->w / 2, b->y + b->h / 2, 3.4f * u, 1, 0xFFFFFF, alpha, label);
    }
}

static void clock_text(char *out, size_t size, int sec) { snprintf(out, size, "%d:%02d", sec / 60, sec % 60); }

static void draw_menu(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f, t = g->screen_time;
    ui_shade(c, 0.82f, 0.0f, 0x05070B);
    float in = ease(t * 2.2f), shift = (in - 1) * 22 * u;
    ui_title(c, 9 * u + shift, 19 * u, 15 * u, 0, 0xFFE08A, ACCENT2, in, "ПОД СНОС");
    ui_rect(c, 9.3f * u + shift, 30.5f * u, 20 * u, 1.1f * u, 0.5f * u, ACCENT, ACCENT2, in);
    ui_text(c, 9.3f * u + shift, 37 * u, 3.0f * u, 0, SOFT, in, "Разбери город по кирпичику");
    button(c, g, find(b, n, B_PLAY), "ИГРАТЬ", true, shift, in);
    button(c, g, find(b, n, B_MAPS), "КАРТЫ", false, (ease(t * 2.2f - 0.15f) - 1) * 22 * u, ease(t * 2.2f - 0.15f));
    button(c, g, find(b, n, B_SETTINGS), "НАСТРОЙКИ", false, (ease(t * 2.2f - 0.3f) - 1) * 22 * u, ease(t * 2.2f - 0.3f));
    ui_text(c, c.w - 4 * u, c.h - 5 * u, 2.2f * u, 2, SOFT, 0.7f, "версия " VERSION);
    ui_text(c, c.w - 4 * u, c.h - 10 * u, 2.4f * u, 2, 0xFFFFFF, 0.8f, LEVEL_NAMES[g->set.level]);
}

/* название карты в одну или две строки */
static void card_name(Canvas c, float cx, float cy, float u, float width, const char *name) {
    float size = 2.7f * u;
    if (ui_width(size, name) <= width) {
        ui_text(c, cx, cy + 2.2f * u, size, 1, 0xFFFFFF, 1, name);
        return;
    }
    char first[64];
    int cut = 0;
    while (name[cut] && name[cut] != ' ' && cut < 62) { first[cut] = name[cut]; cut++; }
    first[cut] = 0;
    const char *second = name[cut] ? name + cut + 1 : "";
    float w1 = ui_width(size, first), w2 = ui_width(size, second), widest = w1 > w2 ? w1 : w2;
    if (widest > width) size *= width / widest;
    ui_text(c, cx, cy, size, 1, 0xFFFFFF, 1, first);
    ui_text(c, cx, cy + 4.6f * u, size, 1, 0xFFFFFF, 1, second);
}

static void draw_maps(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f;
    ui_rect(c, 0, 0, (float)c.w, (float)c.h, 0, 0x05070B, 0x0B1018, 0.62f);
    ui_title(c, c.w / 2.0f, 11 * u, 7 * u, 1, 0xFFFFFF, 0xC9D4E4, 1, "КАРТЫ");
    button(c, g, find(b, n, B_BACK), "НАЗАД", false, 0, 1);
    static const char *const ABOUT[LEVELS] = {"свободная игра", "взрывчатки: 4", "взрывчатки: 6", "взрывчатки: 8"};
    for (int i = 0; i < LEVELS; i++) {
        const Btn *k = find(b, n, B_CARD + i);
        float in = ease(g->screen_time * 2.5f - i * 0.12f), y = k->y + (1 - in) * 14 * u;
        bool down = is_held(g, k->b), chosen = i == g->set.level;
        ui_rect(c, k->x, y, k->w, k->h, 2.8f * u, down ? 0x37445A : 0x1B232F, INK, 0.93f * in);
        float pad = 1.2f * u, iw = k->w - pad * 2, ih = 36 * u;
        ui_image(c, k->x + pad, y + pad, iw, ih, 2 * u, THUMBS[i], THUMB_W, THUMB_H, in);
        card_name(c, k->x + k->w / 2, y + 43 * u, u, iw - 2 * u, LEVEL_NAMES[i]);
        ui_text(c, k->x + k->w / 2, y + 54 * u, 2.2f * u, 1, SOFT, in, ABOUT[i]);
        if (i) {
            char text[48], when[16];
            if (g->set.best[i]) {
                clock_text(when, sizeof when, g->set.best[i]);
                snprintf(text, sizeof text, "рекорд %s", when);
            } else
                snprintf(text, sizeof text, "ещё не снесено");
            ui_text(c, k->x + k->w / 2, y + 60 * u, 2.2f * u, 1, g->set.best[i] ? ACCENT : 0x6F7B8C, in, text);
        }
        ui_frame(c, k->x, y, k->w, k->h, 2.8f * u, (chosen ? 0.65f : 0.3f) * u, chosen ? ACCENT : 0xFFFFFF, (chosen ? 1 : 0.18f) * in);
    }
}

static void draw_settings(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f, W = (float)c.w;
    float pw = 138 * u < W - 6 * u ? 138 * u : W - 6 * u, px = (W - pw) / 2;
    ui_rect(c, 0, 0, W, (float)c.h, 0, 0x05070B, 0x0B1018, 0.6f);
    ui_title(c, W / 2, 10 * u, 6 * u, 1, 0xFFFFFF, 0xC9D4E4, 1, "НАСТРОЙКИ");
    button(c, g, find(b, n, B_BACK), "НАЗАД", false, 0, 1);
    const int value[5] = {g->set.sound, g->set.music, g->set.quality, g->set.rays, g->set.sense};
    for (int row = 0; row < 5; row++) {
        float y = (21.5f + row * 14.5f) * u;
        ui_rect(c, px, y - 1.5f * u, pw, 13 * u, 3 * u, PANEL, INK, 0.8f);
        ui_text(c, px + 4 * u, y + 5 * u, 3.3f * u, 0, 0xFFFFFF, 1, ROWS[row]);
        const Btn *first = find(b, n, B_SET + row * 8);
        int count = OPTIONS[row][2] ? 3 : 2;
        ui_rect(c, first->x, y, first->w * count, 10 * u, 5 * u, 0x070A0F, 0x070A0F, 0.75f);
        for (int k = 0; k < count; k++) {
            const Btn *o = find(b, n, B_SET + row * 8 + k);
            bool on = value[row] == k;
            if (on) ui_rect(c, o->x + 0.6f * u, o->y + 0.6f * u, o->w - 1.2f * u, o->h - 1.2f * u, 4.4f * u, 0xFFC44A, ACCENT2, 1);
            ui_text(c, o->x + o->w / 2, o->y + o->h / 2, 2.8f * u, 1, on ? 0xFFFFFF : SOFT, 1, OPTIONS[row][k]);
        }
    }
    ui_text(c, W / 2, 96.5f * u, 2.2f * u, 1, 0x8B97A8, 1, "«Быстро» — для слабого телефона или если он греется");
}

static void draw_pause(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f, W = (float)c.w;
    ui_rect(c, 0, 0, W, (float)c.h, 0, 0x05070B, 0x05070B, 0.45f);
    ui_rect(c, W / 2 - 40 * u, 7 * u, 80 * u, 85 * u, 5 * u, PANEL, INK, 0.82f);
    ui_frame(c, W / 2 - 40 * u, 7 * u, 80 * u, 85 * u, 5 * u, 0.3f * u, 0xFFFFFF, 0.16f);
    ui_title(c, W / 2, 18 * u, 7.5f * u, 1, 0xFFE08A, ACCENT2, 1, "ПАУЗА");
    button(c, g, find(b, n, B_RESUME), "ПРОДОЛЖИТЬ", true, 0, 1);
    button(c, g, find(b, n, B_RESTART), "ЗАНОВО", false, 0, 1);
    button(c, g, find(b, n, B_SETTINGS), "НАСТРОЙКИ", false, 0, 1);
    button(c, g, find(b, n, B_SLOW), g->slow ? "ЗАМЕДЛЕНИЕ: ВКЛ" : "ЗАМЕДЛЕНИЕ: ВЫКЛ", false, 0, 1);
    button(c, g, find(b, n, B_TO_MENU), "В МЕНЮ", false, 0, 1);
}

static void draw_win(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f, W = (float)c.w, in = ease((g->win_time - 3.5f) * 2.5f), drop = (1 - in) * -12 * u;
    ui_rect(c, 0, 0, W, (float)c.h, 0, 0x05070B, 0x05070B, 0.35f * in);
    ui_rect(c, W / 2 - 46 * u, 11 * u + drop, 92 * u, 78 * u, 5 * u, PANEL, INK, 0.86f * in);
    ui_frame(c, W / 2 - 46 * u, 11 * u + drop, 92 * u, 78 * u, 5 * u, 0.45f * u, ACCENT, 0.8f * in);
    ui_title(c, W / 2, 23 * u + drop, 6.2f * u, 1, 0xFFE08A, ACCENT2, in, "ОБЪЕКТ СНЕСЁН!");
    char when[16], text[64];
    clock_text(when, sizeof when, (int)g->time);
    ui_title(c, W / 2, 38 * u + drop, 9 * u, 1, 0xFFFFFF, 0xD5DEEA, in, when);
    clock_text(when, sizeof when, g->set.best[g->level]);
    snprintf(text, sizeof text, "лучшее время: %s", when);
    ui_text(c, W / 2, 49 * u + drop, 2.6f * u, 1, SOFT, in, text);
    button(c, g, find(b, n, B_NEXT), "СЛЕДУЮЩАЯ КАРТА", true, 0, in);
    button(c, g, find(b, n, B_RESTART), "ЗАНОВО", false, 0, in);
    button(c, g, find(b, n, B_TO_MENU), "В МЕНЮ", false, 0, in);
}

/* значки инструментов; s — половина размера значка */
static void icon_tool(Canvas c, int tool, float x, float y, float s, uint32_t color, float alpha) {
    if (tool == HAMMER) {
        ui_line(c, x - 0.7f * s, y + 0.75f * s, x + 0.2f * s, y - 0.2f * s, 0.26f * s, color, alpha);
        ui_line(c, x - 0.15f * s, y - 0.75f * s, x + 0.75f * s, y + 0.15f * s, 0.55f * s, color, alpha);
    } else if (tool == GRENADE) {
        ui_circle(c, x - 0.05f * s, y + 0.2f * s, 0.58f * s, color, alpha);
        ui_line(c, x - 0.05f * s, y - 0.4f * s, x - 0.05f * s, y - 0.62f * s, 0.42f * s, color, alpha);
        ui_ring(c, x + 0.42f * s, y - 0.58f * s, 0.26f * s, 0.11f * s, color, alpha);
    } else if (tool == LAUNCHER) {
        ui_line(c, x - 0.05f * s, y + 0.05f * s, x + 0.78f * s, y - 0.55f * s, 0.34f * s, color, alpha);
        ui_line(c, x - 0.5f * s, y + 0.38f * s, x - 0.02f * s, y + 0.03f * s, 0.66f * s, color, alpha);
        ui_line(c, x - 0.45f * s, y + 0.5f * s, x - 0.62f * s, y + 0.88f * s, 0.24f * s, color, alpha);
        ui_line(c, x + 0.3f * s, y - 0.12f * s, x + 0.45f * s, y + 0.3f * s, 0.18f * s, color, alpha);
        ui_circle(c, x + 0.84f * s, y - 0.6f * s, 0.2f * s, ACCENT, alpha);
    } else if (tool == SALVO) { /* пакет направляющих: две строки по три ракеты, летящие вверх вправо */
        for (int row = 0; row < 2; row++)
            for (int col = 0; col < 3; col++) {
                float ox = x + (col - 1) * 0.5f * s - 0.2f * s, oy = y + (row - 0.5f) * 0.62f * s + 0.2f * s;
                ui_line(c, ox - 0.28f * s, oy + 0.2f * s, ox + 0.32f * s, oy - 0.2f * s, 0.2f * s, color, alpha);
                ui_circle(c, ox + 0.38f * s, oy - 0.24f * s, 0.12f * s, ACCENT, alpha);
            }
    } else if (tool == SHAHED) { /* треугольное крыло сверху, мотор сзади */
        ui_triangle(c, x, y - 0.85f * s, x - 0.85f * s, y + 0.7f * s, x + 0.85f * s, y + 0.7f * s, color, alpha);
        ui_line(c, x, y - 0.5f * s, x, y + 0.95f * s, 0.2f * s, INK, alpha);
        ui_circle(c, x, y + 0.95f * s, 0.18f * s, ACCENT, alpha);
    } else {
        for (int k = -1; k <= 1; k++) ui_rect(c, x + k * 0.42f * s - 0.17f * s, y - 0.3f * s, 0.34f * s, 1.05f * s, 0.1f * s, color, color, alpha);
        ui_rect(c, x - 0.66f * s, y + 0.12f * s, 1.32f * s, 0.2f * s, 0, INK, INK, alpha);
        ui_line(c, x, y - 0.3f * s, x + 0.3f * s, y - 0.72f * s, 0.1f * s, color, alpha);
        ui_circle(c, x + 0.34f * s, y - 0.76f * s, 0.14f * s, ACCENT, alpha);
    }
}

static void round_button(Canvas c, const Game *g, const Btn *b, uint32_t fill, float alpha, uint32_t rim) {
    float r = b->w / 2, x = b->x + r, y = b->y + r, u = c.h / 100.0f;
    bool down = is_held(g, b->b);
    ui_circle(c, x, y, r, fill, down ? alpha + 0.3f : alpha);
    ui_ring(c, x, y, r, 0.55f * u, rim, down ? 1 : 0.6f);
}

static void icon_car(Canvas c, float x, float y, float s, uint32_t color) {
    ui_rect(c, x - 0.5f * s, y - 0.62f * s, 1.0f * s, 0.55f * s, 0.22f * s, color, color, 1);
    ui_rect(c, x - 0.34f * s, y - 0.48f * s, 0.68f * s, 0.24f * s, 0.06f * s, INK, INK, 0.9f);
    ui_rect(c, x - 0.95f * s, y - 0.15f * s, 1.9f * s, 0.55f * s, 0.2f * s, color, color, 1);
    for (int k = -1; k <= 1; k += 2) {
        ui_circle(c, x + k * 0.52f * s, y + 0.45f * s, 0.27f * s, INK, 1);
        ui_circle(c, x + k * 0.52f * s, y + 0.45f * s, 0.17f * s, color, 1);
    }
}

static void stick_draw(Canvas c, const Game *g) {
    float u = c.h / 100.0f;
    if (g->moving) {
        float dx = g->move_now[0] - g->move_start[0], dy = g->move_now[1] - g->move_start[1], len = sqrtf(dx * dx + dy * dy), max = 14 * u;
        if (len > max) { dx *= max / len; dy *= max / len; }
        ui_circle(c, g->move_start[0], g->move_start[1], 14 * u, 0xFFFFFF, 0.1f);
        ui_ring(c, g->move_start[0], g->move_start[1], 14 * u, 0.5f * u, 0xFFFFFF, 0.45f);
        ui_circle(c, g->move_start[0] + dx, g->move_start[1] + dy, 6 * u, 0xFFFFFF, 0.6f);
    } else {
        ui_ring(c, 22 * u, 76 * u, 12 * u, 0.45f * u, 0xFFFFFF, 0.22f);
        ui_circle(c, 22 * u, 76 * u, 4.5f * u, 0xFFFFFF, 0.18f);
    }
}
static void pause_slow(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f;
    const Btn *k = find(b, n, B_PAUSE);
    round_button(c, g, k, INK, 0.55f, 0xFFFFFF);
    float x = k->x + k->w / 2, y = k->y + k->h / 2;
    for (int i = -1; i <= 1; i += 2) ui_rect(c, x + i * 1.4f * u - 0.75f * u, y - 2.6f * u, 1.5f * u, 5.2f * u, 0.5f * u, 0xFFFFFF, 0xFFFFFF, 0.95f);
    if (g->slow) ui_text(c, c.w - 10 * u, 20 * u, 2.2f * u, 1, 0x9FD0FF, 1, "замедление");
}

/* за рулём: прочность, скорость, выход и ручник */
/* дрон: корпус, четыре луча и круги лопастей */
static void icon_drone(Canvas c, float x, float y, float s, uint32_t color) {
    for (int k = 0; k < 4; k++) {
        float sx = k & 1 ? 1.0f : -1.0f, sy = k & 2 ? 1.0f : -1.0f;
        ui_line(c, x, y, x + sx * 0.85f * s, y + sy * 0.6f * s, 0.2f * s, color, 1);
        ui_ring(c, x + sx * 0.85f * s, y + sy * 0.6f * s, 0.34f * s, 0.12f * s, color, 1);
    }
    ui_rect(c, x - 0.33f * s, y - 0.2f * s, 0.66f * s, 0.4f * s, 0.12f * s, color, color, 1);
}

/* экранные координаты точки мира, false — если она позади камеры */
static bool project(const Camera *cam, float W, float H, const float p[3], float *sx, float *sy) {
    float f[3], r[3], u[3], d[3];
    camera_basis(cam, f, r, u);
    for (int k = 0; k < 3; k++) d[k] = p[k] - cam->pos[k];
    float z = f[0] * d[0] + f[1] * d[1] + f[2] * d[2];
    if (z < 1) return false;
    float scale = H / (2 * (cam->fov > 0 ? cam->fov : FOV) * z);
    *sx = W / 2 + (r[0] * d[0] + r[1] * d[1] + r[2] * d[2]) * scale;
    *sy = H / 2 - (u[0] * d[0] + u[1] * d[1] + u[2] * d[2]) * scale;
    return true;
}

static void signal_bars(Canvas c, float x, float y, float u, float level) {
    for (int i = 0; i < 4; i++) {
        float h = (1.2f + i * 0.95f) * u;
        bool on = level > 0.12f + i * 0.22f;
        ui_rect(c, x + i * 1.7f * u, y - h, 1.2f * u, h, 0.3f * u, on ? 0xFFFFFF : 0x6F7A88, on ? 0xFFFFFF : 0x6F7A88, on ? 0.95f : 0.45f);
    }
}

/* искусственный горизонт: линия и шкала наклона по реальному положению камеры */
static void horizon(Canvas c, const Game *g, float u) {
    float W = (float)c.w, H = (float)c.h, f[3], r[3], up[3];
    camera_basis(&g->cam, f, r, up);
    float fh = sqrtf(f[0] * f[0] + f[2] * f[2]);
    if (fh < 0.25f) return;
    float gx = r[1], gy = up[1], gl = sqrtf(gx * gx + gy * gy);
    if (gl < 1e-3f) return;
    gx /= gl;
    gy /= gl;
    float dir[2] = {gy, gx}; /* вдоль горизонта в экранных координатах, y вниз */
    for (int i = -2; i <= 2; i++) {
        float a = (float)i * 0.2618f, p[3], sx, sy;
        for (int k = 0; k < 3; k++) p[k] = g->cam.pos[k] + 120 * (k == 1 ? sinf(a) : cosf(a) * f[k] / fh);
        if (!project(&g->cam, W, H, p, &sx, &sy)) continue;
        float half = (i ? 4.5f : 13.0f) * u, gap = i ? 0 : 3.2f * u;
        float cx = W / 2, cy = H / 2;
        if (fabsf(sx - cx) > 40 * u || fabsf(sy - cy) > 42 * u) continue;
        float alpha = i ? 0.55f : 0.9f;
        ui_line(c, sx - dir[0] * half, sy - dir[1] * half, sx - dir[0] * gap, sy - dir[1] * gap, 0.28f * u, 0xE6FFEA, alpha);
        ui_line(c, sx + dir[0] * gap, sy + dir[1] * gap, sx + dir[0] * half, sy + dir[1] * half, 0.28f * u, 0xE6FFEA, alpha);
    }
}

/* кольцо гонки: окружность в плоскости, перпендикулярной направлению пролёта */
static void draw_ring(Canvas c, const Game *g, int i, uint32_t color, float alpha, float weight) {
    float u = c.h / 100.0f, W = (float)c.w, H = (float)c.h, px = 0, py = 0;
    bool have = false;
    const float *o = g->ring[i], *n = g->ring_n[i], side[3] = {-n[2], 0, n[0]};
    float dx = o[0] - g->cam.pos[0], dy = o[1] - g->cam.pos[1], dz = o[2] - g->cam.pos[2], dist = sqrtf(dx * dx + dy * dy + dz * dz);
    float thick = clampf(weight * 26 / (dist + 8), 0.22f, 0.9f) * u;
    for (int k = 0; k <= 28; k++) {
        float a = (float)k * 6.2831853f / 28, ca = cosf(a) * RING_R, sa = sinf(a) * RING_R, p[3], sx, sy;
        p[0] = o[0] + side[0] * ca;
        p[1] = o[1] + sa;
        p[2] = o[2] + side[2] * ca;
        bool ok = project(&g->cam, W, H, p, &sx, &sy);
        if (ok && have && fabsf(sx - px) < W && fabsf(sy - py) < H) ui_line(c, px, py, sx, sy, thick, color, alpha);
        have = ok;
        px = sx;
        py = sy;
    }
}
/* куда лететь к кольцу: на экране подпись с расстоянием, за кадром — стрелка у края */
static void ring_pointer(Canvas c, const Game *g, int i, uint32_t color) {
    float u = c.h / 100.0f, W = (float)c.w, H = (float)c.h, f[3], r[3], up[3], sx, sy;
    camera_basis(&g->cam, f, r, up);
    const float *o = g->ring[i];
    float v[3] = {o[0] - g->cam.pos[0], o[1] - g->cam.pos[1], o[2] - g->cam.pos[2]};
    float dist = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    char text[32];
    snprintf(text, sizeof text, "%d м", (int)(dist * 0.3f + 0.5f));
    if (project(&g->cam, W, H, o, &sx, &sy) && sx > 8 * u && sx < W - 8 * u && sy > 12 * u && sy < H - 12 * u) {
        ui_text(c, sx, sy + 5.5f * u, 2.4f * u, 1, color, 0.95f, text);
        return;
    }
    float x = v[0] * r[0] + v[1] * r[1] + v[2] * r[2], y = v[0] * up[0] + v[1] * up[1] + v[2] * up[2];
    float len = sqrtf(x * x + y * y);
    if (len < 1e-3f) { x = 1; y = 0; len = 1; }
    x /= len;
    y /= len;
    float sx_lim = fabsf(x) > 1e-3f ? (W / 2 - 14 * u) / fabsf(x) : 1e9f, sy_lim = fabsf(y) > 1e-3f ? (H / 2 - 18 * u) / fabsf(y) : 1e9f;
    float s = sx_lim < sy_lim ? sx_lim : sy_lim;
    float ax = W / 2 + x * s, ay = H / 2 - y * s, sz = 3.2f * u;
    ui_triangle(c, ax + x * sz, ay - y * sz, ax - x * sz * 0.4f - y * sz * 0.9f, ay + y * sz * 0.4f - x * sz * 0.9f, ax - x * sz * 0.4f + y * sz * 0.9f, ay + y * sz * 0.4f + x * sz * 0.9f, color, 0.95f);
    ui_text(c, ax - x * 5.5f * u, ay + y * 5.5f * u + 1.0f * u, 2.2f * u, 1, color, 0.95f, text);
}

/* тревога при запуске дрона: красная плашка «опасность БПЛА», пока дрон в воздухе — метка сверху */
static void draw_uav(Canvas c, const Game *g) {
    float u = c.h / 100.0f, W = (float)c.w;
    bool blink = fmodf(g->clock, 0.7f) < 0.42f;
    if (g->uav_alert > 0) {
        float fade = clampf(g->uav_alert * 2, 0, 1);
        ui_rect(c, W / 2 - 40 * u, 15 * u, 80 * u, 19 * u, 3 * u, blink ? 0xD8281C : 0x8E1A12, 0xFF8A70, 0.9f * fade);
        ui_frame(c, W / 2 - 40 * u, 15 * u, 80 * u, 19 * u, 3 * u, 0.45f * u, 0xFFFFFF, 0.8f * fade);
        ui_text(c, W / 2, 20 * u, 3.0f * u, 1, 0xFFE3A8, fade, "ВНИМАНИЕ!");
        ui_text(c, W / 2, 27.5f * u, 4.6f * u, 1, 0xFFFFFF, fade, "ОПАСНОСТЬ БПЛА");
    } else if (g->uav_eta <= 0 && g->world.drone.on && g->world.drone.armed) {
        ui_text(c, W / 2, 6 * u, 2.4f * u, 1, 0xFF6A4D, blink ? 0.95f : 0.55f, "БПЛА В ВОЗДУХЕ");
    }
    if (g->uav_eta > 0) {
        char t[48];
        snprintf(t, sizeof t, "ШАХЕД: УДАР ЧЕРЕЗ %.1f с", (double)g->uav_eta);
        ui_text(c, W / 2, g->uav_alert > 0.6f ? 37.5f * u : 6 * u, 3.0f * u, 1, 0xFFFFFF, 1, t);
    }
}

static void draw_flight(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f, W = (float)c.w, H = (float)c.h;
    const World *w = &g->world;
    const Drone *d = &w->drone;
    const Body *body = d->on ? &w->body[d->body] : 0;
    char text[96];
    const uint32_t OSD = 0xE6FFEA;
    horizon(c, g, u);
    ui_circle(c, W / 2, H / 2, 0.35f * u, OSD, 0.9f);
    /* прицел сброса */
    float sx, sy;
    if (g->sight_ok && g->charges > 0 && project(&g->cam, W, H, g->sight, &sx, &sy) && sx > 0 && sx < W && sy > 0 && sy < H) {
        ui_ring(c, sx, sy, 2.6f * u, 0.4f * u, 0xFF6A4D, 0.95f);
        ui_circle(c, sx, sy, 0.35f * u, 0xFF6A4D, 1);
        for (int k = 0; k < 4; k++) {
            float dx = k & 1 ? (k & 2 ? 1.0f : -1.0f) : 0, dy = k & 1 ? 0 : (k & 2 ? 1.0f : -1.0f);
            ui_line(c, sx + dx * 2.9f * u, sy + dy * 2.9f * u, sx + dx * 4.4f * u, sy + dy * 4.4f * u, 0.35f * u, 0xFF6A4D, 0.95f);
        }
    }
    /* сведения слева сверху */
    ui_rect(c, 3 * u, 3 * u, 62 * u, 28 * u, 2.6f * u, PANEL, INK, 0.62f);
    snprintf(text, sizeof text, "ДРОН · %s", drone_mode_name(d->mode));
    ui_text(c, 6 * u, 7.5f * u, 2.6f * u, 0, 0xFFFFFF, 1, text);
    signal_bars(c, 53 * u, 9.2f * u, u, d->signal);
    float bat = clampf(d->battery, 0, 1), bw = 40 * u;
    ui_rect(c, 6 * u, 12.6f * u, bw, 2.2f * u, 1.1f * u, 0x000000, 0x000000, 0.55f);
    uint32_t tone = bat > 0.4f ? 0x5FD36A : bat > 0.18f ? 0xFFC44A : 0xFF5A45;
    if (bat > 0.01f) ui_rect(c, 6 * u, 12.6f * u, bat * bw < 2.2f * u ? 2.2f * u : bat * bw, 2.2f * u, 1.1f * u, tone, tone, 1);
    snprintf(text, sizeof text, "%d%%", (int)(bat * 100 + 0.5f));
    ui_text(c, 62 * u, 13.7f * u, 2.6f * u, 2, tone, 1, text);
    snprintf(text, sizeof text, "%.1f В", 13.2f + 3.6f * bat);
    ui_text(c, 6 * u, 18.6f * u, 2.2f * u, 0, tone, 1, text);
    snprintf(text, sizeof text, "сигнал %d%%", (int)(clampf(d->signal, 0, 1) * 100 + 0.5f));
    ui_text(c, 62 * u, 18.6f * u, 2.2f * u, 2, SOFT, 1, text);
    snprintf(text, sizeof text, "корпус %d%%  ·  заряды %d", (int)clampf(d->hp, 0, 100), g->charges);
    ui_text(c, 6 * u, 23.6f * u, 2.2f * u, 0, SOFT, 1, text);
    int secs = (int)g->flight_time;
    snprintf(text, sizeof text, "полёт %d:%02d  ·  рекорд скорости %d км/ч", secs / 60, secs % 60, (int)(g->top_speed * 3.6f + 0.5f));
    ui_text(c, 6 * u, 28.4f * u, 2.0f * u, 0, SOFT, 0.85f, text);
    /* предупреждения посередине сверху */
    bool blink = fmodf(g->clock, 0.8f) < 0.5f;
    const char *warn = 0;
    uint32_t warn_color = 0xFFC44A;
    if (d->battery <= 0) { warn = "МОТОРЫ ОТКЛЮЧИЛИСЬ"; warn_color = 0xFF5A45; }
    else if (d->rth && d->failsafe == 1) { warn = "НИЗКИЙ ЗАРЯД — ВОЗВРАТ"; warn_color = 0xFF5A45; }
    else if (d->rth && d->failsafe == 2) { warn = "НЕТ СВЯЗИ — ВОЗВРАТ"; warn_color = 0xFF5A45; }
    else if (d->rth) { warn = "ВОЗВРАТ ДОМОЙ"; warn_color = 0x7CE08A; }
    else if (drone_upside_down(w)) { warn = "ПЕРЕВЁРНУТ: НАЖМИ ПЕРЕВОРОТ"; warn_color = 0xFF9A3D; }
    else if (d->signal < 0.25f) warn = "СЛАБЫЙ СИГНАЛ";
    else if (d->battery < 0.28f) warn = "ЗАРЯД НА ИСХОДЕ";
    if (warn && (blink || d->battery > 0.18f)) ui_text(c, W / 2, 14 * u, 3.2f * u, 1, warn_color, 1, warn);
    if (g->msg && g->msg_time > 0) ui_text(c, W / 2, 22 * u, 2.8f * u, 1, 0xFFFFFF, clampf(g->msg_time * 2, 0, 1), g->msg);
    if (g->uav_alert > 0 || g->uav_eta > 0) draw_uav(c, g);
    /* телеметрия внизу */
    if (body) {
        float alt = (body->pos[1] - GROUND) * 0.3f, speed = sqrtf(body->vel[0] * body->vel[0] + body->vel[1] * body->vel[1] + body->vel[2] * body->vel[2]) * 0.3f;
        float dx = body->pos[0] - d->home[0], dz = body->pos[2] - d->home[2], home = sqrtf(dx * dx + dz * dz) * 0.3f;
        ui_rect(c, W / 2 - 36 * u, 82.5f * u, 86 * u, 16.5f * u, 3 * u, PANEL, INK, 0.4f);
        snprintf(text, sizeof text, "%d", (int)(speed * 3.6f + 0.5f));
        ui_text(c, W / 2, 87.5f * u, 6.4f * u, 1, OSD, 0.97f, text);
        ui_text(c, W / 2, 91.5f * u, 2.1f * u, 1, SOFT, 0.9f, "км/ч");
        snprintf(text, sizeof text, "ВЫС %d м", (int)(alt + 0.5f));
        ui_text(c, W / 2 - 26 * u, 95.5f * u, 2.7f * u, 1, OSD, 0.95f, text);
        snprintf(text, sizeof text, "ДОМ %d м", (int)(home + 0.5f));
        ui_text(c, W / 2 + 26 * u, 95.5f * u, 2.7f * u, 1, OSD, 0.95f, text);
        /* стрелка к дому относительно носа: вверх — прямо, вправо — вправо */
        float bearing = atan2f(-dx, -dz) - d->heading, ax = W / 2 + 43 * u, ay = 93.2f * u, s = 3.2f * u;
        float sn = sinf(bearing), cs = cosf(bearing);
        float tx = sn, ty = -cs, qx = cs, qy = sn;
        ui_triangle(c, ax + tx * s, ay + ty * s, ax - tx * s * 0.6f - qx * s * 0.6f, ay - ty * s * 0.6f - qy * s * 0.6f,
                    ax - tx * s * 0.6f + qx * s * 0.6f, ay - ty * s * 0.6f + qy * s * 0.6f, 0x7CE08A, 0.95f);
    }
    /* гонка: кольца, счёт и время */
    if (g->race_on || g->race_done) {
        if (g->race_on) {
            int i = g->race_next;
            draw_ring(c, g, i, 0xFFD23F, 1.0f, 1.0f + g->race_flash);
            ring_pointer(c, g, i, 0xFFD23F);
            if (i + 1 < RINGS) draw_ring(c, g, i + 1, 0x6BD6FF, 0.5f, 0.6f);
            snprintf(text, sizeof text, "КОЛЬЦО %d/%d  ·  %d.%d с", i + 1, RINGS, (int)g->race_time, (int)(g->race_time * 10) % 10);
            ui_text(c, W / 2, 7 * u, 3.3f * u, 1, 0xFFE9A0, 1, text);
        }
        if (g->race_best > 0) {
            snprintf(text, sizeof text, "лучшее время %d.%d с", (int)g->race_best, (int)(g->race_best * 10) % 10);
            ui_text(c, W / 2, g->race_on ? 11.6f * u : 7 * u, 2.2f * u, 1, SOFT, 0.9f, text);
        }
    }
    pause_slow(c, g, b, n);
    const Btn *k = find(b, n, B_DRONE);
    round_button(c, g, k, INK, 0.6f, 0xFFFFFF);
    float x = k->x + k->w / 2, y = k->y + k->h / 2;
    icon_drone(c, x, y - 1.2f * u, 3.2f * u, 0xFFFFFF);
    ui_text(c, x, y + 4.4f * u, 1.8f * u, 1, 0xFFFFFF, 1, "ВЫЙТИ");
    k = find(b, n, B_DMODE);
    round_button(c, g, k, d->mode == DM_ACRO ? 0xC2381F : ACCENT2, 0.6f, 0xFFE3A8);
    x = k->x + k->w / 2;
    y = k->y + k->h / 2;
    ui_text(c, x, y - 2.6f * u, 1.7f * u, 1, 0xFFE3A8, 1, "РЕЖИМ");
    ui_text(c, x, y + 1.9f * u, 2.7f * u, 1, 0xFFFFFF, 1, drone_mode_name(d->mode));
    k = find(b, n, B_GIMBAL);
    round_button(c, g, k, INK, 0.6f, 0xFFFFFF);
    x = k->x + k->w / 2;
    y = k->y + k->h / 2;
    ui_text(c, x, y - 2.6f * u, 1.7f * u, 1, SOFT, 1, "КАМЕРА");
    snprintf(text, sizeof text, "%+d°", drone_tilt_deg(d->tilt));
    ui_text(c, x, y + 1.9f * u, 2.7f * u, 1, 0xFFFFFF, 1, text);
    k = find(b, n, B_RTH);
    round_button(c, g, k, d->rth ? 0x1E9E5A : INK, d->rth ? 0.85f : 0.6f, d->rth ? 0xB8FFD0 : 0xFFFFFF);
    x = k->x + k->w / 2;
    y = k->y + k->h / 2;
    ui_triangle(c, x - 2.7f * u, y - 0.4f * u, x + 2.7f * u, y - 0.4f * u, x, y - 4.4f * u, 0xFFFFFF, 0.95f);
    ui_rect(c, x - 1.9f * u, y - 0.4f * u, 3.8f * u, 2.6f * u, 0.3f * u, 0xFFFFFF, 0xFFFFFF, 0.95f);
    ui_text(c, x, y + 4.3f * u, 1.8f * u, 1, 0xFFFFFF, 1, d->rth ? "ОТМЕНА" : "ДОМОЙ");
    k = find(b, n, B_RATES);
    round_button(c, g, k, INK, 0.6f, 0xFFFFFF);
    x = k->x + k->w / 2;
    y = k->y + k->h / 2;
    ui_text(c, x, y - 2.6f * u, 1.7f * u, 1, SOFT, 1, "СТИКИ");
    ui_text(c, x, y + 1.9f * u, 2.0f * u, 1, 0xFFFFFF, 1, drone_rates_name(d));
    k = find(b, n, B_RACE);
    round_button(c, g, k, g->race_on ? 0xC2381F : INK, g->race_on ? 0.85f : 0.6f, g->race_on ? 0xFFD0C0 : 0xFFD23F);
    x = k->x + k->w / 2;
    y = k->y + k->h / 2;
    ui_ring(c, x, y - 1.4f * u, 2.6f * u, 0.5f * u, g->race_on ? 0xFFFFFF : 0xFFD23F, 1);
    ui_text(c, x, y + 4.4f * u, 1.8f * u, 1, 0xFFFFFF, 1, g->race_on ? "СТОП" : "КОЛЬЦА");
    k = find(b, n, B_FLIP);
    if (k) {
        round_button(c, g, k, 0xE07A1F, 0.9f, 0xFFE0B8);
        x = k->x + k->w / 2;
        y = k->y + k->h / 2;
        ui_ring(c, x, y - 1.8f * u, 3.2f * u, 0.6f * u, 0xFFFFFF, 1);
        ui_text(c, x, y + 5.2f * u, 1.7f * u, 1, 0xFFFFFF, 1, "ПЕРЕВОРОТ");
    }
    k = find(b, n, B_DROP);
    round_button(c, g, k, g->charges > 0 ? RED : 0x4A525E, 0.82f, 0xFFC0B5);
    x = k->x + k->w / 2;
    y = k->y + k->h / 2;
    icon_tool(c, GRENADE, x, y - 2 * u, 4.6f * u, 0xFFFFFF, 1);
    snprintf(text, sizeof text, "СБРОС %d", g->charges);
    ui_text(c, x, y + 5.8f * u, 2.1f * u, 1, 0xFFFFFF, 1, text);
    /* стики: слева тяга и поворот, справа наклон */
    stick_draw(c, g);
    ui_text(c, 22 * u, 95 * u, 2.1f * u, 1, SOFT, 0.85f, "тяга и поворот");
    if (g->looking) {
        float dx = g->look_now[0] - g->look_start[0], dy = g->look_now[1] - g->look_start[1], len = sqrtf(dx * dx + dy * dy), max = 14 * u;
        if (len > max) { dx *= max / len; dy *= max / len; }
        ui_circle(c, g->look_start[0], g->look_start[1], 14 * u, 0xFFFFFF, 0.1f);
        ui_ring(c, g->look_start[0], g->look_start[1], 14 * u, 0.5f * u, 0xFFFFFF, 0.45f);
        ui_circle(c, g->look_start[0] + dx, g->look_start[1] + dy, 6 * u, 0xFFFFFF, 0.6f);
    } else {
        ui_ring(c, W - 42 * u, 76 * u, 12 * u, 0.45f * u, 0xFFFFFF, 0.22f);
        ui_circle(c, W - 42 * u, 76 * u, 4.5f * u, 0xFFFFFF, 0.18f);
        ui_text(c, W - 42 * u, 95 * u, 2.1f * u, 1, SOFT, 0.85f, "наклон");
    }
}

static void draw_drive(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f, W = (float)c.w;
    const Car *car = &g->world.car[g->driving - 1];
    char text[64];
    ui_rect(c, 3 * u, 3 * u, 58 * u, 16.5f * u, 2.6f * u, PANEL, INK, 0.62f);
    ui_text(c, 6 * u, 7.5f * u, 2.6f * u, 0, 0xFFFFFF, 1, car->flooded > 0.7f ? "МОТОР ЗАЛИТ" : "МАШИНА");
    float hp = clampf(car->hp / 100, 0, 1), bw = 40 * u;
    ui_rect(c, 6 * u, 12.6f * u, bw, 2.2f * u, 1.1f * u, 0x000000, 0x000000, 0.55f);
    uint32_t tone = hp > 0.55f ? 0x5FD36A : hp > 0.25f ? 0xFFC44A : 0xFF5A45;
    if (hp > 0.01f) ui_rect(c, 6 * u, 12.6f * u, hp * bw < 2.2f * u ? 2.2f * u : hp * bw, 2.2f * u, 1.1f * u, tone, tone, 1);
    snprintf(text, sizeof text, "%d%%", (int)(hp * 100 + 0.5f));
    ui_text(c, 57.5f * u, 13.7f * u, 2.6f * u, 2, tone, 1, text);
    pause_slow(c, g, b, n);
    snprintf(text, sizeof text, "%d", (int)(fabsf(car->speed) * 1.3f + 0.5f));
    ui_title(c, W / 2, 87 * u, 9 * u, 1, 0xFFFFFF, 0xD5DEEA, 1, text);
    ui_text(c, W / 2, 95 * u, 2.3f * u, 1, SOFT, 1, "км/ч");
    const Btn *k = find(b, n, B_CAR);
    round_button(c, g, k, INK, 0.6f, 0xFFFFFF);
    float x = k->x + k->w / 2, y = k->y + k->h / 2;
    icon_car(c, x, y - 1.8f * u, 4.6f * u, 0xFFFFFF);
    ui_text(c, x, y + 5.6f * u, 2.2f * u, 1, 0xFFFFFF, 1, "ВЫЙТИ");
    k = find(b, n, B_JUMP);
    round_button(c, g, k, ACCENT2, 0.55f, 0xFFE3A8);
    ui_text(c, k->x + k->w / 2, k->y + k->h / 2, 2.5f * u, 1, 0xFFFFFF, 1, "РУЧНИК");
    stick_draw(c, g);
    ui_text(c, 22 * u, 95 * u, 2.2f * u, 1, SOFT, 0.9f, "газ и руль");
}

/* вид с борта шахеда: прицельная рамка, высота, дальность до цели */
static void draw_uav_view(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f, W = (float)c.w, H = (float)c.h;
    bool blink = fmodf(g->clock, 0.8f) < 0.5f;
    char t[64];
    pause_slow(c, g, b, n);
    const Btn *k = find(b, n, B_UAVCAM);
    if (k) {
        round_button(c, g, k, 0x2A5E86, 0.8f, 0xA8D8FF);
        ui_text(c, k->x + k->w / 2, k->y + k->h / 2, 1.7f * u, 1, 0xFFFFFF, 1, "НАЗАД");
    }
    const uint32_t OSD = 0xE6FFEA;
    float cx = W / 2, cy = H / 2, r = 6.5f * u;
    if (g->uav_eta > 0) {
        for (int s = 0; s < 4; s++) { /* уголки рамки */
            float sx = s & 1 ? 1.0f : -1.0f, sy = s & 2 ? 1.0f : -1.0f;
            ui_line(c, cx + sx * r, cy + sy * r, cx + sx * (r - 2.6f * u), cy + sy * r, 0.35f * u, OSD, 0.9f);
            ui_line(c, cx + sx * r, cy + sy * r, cx + sx * r, cy + sy * (r - 2.6f * u), 0.35f * u, OSD, 0.9f);
        }
        ui_circle(c, cx, cy, 0.5f * u, OSD, 0.95f);
        ui_text(c, W / 2, 6 * u, 2.6f * u, 1, 0xFF6A4D, blink ? 1.0f : 0.55f, "ВИД С БОРТА · ШАХЕД");
        snprintf(t, sizeof t, "ДО ЦЕЛИ  %d м", (int)g->uav_range);
        ui_text(c, W / 2 - 30 * u, 90 * u, 3.0f * u, 1, OSD, 1, t);
        snprintf(t, sizeof t, "ВЫСОТА  %d м", (int)g->uav_alt);
        ui_text(c, W / 2 + 30 * u, 90 * u, 3.0f * u, 1, OSD, 1, t);
        snprintf(t, sizeof t, "УДАР ЧЕРЕЗ %.1f с", (double)g->uav_eta);
        ui_text(c, W / 2, 82 * u, 3.4f * u, 1, 0xFFFFFF, 1, t);
    } else {
        ui_text(c, W / 2, 14 * u, 4.2f * u, 1, 0xFF6A4D, blink ? 1.0f : 0.5f, "СВЯЗЬ ПОТЕРЯНА");
    }
    if (g->msg && g->msg_time > 0) ui_text(c, W / 2, 22 * u, 2.8f * u, 1, 0xFFFFFF, clampf(g->msg_time * 2, 0, 1), g->msg);
}

static void draw_play(Canvas c, const Game *g, const Btn *b, int n) {
    float u = c.h / 100.0f, W = (float)c.w, H = (float)c.h;
    if (win_panel(g)) {
        draw_win(c, g, b, n);
        return;
    }
    if (g->uav_view) {
        draw_uav_view(c, g, b, n);
        return;
    }
    if (g->piloting) {
        draw_flight(c, g, b, n);
        return;
    }
    if (g->driving) {
        draw_drive(c, g, b, n);
        return;
    }
    /* гранатомёт в руках: выезжает снизу и отскакивает при выстреле */
    if (g->tool == LAUNCHER && !g->tps) {
        float k = H / 720.0f, down = (1 - ease(g->raise)) * 30 * u, kick = g->recoil * g->recoil;
        ui_sprite(c, W / 2 + GUN_X * k + kick * 3.5f * u, GUN_Y * k + down + kick * 6 * u, k, GUN, GUN_W, GUN_H);
    }
    /* прицел */
    ui_circle(c, W / 2, H / 2, 0.55f * u, 0xFFFFFF, 0.95f);
    ui_ring(c, W / 2, H / 2, 2.0f * u, 0.3f * u, 0xFFFFFF, 0.45f);
    if (g->hit_mark > 0)
        for (int k = 0; k < 4; k++) {
            float sx = k & 1 ? 1.0f : -1.0f, sy = k & 2 ? 1.0f : -1.0f;
            ui_line(c, W / 2 + sx * 2.4f * u, H / 2 + sy * 2.4f * u, W / 2 + sx * 4.2f * u, H / 2 + sy * 4.2f * u, 0.5f * u, ACCENT, 0.95f);
        }
    /* сведения слева сверху */
    char text[64];
    ui_rect(c, 3 * u, 3 * u, 58 * u, g->level ? 20 * u : 16.5f * u, 2.6f * u, PANEL, INK, 0.62f);
    ui_text(c, 6 * u, 7.5f * u, 2.6f * u, 0, 0xFFFFFF, 1, LEVEL_NAMES[g->level]);
    if (g->world.stream) { /* большой город: процентов нет, считаем разбитые кубики */
        snprintf(text, sizeof text, "разбито: %d тыс.", g->percent);
        ui_text(c, 6 * u, 14 * u, 2.4f * u, 0, ACCENT, 1, text);
    } else {
        float done = g->percent / 100.0f, goal = g->level ? TARGET : 1.0f, bw = 40 * u;
        ui_rect(c, 6 * u, 12.6f * u, bw, 2.2f * u, 1.1f * u, 0x000000, 0x000000, 0.55f);
        float fill = clampf(done / goal, 0, 1) * bw;
        if (fill > 1) ui_rect(c, 6 * u, 12.6f * u, fill < 2.2f * u ? 2.2f * u : fill, 2.2f * u, 1.1f * u, 0xFFC44A, ACCENT2, 1);
        snprintf(text, sizeof text, "%d%%", g->percent);
        ui_text(c, 57.5f * u, 13.7f * u, 2.6f * u, 2, ACCENT, 1, text);
    }
    if (g->level) {
        char when[16];
        clock_text(when, sizeof when, (int)g->time);
        snprintf(text, sizeof text, "цель %d%%  ·  %s", (int)(TARGET * 100), when);
        ui_text(c, 6 * u, 19 * u, 2.2f * u, 0, SOFT, 1, text);
    }
    pause_slow(c, g, b, n);
    {
        char sd[48];
        float py = g->level ? 24.5f : 21;
        snprintf(sd, sizeof sd, "солдаты ПВО: %d", bots_alive(&g->world));
        ui_rect(c, 3 * u, py * u, 31 * u, 5 * u, 2.2f * u, PANEL, INK, 0.5f);
        ui_text(c, 5.5f * u, (py + 2.6f) * u, 2.2f * u, 0, g->shot_down ? ACCENT : SOFT, 1, sd);
        if (g->shot_down) {
            snprintf(sd, sizeof sd, "сбито: %d", g->shot_down);
            ui_text(c, 33 * u, (py + 2.6f) * u, 2.2f * u, 2, ACCENT, 1, sd);
        }
    }
    draw_uav(c, g);
    const Btn *k;
    float x, y;
    /* выбор инструмента */
    const int ammo[TOOLS] = {0, g->grenades, g->dynamite, g->rockets, g->salvos, g->shaheds};
    for (int i = 0; i < TOOLS; i++) {
        k = find(b, n, B_HAMMER + i);
        bool on = g->tool == i;
        ui_rect(c, k->x, k->y, k->w, k->h, 3 * u, on ? 0xFFC44A : PANEL, on ? ACCENT2 : INK, on ? 0.95f : 0.55f);
        ui_frame(c, k->x, k->y, k->w, k->h, 3 * u, 0.35f * u, 0xFFFFFF, on ? 0.75f : 0.2f);
        icon_tool(c, i, k->x + k->w / 2, k->y + (i ? 5.8f : 7) * u, 4.6f * u, 0xFFFFFF, 1);
        if (i) {
            snprintf(text, sizeof text, "%d", ammo[i]);
            ui_text(c, k->x + k->w / 2, k->y + 11.6f * u, 2.2f * u, 1, 0xFFFFFF, 1, text);
        }
    }
    /* действие и прыжок */
    k = find(b, n, B_USE);
    round_button(c, g, k, ACCENT2, 0.55f, 0xFFE3A8);
    x = k->x + k->w / 2;
    y = k->y + k->h / 2;
    icon_tool(c, g->tool, x, y - 1.8f * u, 5.8f * u, 0xFFFFFF, 1);
    ui_text(c, x, y + 7 * u, 2.3f * u, 1, 0xFFFFFF, 1, g->tool == HAMMER ? "УДАР" : g->tool == GRENADE ? "БРОСОК" : g->tool == LAUNCHER ? "ОГОНЬ" : g->tool == SALVO ? "ЗАЛП" : g->tool == SHAHED ? "ЗАПУСК" : "СТАВИТЬ");
    k = find(b, n, B_JUMP);
    round_button(c, g, k, INK, 0.5f, 0xFFFFFF);
    x = k->x + k->w / 2;
    y = k->y + k->h / 2;
    ui_triangle(c, x - 3.6f * u, y + 0.2f * u, x + 3.6f * u, y + 0.2f * u, x, y - 4 * u, 0xFFFFFF, 0.95f);
    ui_rect(c, x - 3.6f * u, y + 2.2f * u, 7.2f * u, 1.2f * u, 0.6f * u, 0xFFFFFF, 0xFFFFFF, 0.95f);
    if ((k = find(b, n, B_DETONATE))) {
        round_button(c, g, k, RED, 0.8f, 0xFFC0B5);
        x = k->x + k->w / 2;
        y = k->y + k->h / 2;
        ui_text(c, x, y, 2.5f * u, 1, 0xFFFFFF, 1, "ВЗРЫВ");
    }
    if ((k = find(b, n, B_UAVCAM))) {
        round_button(c, g, k, 0xB03020, 0.82f, 0xFFB0A0);
        x = k->x + k->w / 2;
        y = k->y + k->h / 2;
        ui_text(c, x, y, 2.0f * u, 1, 0xFFFFFF, 1, "ВИД");
    }
    if ((k = find(b, n, B_DRONE))) {
        round_button(c, g, k, 0x2A5E86, 0.78f, 0xA8D8FF);
        x = k->x + k->w / 2;
        y = k->y + k->h / 2;
        icon_drone(c, x, y - 1.2f * u, 3.4f * u, 0xFFFFFF);
        ui_text(c, x, y + 4.4f * u, 1.9f * u, 1, 0xFFFFFF, 1, g->world.drone.on ? "ДРОН" : "ДРОН+");
    }
    if ((k = find(b, n, B_VIEW))) {
        round_button(c, g, k, g->tps ? 0x2A5E86 : INK, g->tps ? 0.8f : 0.55f, g->tps ? 0xA8D8FF : 0xFFFFFF);
        x = k->x + k->w / 2;
        y = k->y + k->h / 2;
        if (g->tps) { /* человечек */
            ui_circle(c, x, y - 3.0f * u, 1.5f * u, 0xFFFFFF, 1);
            ui_rect(c, x - 1.7f * u, y - 1.1f * u, 3.4f * u, 3.4f * u, 0.7f * u, 0xFFFFFF, 0xFFFFFF, 1);
            ui_rect(c, x - 1.7f * u, y + 2.4f * u, 1.4f * u, 2.2f * u, 0.4f * u, 0xFFFFFF, 0xFFFFFF, 1);
            ui_rect(c, x + 0.3f * u, y + 2.4f * u, 1.4f * u, 2.2f * u, 0.4f * u, 0xFFFFFF, 0xFFFFFF, 1);
        } else { /* глаз */
            ui_ring(c, x, y - 0.4f * u, 3.2f * u, 0.6f * u, 0xFFFFFF, 1);
            ui_circle(c, x, y - 0.4f * u, 1.3f * u, 0xFFFFFF, 1);
            ui_text(c, x, y + 4.6f * u, 1.7f * u, 1, 0xFFFFFF, 1, "1 ЛИЦО");
        }
        if (g->tps) ui_text(c, x, y + 5.4f * u, 1.7f * u, 1, 0xFFFFFF, 1, "3 ЛИЦО");
    }
    if ((k = find(b, n, B_CAR))) {
        round_button(c, g, k, 0x1E6FD0, 0.8f, 0x9FD0FF);
        x = k->x + k->w / 2;
        y = k->y + k->h / 2;
        icon_car(c, x, y - 1.6f * u, 4.2f * u, 0xFFFFFF);
        ui_text(c, x, y + 4.8f * u, 2.1f * u, 1, 0xFFFFFF, 1, "СЕСТЬ");
    }
    stick_draw(c, g);
    {   /* здоровье */
        float f = clampf(g->hp / PLAYER_HP, 0, 1), bw = 34 * u, bx = W / 2 - bw / 2, by = 91.5f * u;
        uint32_t col = f > 0.5f ? 0x59D36B : f > 0.25f ? 0xF2B43A : RED;
        ui_rect(c, bx - 1.2f * u, by - 1.2f * u, bw + 2.4f * u, 4.6f * u, 2.3f * u, PANEL, INK, 0.72f);
        if (f > 0.01f) ui_rect(c, bx, by, bw * f > 2.2f * u ? bw * f : 2.2f * u, 2.2f * u, 1.1f * u, col, col, 1);
        snprintf(text, sizeof text, "%d", (int)ceilf(g->hp));
        ui_text(c, bx + bw + 3 * u, by + 1.1f * u, 2.6f * u, 0, 0xFFFFFF, 1, text);
        ui_text(c, bx - 3 * u, by + 1.1f * u, 2.2f * u, 2, SOFT, 1, "HP");
    }
    if (g->hurt > 0) ui_rect(c, 0, 0, W, H, 0, RED, RED, 0.3f * g->hurt);
    if (g->hp <= 0) {
        ui_rect(c, 0, 0, W, H, 0, 0x300000, 0x300000, 0.6f * clampf(g->dead_time * 2, 0, 1));
        ui_text(c, W / 2, H / 2, 6 * u, 1, 0xFFFFFF, clampf(g->dead_time * 2, 0, 1), "ВЫ ПОТЕРЯЛИ СОЗНАНИЕ");
    }
    if (g->time_in < 6) ui_text(c, W / 2, 30 * u, 2.6f * u, 1, 0xFFFFFF, clampf((6 - g->time_in) * 1.5f, 0, 1), "Слева — ходить, справа — смотреть");
}

void screens_draw(Game *g, uint32_t *buf, int w, int h) {
    Canvas c = {buf, w, h};
    Btn b[24];
    int n = screens_layout(g, b);
    switch (g->screen) {
    case SCR_MENU: draw_menu(c, g, b, n); break;
    case SCR_MAPS: draw_maps(c, g, b, n); break;
    case SCR_SETTINGS: draw_settings(c, g, b, n); break;
    case SCR_PAUSE: draw_pause(c, g, b, n); break;
    case SCR_PLAY: draw_play(c, g, b, n); break;
    }
}

/* по этому числу видно, изменилась ли картинка интерфейса */
uint32_t game_hud_stamp(Game *g, int w, int h) {
    g->w = w;
    g->h = h;
    uint32_t s = 2166136261u;
#define MIX(v) s = (s ^ (uint32_t)(v)) * 16777619u
    MIX(w); MIX(h); MIX(g->screen); MIX(g->level); MIX(g->tool); MIX(g->grenades); MIX(g->dynamite); MIX(g->nplaced);
    MIX(g->won); MIX(win_panel(g)); MIX(g->driving); MIX(g->near_car > 0); MIX(g->piloting); MIX(g->world.drone.on);
    if (g->piloting) { /* картинка живая: горизонт, цифры и прицел обновляем двадцать раз в секунду */
        const Drone *d = &g->world.drone;
        MIX((int)(g->clock * 30)); MIX(d->mode); MIX(d->tilt); MIX(d->rth); MIX(g->charges); MIX(g->msg_time > 0);
        MIX(drone_rates(d)); MIX(g->race_on); MIX(g->race_next); MIX(drone_upside_down(&g->world));
        MIX((int)(d->battery * 100)); MIX((int)(d->hp)); MIX((int)(d->signal * 20));
    }
    if (g->driving) {
        const Car *car = &g->world.car[g->driving - 1];
        MIX((int)(fabsf(car->speed) * 1.3f)); MIX((int)car->hp); MIX(car->flooded > 0.7f);
    } MIX(g->rockets); MIX(g->salvos); MIX(g->uav_view); MIX((int)(g->uav_range)); MIX(g->shaheds); MIX(bots_alive(&g->world)); MIX(g->shot_down); MIX(g->uav_alert > 0); MIX((int)(g->clock * 4)); MIX((int)(g->uav_eta * 10)); MIX(g->world.drone.on && g->world.drone.armed); MIX((int)(g->recoil * 40)); MIX((int)(g->raise * 40)); MIX(g->slow); MIX((int)ceilf(g->hp)); MIX((int)(g->hurt * 20)); MIX(g->hp <= 0); MIX((int)(g->dead_time * 20)); MIX(g->tps); MIX(g->percent); MIX((int)g->time); MIX(g->hit_mark > 0);
    MIX(g->set.sound); MIX(g->set.music); MIX(g->set.quality); MIX(g->set.rays); MIX(g->set.sense); MIX(g->set.level);
    for (int i = 0; i < g->nheld; i++) MIX(g->held[i].b);
    MIX(g->moving);
    if (g->moving) { MIX((int)g->move_start[0]); MIX((int)g->move_start[1]); MIX((int)g->move_now[0]); MIX((int)g->move_now[1]); }
    /* пока идёт появление, перерисовываем каждый кадр */
    if (g->screen_time < 1.0f) MIX((int)(g->screen_time * 1000));
    if (win_panel(g) && g->win_time < 4.5f && g->win_time > 3.5f) MIX((int)(g->win_time * 1000));
    if (g->screen == SCR_PLAY && g->time_in < 6.2f) MIX((int)(g->time_in * 8));
    return s ? s : 1;
}
