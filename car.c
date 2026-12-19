/* Машины. Припаркованная — это обычные кубики мира; стоит сесть в неё или взорвать рядом,
   она превращается в твёрдое тело на четырёх колёсах с подвеской. Бьётся, мнётся, горит, тонет. */
#include "core.h"

#define SPRING 2.85f /* длина луча подвески: 2.5 до земли и ход пружины */
#define MOUNT 2.5f

static inline void mv(const float *m, const float *v, float *o) {
    for (int k = 0; k < 3; k++) o[k] = m[k * 3] * v[0] + m[k * 3 + 1] * v[1] + m[k * 3 + 2] * v[2];
}
static inline void mtv(const float *m, const float *v, float *o) {
    for (int k = 0; k < 3; k++) o[k] = m[k] * v[0] + m[3 + k] * v[1] + m[6 + k] * v[2];
}
static inline float dot(const float *a, const float *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
static inline void cross(const float *a, const float *b, float *o) {
    o[0] = a[1] * b[2] - a[2] * b[1];
    o[1] = a[2] * b[0] - a[0] * b[2];
    o[2] = a[0] * b[1] - a[1] * b[0];
}

/* виды машин: все помещаются в одну сетку 7×7×15 с теми же местами колёс, поэтому физика у них общая, а характер разный */
const VType VTYPES[VT_COUNT] = {
    /* имя,           краска, мощность, скорость, сцепление */
    {"СЕДАН",         BLUE,   1.00f, 52, 1.00f},
    {"СПОРТКАР",      RED,    1.40f, 72, 1.20f},
    {"ВНЕДОРОЖНИК",   GREEN,  1.15f, 46, 1.25f},
    {"ПИКАП",         YELLOW, 1.05f, 50, 1.05f},
    {"ФУРГОН",        WHITE,  0.85f, 44, 0.95f},
    {"ТАКСИ",         YELLOW, 1.05f, 54, 1.00f},
    {"ПОЛИЦИЯ",       WHITE,  1.30f, 64, 1.10f},
    {"СКОРАЯ",        WHITE,  0.95f, 50, 1.00f},
    {"ПОЖАРНАЯ",      RED,    0.80f, 40, 0.95f},
    {"ГРУЗОВИК",      BLUE,   0.75f, 40, 0.95f},
    {"МАРШРУТКА",     YELLOW, 0.80f, 42, 0.95f},
    {"САМОКАТ",       GREEN,  1.25f, 34, 0.90f},
    {"ЭЛЕКТРОСКУТЕР", RED,    1.45f, 48, 1.00f},
};
static bool is_scooter(int type) { return type == VT_SCOOTER || type == VT_MOPED; }

/* цвет краски для значка в меню */
uint32_t car_paint_rgb(uint8_t m) {
    switch (m) {
    case RED: return 0xD8402F;
    case BLUE: return 0x2F6FD0;
    case GREEN: return 0x3E9A52;
    case YELLOW: return 0xE8B823;
    case WHITE: return 0xE8ECF1;
    default: return 0xB0B8C4;
    }
}

static void wheels_and_axles(uint8_t m[CAR_D][CAR_H][CAR_W]) {
#define C(a0, y0, b0, a1, y1, b1, mat) \
    for (int b = b0; b <= b1; b++) for (int y = y0; y <= y1; y++) for (int a = a0; a <= a1; a++) m[b][y][a] = mat
    for (int w = 1; w <= 11; w += 10) {
        C(0, 0, w, 0, 1, w + 2, BLACK);
        C(6, 0, w, 6, 1, w + 2, BLACK);
        C(1, 1, w + 1, 5, 1, w + 1, METAL);
    }
#undef C
}

void car_model(uint8_t m[CAR_D][CAR_H][CAR_W], uint8_t paint, int type) {
    memset(m, AIR, CAR_D * CAR_H * CAR_W);
    if (!is_scooter(type)) wheels_and_axles(m);
#define C(a0, y0, b0, a1, y1, b1, mat) \
    for (int b = b0; b <= b1; b++) for (int y = y0; y <= y1; y++) for (int a = a0; a <= a1; a++) m[b][y][a] = mat
    switch (type) {
    case VT_SCOOTER: /* электросамокат: колёса друг за другом, площадка с батареей, стойка и руль */
        C(3, 0, 1, 3, 1, 3, BLACK); C(3, 0, 11, 3, 1, 13, BLACK); /* колёса */
        C(3, 1, 2, 3, 1, 2, METAL); C(3, 1, 12, 3, 1, 12, METAL); /* оси */
        C(2, 2, 4, 4, 2, 12, paint);                               /* площадка */
        C(2, 3, 6, 4, 3, 10, BLACK);                               /* батарея под ногами */
        C(3, 2, 3, 3, 2, 3, METAL);                                /* вилка */
        C(3, 3, 3, 3, 6, 3, METAL);                                /* стойка */
        C(1, 6, 3, 5, 6, 3, BLACK);                                /* руль */
        C(3, 3, 1, 3, 3, 1, LAMPGLASS);                            /* фара */
        C(3, 3, 13, 3, 3, 13, RED);                                /* стоп-сигнал на крыле */
        C(3, 4, 11, 3, 4, 12, BLACK);                              /* заднее крыло */
        break;
    case VT_MOPED: /* электроскутер: сиденье, щиток, фара, багажник */
        C(3, 0, 1, 3, 1, 3, BLACK); C(3, 0, 11, 3, 1, 13, BLACK);
        C(3, 1, 2, 3, 1, 2, METAL); C(3, 1, 12, 3, 1, 12, METAL);
        C(2, 2, 4, 4, 2, 12, paint);                               /* низкая подножка */
        C(2, 3, 9, 4, 4, 13, paint);                               /* кузов под сиденьем */
        C(2, 5, 9, 4, 5, 12, BLACK);                               /* сиденье */
        C(2, 3, 4, 4, 5, 5, paint);                                /* щиток спереди */
        C(3, 3, 3, 3, 3, 3, METAL); C(3, 4, 3, 3, 6, 3, METAL);    /* вилка и стойка */
        C(1, 6, 3, 5, 6, 3, BLACK);                                /* руль */
        C(3, 4, 2, 3, 5, 2, LAMPGLASS);                            /* фара */
        C(2, 3, 14, 4, 3, 14, RED);                                /* задний свет */
        C(2, 6, 13, 4, 6, 14, METAL);                              /* багажник */
        C(3, 4, 11, 3, 4, 12, BLACK);
        break;
    case VT_SPORT: /* низкий клин, длинный капот, антикрыло */
        C(0, 2, 0, 6, 2, 14, paint);
        C(0, 3, 2, 6, 3, 13, paint);
        C(1, 4, 5, 5, 4, 10, GLASS);
        C(1, 5, 6, 5, 5, 9, paint);
        C(0, 4, 5, 0, 4, 10, paint); C(6, 4, 5, 6, 4, 10, paint);
        C(3, 3, 2, 3, 3, 4, WHITE); /* полоса на капоте */
        C(0, 4, 13, 0, 5, 13, BLACK); C(6, 4, 13, 6, 5, 13, BLACK);
        C(0, 5, 13, 6, 5, 14, BLACK);
        C(1, 2, 0, 1, 2, 0, LAMPGLASS); C(5, 2, 0, 5, 2, 0, LAMPGLASS);
        C(1, 3, 14, 1, 3, 14, RED); C(5, 3, 14, 5, 3, 14, RED);
        C(2, 4, 7, 2, 4, 7, DARKWOOD); C(4, 4, 7, 4, 4, 7, DARKWOOD);
        break;
    case VT_JEEP: /* высокий кузов, запаска сзади, кенгурятник */
        C(0, 2, 0, 6, 4, 14, paint);
        C(0, 5, 3, 6, 5, 11, GLASS);
        C(1, 5, 4, 5, 5, 10, AIR);
        C(0, 5, 3, 0, 5, 3, paint); C(6, 5, 3, 6, 5, 3, paint); C(0, 5, 11, 0, 5, 11, paint); C(6, 5, 11, 6, 5, 11, paint);
        C(0, 6, 3, 6, 6, 11, paint);
        C(0, 2, 0, 6, 2, 0, METAL); C(1, 3, 0, 1, 3, 0, LAMPGLASS); C(5, 3, 0, 5, 3, 0, LAMPGLASS);
        C(2, 3, 14, 4, 5, 14, BLACK); C(0, 3, 14, 0, 3, 14, RED); C(6, 3, 14, 6, 3, 14, RED);
        C(1, 6, 5, 1, 6, 10, METAL); C(5, 6, 5, 5, 6, 10, METAL); /* багажник */
        C(2, 5, 7, 2, 5, 7, DARKWOOD); C(4, 5, 7, 4, 5, 7, DARKWOOD);
        break;
    case VT_PICKUP: /* кабина впереди, открытый кузов с ящиками */
        C(0, 2, 0, 6, 3, 7, paint);
        C(0, 4, 2, 6, 5, 7, GLASS);
        C(1, 4, 3, 5, 5, 6, AIR);
        C(0, 4, 2, 0, 5, 2, paint); C(6, 4, 2, 6, 5, 2, paint); C(0, 4, 7, 6, 5, 7, paint);
        C(0, 6, 2, 6, 6, 7, paint);
        C(0, 2, 8, 6, 2, 14, paint);
        C(0, 3, 8, 0, 4, 14, paint); C(6, 3, 8, 6, 4, 14, paint); C(0, 3, 14, 6, 4, 14, paint);
        C(1, 3, 9, 3, 4, 11, GOODS); C(4, 3, 12, 5, 3, 13, GOODS);
        C(1, 3, 0, 1, 3, 0, LAMPGLASS); C(5, 3, 0, 5, 3, 0, LAMPGLASS);
        C(1, 3, 14, 1, 3, 14, RED); C(5, 3, 14, 5, 3, 14, RED);
        C(2, 4, 4, 2, 4, 4, DARKWOOD); C(4, 4, 4, 4, 4, 4, DARKWOOD);
        break;
    case VT_VAN: case VT_AMBULANCE: /* кабина и высокий кузов-фургон */
        C(0, 2, 0, 6, 3, 14, paint);
        C(0, 4, 2, 6, 5, 4, GLASS);
        C(1, 4, 3, 5, 5, 4, AIR);
        C(0, 4, 2, 0, 5, 2, paint); C(6, 4, 2, 6, 5, 2, paint);
        C(0, 4, 5, 6, 6, 14, paint);
        C(0, 6, 2, 6, 6, 4, paint);
        C(0, 5, 6, 0, 5, 7, GLASS); C(6, 5, 6, 6, 5, 7, GLASS);
        C(1, 3, 0, 1, 3, 0, LAMPGLASS); C(5, 3, 0, 5, 3, 0, LAMPGLASS);
        C(1, 3, 14, 1, 3, 14, RED); C(5, 3, 14, 5, 3, 14, RED);
        C(3, 4, 14, 3, 5, 14, BLACK); /* створки сзади */
        C(2, 4, 3, 2, 4, 3, DARKWOOD); C(4, 4, 3, 4, 4, 3, DARKWOOD);
        if (type == VT_AMBULANCE) {
            C(0, 3, 6, 0, 3, 14, RED); C(6, 3, 6, 6, 3, 14, RED); /* полоса */
            C(0, 5, 10, 0, 5, 12, RED); C(0, 4, 11, 0, 6, 11, RED); /* крест */
            C(6, 5, 10, 6, 5, 12, RED); C(6, 4, 11, 6, 6, 11, RED);
            C(1, 6, 3, 2, 6, 3, RED); C(4, 6, 3, 5, 6, 3, BLUE); /* мигалки */
        }
        break;
    case VT_TAXI: case VT_POLICE: case VT_SEDAN: default: /* седан; такси и полиция — с отличиями */
        C(0, 2, 0, 6, 3, 14, paint);
        C(0, 4, 4, 6, 5, 11, GLASS);
        C(1, 4, 5, 5, 5, 10, AIR);
        C(0, 4, 4, 0, 5, 4, paint); C(6, 4, 4, 6, 5, 4, paint);
        C(0, 4, 11, 0, 5, 11, paint); C(6, 4, 11, 6, 5, 11, paint);
        C(0, 6, 4, 6, 6, 11, paint);
        C(1, 3, 0, 1, 3, 0, LAMPGLASS); C(5, 3, 0, 5, 3, 0, LAMPGLASS);
        C(1, 3, 14, 1, 3, 14, RED); C(5, 3, 14, 5, 3, 14, RED);
        C(2, 2, 0, 4, 2, 0, BLACK);
        C(2, 4, 8, 2, 4, 8, DARKWOOD); C(4, 4, 8, 4, 4, 8, DARKWOOD);
        if (type == VT_TAXI) {
            C(2, 6, 7, 4, 6, 8, LAMPGLASS); /* светящийся фонарь на крыше */
            for (int b = 1; b <= 13; b += 2) { m[b][3][0] = BLACK; m[b][3][6] = BLACK; } /* шашечки */
        }
        if (type == VT_POLICE) {
            C(0, 3, 3, 0, 3, 12, BLUE); C(6, 3, 3, 6, 3, 12, BLUE);
            C(0, 2, 3, 0, 2, 12, BLACK); C(6, 2, 3, 6, 2, 12, BLACK);
            C(1, 6, 6, 2, 6, 9, RED); C(4, 6, 6, 5, 6, 9, BLUE); /* мигалки */
        }
        break;
    case VT_FIRE: /* кабина, цистерна и лестница на крыше */
        C(0, 2, 0, 6, 3, 14, paint);
        C(0, 4, 0, 6, 5, 5, paint);
        C(0, 4, 1, 6, 5, 2, GLASS);
        C(1, 4, 1, 5, 5, 2, AIR);
        C(0, 4, 6, 6, 5, 14, paint);
        C(0, 3, 6, 0, 3, 14, WHITE); C(6, 3, 6, 6, 3, 14, WHITE);
        C(1, 6, 6, 1, 6, 14, METAL); C(5, 6, 6, 5, 6, 14, METAL);
        for (int k = 7; k <= 14; k += 2) C(2, 6, k, 4, 6, k, METAL);
        C(2, 6, 1, 2, 6, 1, RED); C(4, 6, 1, 4, 6, 1, BLUE);
        C(1, 3, 0, 1, 3, 0, LAMPGLASS); C(5, 3, 0, 5, 3, 0, LAMPGLASS);
        C(1, 3, 14, 1, 3, 14, YELLOW); C(5, 3, 14, 5, 3, 14, YELLOW);
        break;
    case VT_TRUCK: /* кабина и грузовой фургон */
        C(0, 2, 0, 6, 3, 14, METAL);
        C(0, 4, 0, 6, 5, 4, paint);
        C(0, 4, 1, 6, 5, 2, GLASS);
        C(1, 4, 1, 5, 5, 2, AIR);
        C(0, 4, 5, 6, 6, 14, WHITE);
        C(0, 6, 0, 6, 6, 4, paint);
        C(0, 4, 5, 0, 5, 6, paint); C(6, 4, 5, 6, 5, 6, paint);
        C(1, 3, 0, 1, 3, 0, LAMPGLASS); C(5, 3, 0, 5, 3, 0, LAMPGLASS);
        C(1, 3, 14, 1, 3, 14, RED); C(5, 3, 14, 5, 3, 14, RED);
        C(0, 5, 8, 0, 5, 12, paint); C(6, 5, 8, 6, 5, 12, paint); /* полоса по борту */
        break;
    case VT_BUS: /* маршрутка: длинная, с окнами по бортам и пустым салоном */
        C(0, 2, 0, 6, 3, 14, paint);
        C(0, 4, 0, 6, 6, 14, paint);
        C(1, 4, 1, 5, 5, 13, AIR);
        for (int k = 2; k <= 12; k += 2) { C(0, 4, k, 0, 5, k + 1, GLASS); C(6, 4, k, 6, 5, k + 1, GLASS); }
        C(1, 4, 0, 5, 5, 1, GLASS); /* лобовое */
        C(1, 4, 1, 5, 5, 1, AIR);
        C(2, 4, 3, 2, 4, 3, DARKWOOD); C(4, 4, 3, 4, 4, 3, DARKWOOD);
        C(2, 4, 6, 2, 4, 6, DARKWOOD); C(4, 4, 6, 4, 4, 6, DARKWOOD);
        C(2, 4, 9, 2, 4, 9, DARKWOOD); C(4, 4, 9, 4, 4, 9, DARKWOOD);
        C(0, 6, 0, 6, 6, 14, WHITE);
        C(1, 3, 0, 1, 3, 0, LAMPGLASS); C(5, 3, 0, 5, 3, 0, LAMPGLASS);
        C(1, 3, 14, 1, 3, 14, RED); C(5, 3, 14, 5, 3, 14, RED);
        break;
    }
#undef C
}

/* клетка модели (a, b) припаркованной машины в мире */
static void grid_cell(const Car *c, int a, int b, int *x, int *z) {
    switch (c->heading) {
    case 0: *x = c->x + a; *z = c->z + b; break;
    case 1: *x = c->x + b; *z = c->z + CAR_W - 1 - a; break;
    case 2: *x = c->x + CAR_W - 1 - a; *z = c->z + CAR_D - 1 - b; break;
    default: *x = c->x + CAR_D - 1 - b; *z = c->z + a; break;
    }
}

int car_register(World *w, int x, int z, uint8_t paint, int heading) { return car_register_type(w, x, z, paint, heading, VT_SEDAN); }
int car_register_type(World *w, int x, int z, uint8_t paint, int heading, int type) {
    int slot = -1;
    for (int k = 0; k < w->ncar; k++)
        if (w->car[k].state == CAR_NONE && !w->car[k].driven) { slot = k; break; }
    if (slot < 0) {
        if (w->ncar >= MAX_CARS) return -1;
        slot = w->ncar++;
    }
    Car *c = &w->car[slot];
    memset(c, 0, sizeof *c);
    c->state = CAR_PARKED;
    c->type = (uint8_t)(type % VT_COUNT);
    c->paint = paint;
    c->heading = (uint8_t)heading;
    c->x = x;
    c->z = z;
    c->hp = 100;
    c->wheels = 15;
    c->body = -1;
    return slot;
}

void car_place(World *w, int i) {
    static uint8_t m[CAR_D][CAR_H][CAR_W];
    const Car *c = &w->car[i];
    car_model(m, c->paint, c->type);
    for (int b = 0; b < CAR_D; b++)
        for (int y = 0; y < CAR_H; y++)
            for (int a = 0; a < CAR_W; a++) {
                if (m[b][y][a] == AIR) continue;
                int x, z;
                grid_cell(c, a, b, &x, &z);
                set_voxel(w, x, GROUND + y, z, m[b][y][a]);
            }
}

static void yaw_quat(float yaw, float q[4]) {
    q[0] = q[2] = 0;
    q[1] = sinf(yaw * 0.5f);
    q[3] = cosf(yaw * 0.5f);
}
/* где начало сетки модели в мире при таком повороте */
static void grid_origin(const Car *c, float o[3]) {
    o[0] = (float)c->x + (c->heading == 2 ? CAR_W : c->heading == 3 ? CAR_D : 0);
    o[1] = GROUND;
    o[2] = (float)c->z + (c->heading == 1 ? CAR_W : c->heading == 2 ? CAR_D : 0);
}

bool car_wake(World *w, int i) {
    static uint8_t m[CAR_D][CAR_H][CAR_W];
    static uint8_t vox[CAR_W * CAR_H * CAR_D];
    Car *c = &w->car[i];
    if (c->state != CAR_PARKED) return c->state == CAR_LIVE;
    car_model(m, c->paint, c->type);
    int all = 0, here = 0;
    memset(vox, AIR, sizeof vox);
    for (int b = 0; b < CAR_D; b++)
        for (int y = 0; y < CAR_H; y++)
            for (int a = 0; a < CAR_W; a++) {
                if (m[b][y][a] == AIR) continue;
                all++;
                int x, z;
                grid_cell(c, a, b, &x, &z);
                if (get_voxel(w, x, GROUND + y, z) != m[b][y][a]) continue;
                vox[a + y * CAR_W + b * CAR_W * CAR_H] = m[b][y][a];
                here++;
            }
    if (here < all * 2 / 5) { /* от машины мало что осталось: пусть лежит как есть */
        c->state = CAR_NONE;
        return false;
    }
    for (int b = 0; b < CAR_D; b++)
        for (int y = 0; y < CAR_H; y++)
            for (int a = 0; a < CAR_W; a++) {
                if (!vox[a + y * CAR_W + b * CAR_W * CAR_H]) continue;
                int x, z;
                grid_cell(c, a, b, &x, &z);
                w->v[IDX(x, GROUND + y, z)] = AIR;
            }
    float origin[3], q[4];
    grid_origin(c, origin);
    yaw_quat((float)c->heading * 1.5707963f, q);
    c->body = body_spawn(w, vox, CAR_W, CAR_H, CAR_D, origin, q, i + 1);
    if (c->body >= 0) w->body[c->body].scooter = is_scooter(c->type);
    c->state = CAR_LIVE;
    c->hp = 100.0f * here / all;
    c->still = 0;
    w->dirty = true;
    return true;
}

static Body *body_of(World *w, int i) {
    Car *c = &w->car[i];
    if (c->state != CAR_LIVE) return 0;
    Body *b = &w->body[c->body];
    return b->used && b->car == i + 1 ? b : 0;
}

bool car_center(const World *w, int i, float out[3]) {
    const Car *c = &w->car[i];
    if (c->state == CAR_PARKED) {
        bool turned = c->heading & 1;
        out[0] = c->x + (turned ? CAR_D : CAR_W) * 0.5f;
        out[1] = GROUND + 3.5f;
        out[2] = c->z + (turned ? CAR_W : CAR_D) * 0.5f;
        return true;
    }
    if (c->state != CAR_LIVE) return false;
    const Body *b = &w->body[c->body];
    if (!b->used || b->car != i + 1) return false;
    for (int k = 0; k < 3; k++) out[k] = (b->lo[k] + b->hi[k]) * 0.5f;
    return true;
}

static void world_of(const Body *b, float x, float y, float z, float out[3]) {
    float l[3] = {x - b->com[0], y - b->com[1], z - b->com[2]};
    mv(b->rot, l, out);
    for (int k = 0; k < 3; k++) out[k] += b->pos[k];
}

static bool solid_under(const World *w, const Body *self, const float p[3], bool *world) {
    *world = false;
    if (p[1] < GROUND) { *world = true; return true; }
    if (get_voxel(w, (int)floorf(p[0]), (int)floorf(p[1]), (int)floorf(p[2])) != AIR) { *world = true; return true; }
    for (int i = 0; i < MAX_BODIES; i++) {
        const Body *b = &w->body[i];
        if (!b->used || b == self || p[0] < b->lo[0] || p[0] > b->hi[0] || p[1] < b->lo[1] || p[1] > b->hi[1] || p[2] < b->lo[2] || p[2] > b->hi[2])
            continue;
        float rel[3] = {p[0] - b->pos[0], p[1] - b->pos[1], p[2] - b->pos[2]}, l[3];
        mtv(b->rot, rel, l);
        int x = (int)floorf(l[0] + b->com[0]), y = (int)floorf(l[1] + b->com[1]), z = (int)floorf(l[2] + b->com[2]);
        if (x >= 0 && y >= 0 && z >= 0 && x < b->w && y < b->h && z < b->d && b->vox[x + y * b->w + z * b->w * b->h]) return true;
    }
    return false;
}

static const float WHEEL[4][2] = {{0.6f, 2.5f}, {6.4f, 2.5f}, {0.6f, 12.5f}, {6.4f, 12.5f}};
/* у самоката и скутера колёса друг за другом посередине: узкая колея, поэтому их держит стабилизатор */
static const float WHEEL_S[4][2] = {{2.6f, 2.5f}, {4.4f, 2.5f}, {2.6f, 12.5f}, {4.4f, 12.5f}};
static bool body_scooter(const Body *b) { return b->scooter; }

/* расстояние от крепления колеса до опоры вдоль «низа» машины; SPRING — колесо в воздухе */
static float wheel_ray(const World *w, const Body *b, int wheel, const float up[3], float mount[3]) {
    const float(*wp)[2] = body_scooter(b) ? WHEEL_S : WHEEL;
    world_of(b, wp[wheel][0], MOUNT, wp[wheel][1], mount);
    for (float d = 0.6f; d < SPRING; d += 0.12f) {
        float p[3] = {mount[0] - up[0] * d, mount[1] - up[1] * d, mount[2] - up[2] * d};
        bool world;
        if (!solid_under(w, b, p, &world)) continue;
        if (world && up[1] > 0.5f) { /* точная высота верха клетки */
            float exact = (mount[1] - (floorf(p[1]) + 1)) / up[1];
            if (p[1] < GROUND) exact = (mount[1] - GROUND) / up[1];
            return clampf(exact, 0.6f, d);
        }
        return d;
    }
    return SPRING;
}

bool car_supported(const World *w, const Body *b) {
    float up[3] = {b->rot[1], b->rot[4], b->rot[7]}, mount[3];
    int on = 0;
    for (int k = 0; k < 4; k++) on += wheel_ray(w, b, k, up, mount) < SPRING;
    return on >= 2;
}

static void impulse(Body *b, const float r[3], const float j[3]) {
    float t[3], dw[3];
    for (int k = 0; k < 3; k++) b->vel[k] += j[k] * b->inv_mass;
    cross(r, j, t);
    mv(b->inv_world, t, dw);
    for (int k = 0; k < 3; k++) b->ang[k] += dw[k];
}
static float heft(const Body *b, const float r[3], const float n[3]) {
    float rn[3], t[3], u[3];
    cross(r, n, rn);
    mv(b->inv_world, rn, t);
    cross(t, r, u);
    return 1.0f / (b->inv_mass + dot(n, u));
}

/* с какой скорости машина прошибает материал */
static float ram_speed(uint8_t m) {
    switch (m) {
    case GLASS: case LAMP: case LAMPGLASS: case LEAF: return 6;
    case WOOD: case DARKWOOD: case PARQUET: case BOOKS: case GOODS: case CARPET: case BARREL: return 10;
    case CONCRETE: return 27;
    case METAL: return 36;
    case BRICK: case TILE: return 17;
    case TRUNK: return 22;
    default: return 14;
    }
}

/* на скорости машина проламывает клетки, в которые вот-вот въедет */
static void ram(World *w, int i, Body *b) {
    Car *c = &w->car[i];
    float speed = sqrtf(dot(b->vel, b->vel));
    if (speed < 7) return;
    float ahead = 0.05f;
    int lo[3], hi[3];
    for (int k = 0; k < 3; k++) {
        float a = b->vel[k] * ahead;
        lo[k] = (int)floorf(b->lo[k] + (a < 0 ? a : 0));
        hi[k] = (int)floorf(b->hi[k] + (a > 0 ? a : 0));
    }
    if (lo[1] < GROUND) lo[1] = GROUND;
    float weight = 0, at[3] = {0};
    int broken = 0;
    uint8_t what = AIR;
    for (int y = lo[1]; y <= hi[1] && broken < 90; y++)
        for (int z = lo[2]; z <= hi[2]; z++)
            for (int x = lo[0]; x <= hi[0]; x++) {
                uint8_t m = get_voxel(w, x, y, z);
                if (m == AIR || speed < ram_speed(m)) continue;
                float rel[3] = {x + 0.5f - b->vel[0] * ahead - b->pos[0], y + 0.5f - b->vel[1] * ahead - b->pos[1],
                                z + 0.5f - b->vel[2] * ahead - b->pos[2]}, l[3];
                mtv(b->rot, rel, l);
                for (int k = 0; k < 3; k++) l[k] += b->com[k];
                if (l[0] < -0.4f || l[0] > CAR_W + 0.4f || l[1] < 1.9f || l[1] > CAR_H + 0.4f || l[2] < -0.4f || l[2] > CAR_D + 0.4f) continue;
                break_voxel(w, IDX(x, y, z));
                broken++;
                weight += m == CONCRETE ? 2.4f : m == BRICK || m == TILE ? 2.0f : m == METAL ? 3.0f : m == GLASS || m == LEAF ? 0.3f : 0.8f;
                at[0] += x + 0.5f; at[1] += y + 0.5f; at[2] += z + 0.5f;
                what = m;
            }
    if (!broken) return;
    w->dirty = true;
    for (int k = 0; k < 3; k++) at[k] /= (float)broken;
    float keep = clampf(1 - weight * 1.1f / b->mass, 0.7f, 1);
    for (int k = 0; k < 3; k++) b->vel[k] *= keep;
    c->hp -= weight * speed * 0.0022f;
    if (broken > 3) {
        emit(w, EV_BREAK, at, clampf(speed / 30, 0.3f, 1), what);
        puff(w, at, 3.0f, 1.3f, false);
    }
    if (weight > 6 && c->hit_wait <= 0 && speed > 16) { /* мнётся нос (или корма, если задом) */
        float front[3] = {b->rot[2], b->rot[5], b->rot[8]};
        float end = dot(front, b->vel) < 0 ? 0.3f : CAR_D - 0.3f, p[3];
        world_of(b, 0.5f + rng_f(w) * 6, 2.5f + rng_f(w) * 1.5f, end, p);
        c->hit_wait = 0.3f;
        car_carve(w, c->body, p, 1.0f + speed / 40, 0);
    }
}

void car_forces(World *w, float dt) {
    for (int i = 0; i < w->ncar; i++) {
        Car *c = &w->car[i];
        Body *b = body_of(w, i);
        if (!b) continue;
        if (c->driven || c->ai) { b->asleep = false; b->still = 0; }
        if (b->asleep) { c->grounded = 4; continue; }
        float up[3] = {b->rot[1], b->rot[4], b->rot[7]};
        float fwd[3] = {-b->rot[2], -b->rot[5], -b->rot[8]};
        float right[3];
        cross(up, fwd, right);
        const VType *vt = &VTYPES[c->type % VT_COUNT];
        float target = c->steer * 0.62f / (1 + fabsf(c->speed) / 34.0f);
        c->angle += clampf(target - c->angle, -3 * dt, 3 * dt);
        float mass = b->mass, spring = mass * 32.0f / 1.4f, damp = mass * 2.2f;
        bool engine = (c->driven || c->ai) && !c->dead && c->flooded < 0.7f;
        int on = 0;
        for (int k = 0; k < 4; k++) {
            if (!(c->wheels & (1 << k))) continue;
            float mount[3], d = wheel_ray(w, b, k, up, mount);
            if (d >= SPRING) continue;
            on++;
            float arm[3], vel[3];
            for (int n = 0; n < 3; n++) arm[n] = mount[n] - b->pos[n];
            cross(b->ang, arm, vel);
            for (int n = 0; n < 3; n++) vel[n] += b->vel[n];
            float force = clampf(spring * (SPRING - d) - damp * dot(vel, up), 0, mass * 48), j[3];
            for (int n = 0; n < 3; n++) j[n] = up[n] * force * dt;
            impulse(b, arm, j);
            /* шина: точка приложения на высоте центра тяжести, чтобы не опрокидывало в поворотах */
            float cp[3], r[3];
            for (int n = 0; n < 3; n++) cp[n] = mount[n] - up[n] * d - b->pos[n];
            float h = dot(cp, up);
            for (int n = 0; n < 3; n++) r[n] = cp[n] - up[n] * h;
            float a = k < 2 ? c->angle : 0, dir[3], side[3];
            for (int n = 0; n < 3; n++) dir[n] = fwd[n] * cosf(a) + right[n] * sinf(a);
            cross(up, dir, side);
            cross(b->ang, r, vel);
            for (int n = 0; n < 3; n++) vel[n] += b->vel[n];
            float vs = dot(vel, side), vf = dot(vel, dir);
            float grip = (c->handbrake && k >= 2 ? 0.45f : 1.7f) * vt->grip;
            float aero = 1.0f + 0.35f * clampf(vf * vf / (vt->top * vt->top), 0, 1.5f); /* прижимная сила на скорости */
            /* шина теряет сцепление, когда боковое скольжение велико: заносы, а не рельсы */
            float slip = fabsf(vs) / (fabsf(vf) + 6.0f);
            float fall = slip > 0.35f ? clampf(1.0f - (slip - 0.35f) * 0.9f, 0.62f, 1.0f) : 1.0f;
            float limit = grip * aero * fall * (force > mass * 6 ? force : mass * 6) * dt;
            float js = -vs * heft(b, r, side) * 0.18f;
            float drive = 0, hold = 0; /* разгон и торможение, клеток в секунду за секунду */
            if (!c->driven && !c->ai) hold = 30;
            else if (c->handbrake && k >= 2) hold = 40;
            else if (engine && c->gas > 0.08f) {
                if (vf < -2) hold = 48 * c->gas;
                else drive = 26 * vt->power * c->gas * clampf(1 - vf / vt->top, 0, 1);
            } else if (engine && c->gas < -0.08f) {
                if (vf > 2) hold = -48 * c->gas;
                else drive = 18 * vt->power * c->gas * clampf(1 + vf / 18, 0, 1);
            } else hold = 5;
            float jf = drive * mass * 0.25f * dt;
            if (hold > 0) jf = clampf(-vf, -hold * dt, hold * dt) * mass * 0.25f;
            /* круг трения: тяга и боковая сила делят один и тот же запас сцепления */
            float jlim = limit * 1.15f;
            jf = clampf(jf, -jlim, jlim);
            float rest = limit * limit - jf * jf * 0.5f, floor_ = limit * limit * 0.25f;
            float side_room = sqrtf(rest > floor_ ? rest : floor_);
            js = clampf(js, -side_room, side_room);
            for (int n = 0; n < 3; n++) j[n] = side[n] * js + dir[n] * jf;
            impulse(b, r, j);
            /* дым и пыль из-под скользящего колеса */
            if (k >= 2 && (c->driven || c->ai) && (fabsf(vs) > 7.0f || (c->handbrake && fabsf(vf) > 8.0f)) && rng_next(w) % 3 == 0) {
                float at[3];
                for (int n = 0; n < 3; n++) at[n] = mount[n] - up[n] * d;
                puff(w, at, 1.2f, 1.1f, false);
            }
        }
        c->grounded = (float)on;
        if (on >= 2) { /* стабилизатор: гасит крен и клевки, машину труднее опрокинуть */
            float roll = dot(b->ang, fwd), pitch = dot(b->ang, right);
            float k = clampf(dt * 2.4f, 0, 1);
            for (int n = 0; n < 3; n++) b->ang[n] -= fwd[n] * roll * k + right[n] * pitch * k * 0.5f;
        }
        if (on >= 1 && (c->driven || c->ai)) { /* сопротивление воздуха: скорость упирается в потолок плавно */
            float sp = sqrtf(dot(b->vel, b->vel));
            float drag = clampf(sp * 0.0016f * dt, 0, 0.05f);
            for (int n = 0; n < 3; n++) b->vel[n] -= b->vel[n] * drag;
        }
        if (on >= 3) { /* гасим лишнее вращение, чтобы не крутило волчком */
            float spin = dot(b->ang, up);
            float extra = spin * clampf(dt * (c->handbrake ? 0.3f : 1.6f), 0, 1);
            for (int n = 0; n < 3; n++) b->ang[n] -= up[n] * extra;
        }
        ram(w, i, b);
        if (!(b = body_of(w, i))) continue;
        /* брошенная машина засыпает на колёсах */
        if (!c->driven && !c->ai && on >= 3 && dot(b->vel, b->vel) < 0.6f && dot(b->ang, b->ang) < 0.05f) c->still += dt;
        else c->still = 0;
        if (c->still > 0.8f) {
            b->asleep = true;
            memset(b->vel, 0, 12);
            memset(b->ang, 0, 12);
        }
    }
}

static int wheel_bits(const Body *b) {
    int bits = 0;
    for (int k = 0; k < 4; k++) {
        int a = body_scooter(b) ? 3 : k & 1 ? 6 : 0, z0 = k < 2 ? 1 : 11, n = 0;
        for (int z = z0; z < z0 + 3; z++)
            for (int y = 0; y < 2; y++) n += b->vox[a + y * b->w + z * b->w * b->h] != AIR;
        if (n >= 3) bits |= 1 << k;
    }
    return bits;
}

/* удар по машине: вмятина, царапины; отвалившиеся куски разлетаются */
void car_carve(World *w, int index, const float at[3], float r, const float push[3]) {
    Body *b = &w->body[index];
    if (!b->used || !b->car) return;
    int i = b->car - 1;
    Car *c = &w->car[i];
    if (c->boom) return; /* свой же взрыв не должен стереть остов */
    float rel[3], l[3];
    for (int k = 0; k < 3; k++) rel[k] = at[k] - b->pos[k];
    mtv(b->rot, rel, l);
    for (int k = 0; k < 3; k++) l[k] += b->com[k];
    int removed = 0;
    for (int z = 0; z < b->d; z++)
        for (int y = 0; y < b->h; y++)
            for (int x = 0; x < b->w; x++) {
                uint8_t *v = &b->vox[x + y * b->w + z * b->w * b->h];
                if (*v == AIR) continue;
                float dx = x + 0.5f - l[0], dy = y + 0.5f - l[1], dz = z + 0.5f - l[2], d2 = dx * dx + dy * dy + dz * dz;
                float k = *v == GLASS ? 1.7f : *v == METAL ? 0.7f : 1.0f;
                if (d2 > r * r * k * k) {
                    if (d2 < (r + 1.3f) * (r + 1.3f) && *v == c->paint && rng_next(w) % 4 == 0) *v = METAL; /* содрана краска */
                    continue;
                }
                float p[3];
                world_of(b, x + 0.5f, y + 0.5f, z + 0.5f, p);
                if (rng_next(w) % 3 == 0) spawn_debris(w, p, *v, at, r * 3.0f);
                *v = AIR;
                removed++;
            }
    b->asleep = false;
    b->still = 0;
    c->still = 0;
    if (push) {
        float arm[3];
        for (int k = 0; k < 3; k++) arm[k] = at[k] - b->pos[k];
        impulse(b, arm, push);
    }
    if (!removed) {
        b->version = ++w->version;
        return;
    }
    c->hp -= removed * 0.12f;
    /* оставляем самый большой связный кусок, остальное рассыпается */
    static uint8_t mark[CAR_W * CAR_H * CAR_D];
    static int16_t stack[CAR_W * CAR_H * CAR_D];
    const int n = CAR_W * CAR_H * CAR_D;
    memset(mark, 0, sizeof mark);
    int label = 0, best = 0, best_size = 0;
    for (int s = 0; s < n; s++) {
        if (!b->vox[s] || mark[s]) continue;
        label = label < 250 ? label + 1 : 250;
        int sp = 0, count = 0;
        stack[sp++] = (int16_t)s;
        mark[s] = (uint8_t)label;
        while (sp) {
            int q = stack[--sp], x = q % CAR_W, y = q / CAR_W % CAR_H, z = q / (CAR_W * CAR_H);
            count++;
            const int nb[6] = {x > 0 ? q - 1 : -1, x < CAR_W - 1 ? q + 1 : -1, y > 0 ? q - CAR_W : -1, y < CAR_H - 1 ? q + CAR_W : -1,
                               z > 0 ? q - CAR_W * CAR_H : -1, z < CAR_D - 1 ? q + CAR_W * CAR_H : -1};
            for (int k = 0; k < 6; k++)
                if (nb[k] >= 0 && b->vox[nb[k]] && !mark[nb[k]]) {
                    mark[nb[k]] = (uint8_t)label;
                    stack[sp++] = (int16_t)nb[k];
                }
        }
        if (count > best_size) { best_size = count; best = label; }
    }
    int loose = 0;
    for (int s = 0; s < n; s++)
        if (b->vox[s] && mark[s] != best) {
            if (loose++ % 2 == 0) {
                float p[3];
                world_of(b, s % CAR_W + 0.5f, s / CAR_W % CAR_H + 0.5f, s / (CAR_W * CAR_H) + 0.5f, p);
                spawn_debris(w, p, b->vox[s], at, 9);
            }
            b->vox[s] = AIR;
        }
    c->wheels = (uint8_t)wheel_bits(b);
    if (best_size < 60) { /* разнесло в щепки */
        free(b->vox);
        free(b->pts);
        b->vox = 0;
        b->pts = 0;
        b->used = false;
        c->state = CAR_NONE;
        return;
    }
    body_reshape(w, index);
}

/* взрыв рядом: припаркованные оживают, всем достаётся урон */
void car_blast(World *w, const float at[3], float r) {
    for (int i = 0; i < w->ncar; i++) {
        Car *c = &w->car[i];
        float m[3];
        if (!car_center(w, i, m)) continue;
        float dx = m[0] - at[0], dy = m[1] - at[1], dz = m[2] - at[2], d = sqrtf(dx * dx + dy * dy + dz * dz);
        if (d > r * 2.0f + 5) continue;
        if (c->state == CAR_PARKED && !car_wake(w, i)) continue;
        float reach = r * 2.0f + 3;
        if (d < reach) c->hp -= (1 - d / reach) * r * 9;
    }
}

/* удар о стену или упавшим куском (из расчёта столкновений) */
void car_hit(World *w, int i, const float at[3], float speed) {
    Car *c = &w->car[i];
    if (speed < 11 || c->hit_wait > 0 || !body_of(w, i)) return;
    c->hit_wait = 0.25f;
    c->hp -= (speed - 11) * 1.1f;
    car_carve(w, c->body, at, 0.9f + (speed - 11) / 16, 0);
}

static void explode(World *w, int i) {
    Car *c = &w->car[i];
    Body *b = body_of(w, i);
    if (!b) return;
    c->dead = true;
    for (int s = 0; s < b->w * b->h * b->d; s++) {
        uint8_t *v = &b->vox[s];
        if (*v == c->paint) *v = rng_next(w) % 3 ? BLACK : DARKWOOD;
        else if (*v == GLASS || *v == LAMPGLASS) *v = AIR;
    }
    body_reshape(w, c->body);
    float at[3] = {(b->lo[0] + b->hi[0]) * 0.5f, b->lo[1] + 1.5f, (b->lo[2] + b->hi[2]) * 0.5f};
    b->vel[1] += 14;
    b->ang[0] += rng_f(w) * 2 - 1;
    b->ang[2] += rng_f(w) * 2 - 1;
    c->boom = true;
    blast(w, at, 5.5f);
    after_damage(w);
    c->boom = false;
}

void car_update(World *w, float dt) {
    for (int i = 0; i < w->ncar; i++) {
        Car *c = &w->car[i];
        if (c->state != CAR_LIVE) continue;
        Body *b = body_of(w, i);
        if (!b) { c->state = CAR_NONE; continue; }
        c->hit_wait -= dt;
        float fwd[3] = {-b->rot[2], -b->rot[5], -b->rot[8]};
        c->speed = dot(fwd, b->vel);
        if (b->wet > 0.42f) c->flooded = clampf(c->flooded + dt * 0.3f, 0, 1);
        if (c->hp < 0) c->hp = 0;
        if (!c->dead && c->hp <= 0) {
            explode(w, i);
            continue;
        }
        if (c->hp < 45 && b->wet < 0.3f) {
            c->smoke_wait -= dt;
            if (c->smoke_wait <= 0) {
                c->smoke_wait = c->dead ? 0.35f : 0.05f + c->hp * 0.005f;
                float p[3];
                world_of(b, 3.5f, 4.5f, 2.0f, p);
                puff(w, p, 1.5f, 0.6f, c->hp < 20 && !c->dead && rng_next(w) % 2);
            }
        }
        /* перевернулись с водителем — ставим обратно на колёса */
        if (c->driven && b->rot[4] < 0.35f && dot(b->vel, b->vel) < 25) c->over += dt;
        else c->over = 0;
        if (c->over > 1.4f) {
            float yaw = atan2f(b->rot[2], b->rot[8]);
            yaw_quat(yaw, b->q);
            b->pos[1] += 3.5f;
            memset(b->vel, 0, 12);
            memset(b->ang, 0, 12);
            c->over = 0;
            body_reshape(w, c->body);
        }
    }
}

/* ---------- движение на трассе ---------- */
float hwy_lane_z(int dir, int lane) {
    static const float Z[2][3] = {{41.5f, 47.5f, 53.5f}, {68.5f, 74.5f, 80.5f}};
    return (float)(HWY_CZ * CH) + Z[dir & 1][lane % 3];
}
/* полосы, по которым едут машины: шесть на трассе и по две на городских улицах вдоль x (кроме рядов старого городка) */
typedef struct { float z; int dir; bool hwy; } Lane;
static int lanes_near(const World *w, float gz, Lane out[24]) {
    int n = 0;
    for (int d = 0; d < 2; d++)
        for (int l = 0; l < 3; l++)
            if (n < 24) out[n++] = (Lane){hwy_lane_z(d, l), d, true};
    for (int gcz = CHUNK_Z0; gcz < CHUNK_Z1; gcz++) {
        if (gcz >= 0 && gcz <= 2) continue; /* улицы старого городка идут не по сетке кусков */
        if (gcz == HWY_CZ) { /* северная улица у трассы */ }
        float base = (float)(gcz * CH);
        for (int d = 0; d < 2; d++)
            if (n < 24 && fabsf(base + 6.5f + 10.0f * (float)d - gz) < 260) out[n++] = (Lane){base + 6.5f + 10.0f * (float)d, d, false};
    }
    (void)w;
    return n;
}
int traffic_count(const World *w) {
    int n = 0;
    for (int i = 0; i < w->ncar; i++) n += w->car[i].ai && w->car[i].state == CAR_LIVE;
    return n;
}
/* лёгкий автопилот: держится в своей полосе и сбавляет скорость перед машиной впереди */
static void ai_drive(World *w, int i, float dt) {
    Car *c = &w->car[i];
    Body *b = body_of(w, i);
    if (!b) return;
    float sgn = c->want_speed >= 0 ? 1.0f : -1.0f, want = c->want_speed < 0 ? -c->want_speed : c->want_speed;
    float lane_z = c->lane - (float)w->oz;
    float up[3] = {b->rot[1], b->rot[4], b->rot[7]}, fwd[3] = {-b->rot[2], -b->rot[5], -b->rot[8]}, right[3];
    cross(up, fwd, right);
    float to_right = (sgn > 0 ? -1.0f : 1.0f) * (b->pos[2] - lane_z); /* >0: машина правее оси полосы */
    float fr = fwd[2] * (sgn > 0 ? -1.0f : 1.0f);                     /* >0: нос смотрит правее направления полосы */
    c->steer = clampf(-(0.09f * to_right + 2.6f * fr), -1, 1);
    /* впереди медленнее: тормозим */
    float ahead = 1e9f, ahead_v = want;
    for (int k = 0; k < w->ncar; k++) {
        if (k == i || w->car[k].state != CAR_LIVE) continue;
        const Body *o = body_of(w, k);
        if (!o) continue;
        float dx = (o->pos[0] - b->pos[0]) * sgn, dz = o->pos[2] - b->pos[2];
        if (dx < 3 || dx > 60 || fabsf(dz) > 4.5f) continue;
        if (dx < ahead) { ahead = dx; ahead_v = (o->vel[0] * sgn) > 0 ? o->vel[0] * sgn : 0; }
    }
    float v = b->vel[0] * sgn, target = want;
    if (ahead < 60) {
        float safe = ahead_v + (ahead - 14.0f) * 0.9f;
        if (safe < target) target = safe > 0 ? safe : 0;
    }
    c->gas = clampf((target - v) * 0.35f, -1, 1);
    c->handbrake = false;
    (void)dt;
}
#define TRAFFIC_MAX 12
void traffic_update(World *w, const float focus[3], float dt) {
    if (!w->stream) return;
    float gz = (float)w->oz + focus[2];
    const float xmin = (float)(CHUNK_X0 * CH + 40), xmax = (float)(CHUNK_X1 * CH - 40);
    int count = 0;
    for (int i = 0; i < w->ncar; i++) {
        Car *c = &w->car[i];
        if (!c->ai) continue;
        Body *b = body_of(w, i);
        if (c->state != CAR_LIVE || !b || c->driven) { c->ai = false; continue; }
        float dx = b->pos[0] - focus[0], bx = (float)w->ox + b->pos[0];
        bool flipped = b->rot[4] < 0.3f;
        c->stuck = (flipped || (fabsf(c->speed) < 1.5f && c->want_speed != 0)) ? c->stuck + dt : 0;
        bool far = fabsf(c->lane - gz) > 260 || fabsf(dx) > 320 || b->pos[0] < -20 || b->pos[0] > SX + 20 || bx < xmin - 30 || bx > xmax + 30;
        if (c->dead || c->hp < 40 || c->stuck > 5 || far) {
            if (c->dead || c->hp < 40 || c->stuck > 5) { c->ai = false; continue; } /* остаётся на дороге остовом */
            b->asleep = false;
            c->ai = false;
            body_free(w, c->body);
            c->state = CAR_NONE;
            continue;
        }
        ai_drive(w, i, dt);
        count++;
    }
    static float wait;
    wait -= dt;
    if (wait > 0 || count >= TRAFFIC_MAX) return;
    wait = 0.9f;
    Lane lanes[24];
    int nl0 = lanes_near(w, gz, lanes), nl = 0;
    for (int k = 0; k < nl0; k++) /* только полосы рядом с игроком */
        {
            float lzk = lanes[k].z - (float)w->oz; /* и чтобы полоса лежала внутри загруженного окна */
            if (fabsf(lanes[k].z - gz) <= 200 && lzk > 14 && lzk < SZ - 14) lanes[nl++] = lanes[k];
        }
    if (nl == 0) return;
    int pick = (int)(rng_next(w) % (uint32_t)nl);
    Lane ln = lanes[pick];
    float sgn = ln.dir ? -1.0f : 1.0f, x = focus[0] - sgn * (110 + (float)(rng_next(w) % 90));
    if (x < 24 || x > SX - 24 || (float)w->ox + x < xmin || (float)w->ox + x > xmax) {
        x = focus[0] + sgn * (130 + (float)(rng_next(w) % 60)), sgn = -sgn;
        ln = (Lane){ln.z, ln.dir ^ 1, ln.hwy};
        if (!ln.hwy) ln.z = ln.z + (ln.dir ? 10.0f : -10.0f); /* на городской улице другое направление — другая половина проезда */
        else ln.z = hwy_lane_z(ln.dir, pick % 3);
    }
    if (x < 24 || x > SX - 24 || (float)w->ox + x < xmin || (float)w->ox + x > xmax) return;
    int lane_i = pick % 3;
    float lz = ln.z - (float)w->oz;
    int dir = ln.dir;
    int heading = dir ? 1 : 3; /* нос вдоль направления: 1 — на -x, 3 — на +x */
    int x0 = (int)x - CAR_D / 2, z0 = (int)lz - CAR_W / 2;
    for (int zz = z0; zz < z0 + CAR_W; zz++)
        for (int xx = x0 - 6; xx < x0 + CAR_D + 6; xx++)
            for (int y = GROUND; y < GROUND + CAR_H; y++)
                if (get_voxel(w, xx, y, zz) != AIR) return; /* занято */
    for (int k = 0; k < w->ncar; k++) { /* не вплотную к другой машине */
        const Car *o = &w->car[k];
        float c[3];
        if (o->state != CAR_NONE && car_center(w, k, c) && fabsf(c[2] - lz) < 5 && fabsf(c[0] - x) < 40) return;
    }
    static const uint8_t PAINTS[5] = {RED, BLUE, GREEN, WHITE, YELLOW};
    static const uint8_t TYPES[9] = {VT_SEDAN, VT_SPORT, VT_JEEP, VT_PICKUP, VT_VAN, VT_TAXI, VT_TRUCK, VT_BUS, VT_POLICE};
    int type = TYPES[rng_next(w) % 9];
    uint8_t paint = type == VT_TAXI || type == VT_POLICE ? VTYPES[type].paint : PAINTS[rng_next(w) % 5];
    int slot = car_register_type(w, x0, z0, paint, heading, type);
    if (slot < 0) return;
    car_place(w, slot);
    if (!car_wake(w, slot)) return;
    Car *c = &w->car[slot];
    Body *b = &w->body[c->body];
    float cruise = ln.hwy ? (30.0f + 5.0f * (float)lane_i + (float)(rng_next(w) % 8)) : (17.0f + (float)(rng_next(w) % 7));
    cruise *= (VTYPES[type].top > 60 ? 1.15f : VTYPES[type].top < 45 ? 0.85f : 1.0f);
    c->ai = true;
    c->lane = ln.z;
    c->want_speed = cruise * sgn;
    c->stuck = 0;
    b->vel[0] = cruise * sgn;
    b->asleep = false;
}
