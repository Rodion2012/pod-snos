/* Общее для правил (game.c) и экранов (screens.c). */
#pragma once
#include "core.h"

#define TARGET 0.80f
#define PLAYER_HP 100.0f
#define EYE 5.0f      /* глаза над ногами */
#define TPS_DIST 15.0f
#define LEVELS 4
enum { HAMMER, GRENADE, DYNAMITE, LAUNCHER, SALVO, SHAHED, TOOLS };
#define MENU_TOOLS 5 /* в меню оружия шахеда нет: он остался в движке только для испытаний */
#define SALVO_SIZE 12 /* ракет в одном залпе СЗО */
enum { SCR_MENU, SCR_MAPS, SCR_SETTINGS, SCR_PLAY, SCR_PAUSE };
enum { Q_AUTO, Q_FAST, Q_NICE };
#define RINGS 8
#define RING_R 7.0f /* радиус кольца в кубиках: дрон шириной 5 проходит свободно */
typedef struct { float pos[3], vel[3], fuse; bool rocket; float trail; bool small; /* ракета залпа: взрыв поменьше */ } Grenade;
typedef struct {
    int sound, music, quality, rays, sense, level;
    int best[LEVELS]; /* лучшее время в секундах, 0 — ещё нет */
} Settings;
typedef struct { int b; float x, y, w, h; } Btn;
#define MAX_BTN 14

struct Game {
    World world;
    Settings set;
    char save_path[256];
    int screen, back_to; /* back_to — куда вернуться из настроек */
    int level;
    Camera cam;
    float vy, cooldown, shake, time, clock, screen_time, orbit;
    float step_walk, win_time;
    bool on_ground, won, slow;
    int tool, grenades, dynamite;
    int placed[8][3], nplaced;
    Grenade flying[8];
    int nflying;
    int move_id, look_id;
    bool moving, looking;
    float move_start[2], move_now[2], look_at[2];
    struct { int id, b; } held[16];
    Pad pad;                        /* последнее состояние геймпада */
    bool pad_used;                  /* геймпадом уже пользовались: показываем рамку выбора */
    int focus;                      /* какая кнопка выбрана в меню (по геймпаду) */
    float pad_nav;                  /* повтор при удержании крестовины */
    int nheld, w, h;
    Frame *frame;
    float hit_mark, time_in, percent_wait;
    int percent;
    long destroyed;                    /* сколько кубиков разбито в большом городе (уровень 0) */
    int last_high;
    bool rebase;                       /* после сдвига окна счёт кубиков начинается заново */
    int rockets, salvos, shaheds;
    int salvo_left;                    /* сколько ракет залпа ещё не улетело */
    float salvo_wait, salvo_aim[3], salvo_from[3], salvo_right[3];
    float recoil, raise; /* гранатомёт в руках: отдача и появление */
    int driving, near_car;            /* номер машины + 1 */
    float cam_dist, look_idle, seen_yaw, seen_pitch;
    bool swimming;
    float hp, hurt, invuln, calm, dead_time, safe[3], safe_wait, coyote; /* здоровье игрока, красная вспышка, неуязвимость после удара, последнее безопасное место */
    float walk_phase, walk_amp, tp_dist; /* шаг фигурки и расстояние камеры за спиной */
    bool tps, safe_ok;                  /* вид от третьего лица */
    bool veh_open;                      /* открыто меню транспорта */
    float boom_arm;                     /* первое нажатие «подрыв» взводит кнопку на пару секунд */
    int spawned;                        /* сколько машин вызвано за уровень (для разных цветов) */
    /* дрон: смотрим его камерой, слева стик тяги и рыскания, справа — наклона */
    bool piloting;
    int charges;
    Camera pilot_cam;
    float look_start[2], look_now[2];
    const char *msg;
    char msg_buf[64]; /* текст сообщения копируем: строки с числами собираются на стеке */
    float msg_time, drop_wait, sight[3];
    bool sight_ok;
    float fov_now, noise_now, burst, last_hp, flight_time, top_speed; /* картинка с борта и счётчики полёта */
    int shot_down, soldiers_lost;      /* сколько шахедов сбили солдаты и сколько солдат потеряно за уровень */
    bool uav_view;                     /* камера на борту шахеда */
    float uav_view_hold, uav_range, uav_alt;
    Camera uav_cam;
    float uav_eta, uav_dist;           /* до удара ближайшего шахеда, с; 0 — нет */
    float uav_alert;                   /* «опасность БПЛА»: сколько ещё показывать тревогу после запуска */
    bool race_on, race_done; /* гонка по кольцам */
    int race_next;
    float race_time, race_best, race_flash, race_side, race_start;
    float ring[RINGS][3], ring_n[RINGS][3];
};

extern const char *const LEVEL_NAMES[LEVELS];
void game_load(Game *, int level);
void game_use_tool(Game *);
void game_detonate(Game *);
void game_jump(Game *);
void game_view_toggle(Game *);   /* вид от первого/третьего лица */
void game_hurt(Game *, float dmg);
void game_drone_detonate(Game *);          /* подрыв своего дрона в полёте */
void game_teleport(Game *, float gx, float gz, float yaw);
void game_travel(Game *);                  /* из города на трассу и обратно */
bool game_on_highway(const Game *);
void game_spawn_vehicle(Game *, int type); /* поставить машину впереди и сразу сесть */
void game_toggle_slow(Game *);
void game_car(Game *); /* сесть в машину или выйти */
void game_drone(Game *);        /* взять управление дроном или вернуться к себе */
void game_drone_mode(Game *);
void game_drone_tilt(Game *);
void game_drone_return(Game *);
void game_drone_drop(Game *);
void game_drone_rates(Game *); /* профиль чувствительности стиков */
void game_uav_view(Game *);   /* включить/выключить вид с борта шахеда */
void game_drone_flip(Game *);  /* перевернуть дрон, лежащий вверх колёсами */
void game_race(Game *);        /* гонка по кольцам: начать или отменить */
bool game_sight(const Game *, float out[3]); /* куда упадёт заряд, если бросить сейчас */
void game_save(const Game *);

/* экраны */
void screens_touch(Game *, Touch);
#define PAD_ID 900 /* номер «пальца» геймпада */
void screens_draw(Game *, uint32_t *buf, int w, int h);
void screens_go(Game *, int screen);
int screens_layout(const Game *, Btn out[24]);
