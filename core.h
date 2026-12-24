#pragma once
#include "game.h"
#define SX 512
#define SY 64
#define SZ 512
#define VOL (SX * SY * SZ)
#define GROUND 2
#define LINE (GROUND + 6)
#define MAX_DEBRIS 700
#define MAX_SMOKE 110
#define FOV 0.72f
/* full: направления заданы целиком (полёт кувырками), иначе из yaw, pitch и roll */
typedef struct { float pos[3], yaw, pitch, roll; bool full; float f[3], r[3], u[3]; float fov; /* 0 — обычный */ } Camera;
#define IDX(x, y, z) ((x) + (z) * SX + (y) * SX * SZ)
enum { AIR, EARTH, BRICK, CONCRETE, WOOD, METAL, GLASS, ROOF, CHARGE,
       GRASS, ASPHALT, MARK, SIDEWALK, PARQUET, TILE, CARPET, SAND, DIRT, PLASTER, PLASTER_Y, PLASTER_B, PLASTER_G,
       DARKWOOD, WHITE, BLACK, RED, BLUE, GREEN, YELLOW, LEAF, TRUNK, BOOKS, GOODS, WATER, LAMP, LAMPGLASS, ROOFRED,
       BURNING, BARREL, MATERIALS };
#define MAX_BODIES 64
#define SLOT 32 /* наибольший размер куска по каждой оси */
#define MAX_BURN 500
#define MAX_EVENTS 48
#define MAX_LAMPS 128
#define MAX_REGIONS 400
#define MAX_CARS 28
#define MAX_WET 260000      /* клеток с водой */
#define MAX_SOURCES 40
#define CAR_W 7
#define CAR_H 7
#define CAR_D 15
typedef struct { int x0, z0, x1, z1; float limit; } Region;

typedef struct { float pos[3], vel[3], life; uint8_t mat; } Debris;
typedef struct { float pos[3], vel[3], radius, life, max; bool fire; } Puff;
typedef struct { float pos[3], life; } Flash;
/* твёрдое тело: кусок постройки со своей воксельной сеткой */
typedef struct {
    bool used, asleep;
    int w, h, d, count;
    uint8_t *vox;          /* x + y*w + z*w*h */
    float com[3];          /* центр масс в клетках своей сетки */
    float pos[3], q[4];    /* где центр масс в мире и поворот */
    float vel[3], ang[3];
    float mass, inv_mass, inv_local[9], inv_world[9], rot[9];
    float lo[3], hi[3];    /* рамка в мире */
    float *pts;            /* точки для столкновений, от центра масс */
    int npts, contacts;
    float still, age, check;
    uint32_t version;      /* растёт, когда меняется форма */
    int gen;               /* сколько раз уже раскалывалось */
    float push[3], turn[3]; /* выталкивание из проникновения */
    int car;               /* номер машины + 1, у обычных кусков 0 */
    bool scooter;          /* самокат или скутер: колёса друг за другом по центру */
    bool drone;            /* это дрон игрока: им управляет drone.c */
    bool bot;              /* солдат: стоит и ходит сам, им управляет drone.c */
    bool uav;              /* дрон-камикадзе: летит по прямой, им управляет drone.c */
    float wet;             /* какая часть куска под водой */
} Body;
/* пожарный гидрант: пока цел, молчит; сломанный бьёт фонтаном, пока не кончится запас */
typedef struct { int x, y, z, left; bool on; float spray; } Source;
enum { CAR_NONE, CAR_PARKED, CAR_LIVE };
typedef struct {
    uint8_t state, paint, heading, type; /* type: вид машины VT_*; heading: куда смотрит нос припаркованной: -z, -x, +z, +x */
    bool driven, dead, handbrake, boom, ai; /* ai: едет сам по трассе */
    int x, z, body;
    float hp, gas, steer, angle;   /* angle — поворот передних колёс */
    float flooded, hit_wait, smoke_wait, over, still, speed, grounded, want_speed, stuck;
    float lane;                    /* ai: мировой z оси полосы, по которой едет машина */
    uint8_t wheels;                /* какие колёса на месте: биты 0..3 */
} Car;
/* дрон: четырёхлопастный квадрокоптер из кубиков; один на игрока */
#define DRONE_W 5
#define DRONE_H 2
#define DRONE_D 5
#define DRONE_RANGE 260.0f /* дальше этого связь пропадает */
enum { DM_AUTO, DM_STAB, DM_ACRO, DM_MODES };
enum { DR_NONE, DR_CRASH, DR_WATER, DR_BLAST, DR_SHOT, DR_SELF };
typedef struct {
    bool on, armed, controlled, rth, forced, landed, broke;
    uint8_t mode, tilt;            /* режим полёта и угол камеры */
    int body, reason;
    float hp, battery, signal;     /* корпус 0..100, заряд и связь 0..1 */
    float roll, pitch, yaw, thr;   /* стики -1..1 */
    float pilot[3], home[3];       /* где стоит пилот и куда возвращаться */
    float hold[3];
    bool holding, holding_y;
    float idle, age, thrust, rth_alt, still, dust, low_signal, check, heading;
    float unstick, esc[2];
    int esc_n, esc_i;
    float flip, flip_dir;           /* идёт переворот «черепахой» */
    int rates;                     /* профиль чувствительности стиков: 0 мягко, 1 средне, 2 резко */
    bool jam;                      /* заклинило: сказать игроку */         /* застрял в ветках или под навесом: отходим в сторону */
    int failsafe;                  /* почему возврат принудительный: 1 заряд, 2 связь */
    int phase;                     /* возврат: 0 набор высоты, 1 полёт, 2 посадка */
} Drone;
#define MAX_UAV 3
#define UAV_SPEED 62.0f /* кубиков в секунду */
typedef struct { bool on; int body; float pos[3], dir[3], target[3], age, hp; } Uav; /* дрон-камикадзе: прямой заход на цель */
#define MAX_BOTS 12
/* солдат ПВО: смотрит, ходит по тротуару, стреляет очередями по шахедам и дрону */
enum { BS_PATROL, BS_POST, BS_ENGAGE, BS_COVER };
typedef struct {
    bool on; int body; float pos[3], yaw, hp, fire_wait, burst, walk, dir[2], home[3], seen; int target;
    uint8_t state; bool crouched;
    float skill, track, reload, rest, scare, phase, speed, recoil, point, lost, go[2], leash, look;
    int ammo; uint32_t pose;
} Bot; /* солдат ПВО: умеет ходить, бегать, приседать, целиться, перезаряжаться и прятаться от взрыва */
typedef struct { int i; float time, life; uint8_t was; } Burn;
enum { EV_BREAK, EV_BLAST, EV_IMPACT, EV_IGNITE, EV_SPLASH, EV_SHOT, EV_FOOT };
typedef struct { uint8_t kind, mat; float pos[3], power; } Event;
typedef struct { float pos[3], delay; } Pending;
typedef struct {
    uint8_t v[VOL];
    Body body[MAX_BODIES];
    uint32_t version;
    Burn burn[MAX_BURN];
    int nburn;
    float burn_tick, settle_wait;
    bool burnt;
    Event event[MAX_EVENTS];
    int nevent;
    Pending pending[16];
    int npending;
    Debris debris[MAX_DEBRIS];
    Puff smoke[MAX_SMOKE];
    Flash flash[3];
    int ndebris, nsmoke, nflash, top, initial_high;
    uint32_t rng;
    bool dirty;
    Region region[MAX_REGIONS];
    int nregions, lamp[MAX_LAMPS][3], nlamps;
    float sun[3];
    uint8_t ground;
    /* вода: уровень 0..8 в пустых клетках, список мокрых клеток */
    uint8_t water[VOL];
    uint8_t listed[VOL / 8];
    int wet[MAX_WET], nwet;
    float water_wait;
    uint32_t water_tick;
    Source source[MAX_SOURCES];
    int nsource;
    Car car[MAX_CARS];
    int ncar;
    Drone drone;
    Uav uav[MAX_UAV];
    Bot bot[MAX_BOTS];
    int uav_shot, bots_lost, bots_shots; /* сбито шахедов, потеряно солдат, выстрелов очередями: игра забирает и обнуляет */
    float alarm, threat[3];            /* тревога: сколько секунд ещё; где в последний раз видели угрозу */
    bool fog_on;                       /* у края подгружаемого окна город тонет в дымке */
    float fog[4];                      /* x0, z0, x1, z1: где дымка кончается, в клетках окна */
    bool stream;                       /* мир подгружается кусками: окно сдвигается за игроком */
    int ox, oz;                        /* где окно стоит в большом мире (кратно куску), в клетках */
    int uav_boom; /* сколько камикадзе взорвалось с прошлого раза: игра пересчитывает обрушения */
} World;

static inline bool inside(int x, int y, int z) {
    return x >= 0 && y >= 0 && z >= 0 && x < SX && y < SY && z < SZ;
}
static inline uint8_t get_voxel(const World *w, int x, int y, int z) {
    return inside(x, y, z) ? w->v[IDX(x, y, z)] : AIR;
}
static inline float clampf(float v, float a, float b) { return v < a ? a : v > b ? b : v; }

/* физика */
void emit(World *, int kind, const float pos[3], float power, uint8_t mat);
void settle_loose(World *);
void phys_reset(World *);
float phys_step(World *, float dt);
void phys_blast(World *, const float c[3], float r);
void phys_wake(World *, const float c[3], float r);
typedef struct { bool ok; float t; int body, cell[3], axis; uint8_t mat; float n[3], local[3]; } BodyHit;
BodyHit body_ray(const World *, const float o[3], const float d[3], float max, bool through_glass);
void body_carve(World *, int body, const float at[3], float r, const float push[3]);
bool body_solid(const World *, const float p[3]);
int bodies_awake(const World *);
void spawn_debris(World *, const float at[3], uint8_t mat, const float from[3], float power);
void puff(World *, const float at[3], float spread, float radius, bool fire);
void ignite(World *, int index);
bool flammable(uint8_t);
void break_voxel(World *, int index);
uint32_t rng_next(World *);
float rng_f(World *);
void world_reset(World *);

/* вода */
#define WATER_FULL 8
void water_reset(World *);
void water_rebuild(World *); /* после сдвига окна: заново собрать список мокрых клеток */
void water_put(World *, int x, int y, int z, int level);
void water_box(World *, int x0, int y0, int z0, int x1, int y1, int z1);
void water_source(World *, int x, int y, int z, int amount);
void water_step(World *, float dt);
bool water_at(const World *, const float p[3]);
void water_flow(const World *, const float p[3], float out[2]);
void water_splash(World *, const float c[3], float r);

/* машины */
enum { VT_SEDAN, VT_SPORT, VT_JEEP, VT_PICKUP, VT_VAN, VT_TAXI, VT_POLICE, VT_AMBULANCE, VT_FIRE, VT_TRUCK, VT_BUS, VT_SCOOTER, VT_MOPED, VT_COUNT };
typedef struct { const char *name; uint8_t paint; float power, top, grip; } VType;
extern const VType VTYPES[VT_COUNT];
uint32_t car_paint_rgb(uint8_t paint);
void car_model(uint8_t out[CAR_D][CAR_H][CAR_W], uint8_t paint, int type);
int car_register(World *, int x, int z, uint8_t paint, int heading);
int car_register_type(World *, int x, int z, uint8_t paint, int heading, int type);
void car_place(World *, int car);                 /* поставить припаркованную в сетку мира */
bool car_wake(World *, int car);                  /* из кубиков мира — в живую машину */
void car_forces(World *, float dt);               /* подвеска, колёса, таран — каждый шаг физики */
void car_update(World *, float dt);
void car_hit(World *, int car, const float at[3], float speed);
void car_carve(World *, int body, const float at[3], float r, const float push[3]);
void car_blast(World *, const float c[3], float r);
bool car_center(const World *, int car, float out[3]);
bool car_supported(const World *, const Body *);
/* дрон */
bool drone_spawn(World *, const float pos[3], float yaw);
void drone_forces(World *, float dt);   /* тяга и стабилизация — каждый шаг физики */
void drone_update(World *, float dt);
void drone_hit(World *, const float at[3], float speed);
void drone_blast(World *, const float c[3], float r);
void drone_camera(const World *, Camera *);
bool drone_center(const World *, float out[3]);
bool drone_free(const World *, const float pos[3]); /* помещается ли дрон */
void drone_arm(World *, bool on);
bool drone_self_destruct(World *); /* подрыв своего дрона пилотом: он разлетается, точку взрыва игра берёт до вызова */
void drone_return(World *, bool on, bool forced);
void drone_attitude(const World *, float *roll, float *pitch);
void bots_spawn(World *, const int spots[][2], int n); /* расставить солдат */
void bots_update(World *, float dt);
void bot_blast(World *, const float c[3], float r);
int bots_alive(const World *);
void bots_clear(World *); /* убрать всех солдат без взрыва (для испытаний) */
bool uav_launch(World *, const float target[3], const float away[2]); /* запустить камикадзе на точку */
void uav_update(World *, float dt);
int uav_nearest(const World *, const float from[3], float *dist, float *eta); /* ближайший в воздухе: номер или -1 */
const char *drone_mode_name(int mode);
int drone_rates(const Drone *);
const char *drone_rates_name(const Drone *);
void drone_flip(World *); /* «черепаха»: перевернуть дрон, лежащий вверх колёсами */
bool drone_upside_down(const World *);
int drone_tilt_deg(int index); /* угол камеры в градусах */
int body_spawn(World *, const uint8_t *vox, int w, int h, int d, const float origin[3], const float q[4], int car);
void body_reshape(World *, int body);
void body_set_voxels(World *, int body, const uint8_t *vox); /* сменить кадр фигурки: размеры и центр масс те же */
void body_move(World *, int body, const float pos[3], const float q[4]); /* поставить и обнулить скорость */
void body_free(World *, int body);             /* форма изменилась: пересчитать массу и точки */
int prune(World *);
void region_seal(World *, int r); /* посчитать предел нагрузки области */
/* подгрузка мира кусками 128×128: окно SX×SZ движется по большому городу */
#define CH 128
#define CHUNK_X0 (-8)
#define CHUNK_X1 14
#define CHUNK_Z0 (-6)
#define CHUNK_Z1 9
/* скоростная трасса идёт с запада на восток по ряду кусков HWY_CZ, сразу к югу от старого городка */
#define HWY_CZ 3
float hwy_lane_z(int dir, int lane); /* z середины полосы в мировых координатах: dir 0 — на восток (+x), 1 — на запад */
void traffic_update(World *, const float focus[3], float dt);
int traffic_count(const World *);
void stream_begin(World *);               /* окно стоит в начале города, хранилище пусто */
void stream_end(void);
bool stream_shift(World *, int dcx, int dcz); /* сдвинуть окно на куски; сущностям нужно перевести координаты */
int stream_stored(void);                  /* сколько кусков лежит в хранилище */
size_t stream_bytes(void);
void gen_chunk(World *, int gcx, int gcz, int bx, int bz); /* town.c: построить кусок города в окне */
void world_translate(World *, int dx, int dz);            /* сдвинуть все сущности на (-dx, -dz) клеток */
void build_town(World *);
const uint8_t *font_glyph(uint32_t);
uint32_t font_next(const char **);
void set_voxel(World *, int, int, int, uint8_t);
void fill(World *, int, int, int, int, int, int, uint8_t);
void seal(World *);
int count_high(const World *);
float demolished(const World *);
int blast(World *, const float c[3], float r);
void after_damage(World *);
float world_step(World *, float dt);

/* рендер */
typedef struct { bool ok; float t; int cell[3], axis; uint8_t mat; bool body; float n[3], local[3]; } Hit;
typedef struct Frame Frame;
typedef struct { const World *world; Camera cam; bool rays; int ngrenades; float grenade[8][3]; int quality; bool blur; bool rocket[8]; bool under; float analog, noise; /* вид «с борта»: сила аналоговой картинки и помех */
    bool figure; float fig_pos[3], fig_side[3], fig_ahead[3], fig_swing; /* фигурка игрока при виде от третьего лица */ } View;
void game_view(Game *, View *);
void game_hud(Game *, uint32_t *buf, int w, int h);
void material_color(uint8_t, float[3]);
Frame *frame_new(void);
void camera_basis(const Camera *, float f[3], float r[3], float u[3]);
Hit cast_ray(const World *, const uint8_t *blocks, const float o[3], const float d[3], float max, bool through_glass);
void render(const World *, const Camera *, int w, int h, uint32_t *buf, Frame *, int threads, bool rays);
void render_point(const Camera *, int w, int h, uint32_t *buf, const Frame *, const float p[3], float size, const float c[3]);
uint32_t rgb(float r, float g, float b);
void make_blocks(const World *, uint8_t *);

int text_width(const char *, int scale);
void draw_text(uint32_t *buf, int w, int h, int x, int y, int scale, uint32_t color, const char *);
