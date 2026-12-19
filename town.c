/* Городок: перекрёсток, дома с обстановкой, магазин, кафе, библиотека, гараж, парк. */
#include "core.h"

#define G GROUND
#define F(x0, y0, z0, x1, y1, z1, m) fill(w, x0, y0, z0, x1, y1, z1, m)
#define S(x, y, z, m) set_voxel(w, x, y, z, m)
#define CLEAR(x0, y0, z0, x1, y1, z1) fill(w, x0, y0, z0, x1, y1, z1, AIR)

static void paint(World *w, int x0, int z0, int x1, int z1, uint8_t m) {
    for (int z = z0; z <= z1; z++)
        for (int x = x0; x <= x1; x++)
            if (inside(x, 0, z)) w->v[IDX(x, G - 1, z)] = m;
}
static void region(World *w, int x0, int z0, int x1, int z1) {
    if (w->nregions < MAX_REGIONS) w->region[w->nregions++] = (Region){x0, z0, x1, z1, 1e30f};
}
static void lamp(World *w, int x, int y, int z) {
    S(x, y, z, LAMP);
    if (w->nlamps < MAX_LAMPS) {
        int *l = w->lamp[w->nlamps++];
        l[0] = x; l[1] = y; l[2] = z;
    }
}
/* лампа на шнуре под потолком */
static void pendant(World *w, int x, int y, int z, int ceiling) {
    F(x, y + 1, z, x, ceiling - 1, z, BLACK);
    lamp(w, x, y, z);
}
/* двухслойные стены: снаружи отделка, внутри штукатурка */
static void walls(World *w, int x0, int z0, int x1, int z1, int y0, int y1, uint8_t out, uint8_t in) {
    F(x0, y0, z0, x1, y1, z1, out);
    F(x0 + 1, y0, z0 + 1, x1 - 1, y1, z1 - 1, in);
    CLEAR(x0 + 2, y0, z0 + 2, x1 - 2, y1, z1 - 2);
}
/* окна: стекло в наружном слое, внутренний слой убран; рама и подоконник */
static void window_z(World *w, int x0, int x1, int y0, int y1, int z, int inward) {
    F(x0, y0, z, x1, y1, z, GLASS);
    CLEAR(x0, y0, z + inward, x1, y1, z + inward);
    F(x0, y0 - 1, z - inward, x1, y0 - 1, z - inward, WHITE);
}
static void window_x(World *w, int z0, int z1, int y0, int y1, int x, int inward) {
    F(x, y0, z0, x, y1, z1, GLASS);
    CLEAR(x + inward, y0, z0, x + inward, y1, z1);
    F(x - inward, y0 - 1, z0, x - inward, y0 - 1, z1, WHITE);
}
/* буквы из кубиков: (x,z) — левый край, (dx,dz) — направление чтения */
static void sign(World *w, const char *text, int x, int y, int z, int dx, int dz, uint8_t m) {
    for (int n = 0; *text; n++) {
        const uint8_t *rows = font_glyph(font_next(&text));
        if (!rows) continue;
        for (int row = 0; row < 7; row++)
            for (int c = 0; c < 5; c++)
                if (rows[row] & (16 >> c)) S(x + dx * (n * 6 + c), y + 6 - row, z + dz * (n * 6 + c), m);
    }
}

/* ---------- мебель ---------- */
static void table(World *w, int x, int y, int z, int rx, int rz, uint8_t top) {
    F(x, y, z, x, y + 1, z, DARKWOOD);
    F(x - rx, y + 2, z - rz, x + rx, y + 2, z + rz, top);
}
/* (bx,bz) — в какую сторону спинка */
static void chair(World *w, int x, int y, int z, int bx, int bz, uint8_t m) {
    S(x, y, z, DARKWOOD);
    S(x, y + 1, z, m);
    S(x + bx, y + 1, z + bz, m);
    F(x + bx, y + 2, z + bz, x + bx, y + 3, z + bz, m);
}
static void plant(World *w, int x, int y, int z) {
    F(x, y, z, x + 1, y + 1, z + 1, ROOFRED);
    F(x, y + 2, z, x + 1, y + 4, z + 1, LEAF);
    S(x - 1, y + 3, z, LEAF);
    S(x + 2, y + 4, z + 1, LEAF);
    S(x, y + 5, z + 1, LEAF);
}
/* стеллаж: полки и товар на них; всё сплошное и стоит на полу */
static void rack(World *w, int x0, int y, int z0, int x1, int z1, int levels, uint8_t stuff) {
    for (int i = 0; i < levels; i++) {
        F(x0, y + i * 2, z0, x1, y + i * 2, z1, DARKWOOD);
        F(x0, y + i * 2 + 1, z0, x1, y + i * 2 + 1, z1, stuff);
    }
    F(x0, y + levels * 2, z0, x1, y + levels * 2, z1, DARKWOOD);
}

/* ---------- улица ---------- */
static bool gen_mode; /* строится кусок подгружаемого города: занятые места старого городка не учитываются */
static void tree(World *w, int x, int z, int h, int r) {
    /* здесь стоят водонапорная башня, водохранилище и бассейн */
    static const int busy[3][4] = {{14, 18, 34, 38}, {10, 160, 74, 192}, {116, 156, 164, 184}};
    for (int i = 0; i < 3 && !gen_mode; i++)
        if (x + r >= busy[i][0] && x - r <= busy[i][2] && z + r >= busy[i][1] && z - r <= busy[i][3]) return;
    F(x, G, z, x + 1, G + h, z + 1, TRUNK);
    int cy = G + h + r - 1;
    for (int dy = -r; dy <= r; dy++)
        for (int dz = -r - 1; dz <= r + 1; dz++)
            for (int dx = -r - 1; dx <= r + 1; dx++) {
                uint32_t n = (uint32_t)(x + dx) * 73856093u ^ (uint32_t)(cy + dy) * 19349663u ^ (uint32_t)(z + dz) * 83492791u;
                float wobble = ((n >> 9) & 15) / 15.0f * 1.7f - 0.6f;
                if (sqrtf((float)(dx * dx + dz * dz) + dy * dy * 1.5f) < r + wobble) S(x + dx, cy + dy, z + dz, LEAF);
            }
}
static void car(World *w, int x, int z, uint8_t paint_, bool along_x) {
    int i = car_register(w, x, z, paint_, along_x ? 1 : 0);
    if (i >= 0) car_place(w, i);
}
static void street_lamp(World *w, int x, int z, int dx, int dz) {
    F(x, G, z, x, G + 14, z, BLACK);
    for (int k = 0; k <= 3; k++) S(x + dx * k, G + 14, z + dz * k, BLACK);
    S(x + dx * 3, G + 13, z + dz * 3, LAMPGLASS);
}
static void bench(World *w, int x, int z, bool along_x, int back) {
    int ax = along_x, az = !along_x;
    for (int e = 0; e <= 6; e += 6) S(x + ax * e, G, z + az * e, BLACK);
    F(x, G + 1, z, x + ax * 6, G + 1, z + az * 6, WOOD);
    F(x + az * back, G + 1, z + ax * back, x + az * back + ax * 6, G + 1, z + ax * back + az * 6, WOOD);
    F(x + az * back, G + 2, z + ax * back, x + az * back + ax * 6, G + 3, z + ax * back + az * 6, WOOD);
}
static void bin(World *w, int x, int z) {
    F(x, G, z, x + 1, G + 2, z + 1, GREEN);
    F(x, G + 3, z, x + 1, G + 3, z + 1, BLACK);
}
static void fence(World *w, int x0, int z0, int x1, int z1) {
    for (int x = x0; x <= x1; x++)
        for (int z = z0; z <= z1; z++) {
            S(x, G + 2, z, WHITE);
            if ((x + z) % 2 == 0) F(x, G, z, x, G + 3, z, WHITE);
        }
}
static void flowers(World *w, int x0, int z0, int x1, int z1) {
    paint(w, x0, z0, x1, z1, DIRT);
    for (int x = x0; x <= x1; x++)
        for (int z = z0; z <= z1; z++) {
            int n = (x * 7 + z * 13) % 11;
            if (n < 4) S(x, G, z, LEAF);
            if (n == 0) S(x, G + 1, z, RED);
            if (n == 1) S(x, G + 1, z, YELLOW);
        }
}

/* ---------- здания ---------- */
static void shop(World *w) {
    region(w, 50, 29, 87, 85);
    paint(w, 54, 32, 81, 81, TILE);
    paint(w, 82, 30, 85, 83, SIDEWALK);
    walls(w, 52, 30, 83, 83, G, G + 11, BRICK, PLASTER);
    F(52, G + 12, 30, 83, G + 12, 83, CONCRETE);
    walls(w, 52, 30, 83, 83, G + 13, G + 14, BRICK, BRICK);
    window_x(w, 33, 47, G + 2, G + 8, 83, -1);
    window_x(w, 63, 79, G + 2, G + 8, 83, -1);
    window_z(w, 60, 72, G + 3, G + 8, 30, 1);
    window_z(w, 60, 72, G + 3, G + 8, 83, -1);
    CLEAR(82, G, 52, 83, G + 7, 57);
    /* козырёк в полоску и вывеска */
    for (int z = 50; z <= 59; z++) F(84, G + 9, z, 87, G + 9, z, (z / 2) % 2 ? RED : WHITE);
    F(83, G + 13, 32, 83, G + 21, 81, DARKWOOD);
    sign(w, "ПРОДУКТЫ", 84, G + 14, 33, 0, 1, YELLOW);
    /* торговый зал */
    const int rows[4] = {36, 45, 65, 74};
    for (int i = 0; i < 4; i++) rack(w, 59, G, rows[i], 74, rows[i] + 1, 3, GOODS);
    /* холодильники вдоль дальней стены */
    for (int z = 33; z <= 80; z++) {
        bool post = (z - 33) % 8 == 0 || z == 80;
        F(54, G, z, 54, G + 7, z, post ? WHITE : GOODS);
        F(55, G + 1, z, 55, G + 6, z, post ? WHITE : GLASS);
        S(55, G, z, WHITE);
        F(54, G + 8, z, 55, G + 8, z, WHITE);
    }
    /* касса */
    F(75, G, 60, 76, G + 2, 68, DARKWOOD);
    F(75, G + 3, 60, 76, G + 3, 68, WOOD);
    F(75, G + 4, 62, 75, G + 5, 63, BLACK);
    S(76, G + 4, 66, GOODS);
    /* ящики с овощами у окна */
    for (int z = 35; z <= 45; z += 5) {
        F(78, G, z, 80, G + 1, z + 3, WOOD);
        F(78, G + 2, z, 80, G + 2, z + 3, z == 40 ? RED : z == 35 ? GREEN : YELLOW);
    }
    plant(w, 79, G, 78);
    pendant(w, 66, G + 10, 41, G + 12);
    pendant(w, 66, G + 10, 70, G + 12);
    pendant(w, 72, G + 10, 55, G + 12);
    pendant(w, 58, G + 10, 55, G + 12);
}

static void cafe(World *w) {
    region(w, 104, 48, 141, 85);
    paint(w, 110, 52, 137, 81, PARQUET);
    paint(w, 106, 50, 107, 83, SIDEWALK);
    walls(w, 108, 50, 139, 83, G, G + 10, BRICK, PLASTER_Y);
    F(108, G + 11, 50, 139, G + 11, 83, WOOD);
    walls(w, 108, 50, 139, 83, G + 12, G + 13, BRICK, BRICK);
    window_x(w, 53, 62, G + 2, G + 8, 108, 1);
    window_x(w, 73, 80, G + 2, G + 8, 108, 1);
    window_z(w, 115, 122, G + 3, G + 8, 50, 1);
    window_z(w, 127, 134, G + 3, G + 8, 50, 1);
    CLEAR(108, G, 65, 109, G + 7, 70);
    for (int z = 51; z <= 82; z++) F(105, G + 9, z, 107, G + 9, z, (z / 2) % 2 ? GREEN : WHITE);
    F(108, G + 12, 52, 108, G + 21, 81, DARKWOOD);
    sign(w, "КАФЕ", 107, G + 14, 78, 0, -1, WHITE);
    /* стойка с кофемашиной */
    F(130, G, 55, 132, G + 2, 77, DARKWOOD);
    F(129, G + 3, 55, 132, G + 3, 77, WOOD);
    F(131, G + 4, 58, 132, G + 6, 61, METAL);
    S(130, G + 4, 59, BLACK);
    for (int z = 65; z <= 75; z += 3) S(130, G + 4, z, WHITE);
    for (int z = 57; z <= 75; z += 6) { S(127, G, z, METAL); S(127, G + 1, z, METAL); S(127, G + 2, z, RED); }
    /* полки с бутылками на задней стене */
    for (int i = 0; i < 3; i++) {
        F(137, G + 3 + i * 3, 56, 137, G + 3 + i * 3, 76, DARKWOOD);
        F(137, G + 4 + i * 3, 57, 137, G + 4 + i * 3, 75, GOODS);
    }
    const int tables[5][2] = {{115, 57}, {115, 77}, {123, 63}, {123, 74}, {123, 54}};
    for (int i = 0; i < 5; i++) {
        int x = tables[i][0], z = tables[i][1];
        table(w, x, G, z, 1, 1, WHITE);
        chair(w, x - 2, G, z, -1, 0, RED);
        chair(w, x + 2, G, z, 1, 0, RED);
        S(x, G + 3, z, i % 2 ? YELLOW : BLUE);
        pendant(w, x, G + 8, z, G + 11);
    }
    plant(w, 111, G, 53);
    plant(w, 111, G, 79);
    plant(w, 135, G, 79);
    pendant(w, 129, G + 8, 68, G + 11);
}

static void house(World *w) {
    region(w, 42, 103, 81, 141);
    paint(w, 46, 110, 61, 137, PARQUET);
    paint(w, 63, 110, 77, 137, TILE);
    paint(w, 52, 106, 56, 109, SIDEWALK);
    walls(w, 44, 108, 79, 139, G, G + 9, PLASTER_B, PLASTER);
    F(44, G + 10, 108, 79, G + 10, 139, WOOD);
    walls(w, 44, 108, 79, 139, G + 11, G + 20, PLASTER_B, PLASTER_Y);
    F(44, G + 21, 108, 79, G + 21, 139, WOOD);
    /* пояс и углы */
    for (int y = G; y <= G + 20; y++) { S(44, y, 108, WHITE); S(79, y, 108, WHITE); S(44, y, 139, WHITE); S(79, y, 139, WHITE); }
    F(44, G + 10, 108, 79, G + 10, 108, WHITE);
    /* двускатная крыша и фронтоны */
    for (int k = 0; k <= 16; k++) {
        int y = G + 22 + k / 2;
        F(43, y, 107 + k, 80, y, 107 + k, ROOFRED);
        F(43, y, 140 - k, 80, y, 140 - k, ROOFRED);
        if (k / 2 > 0) {
            F(44, G + 22, 107 + k, 45, y - 1, 107 + k, PLASTER_B);
            F(44, G + 22, 140 - k, 45, y - 1, 140 - k, PLASTER_B);
            F(78, G + 22, 107 + k, 79, y - 1, 107 + k, PLASTER_B);
            F(78, G + 22, 140 - k, 79, y - 1, 140 - k, PLASTER_B);
        }
    }
    F(70, G + 22, 128, 73, G + 34, 131, BRICK);
    F(69, G + 35, 127, 74, G + 35, 132, CONCRETE);
    /* внутренняя перегородка с проёмами */
    F(62, G, 110, 62, G + 20, 137, PLASTER);
    CLEAR(62, G, 115, 62, G + 7, 121);
    CLEAR(62, G + 11, 115, 62, G + 18, 121);
    /* дверь и крыльцо */
    CLEAR(52, G, 108, 56, G + 7, 109);
    F(49, G + 8, 104, 59, G + 8, 107, ROOFRED);
    F(49, G, 104, 49, G + 7, 104, WHITE);
    F(59, G, 104, 59, G + 7, 104, WHITE);
    for (int floor = 0; floor < 2; floor++) {
        int y = G + floor * 11;
        if (floor) window_z(w, 49, 58, y + 2, y + 7, 108, 1);
        else window_z(w, 46, 49, y + 2, y + 7, 108, 1);
        window_z(w, 66, 74, y + 2, y + 7, 108, 1);
        window_z(w, 66, 72, y + 3, y + 7, 139, -1);
        window_x(w, 114, 122, y + 2, y + 7, 44, 1);
        window_x(w, 116, 124, y + 3, y + 7, 79, -1);
    }
    /* лестница вдоль дальней стены */
    CLEAR(51, G + 10, 132, 59, G + 10, 137);
    for (int k = 0; k <= 10; k++) F(49 + k, G, 132, 49 + k, G + k, 137, WOOD);
    /* гостиная */
    paint(w, 49, 115, 58, 126, CARPET);
    F(46, G, 114, 49, G + 1, 126, RED);
    F(46, G + 2, 114, 46, G + 4, 126, RED);
    F(46, G + 2, 114, 49, G + 2, 114, RED);
    F(46, G + 2, 126, 49, G + 2, 126, RED);
    S(47, G + 2, 117, YELLOW);
    S(47, G + 2, 123, BLUE);
    F(53, G, 118, 54, G, 122, DARKWOOD);
    F(52, G + 1, 117, 55, G + 1, 123, WOOD);
    S(53, G + 2, 119, WHITE);
    S(54, G + 2, 121, BOOKS);
    F(59, G, 124, 61, G + 1, 130, DARKWOOD);
    F(61, G + 2, 125, 61, G + 6, 129, BLACK);
    plant(w, 59, G, 111);
    pendant(w, 53, G + 8, 120, G + 10);
    /* кухня */
    F(64, G, 135, 77, G + 2, 137, WHITE);
    F(64, G + 3, 135, 77, G + 3, 137, DARKWOOD);
    F(68, G + 3, 135, 70, G + 3, 136, BLACK);
    F(68, G + 4, 135, 68, G + 4, 135, METAL);
    F(73, G + 3, 135, 74, G + 3, 136, METAL);
    F(64, G + 7, 137, 65, G + 9, 137, WOOD);
    F(73, G + 7, 137, 77, G + 9, 137, WOOD);
    F(75, G, 129, 77, G + 8, 133, WHITE);
    F(74, G + 3, 130, 74, G + 6, 130, METAL);
    table(w, 69, G, 120, 2, 2, WOOD);
    chair(w, 65, G, 120, -1, 0, DARKWOOD);
    chair(w, 73, G, 120, 1, 0, DARKWOOD);
    chair(w, 69, G, 116, 0, -1, DARKWOOD);
    S(68, G + 3, 120, WHITE);
    S(70, G + 3, 121, RED);
    pendant(w, 69, G + 8, 120, G + 10);
    /* спальня наверху */
    int y = G + 11;
    paint(w, 63, 110, 63, 110, TILE);
    F(68, y, 127, 77, y, 137, DARKWOOD);
    F(68, y + 1, 127, 76, y + 1, 137, WHITE);
    F(68, y + 1, 127, 73, y + 1, 137, BLUE);
    F(75, y + 2, 129, 76, y + 2, 131, WHITE);
    F(75, y + 2, 133, 76, y + 2, 135, WHITE);
    F(77, y + 1, 127, 77, y + 4, 137, DARKWOOD);
    F(75, y, 124, 77, y + 1, 125, WOOD);
    lamp(w, 76, y + 2, 124);
    F(63, y, 133, 65, y + 7, 137, DARKWOOD);
    F(66, y + 2, 135, 66, y + 4, 135, METAL);
    F(66, y - 1, 112, 74, y - 1, 118, WOOD);
    plant(w, 75, y, 111);
    pendant(w, 70, y + 8, 121, y + 10);
    /* кабинет */
    F(46, y, 112, 46, y + 1, 112, DARKWOOD);
    F(46, y, 120, 46, y + 1, 120, DARKWOOD);
    F(46, y + 2, 112, 49, y + 2, 120, WOOD);
    F(46, y + 3, 115, 46, y + 5, 118, BLACK);
    S(48, y + 3, 116, WHITE);
    S(47, y + 3, 113, YELLOW);
    chair(w, 51, y, 116, 1, 0, BLUE);
    rack(w, 58, y, 123, 61, 130, 3, BOOKS);
    pendant(w, 53, y + 8, 120, y + 10);
}

static void library(World *w) {
    region(w, 110, 104, 149, 139);
    paint(w, 114, 110, 145, 135, PARQUET);
    paint(w, 127, 106, 132, 109, SIDEWALK);
    walls(w, 112, 108, 147, 137, G, G + 11, BRICK, PLASTER_G);
    F(112, G + 12, 108, 147, G + 12, 137, CONCRETE);
    walls(w, 112, 108, 147, 137, G + 13, G + 14, BRICK, BRICK);
    window_z(w, 115, 123, G + 2, G + 8, 108, 1);
    window_z(w, 136, 144, G + 2, G + 8, 108, 1);
    window_x(w, 116, 122, G + 8, G + 10, 112, 1);
    window_x(w, 116, 122, G + 8, G + 10, 147, -1);
    CLEAR(127, G, 108, 132, G + 7, 109);
    for (int x = 125; x <= 134; x += 9) F(x, G, 107, x, G + 9, 107, WHITE);
    F(125, G + 9, 105, 134, G + 10, 107, WHITE);
    F(113, G + 13, 108, 146, G + 21, 108, DARKWOOD);
    sign(w, "КНИГИ", 115, G + 14, 107, 1, 0, YELLOW);
    /* стеллажи */
    rack(w, 114, G, 113, 115, 133, 4, BOOKS);
    rack(w, 144, G, 113, 145, 133, 4, BOOKS);
    rack(w, 120, G, 127, 126, 128, 3, BOOKS);
    rack(w, 133, G, 127, 139, 128, 3, BOOKS);
    rack(w, 118, G, 134, 141, 135, 4, BOOKS);
    /* читальные столы с лампами */
    for (int i = 0; i < 2; i++) {
        int x = i ? 138 : 120;
        table(w, x, G, 118, 2, 3, WOOD);
        F(x, G, 120, x, G + 1, 120, DARKWOOD);
        chair(w, x - 3, G, 117, -1, 0, DARKWOOD);
        chair(w, x + 3, G, 119, 1, 0, DARKWOOD);
        S(x, G + 3, 118, BLACK);
        lamp(w, x, G + 4, 118);
        S(x + 1, G + 3, 120, BOOKS);
        S(x - 1, G + 3, 116, BOOKS);
    }
    /* стойка и глобус */
    F(136, G, 111, 141, G + 2, 112, DARKWOOD);
    F(138, G + 3, 111, 139, G + 4, 111, BLACK);
    F(130, G, 121, 130, G + 2, 121, DARKWOOD);
    for (int dy = -2; dy <= 2; dy++)
        for (int dz = -2; dz <= 2; dz++)
            for (int dx = -2; dx <= 2; dx++)
                if (dx * dx + dy * dy + dz * dz <= 5) S(130 + dx, G + 5 + dy, 121 + dz, (dx * 3 + dy * 5 + dz * 7 + 40) % 7 < 3 ? GREEN : BLUE);
    paint(w, 126, 112, 133, 124, CARPET);
    plant(w, 118, G, 111);
    pendant(w, 122, G + 10, 122, G + 12);
    pendant(w, 137, G + 10, 122, G + 12);
    pendant(w, 130, G + 10, 114, G + 12);
    pendant(w, 130, G + 10, 131, G + 12);
}

static void garage(World *w) {
    region(w, 154, 108, 181, 137);
    paint(w, 158, 112, 177, 133, SIDEWALK);
    paint(w, 160, 106, 174, 111, ASPHALT);
    walls(w, 156, 110, 179, 135, G, G + 10, BRICK, CONCRETE);
    F(156, G + 11, 110, 179, G + 11, 135, METAL);
    CLEAR(160, G, 110, 175, G + 8, 111);
    F(160, G + 9, 109, 175, G + 9, 109, METAL);
    window_x(w, 118, 126, G + 5, G + 8, 179, -1);
    car(w, 161, 115, BLUE, false);
    F(174, G + 2, 122, 177, G + 2, 133, WOOD);
    F(174, G, 122, 174, G + 1, 122, METAL);
    F(174, G, 133, 174, G + 1, 133, METAL);
    F(176, G + 3, 124, 177, G + 4, 126, RED);
    F(175, G + 3, 129, 175, G + 3, 131, METAL);
    for (int i = 0; i < 3; i++) {
        F(158, G + i * 2, 130, 160, G + i * 2 + 1, 132, BLACK);
        S(159, G + i * 2 + 1, 131, METAL);
    }
    rack(w, 162, G, 132, 170, 133, 3, GOODS);
    pendant(w, 172, G + 9, 122, G + 11);
}

static void clock_tower(World *w) {
    region(w, 18, 56, 36, 74);
    walls(w, 20, 58, 33, 71, G, G + 25, BRICK, PLASTER);
    CLEAR(32, G, 62, 33, G + 7, 66);
    for (int y = G + 9; y <= G + 25; y += 8) F(19, y, 57, 34, y, 72, CONCRETE);
    CLEAR(24, G + 9, 62, 29, G + 9, 67);
    window_x(w, 62, 66, G + 11, G + 15, 33, -1);
    window_z(w, 24, 29, G + 11, G + 15, 58, 1);
    /* циферблаты на двух сторонах */
    for (int a = -4; a <= 4; a++)
        for (int b = -4; b <= 4; b++) {
            if (a * a + b * b > 19) continue;
            uint8_t m = (a == 0 && b >= 0 && b <= 3) || (b == 0 && a >= 0 && a <= 2) ? BLACK : a * a + b * b > 11 ? YELLOW : WHITE;
            S(34, G + 21 + b, 64 - a, m);
            S(26 + a, G + 21 + b, 57, m);
        }
    for (int k = 0; k <= 7; k++) F(19 + k, G + 26 + k, 57 + k, 34 - k, G + 26 + k, 72 - k, ROOFRED);
    pendant(w, 23, G + 7, 68, G + 9);
}

static void park(World *w) {
    paint(w, 108, 26, 168, 33, SIDEWALK);
    paint(w, 128, 8, 135, 46, SIDEWALK);
    for (int dz = -10; dz <= 10; dz++)
        for (int dx = -10; dx <= 10; dx++) {
            float r = sqrtf((float)(dx * dx + dz * dz));
            if (r > 10.5f) continue;
            paint(w, 132 + dx, 29 + dz, 132 + dx, 29 + dz, SIDEWALK);
            if (r > 6.5f && r <= 8.3f) F(132 + dx, G, 29 + dz, 132 + dx, G + 2, 29 + dz, CONCRETE);
            else if (r <= 6.5f) water_box(w, 132 + dx, G, 29 + dz, 132 + dx, G + 1, 29 + dz);
        }
    F(131, G, 28, 133, G + 4, 30, CONCRETE);
    F(130, G + 5, 27, 134, G + 5, 31, CONCRETE);
    F(131, G + 6, 28, 133, G + 6, 30, WATER);
    S(132, G + 7, 29, WATER);
    bench(w, 117, 20, true, -1);
    bench(w, 143, 20, true, -1);
    bench(w, 117, 38, true, 1);
    bench(w, 143, 38, true, 1);
    flowers(w, 112, 10, 124, 15);
    flowers(w, 142, 10, 154, 15);
    flowers(w, 112, 41, 123, 44);
    flowers(w, 142, 41, 154, 44);
    tree(w, 114, 20, 8, 5);
    tree(w, 152, 20, 9, 5);
    tree(w, 162, 42, 7, 4);
    tree(w, 119, 42, 7, 4);
    tree(w, 160, 10, 8, 5);
    /* беседка */
    paint(w, 156, 26, 168, 38, PARQUET);
    for (int i = 0; i < 4; i++) F(156 + (i & 1) * 12, G, 26 + (i >> 1) * 12, 156 + (i & 1) * 12, G + 10, 26 + (i >> 1) * 12, WHITE);
    for (int k = 0; k <= 6; k++) F(155 + k, G + 11 + k / 2, 25 + k, 169 - k, G + 11 + k / 2, 39 - k, ROOFRED);
    F(156, G + 10, 26, 168, G + 10, 38, WOOD);
    table(w, 162, G, 32, 1, 1, WOOD);
    chair(w, 159, G, 32, -1, 0, WOOD);
    chair(w, 165, G, 32, 1, 0, WOOD);
}

static void playground(World *w) {
    paint(w, 14, 112, 38, 138, DIRT);
    paint(w, 18, 116, 26, 124, SAND);
    for (int x = 17; x <= 27; x++) { S(x, G, 115, WOOD); S(x, G, 125, WOOD); }
    for (int z = 115; z <= 125; z++) { S(17, G, z, WOOD); S(27, G, z, WOOD); }
    F(20, G, 119, 21, G, 120, SAND);
    S(24, G, 122, RED);
    /* качели */
    for (int x = 18; x <= 34; x += 16) F(x, G, 132, x, G + 10, 132, RED);
    F(18, G + 11, 132, 34, G + 11, 132, RED);
    for (int x = 23; x <= 29; x += 6) {
        F(x - 1, G + 3, 132, x - 1, G + 10, 132, BLACK);
        F(x + 1, G + 3, 132, x + 1, G + 10, 132, BLACK);
        F(x - 1, G + 2, 131, x + 1, G + 2, 133, YELLOW);
    }
    /* горка */
    F(34, G, 118, 36, G + 5, 118, BLUE);
    for (int k = 0; k <= 6; k++) F(34, G + 6 - k, 119 + k, 36, G + 6 - k, 120 + k, YELLOW);
}

/* две улицы в каждую сторону: сетка кварталов */
static const int ROAD_X[3] = {86, 278, 470}, ROAD_Z[3] = {86, 196, 306};
static bool crossing(const int *roads, int i) {
    for (int k = 0; k < 3; k++)
        if (i > roads[k] - 10 && i < roads[k] + 30) return true;
    return false;
}
static void streets(World *w) {
    paint(w, 0, 0, SX - 1, SZ - 1, GRASS);
    for (int r = 0; r < 3; r++) {
        paint(w, ROAD_X[r], 0, ROAD_X[r] + 19, SZ - 1, SIDEWALK);
        paint(w, 0, ROAD_Z[r], SX - 1, ROAD_Z[r] + 19, SIDEWALK);
    }
    for (int r = 0; r < 3; r++) {
        paint(w, ROAD_X[r] + 2, 0, ROAD_X[r] + 17, SZ - 1, ASPHALT);
        paint(w, 0, ROAD_Z[r] + 2, SX - 1, ROAD_Z[r] + 17, ASPHALT);
    }
    for (int r = 0; r < 3; r++) {
        for (int i = 0; i < SX; i++)
            if (i % 10 < 5 && !crossing(ROAD_X, i)) paint(w, i, ROAD_Z[r] + 9, i, ROAD_Z[r] + 10, MARK);
        for (int i = 0; i < SZ; i++)
            if (i % 10 < 5 && !crossing(ROAD_Z, i)) paint(w, ROAD_X[r] + 9, i, ROAD_X[r] + 10, i, MARK);
    }
    for (int a = 0; a < 3; a++)
        for (int b = 0; b < 3; b++) {
            int x = ROAD_X[a], z = ROAD_Z[b];
            for (int k = 5; k <= 14; k += 3) {
                paint(w, x + k, z - 4, x + k + 1, z + 2, MARK);
                paint(w, x + k, z + 17, x + k + 1, z + 23, MARK);
                paint(w, x - 4, z + k, x + 2, z + k + 1, MARK);
                paint(w, x + 17, z + k, x + 23, z + k + 1, MARK);
            }
        }
    for (int r = 0; r < 3; r++) {
        for (int i = 18; i < SX - 14; i += 26) {
            if (!crossing(ROAD_X, i + 9)) street_lamp(w, i + 9, ROAD_Z[r] + 1, 0, 1);
            if (!crossing(ROAD_X, i)) street_lamp(w, i, ROAD_Z[r] + 18, 0, -1);
        }
        for (int i = 18; i < SZ - 14; i += 26) {
            if (!crossing(ROAD_Z, i)) street_lamp(w, ROAD_X[r] + 1, i, 1, 0);
            if (!crossing(ROAD_Z, i + 9)) street_lamp(w, ROAD_X[r] + 18, i + 9, -1, 0);
        }
    }
}

/* ---------- новые кварталы ---------- */
static void bed(World *w, int x, int y, int z, uint8_t cover) {
    F(x, y, z, x + 4, y, z + 8, DARKWOOD);
    F(x, y + 1, z + 1, x + 4, y + 1, z + 8, cover);
    F(x + 1, y + 2, z + 1, x + 3, y + 2, z + 2, WHITE);
    F(x, y + 1, z, x + 4, y + 3, z, DARKWOOD);
}
/* спинка со стороны меньших z */
static void sofa(World *w, int x, int y, int z, int len, uint8_t m) {
    F(x, y, z, x + len - 1, y + 1, z + 2, m);
    F(x, y + 2, z, x + len - 1, y + 3, z, m);
    F(x, y + 2, z, x, y + 2, z + 2, m);
    F(x + len - 1, y + 2, z, x + len - 1, y + 2, z + 2, m);
}
static void tv(World *w, int x, int y, int z) {
    F(x, y, z, x + 5, y + 1, z + 1, DARKWOOD);
    F(x, y + 2, z + 1, x + 5, y + 5, z + 1, BLACK);
}
static void wardrobe(World *w, int x, int y, int z) {
    F(x, y, z, x + 4, y + 6, z + 1, DARKWOOD);
    S(x + 1, y + 3, z - 1, METAL);
    S(x + 3, y + 3, z - 1, METAL);
}
/* лестница: по кубику вверх на каждый шаг, ступени в два кубика держат друг друга */
static void stairs_x(World *w, int x, int y, int z0, int z1, int rise, int dir) {
    for (int k = 0; k < rise; k++) F(x + dir * k, y + (k ? k - 1 : 0), z0, x + dir * k, y + k, z1, CONCRETE);
}
static void stairs_z(World *w, int x0, int x1, int y, int z, int rise, int dir) {
    for (int k = 0; k < rise; k++) F(x0, y + (k ? k - 1 : 0), z + dir * k, x1, y + k, z + dir * k, CONCRETE);
}

static void pump(World *w, int x, int z) {
    F(x, G, z - 1, x + 1, G, z + 2, CONCRETE);
    F(x, G + 1, z, x + 1, G + 4, z + 1, BARREL); /* колонка с топливом: взрывается */
    F(x, G + 5, z, x + 1, G + 6, z + 1, WHITE);
    F(x, G + 3, z - 1, x, G + 4, z - 1, BLACK);
}
static void gas_station(World *w) {
    region(w, 190, 30, 244, 72);
    region(w, 248, 14, 272, 50);
    paint(w, 186, 10, 274, 85, ASPHALT);
    paint(w, 186, 8, 274, 9, SIDEWALK);
    for (int i = 0; i < 4; i++) {
        int x = 197 + (i & 1) * 39, z = 40 + (i >> 1) * 20;
        F(x, G, z, x + 1, G + 13, z + 1, WHITE);
    }
    F(192, G + 14, 32, 241, G + 15, 68, WHITE);
    F(192, G + 14, 32, 241, G + 14, 32, RED);
    F(192, G + 14, 32, 192, G + 14, 68, RED);
    F(241, G + 14, 32, 241, G + 14, 68, RED);
    F(192, G + 16, 68, 241, G + 24, 68, BLUE);
    sign(w, "ЗАПРАВКА", 240, G + 17, 69, -1, 0, WHITE);
    for (int i = 0; i < 4; i++) pump(w, 208 + (i & 1) * 16, 44 + (i >> 1) * 12);
    lamp(w, 204, G + 13, 50);
    lamp(w, 218, G + 13, 50);
    lamp(w, 232, G + 13, 50);
    car(w, 213, 40, YELLOW, false);
    car(w, 228, 46, WHITE, false);
    /* магазинчик при заправке */
    paint(w, 252, 18, 268, 46, TILE);
    walls(w, 250, 16, 270, 48, G, G + 10, PLASTER_Y, WHITE);
    F(250, G + 11, 16, 270, G + 11, 48, RED);
    CLEAR(250, G, 28, 251, G + 7, 34);
    window_x(w, 37, 45, G + 2, G + 7, 250, 1);
    window_z(w, 254, 266, G + 2, G + 7, 48, -1);
    rack(w, 256, G, 21, 265, 22, 2, GOODS);
    rack(w, 259, G, 30, 265, 31, 2, GOODS);
    F(255, G, 40, 256, G + 2, 45, DARKWOOD);
    F(255, G + 3, 42, 255, G + 4, 43, BLACK);
    F(268, G, 20, 268, G + 7, 44, GOODS);
    pendant(w, 260, G + 8, 36, G + 11);
}

static void fire_truck(World *w, int x, int z) {
    for (int o = 2; o <= 16; o += 14) {
        F(x, G, z + o, x, G + 2, z + o + 3, BLACK);
        F(x + 8, G, z + o, x + 8, G + 2, z + o + 3, BLACK);
        F(x + 1, G + 1, z + o + 1, x + 7, G + 1, z + o + 1, METAL);
    }
    F(x, G + 3, z, x + 8, G + 5, z + 21, RED);
    F(x, G + 6, z + 16, x + 8, G + 9, z + 21, RED);
    CLEAR(x + 1, G + 6, z + 17, x + 7, G + 8, z + 20);
    F(x + 1, G + 7, z + 21, x + 7, G + 8, z + 21, GLASS);
    F(x, G + 7, z + 18, x, G + 8, z + 19, GLASS);
    F(x + 8, G + 7, z + 18, x + 8, G + 8, z + 19, GLASS);
    F(x + 3, G + 10, z + 18, x + 5, G + 10, z + 19, BLUE);
    S(x + 1, G + 4, z + 21, LAMPGLASS);
    S(x + 7, G + 4, z + 21, LAMPGLASS);
    F(x + 2, G + 6, z, x + 2, G + 6, z + 14, METAL);
    F(x + 6, G + 6, z, x + 6, G + 6, z + 14, METAL);
    for (int k = 0; k <= 14; k += 2) F(x + 3, G + 6, z + k, x + 5, G + 6, z + k, METAL);
}
static void fire_station(World *w) {
    region(w, 304, 18, 367, 62);
    region(w, 368, 20, 382, 36);
    paint(w, 308, 22, 364, 56, CONCRETE);
    paint(w, 308, 59, 362, 85, SIDEWALK);
    walls(w, 306, 20, 366, 58, G, G + 13, BRICK, CONCRETE);
    F(306, G + 14, 20, 366, G + 14, 58, CONCRETE);
    walls(w, 306, 20, 366, 58, G + 15, G + 23, BRICK, PLASTER);
    F(306, G + 24, 20, 366, G + 24, 58, ROOF);
    CLEAR(312, G, 57, 328, G + 10, 58);
    CLEAR(336, G, 57, 352, G + 10, 58);
    F(311, G + 11, 59, 329, G + 11, 59, WHITE);
    F(335, G + 11, 59, 353, G + 11, 59, WHITE);
    fire_truck(w, 316, 27);
    fire_truck(w, 340, 30);
    for (int x = 310; x <= 354; x += 11) window_z(w, x, x + 6, G + 17, G + 21, 58, -1);
    window_x(w, 26, 34, G + 17, G + 21, 306, 1);
    window_x(w, 42, 50, G + 17, G + 21, 306, 1);
    CLEAR(358, G + 14, 39, 363, G + 14, 51);
    stairs_z(w, 358, 363, G, 52, 15, -1);
    for (int i = 0; i < 4; i++) bed(w, 310 + i * 9, G + 15, 23, i & 1 ? BLUE : RED);
    table(w, 334, G + 15, 45, 3, 2, WOOD);
    chair(w, 329, G + 15, 45, -1, 0, DARKWOOD);
    chair(w, 339, G + 15, 45, 1, 0, DARKWOOD);
    wardrobe(w, 348, G + 15, 22);
    pendant(w, 322, G + 11, 40, G + 14);
    pendant(w, 346, G + 11, 40, G + 14);
    pendant(w, 322, G + 21, 38, G + 24);
    pendant(w, 346, G + 21, 38, G + 24);
    F(310, G + 25, 58, 362, G + 33, 58, RED);
    sign(w, "ПОЖАРНАЯ", 359, G + 26, 59, -1, 0, WHITE);
    /* смотровая вышка */
    walls(w, 370, 22, 380, 32, G, G + 36, BRICK, PLASTER);
    CLEAR(370, G, 25, 371, G + 7, 29);
    F(369, G + 37, 21, 381, G + 37, 33, CONCRETE);
    for (int i = 0; i < 2; i++) {
        window_x(w, 25, 29, G + 30, G + 34, i ? 380 : 370, i ? -1 : 1);
        window_z(w, 373, 377, G + 30, G + 34, i ? 32 : 22, i ? -1 : 1);
    }
    for (int k = 0; k <= 6; k++) F(369 + k, G + 38 + k, 21 + k, 381 - k, G + 38 + k, 33 - k, ROOFRED);
}

static void school(World *w) {
    region(w, 307, 112, 353, 190);
    paint(w, 298, 146, 309, 158, SIDEWALK);
    paint(w, 353, 114, 380, 190, SIDEWALK);
    paint(w, 312, 116, 348, 186, PARQUET);
    for (int f = 0; f < 3; f++) {
        int y = G + f * 10;
        walls(w, 310, 114, 350, 188, y, y + 8, BRICK, PLASTER);
        F(310, y + 9, 114, 350, y + 9, 188, CONCRETE);
        for (int z = 118; z <= 178; z += 12) {
            if (f || z != 154) window_x(w, z, z + 6, y + 3, y + 6, 310, 1);
            window_x(w, z, z + 6, y + 3, y + 6, 350, -1);
        }
        F(320, y, 116, 320, y + 8, 186, PLASTER_B);
        for (int c = 0; c < 3; c++) {
            int z = 116 + c * 24;
            if (c) F(321, y, z - 1, 348, y + 8, z - 1, PLASTER);
            CLEAR(320, y, z + 8, 320, y + 6, z + 13);
            F(348, y + 2, z + 4, 348, y + 6, z + 17, GREEN);
            for (int i = 0; i < 2; i++)
                for (int j = 0; j < 2; j++) {
                    int dx = 328 + i * 8, dz = z + 4 + j * 11;
                    F(dx + 1, y, dz, dx + 1, y + 1, dz, DARKWOOD);
                    F(dx, y + 2, dz - 2, dx + 1, y + 2, dz + 2, WOOD);
                    chair(w, dx - 2, y, dz, -1, 0, BLUE);
                }
            F(344, y, z + 7, 345, y + 2, z + 12, DARKWOOD);
            pendant(w, 334, y + 7, z + 11, y + 9);
        }
        int sz = f % 2 ? 150 : 124;
        CLEAR(312, y + 9, sz, 316, y + 9, sz + 8);
        stairs_z(w, 312, 316, y, sz, 10, 1);
        pendant(w, 316, y + 7, 182, y + 9);
    }
    CLEAR(310, G, 149, 311, G + 7, 156);
    walls(w, 310, 114, 350, 188, G + 30, G + 31, BRICK, BRICK);
    F(309, G + 29, 136, 309, G + 39, 168, DARKWOOD);
    sign(w, "ШКОЛА", 308, G + 31, 166, 0, -1, WHITE);
    /* двор: кольцо, скамейки, забор */
    F(376, G, 150, 376, G + 13, 150, METAL);
    F(375, G + 10, 147, 375, G + 15, 153, WHITE);
    F(372, G + 11, 149, 374, G + 11, 151, RED);
    CLEAR(373, G + 11, 150, 373, G + 11, 150);
    bench(w, 358, 118, true, -1);
    bench(w, 358, 182, true, 1);
    fence(w, 382, 112, 382, 192);
}

/* пятиэтажка без пятого этажа: две квартиры на площадке, лестница посередине */
static void apartments(World *w) {
    region(w, 193, 112, 265, 152);
    paint(w, 224, 106, 234, 117, SIDEWALK);
    paint(w, 198, 120, 260, 146, PARQUET);
    for (int f = 0; f < 4; f++) {
        int y = G + f * 10;
        walls(w, 196, 118, 262, 148, y, y + 8, BRICK, f % 2 ? PLASTER_G : PLASTER_Y);
        F(196, y + 9, 118, 262, y + 9, 148, CONCRETE);
        F(220, y, 120, 220, y + 8, 146, PLASTER);
        F(238, y, 120, 238, y + 8, 146, PLASTER);
        CLEAR(220, y, 136, 220, y + 6, 141);
        CLEAR(238, y, 136, 238, y + 6, 141);
        const int wx[4] = {201, 210, 243, 252};
        for (int i = 0; i < 4; i++) {
            window_z(w, wx[i], wx[i] + 5, y + 3, y + 6, 118, 1);
            window_z(w, wx[i], wx[i] + 5, y + 3, y + 6, 148, -1);
        }
        window_z(w, 227, 231, y + 3, y + 6, 148, -1);
        if (f)
            for (int i = 0; i < 2; i++) {
                int x = i ? 242 : 200;
                F(x, y - 1, 115, x + 16, y - 1, 117, CONCRETE);
                F(x, y, 115, x + 16, y + 1, 115, METAL);
                F(x, y, 116, x, y + 1, 117, METAL);
                F(x + 16, y, 116, x + 16, y + 1, 117, METAL);
            }
        /* левая квартира */
        bed(w, 199, y, 137, BLUE);
        wardrobe(w, 208, y, 144);
        sofa(w, 199, y, 121, 9, RED);
        tv(w, 200, y, 131);
        table(w, 213, y, 128, 2, 1, WOOD);
        chair(w, 209, y, 128, -1, 0, DARKWOOD);
        chair(w, 217, y, 128, 1, 0, DARKWOOD);
        F(214, y, 144, 218, y + 2, 146, WHITE);
        pendant(w, 208, y + 7, 134, y + 9);
        /* правая */
        bed(w, 255, y, 137, RED);
        wardrobe(w, 246, y, 144);
        sofa(w, 250, y, 121, 9, GREEN);
        tv(w, 252, y, 131);
        table(w, 244, y, 128, 1, 1, WHITE);
        chair(w, 247, y, 128, 1, 0, DARKWOOD);
        F(240, y, 120, 242, y + 6, 122, WHITE);
        pendant(w, 250, y + 7, 134, y + 9);
        /* марши через этаж идут рядом, а не друг над другом */
        int z = f % 2 ? 132 : 123;
        CLEAR(224, y + 9, z, 232, y + 9, z + 5);
        stairs_x(w, 224, y, z, z + 5, 10, 1);
        pendant(w, 229, y + 7, 142, y + 9);
    }
    CLEAR(226, G, 118, 232, G + 7, 119);
    F(224, G + 8, 114, 234, G + 8, 117, CONCRETE);
    walls(w, 196, 118, 262, 148, G + 40, G + 41, BRICK, BRICK);
}

static void construction(World *w) {
    region(w, 196, 158, 240, 190);
    region(w, 246, 166, 262, 182);
    paint(w, 192, 154, 274, 192, DIRT);
    /* недостроенный каркас */
    for (int x = 198; x <= 237; x += 13)
        for (int z = 160; z <= 186; z += 13) {
            int top = x > 215 ? G + 22 : G + 33;
            F(x, G, z, x + 1, top, z + 1, CONCRETE);
            F(x, top + 1, z, x, top + 3, z, METAL);
            F(x + 1, top + 1, z + 1, x + 1, top + 2, z + 1, METAL);
        }
    F(198, G + 11, 160, 238, G + 11, 187, CONCRETE);
    F(198, G + 22, 160, 238, G + 22, 187, CONCRETE);
    F(198, G + 33, 160, 212, G + 33, 187, CONCRETE);
    CLEAR(214, G + 11, 180, 224, G + 11, 184);
    stairs_x(w, 214, G, 180, 184, 12, 1);
    F(198, G, 162, 198, G + 6, 185, BRICK);
    F(200, G, 187, 222, G + 4, 187, BRICK);
    /* башенный кран */
    for (int i = 0; i < 4; i++) F(252 + (i & 1) * 4, G, 172 + (i >> 1) * 4, 252 + (i & 1) * 4, G + 48, 172 + (i >> 1) * 4, YELLOW);
    for (int y = G + 4; y <= G + 48; y += 4) {
        F(252, y, 172, 256, y, 172, YELLOW);
        F(252, y, 176, 256, y, 176, YELLOW);
        F(252, y, 172, 252, y, 176, YELLOW);
        F(256, y, 172, 256, y, 176, YELLOW);
    }
    F(214, G + 49, 173, 272, G + 49, 175, YELLOW);
    F(222, G + 53, 174, 264, G + 53, 174, YELLOW);
    for (int x = 222; x <= 264; x += 6) F(x, G + 50, 174, x, G + 52, 174, YELLOW);
    F(266, G + 45, 171, 272, G + 48, 177, CONCRETE);
    F(247, G + 43, 173, 251, G + 48, 175, YELLOW);
    F(247, G + 44, 173, 247, G + 47, 175, GLASS);
    F(220, G + 43, 174, 220, G + 48, 174, BLACK);
    F(217, G + 39, 172, 223, G + 42, 176, WOOD);
    /* склад материалов */
    for (int i = 0; i < 3; i++) F(242 + i * 8, G, 158, 247 + i * 8, G + 2 + i % 2, 162, BRICK);
    for (int k = 0; k < 4; k++) F(262 + k, G + k, 182 + k, 272 - k, G + k, 190 - k, SAND);
    for (int k = 0; k < 3; k++) F(240, G + k, 184 + k, 248, G + k, 185 + k, METAL);
}

static void chimney(World *w, int x, int z) {
    region(w, x - 1, z - 1, x + 7, z + 7);
    walls(w, x, z, x + 6, z + 6, G, G + 52, BRICK, BRICK);
    for (int y = G + 40; y <= G + 52; y += 6) {
        walls(w, x, z, x + 6, z + 6, y, y + 2, WHITE, WHITE);
        walls(w, x, z, x + 6, z + 6, y - 3, y - 1, RED, RED);
    }
}
static void factory(World *w) {
    region(w, 8, 224, 74, 280);
    paint(w, 4, 218, 84, 284, CONCRETE);
    walls(w, 10, 228, 72, 276, G, G + 18, BRICK, CONCRETE);
    /* зубчатая крыша с окнами */
    for (int s = 0; s < 3; s++) {
        int x0 = 10 + s * 21;
        for (int k = 0; k <= 20; k++) {
            int y = G + 19 + k / 3;
            F(x0 + k, y - 1, 228, x0 + k, y, 276, METAL);
            F(x0 + k, G + 19, 228, x0 + k, y - 1, 229, BRICK);
            F(x0 + k, G + 19, 275, x0 + k, y - 1, 276, BRICK);
        }
        F(x0 + 20, G + 19, 230, x0 + 20, G + 24, 274, GLASS);
    }
    CLEAR(36, G, 228, 46, G + 10, 229);
    for (int x = 14; x <= 62; x += 16) {
        if (x != 30 && x != 46) window_z(w, x, x + 8, G + 6, G + 12, 228, 1);
        window_z(w, x, x + 8, G + 6, G + 12, 276, -1);
    }
    window_x(w, 236, 248, G + 6, G + 12, 10, 1);
    window_x(w, 256, 268, G + 6, G + 12, 10, 1);
    /* конвейер */
    for (int x = 16; x <= 60; x += 11) F(x, G, 244, x, G + 1, 246, BLACK);
    F(16, G + 2, 243, 61, G + 2, 247, METAL);
    for (int x = 19; x <= 55; x += 9) F(x, G + 3, 244, x + 3, G + 5, 246, WOOD);
    /* цистерны */
    for (int i = 0; i < 3; i++) {
        int cx = 22 + i * 14, cz = 265;
        for (int y = G; y <= G + 12; y++)
            for (int z = cz - 5; z <= cz + 5; z++)
                for (int x = cx - 5; x <= cx + 5; x++)
                    if ((x - cx) * (x - cx) + (z - cz) * (z - cz) <= 25) S(x, y, z, METAL);
    }
    for (int i = 0; i < 4; i++) {
        int x = 61 + (i & 1) * 5, z = 260 + (i >> 1) * 6;
        F(x, G, z, x + 2, G + 3, z + 2, BARREL);
    }
    pendant(w, 24, G + 14, 238, G + 22);
    pendant(w, 45, G + 14, 238, G + 22);
    pendant(w, 66, G + 14, 238, G + 22);
    pendant(w, 34, G + 14, 255, G + 19 + 3 / 3);
    F(26, G + 16, 227, 56, G + 25, 227, DARKWOOD);
    sign(w, "ЗАВОД", 27, G + 17, 226, 1, 0, YELLOW);
    chimney(w, 75, 232);
    chimney(w, 75, 262);
}

static void cinema(World *w) {
    region(w, 110, 222, 175, 284);
    paint(w, 130, 216, 154, 223, SIDEWALK);
    paint(w, 114, 226, 170, 240, TILE);
    paint(w, 114, 243, 170, 280, CARPET);
    walls(w, 112, 224, 172, 282, G, G + 20, PLASTER_B, DARKWOOD);
    F(112, G + 21, 224, 172, G + 21, 282, CONCRETE);
    CLEAR(136, G, 224, 148, G + 8, 225);
    window_z(w, 116, 128, G + 3, G + 9, 224, 1);
    window_z(w, 156, 168, G + 3, G + 9, 224, 1);
    F(130, G + 10, 220, 154, G + 11, 223, RED);
    F(128, G + 22, 224, 156, G + 30, 224, BLACK);
    sign(w, "КИНО", 131, G + 23, 223, 1, 0, YELLOW);
    /* фойе */
    F(116, G, 232, 126, G + 2, 234, RED);
    F(116, G + 3, 232, 126, G + 3, 234, WOOD);
    F(118, G + 4, 233, 120, G + 6, 233, YELLOW);
    sofa(w, 158, G, 234, 10, BLUE);
    plant(w, 166, G, 228);
    for (int i = 0; i < 3; i++) F(130 + i * 12, G + 5, 241, 136 + i * 12, G + 12, 241, i == 0 ? RED : i == 1 ? BLUE : YELLOW);
    F(114, G, 242, 170, G + 20, 242, PLASTER_Y);
    CLEAR(118, G, 242, 125, G + 7, 242);
    CLEAR(159, G, 242, 166, G + 7, 242);
    /* зал */
    F(122, G + 6, 280, 162, G + 17, 280, WHITE);
    for (int row = 0; row < 6; row++) {
        int z = 248 + row * 5;
        for (int x = 119; x <= 161; x += 6) {
            if (x > 135 && x < 147) continue;
            F(x, G, z, x + 4, G + 1, z + 1, RED);
            F(x, G + 2, z, x + 4, G + 3, z, RED);
        }
    }
    pendant(w, 128, G + 15, 234, G + 21);
    pendant(w, 156, G + 15, 234, G + 21);
    pendant(w, 118, G + 16, 262, G + 21);
    pendant(w, 166, G + 16, 262, G + 21);
}

static void cottage(World *w, int x0, int z0, uint8_t wall, uint8_t roof, uint8_t soft) {
    int x1 = x0 + 23, z1 = z0 + 23;
    region(w, x0 - 2, z0 - 3, x1 + 2, z1 + 2);
    paint(w, x0 + 2, z0 + 2, x1 - 2, z1 - 2, PARQUET);
    paint(w, x0 + 4, z0 - 10, x0 + 8, z0 + 1, SIDEWALK);
    walls(w, x0, z0, x1, z1, G, G + 9, wall, PLASTER);
    F(x0, G + 10, z0, x1, G + 10, z1, WOOD);
    for (int k = 0; k <= 12; k++) {
        int y = G + 11 + k / 2;
        F(x0 - 1, y, z0 - 1 + k, x1 + 1, y, z0 - 1 + k, roof);
        F(x0 - 1, y, z1 + 1 - k, x1 + 1, y, z1 + 1 - k, roof);
        if (k / 2 > 0)
            for (int side = 0; side < 2; side++) {
                int x = side ? x1 - 1 : x0;
                F(x, G + 11, z0 - 1 + k, x + 1, y - 1, z0 - 1 + k, wall);
                F(x, G + 11, z1 + 1 - k, x + 1, y - 1, z1 + 1 - k, wall);
            }
    }
    CLEAR(x0 + 4, G, z0, x0 + 8, G + 7, z0 + 1);
    window_z(w, x0 + 12, x0 + 19, G + 3, G + 7, z0, 1);
    window_z(w, x0 + 8, x0 + 16, G + 3, G + 7, z1, -1);
    window_x(w, z0 + 8, z0 + 15, G + 3, G + 7, x0, 1);
    window_x(w, z0 + 8, z0 + 15, G + 3, G + 7, x1, -1);
    bed(w, x1 - 6, G, z1 - 10, soft);
    sofa(w, x0 + 3, G, z0 + 11, 8, soft);
    tv(w, x0 + 4, G, z0 + 19);
    table(w, x1 - 6, G, z0 + 6, 1, 1, WOOD);
    chair(w, x1 - 9, G, z0 + 6, -1, 0, DARKWOOD);
    pendant(w, x0 + 12, G + 7, z0 + 12, G + 10);
    fence(w, x0 - 3, z0 - 6, x0 + 2, z0 - 6);
    fence(w, x0 + 10, z0 - 6, x1 + 3, z0 - 6);
    flowers(w, x0 + 11, z0 - 3, x1 - 1, z0 - 2);
}

static void stadium(World *w) {
    paint(w, 306, 224, 378, 278, SIDEWALK);
    paint(w, 309, 227, 375, 275, GRASS);
    paint(w, 311, 229, 373, 229, MARK);
    paint(w, 311, 273, 373, 273, MARK);
    paint(w, 311, 229, 311, 273, MARK);
    paint(w, 373, 229, 373, 273, MARK);
    paint(w, 342, 229, 342, 273, MARK);
    for (int dz = -9; dz <= 9; dz++)
        for (int dx = -9; dx <= 9; dx++)
            if (dx * dx + dz * dz <= 81 && dx * dx + dz * dz > 62) paint(w, 342 + dx, 251 + dz, 342 + dx, 251 + dz, MARK);
    for (int i = 0; i < 2; i++) {
        int x = i ? 373 : 311;
        F(x, G, 242, x, G + 8, 242, WHITE);
        F(x, G, 260, x, G + 8, 260, WHITE);
        F(x, G + 9, 242, x, G + 9, 260, WHITE);
    }
    /* трибуна */
    for (int s = 0; s < 5; s++) {
        F(316, G, 279 + s, 368, G + s * 2, 279 + s, CONCRETE);
        F(316, G + s * 2 + 1, 279 + s, 368, G + s * 2 + 1, 279 + s, s % 2 ? RED : BLUE);
    }
    for (int i = 0; i < 4; i++) {
        int x = i & 1 ? 379 : 305, z = i >> 1 ? 280 : 224;
        F(x, G, z, x, G + 30, z, METAL);
        F(x - 2, G + 31, z, x + 2, G + 34, z, METAL);
        F(x - 1, G + 32, z + (i >> 1 ? -1 : 1), x + 1, G + 33, z + (i >> 1 ? -1 : 1), LAMPGLASS);
    }
}

/* ---------- вода ---------- */
static void water_tower(World *w) {
    region(w, 14, 18, 34, 38);
    paint(w, 14, 18, 34, 38, SIDEWALK);
    for (int i = 0; i < 4; i++) {
        int x = 18 + (i & 1) * 11, z = 22 + (i >> 1) * 11;
        F(x, G, z, x + 1, G + 13, z + 1, CONCRETE);
    }
    F(20, G + 6, 22, 28, G + 6, 22, METAL);
    F(20, G + 6, 34, 28, G + 6, 34, METAL);
    F(18, G + 6, 24, 18, G + 6, 32, METAL);
    F(30, G + 6, 24, 30, G + 6, 32, METAL);
    for (int z = 18; z <= 38; z++)
        for (int x = 14; x <= 34; x++) {
            float r = sqrtf((x - 24.0f) * (x - 24.0f) + (z - 28.0f) * (z - 28.0f));
            if (r > 9.3f) continue;
            S(x, G + 14, z, CONCRETE);
            if (r > 7.6f)
                for (int y = G + 15; y <= G + 25; y++) S(x, y, z, (y - G) % 5 == 0 ? METAL : BRICK);
            else water_box(w, x, G + 15, z, x, G + 23, z);
            if (r <= 9.3f - 2.4f) S(x, G + 28, z, ROOF);
            else S(x, G + 26, z, ROOF);
            if (r > 6.0f && r <= 7.6f) S(x, G + 27, z, ROOF);
        }
    for (int y = G; y < G + 26; y++) { /* лесенка */
        S(23, y, 18, METAL);
        S(25, y, 18, METAL);
        if (y % 2 == 0) S(24, y, 18, METAL);
    }
}
/* водохранилище за толстой стеной: пробей её — и зальёт улицу */
static void reservoir(World *w) {
    region(w, 10, 160, 74, 192);
    paint(w, 8, 158, 76, 194, SIDEWALK);
    paint(w, 14, 164, 70, 188, TILE);
    F(12, G, 162, 72, G + 9, 190, BRICK);
    CLEAR(14, G, 164, 70, G + 9, 188);
    water_box(w, 14, G, 164, 70, G + 7, 188);
    F(12, G + 10, 162, 72, G + 10, 190, CONCRETE);
    CLEAR(14, G + 10, 164, 70, G + 10, 188);
    for (int x = 12; x <= 72; x += 12) {
        F(x, G, 160, x + 1, G + 7, 161, CONCRETE);
        F(x, G, 191, x + 1, G + 7, 192, CONCRETE);
    }
    F(24, G + 11, 189, 58, G + 19, 189, DARKWOOD); /* щит под буквы */
    sign(w, "ДАМБА", 56, G + 11, 190, -1, 0, WHITE);
}
static void pool(World *w) {
    paint(w, 114, 154, 166, 186, TILE);
    F(118, G, 158, 162, G + 3, 182, WHITE);
    CLEAR(120, G, 160, 160, G + 3, 180);
    paint(w, 120, 160, 160, 180, SIDEWALK);
    water_box(w, 120, G, 160, 160, G + 2, 180);
    for (int z = 164; z <= 176; z += 6) F(120, G, z, 160, G, z, BLUE); /* дорожки на дне */
    F(154, G + 4, 169, 161, G + 4, 171, METAL); /* трамплин */
    for (int k = 0; k < 3; k++) F(139, G + k, 154 + k, 141, G + k, 157, CONCRETE); /* ступени наверх */
    for (int x = 122; x <= 154; x += 16) {
        F(x, G, 185, x + 6, G, 186, RED);
        F(x, G + 1, 186, x + 6, G + 2, 186, RED);
    }
}
/* гидрант: выбей — ударит фонтан */
static void hydrant(World *w, int x, int z) {
    F(x, G, z, x, G + 2, z, RED);
    S(x - 1, G + 1, z, METAL);
    S(x + 1, G + 1, z, METAL);
    S(x, G + 3, z, METAL);
    water_source(w, x, G + 1, z, 30000);
}

static void districts(World *w) {
    gas_station(w);
    fire_station(w);
    school(w);
    apartments(w);
    construction(w);
    factory(w);
    cinema(w);
    cottage(w, 190, 230, PLASTER_B, ROOFRED, BLUE);
    cottage(w, 221, 236, PLASTER_Y, ROOF, RED);
    cottage(w, 251, 230, PLASTER_G, ROOFRED, GREEN);
    stadium(w);
    car(w, 283, 40, BLUE, false);
    car(w, 287, 150, RED, false);
    car(w, 283, 244, WHITE, false);
    car(w, 140, 201, YELLOW, true);
    car(w, 232, 205, BLUE, true);
    car(w, 320, 91, RED, true);
    const int trees[][2] = {{190, 80}, {118, 188}, {134, 182}, {150, 190}, {166, 184}, {182, 176}, {30, 188}, {62, 184},
                            {10, 220}, {100 + 10, 270}, {180, 270}, {182, 230}, {270, 270}, {236, 276}, {204, 276},
                            {300, 70}, {372, 56}, {374, 76}, {300, 130}, {368, 106}, {300, 176}, {366, 194}, {96 + 14, 8},
                            {298 + 6, 8}, {350, 8}, {376, 8}, {320, 8}, {8, 284 - 2}, {90 + 20, 250}, {376, 216 + 2}};
    for (unsigned i = 0; i < sizeof trees / sizeof *trees; i++) tree(w, trees[i][0], trees[i][1], 6 + i % 4, 4 + i % 2);
}


/* ---------- расширение города: новые кварталы на востоке и юге ---------- */
/* многоэтажка: по этажу девять клеток (восемь воздуха и перекрытие), лестница в углу, в каждой квартире мебель */
static void tower(World *w, int x0, int z0, int sx, int sz, int floors, uint8_t wall, uint8_t soft) {
    int x1 = x0 + sx - 1, z1 = z0 + sz - 1;
    region(w, x0 - 2, z0 - 3, x1 + 2, z1 + 2);
    paint(w, x0 + 9, z0 - 8, x0 + 13, z0 + 1, SIDEWALK);
    for (int f = 0; f < floors; f++) {
        int y = G + f * 9;
        walls(w, x0, z0, x1, z1, y, y + 7, wall, PLASTER);
        F(x0, y + 8, z0, x1, y + 8, z1, CONCRETE);
        if (f) {
            CLEAR(x0 + 2, y - 1, z0 + 2, x0 + 4, y - 1, z0 + 10); /* проём над лестницей нижнего этажа */
        }
        if (f < floors - 1) CLEAR(x0 + 2, y + 8, z0 + 2, x0 + 4, y + 8, z0 + 9);
        stairs_z(w, x0 + 2, x0 + 4, y, z0 + 2, 8, 1);
        for (int k = 6; k + 4 < sx - 4; k += 7) {
            window_z(w, x0 + k, x0 + k + 3, y + 2, y + 5, z0, 1);
            window_z(w, x0 + k, x0 + k + 3, y + 2, y + 5, z1, -1);
        }
        for (int k = 6; k + 4 < sz - 4; k += 7) {
            window_x(w, z0 + k, z0 + k + 3, y + 2, y + 5, x0, 1);
            window_x(w, z0 + k, z0 + k + 3, y + 2, y + 5, x1, -1);
        }
        /* перегородка с проёмом делит этаж на две комнаты */
        int px = x0 + sx / 2;
        F(px, y, z0 + 2, px, y + 7, z1 - 2, PLASTER);
        CLEAR(px, y, z0 + 12, px, y + 5, z0 + 15);
        bed(w, x1 - 8, y, z1 - 11, soft);
        sofa(w, px + 3, y, z0 + 4, 7, soft);
        tv(w, px + 3, y, z0 + 11);
        table(w, x0 + 8, y, z1 - 9, 1, 1, WOOD);
        chair(w, x0 + 11, y, z1 - 9, -1, 0, DARKWOOD);
        wardrobe(w, x0 + 6, y, z1 - 3);
        pendant(w, x0 + sx / 4 + 3, y + 5, z0 + sz / 2, y + 8);
    }
    int top = G + floors * 9 - 1;
    F(x0 - 1, top + 1, z0 - 1, x1 + 1, top + 1, z1 + 1, CONCRETE);
    F(x0 - 1, top + 2, z0 - 1, x1 + 1, top + 2, z0 - 1, CONCRETE);
    F(x0 - 1, top + 2, z1 + 1, x1 + 1, top + 2, z1 + 1, CONCRETE);
    F(x0 - 1, top + 2, z0, x0 - 1, top + 2, z1, CONCRETE);
    F(x1 + 1, top + 2, z0, x1 + 1, top + 2, z1, CONCRETE);
    F(x1 - 6, top + 2, z0 + 6, x1 - 2, top + 5, z0 + 10, METAL); /* бак на крыше */
    CLEAR(x0 + 10, G, z0, x0 + 12, G + 5, z0 + 1); /* подъезд */
}

/* большой магазин: стеклянная витрина, ряды стеллажей с товаром, кассы */
static void market(World *w, int x0, int z0) {
    int x1 = x0 + 59, z1 = z0 + 35;
    region(w, x0 - 2, z0 - 3, x1 + 2, z1 + 2);
    paint(w, x0, z0 - 8, x1, z0 + 1, SIDEWALK);
    walls(w, x0, z0, x1, z1, G, G + 11, BRICK, PLASTER);
    F(x0, G + 12, z0, x1, G + 12, z1, CONCRETE);
    F(x0 - 1, G + 13, z0 - 1, x1 + 1, G + 13, z1 + 1, ROOF);
    F(x0 + 2, G + 14, z0 + 2, x1 - 2, G + 14, z1 - 2, ROOF);
    window_z(w, x0 + 4, x0 + 36, G + 2, G + 8, z0, 1);
    CLEAR(x0 + 40, G, z0, x0 + 46, G + 6, z0 + 1);
    for (int k = 0; k < 4; k++) {
        int z = z0 + 8 + k * 6;
        F(x0 + 8, G, z, x1 - 20, G + 1, z + 1, METAL);
        F(x0 + 8, G + 2, z, x1 - 20, G + 4, z + 1, GOODS);
        F(x0 + 8, G + 5, z, x1 - 20, G + 5, z + 1, METAL);
    }
    for (int k = 0; k < 3; k++) {
        F(x1 - 14, G, z0 + 6 + k * 8, x1 - 8, G + 2, z0 + 8 + k * 8, DARKWOOD);
        F(x1 - 14, G + 3, z0 + 6 + k * 8, x1 - 12, G + 3, z0 + 8 + k * 8, BLACK);
    }
    for (int k = 0; k < 4; k++) pendant(w, x0 + 12 + k * 14, G + 8, z0 + 17, G + 12);
    window_x(w, z0 + 8, z0 + 26, G + 3, G + 8, x1, -1);
    F(x0 + 10, G + 14, z0 - 1, x0 + 50, G + 18, z0 - 1, RED); /* вывеска */
    F(x0 + 12, G + 15, z0 - 2, x0 + 48, G + 17, z0 - 2, WHITE);
}

/* ряд двухэтажных коттеджей вдоль улицы */
static void cottage_row(World *w, int x0, int z0, int n, int step) {
    static const uint8_t wall[4] = {PLASTER_B, PLASTER_Y, PLASTER_G, PLASTER}, roof[3] = {ROOFRED, ROOF, ROOFRED}, soft[4] = {BLUE, RED, GREEN, YELLOW};
    for (int i = 0; i < n; i++) cottage(w, x0 + i * step, z0, wall[i % 4], roof[i % 3], soft[i % 4]);
}

static void districts_east(World *w) {
    /* северо-восток: коттеджи по двум рядам */
    cottage_row(w, 388, 14, 3, 27);
    cottage_row(w, 388, 52, 3, 27);
    /* средний ряд: два дома-башни и сквер */
    tower(w, 392, 122, 22, 22, 6, BRICK, BLUE);
    tower(w, 426, 122, 22, 22, 4, PLASTER_Y, RED);
    paint(w, 386, 158, 466, 196, GRASS);
    for (int x = 392; x < 462; x += 16) tree(w, x, 170, 7, 4);
    bench(w, 400, 184, true, -1);
    bench(w, 430, 184, true, -1);
    flowers(w, 410, 160, 440, 162);
    /* юго-восток: большой магазин и коттеджи */
    market(w, 396, 226);
    cottage_row(w, 388, 270, 3, 27);
    /* юг: три ряда коттеджей между улицами */
    cottage_row(w, 4, 340, 3, 27);
    cottage_row(w, 108, 340, 6, 27);
    cottage_row(w, 300, 340, 6, 27);
    tower(w, 242, 262, 22, 22, 5, BRICK, BLUE);
    car(w, 300, 312, RED, true);
    car(w, 150, 318, YELLOW, true);
    car(w, 420, 108, BLUE, true);
    car(w, 478, 150, WHITE, false);
    car(w, 478, 250, GREEN, false);
    car(w, 60, 318, BLUE, true);
    hydrant(w, 395, 110);
    hydrant(w, 395, 215);
    hydrant(w, 100, 330);
    hydrant(w, 300, 330);
    bin(w, 394, 106);
    bin(w, 90, 330);
    const int trees[][2] = {{300, 340}, {120, 330}, {260, 330}, {470 + 30, 40}, {500, 120}, {502, 220}, {500, 320}, {440, 330},
                            {10, 330}, {200, 330}, {360, 330}, {380, 330}, {500, 370}, {250, 372}, {100, 372}, {20, 372}, {400, 372}};
    for (unsigned i = 0; i < sizeof trees / sizeof *trees; i++) tree(w, trees[i][0], trees[i][1], 6 + i % 4, 4 + i % 2);
}

void build_town(World *w) {
    w->ground = GRASS;
    w->sun[0] = 0.42f; w->sun[1] = 0.60f; w->sun[2] = -0.62f;
    streets(w);
    shop(w);
    cafe(w);
    house(w);
    library(w);
    garage(w);
    clock_tower(w);
    park(w);
    playground(w);
    districts(w);
    districts_east(w);
    water_tower(w);
    reservoir(w);
    pool(w);
    const int taps[][2] = {{88, 44}, {104, 66}, {88, 126}, {200, 108}, {276, 150}, {108, 194}, {88, 222}, {296, 60}};
    for (unsigned i = 0; i < sizeof taps / sizeof *taps; i++) hydrant(w, taps[i][0], taps[i][1]);
    /* машины и мелочи на улицах */
    int mine = car_register(w, 90, 27, RED, 2); /* прямо перед игроком */
    if (mine >= 0) car_place(w, mine);
    car(w, 91, 138, RED, false);
    car(w, 95, 128, YELLOW, false);
    car(w, 30, 91, GREEN, true);
    car(w, 132, 94, WHITE, true);
    /* остановка */
    F(104, G, 30, 104, G + 9, 30, BLACK);
    F(104, G, 44, 104, G + 9, 44, BLACK);
    F(105, G + 1, 31, 105, G + 8, 43, GLASS);
    F(105, G, 30, 105, G + 9, 30, BLACK);
    F(105, G, 44, 105, G + 9, 44, BLACK);
    F(105, G + 9, 31, 105, G + 9, 43, BLACK);
    F(101, G + 10, 30, 105, G + 10, 44, BLUE);
    bin(w, 86, 80);
    bin(w, 104, 108);
    bin(w, 108, 86);
    F(84, G, 106, 84, G + 3, 106, BLACK);
    F(83, G + 4, 105, 85, G + 6, 107, BLUE);
    F(107, G, 84, 108, G + 2, 84, RED);
    bench(w, 62, 85, true, -1);
    bench(w, 118, 105, true, -1);
    /* заборы и дворы */
    fence(w, 40, 106, 40, 150);
    fence(w, 40, 150, 83, 150);
    fence(w, 83, 108, 83, 150);
    flowers(w, 45, 105, 48, 106);
    flowers(w, 62, 105, 78, 106);
    flowers(w, 112, 141, 147, 144);
    tree(w, 56, 147, 8, 4);
    tree(w, 72, 147, 7, 3);
    const int trees[][2] = {{12, 16}, {30, 12}, {50, 18}, {68, 12}, {78, 24}, {14, 36}, {30, 44}, {12, 80}, {40, 78},
                            {12, 162}, {28, 170}, {48, 166}, {66, 172}, {80, 162}, {112, 156}, {128, 168}, {146, 158},
                            {164, 170}, {178, 156}, {176, 56}, {160, 66}, {178, 80}, {152, 78}, {174, 16}, {30, 150},
                            {12, 110}, {180, 144}, {42, 34}, {40, 20}};
    for (unsigned i = 0; i < sizeof trees / sizeof *trees; i++) tree(w, trees[i][0], trees[i][1], 6 + i % 4, 4 + i % 2);
}


/* ---------- подгружаемый город: кусок 128×128 строится по номеру ---------- */
static uint32_t hsh(uint32_t a, uint32_t b) {
    uint32_t h = a * 0x9E3779B1u ^ b * 0x85EBCA6Bu;
    h ^= h >> 15; h *= 0x2C1B3C6Du; h ^= h >> 12; h *= 0x297A2D39u; h ^= h >> 15;
    return h;
}
/* склад: большой ангар с воротами и штабелями ящиков */
static void warehouse(World *w, int x0, int z0, int sx, int sz, uint8_t wall) {
    int x1 = x0 + sx - 1, z1 = z0 + sz - 1;
    region(w, x0 - 2, z0 - 3, x1 + 2, z1 + 2);
    paint(w, x0 - 2, z0 - 12, x1 + 2, z0 + 1, ASPHALT);
    walls(w, x0, z0, x1, z1, G, G + 12, wall, PLASTER);
    F(x0, G + 13, z0, x1, G + 13, z1, METAL);
    F(x0 - 1, G + 14, z0 - 1, x1 + 1, G + 14, z1 + 1, ROOF);
    CLEAR(x0 + sx / 2 - 5, G, z0, x0 + sx / 2 + 5, G + 8, z0 + 1);
    window_z(w, x0 + 5, x0 + 15, G + 8, G + 10, z0, 1);
    window_z(w, x0 + sx - 16, x0 + sx - 6, G + 8, G + 10, z0, 1);
    for (int k = 0; k < sx / 12; k++) {
        int x = x0 + 5 + k * 12;
        F(x, G, z0 + 10, x + 7, G + 3, z0 + 15, DARKWOOD);
        F(x, G + 4, z0 + 10, x + 5, G + 6, z0 + 14, GOODS);
        F(x + 1, G, z1 - 12, x + 8, G + 3, z1 - 6, GOODS);
    }
    for (int k = 0; k < 3; k++) pendant(w, x0 + sx / 4 + k * sx / 4, G + 8, z0 + sz / 2, G + 12);
}
/* скверы, дорожки и скамейки */
static void gen_park(World *w, int bx, int bz, uint32_t h) {
    paint(w, bx + 24, bz + 24, bx + 127, bz + 127, GRASS);
    int c = 56 + (int)(h % 24);
    paint(w, bx + c, bz + 24, bx + c + 3, bz + 127, SIDEWALK);
    paint(w, bx + 24, bz + c, bx + 127, bz + c + 3, SIDEWALK);
    for (int i = 0; i < 24; i++) {
        uint32_t q = hsh(h, (uint32_t)i);
        int x = bx + 24 + (int)(q % 100), z = bz + 24 + (int)(q / 100 % 100);
        if ((x - bx >= c - 6 && x - bx <= c + 9) || (z - bz >= c - 6 && z - bz <= c + 9)) continue;
        tree(w, x, z, 6 + (int)(q >> 20) % 4, 4 + (int)(q >> 24) % 2);
    }
    bench(w, bx + c - 8, bz + 40, false, -1);
    bench(w, bx + c + 6, bz + 90, false, 1);
    bench(w, bx + 36, bz + c - 3, true, -1);
    bench(w, bx + 100, bz + c + 5, true, 1);
    flowers(w, bx + c + 8, bz + c + 8, bx + c + 22, bz + c + 12);
    flowers(w, bx + c - 22, bz + c - 12, bx + c - 8, bz + c - 8);
    bin(w, bx + c - 6, bz + c - 6);
}
static const uint8_t WALLS_[4] = {PLASTER_B, PLASTER_Y, PLASTER_G, PLASTER}, ROOFS_[3] = {ROOFRED, ROOF, ROOFRED}, SOFT_[4] = {BLUE, RED, GREEN, YELLOW};
static void gen_cottages(World *w, int bx, int bz, int lz0, int n, uint32_t h, bool (*ok)(int, int, int, int)) {
    for (int k = 0; k < n; k++) {
        uint32_t q = hsh(h, (uint32_t)(lz0 * 7 + k));
        int x0 = 21 + 27 * k;
        if (ok && !ok(x0 - 3, lz0 - 11, x0 + 26, lz0 + 26)) continue;
        if (q % 10 == 0) { tree(w, bx + x0 + 10, bz + lz0 + 8, 7, 4); continue; }
        cottage(w, bx + x0, bz + lz0, WALLS_[q >> 4 & 3], ROOFS_[(q >> 8 & 3) % 3], SOFT_[q >> 12 & 3]);
    }
}
static int resv[6][4], nresv;
static bool lot_ok(int x0, int z0, int x1, int z1) {
    for (int i = 0; i < nresv; i++)
        if (x1 >= resv[i][0] && x0 <= resv[i][2] && z1 >= resv[i][1] && z0 <= resv[i][3]) return false;
    return true;
}
static void pcl(World *w, int bx, int bz, int x0, int z0, int x1, int z1, uint8_t m) {
    if (x0 < 0) x0 = 0;
    if (z0 < 0) z0 = 0;
    if (x1 > CH - 1) x1 = CH - 1;
    if (z1 > CH - 1) z1 = CH - 1;
    if (x0 <= x1 && z0 <= z1) paint(w, bx + x0, bz + z0, bx + x1, bz + z1, m);
}
/* дорога на сетке: вдоль z (vert) или вдоль x; (a0..a1) — вдоль, p — поперёк */
static bool road_old; /* продолжение улицы старого городка: её ширина 20, а не 24 */
static void gen_road(World *w, int bx, int bz, bool vert, int a0, int a1, int p) {
    for (int pass = 0; pass < 3; pass++) {
        int s = pass == 0 ? 0 : 2, e = pass == 0 ? (road_old ? 19 : 23) : pass == 1 ? (road_old ? 17 : 21) : 12;
        uint8_t m = pass == 0 ? SIDEWALK : pass == 1 ? ASPHALT : MARK;
        if (pass == 2) {
            for (int i = a0; i <= a1; i++)
                if (i % 10 < 5 && i > 26) {
                    int mk = road_old ? 9 : 11;
                    if (vert) pcl(w, bx, bz, p + mk, i, p + mk + 1, i, m);
                    else pcl(w, bx, bz, i, p + mk, i, p + mk + 1, m);
                }
            continue;
        }
        if (vert) pcl(w, bx, bz, p + s, a0, p + e, a1, m);
        else pcl(w, bx, bz, a0, p + s, a1, p + e, m);
    }
    for (int i = 26; i + 4 < a1 + 1; i += 26) {
        if (i < a0) continue;
        if (vert) street_lamp(w, bx + p + 1, bz + i, 1, 0);
        else street_lamp(w, bx + i + 9, bz + p + 1, 0, 1);
    }
}


/* ---------- скоростная трасса: две проезжей части по три полосы, барьер, фонари, указатели, съезды ---------- */
static void hwy_gap_rail(World *w, int bx, int bz, int zl, int gap0, int gap1) {
    for (int x = 0; x < CH; x++) {
        if (x >= gap0 && x <= gap1) continue;
        F(bx + x, G, bz + zl, bx + x, G + 1, bz + zl, x % 6 == 0 ? BLACK : METAL);
    }
}
static void highway(World *w, int bx, int bz, int gcx, uint32_t h) {
    pcl(w, bx, bz, 0, 35, CH - 1, 86, ASPHALT);
    const int solid[4] = {38, 56, 65, 83}, dashed[4] = {44, 50, 71, 77};
    for (int i = 0; i < 4; i++) pcl(w, bx, bz, 0, solid[i], CH - 1, solid[i], MARK);
    for (int i = 0; i < 4; i++)
        for (int x = 0; x < CH; x++)
            if ((bx + x) % 14 < 7) pcl(w, bx, bz, x, dashed[i], x, dashed[i], MARK);
    pcl(w, bx, bz, 0, 59, CH - 1, 62, CONCRETE); /* бетонный барьер между направлениями */
    F(bx, G, bz + 59, bx + CH - 1, G + 2, bz + 62, CONCRETE);
    F(bx, G + 3, bz + 59, bx + CH - 1, G + 3, bz + 59, METAL);
    /* съезд с городской улицы: в ограждении проём, поперёк обочины асфальт */
    pcl(w, bx, bz, 56, 16, 67, 36, ASPHALT);
    pcl(w, bx, bz, 61, 16, 61, 34, MARK);
    pcl(w, bx, bz, 56, 85, 67, 86, ASPHALT);
    hwy_gap_rail(w, bx, bz, 34, 56, 67);
    hwy_gap_rail(w, bx, bz, 87, 56, 67);
    /* фонари на барьере, двойные */
    for (int x = 14; x < CH; x += 28) {
        F(bx + x, G + 4, bz + 60, bx + x, G + 13, bz + 60, BLACK);
        F(bx + x, G + 13, bz + 55, bx + x, G + 13, bz + 65, BLACK);
        S(bx + x, G + 12, bz + 55, LAMPGLASS);
        S(bx + x, G + 12, bz + 65, LAMPGLASS);
        lamp(w, bx + x, G + 12, bz + 56);
        lamp(w, bx + x, G + 12, bz + 64);
    }
    /* портал с указателями над обеими сторонами каждые три куска */
    if ((gcx + 40) % 3 == 0) {
        int x = bx + 70;
        F(x, G, bz + 33, x, G + 13, bz + 33, METAL);
        F(x, G, bz + 88, x, G + 13, bz + 88, METAL);
        F(x, G + 13, bz + 33, x, G + 13, bz + 88, METAL);
        F(x + 1, G + 9, bz + 40, x + 1, G + 12, bz + 54, BLUE);   /* на восток */
        F(x + 3, G + 9, bz + 67, x + 3, G + 12, bz + 81, BLUE);   /* на запад */
        sign(w, "ТРАССА", x + 1, G + 8, bz + 53, 0, -1, WHITE);
        sign(w, "ГОРОД", x + 3, G + 8, bz + 68, 0, 1, WHITE);
    }
    /* лесополоса по обе стороны */
    for (int i = 0; i < 5; i++) {
        uint32_t q = hsh(h, (uint32_t)(i + 50));
        tree(w, bx + 8 + (int)(q % 110), bz + 24 + (int)(q >> 9) % 7, 6 + (int)(q >> 14) % 4, 4);
        tree(w, bx + 8 + (int)((q >> 3) % 110), bz + 94 + (int)(q >> 11) % 26, 6 + (int)(q >> 16) % 4, 4);
    }
}

void gen_chunk(World *w, int gcx, int gcz, int bx, int bz) {
    gen_mode = true;
    int reg0 = w->nregions;
    uint32_t h = hsh((uint32_t)(gcx + 100), (uint32_t)(gcz + 100));
    nresv = 0;
    paint(w, bx, bz, bx + CH - 1, bz + CH - 1, GRASS);
    /* улицы по краю куска: вдоль x у северной стороны, вдоль z у западной */
    gen_road(w, bx, bz, false, 0, CH - 1, 0);
    const bool hwy = gcz == HWY_CZ;
    if (!hwy) gen_road(w, bx, bz, true, 24, CH - 1, 0);
    pcl(w, bx, bz, 0, 0, 23, 23, SIDEWALK);
    pcl(w, bx, bz, 2, 0, 21, 23, ASPHALT);
    pcl(w, bx, bz, 0, 2, 23, 21, ASPHALT);
    /* продолжения улиц старого городка, не доходящих до сетки */
    if (gcx == -1 && gcz >= 0 && gcz <= 2) {
        int lz = ROAD_Z[gcz] - gcz * CH;
        road_old = true;
        gen_road(w, bx, bz, false, 24, CH - 1, lz);
        road_old = false;
        resv[nresv][0] = 20; resv[nresv][1] = lz; resv[nresv][2] = CH - 1; resv[nresv++][3] = lz + 23;
    }
    if (gcz == -1 && gcx >= 0 && gcx <= 3) {
        int lx = ROAD_X[gcx == 0 ? 0 : gcx == 2 ? 1 : gcx == 3 ? 2 : 0] - gcx * CH;
        if (gcx != 1 && lx >= 0 && lx <= CH - 20) {
            road_old = true;
            gen_road(w, bx, bz, true, 24, CH - 1, lx);
            road_old = false;
            resv[nresv][0] = lx; resv[nresv][1] = 20; resv[nresv][2] = lx + 23; resv[nresv++][3] = CH - 1;
        }
    }
    /* кварталы */
    int kind = (int)(h >> 8) % 7;
    if (gcx == 0 && gcz == -1) kind = 0;
    if (hwy) highway(w, bx, bz, gcx, h);
    else switch (kind) {
    case 0:
    case 1:
        gen_cottages(w, bx, bz, 30, 4, h, lot_ok);
        gen_cottages(w, bx, bz, 64, 4, h, lot_ok);
        gen_cottages(w, bx, bz, 98, 4, h, lot_ok);
        break;
    case 2:
        for (int r = 0; r < 2; r++)
            for (int k = 0; k < 3; k++) {
                int x0 = 24 + 34 * k, z0 = 34 + 50 * r;
                if (!lot_ok(x0 - 3, z0 - 10, x0 + 26, z0 + 26)) continue;
                uint32_t q = hsh(h, (uint32_t)(r * 3 + k));
                tower(w, bx + x0, bz + z0, 22, 22, 4 + (int)(q % 3), (q >> 8 & 1) ? BRICK : PLASTER_Y, SOFT_[q >> 12 & 3]);
            }
        for (int k = 0; k < 4; k++) tree(w, bx + 30 + 25 * k, bz + 118, 7, 4);
        break;
    case 3:
        if (lot_ok(27, 24, 93, 76)) {
            market(w, bx + 30, bz + 34);
            paint(w, bx + 24, bz + 74, bx + 98, bz + 90, ASPHALT);
            for (int k = 0; k < 6; k++) paint(w, bx + 30 + k * 12, bz + 76, bx + 30 + k * 12, bz + 84, MARK);
            const uint8_t col[4] = {RED, BLUE, WHITE, YELLOW};
            for (int k = 0; k < 4; k++)
                if (hsh(h, (uint32_t)k) % 3) car(w, bx + 33 + k * 24, bz + 78, col[(h >> k) & 3], false);
        }
        gen_cottages(w, bx, bz, 100, 4, h, lot_ok);
        break;
    case 4:
        if (lot_ok(24, 24, CH - 1, CH - 1)) gen_park(w, bx, bz, h);
        else gen_cottages(w, bx, bz, 30, 4, h, lot_ok);
        break;
    case 5:
        for (int k = 0; k < 2; k++) {
            int x0 = 24 + 40 * k;
            if (!lot_ok(x0 - 3, 24, x0 + 26, 60)) continue;
            uint32_t q = hsh(h, (uint32_t)k + 9);
            tower(w, bx + x0, bz + 34, 22, 22, 5 + (int)(q % 2), BRICK, SOFT_[q >> 12 & 3]);
        }
        gen_cottages(w, bx, bz, 78, 4, h, lot_ok);
        for (int k = 0; k < 4; k++) tree(w, bx + 30 + 25 * k, bz + 112, 7, 4);
        break;
    default:
        if (lot_ok(24, 26, CH - 1, 120)) {
            warehouse(w, bx + 30, bz + 40, 66, 40, (h >> 12 & 1) ? CONCRETE : BRICK);
            warehouse(w, bx + 30, bz + 98, 48, 26, BRICK);
        } else gen_cottages(w, bx, bz, 64, 4, h, lot_ok);
        break;
    }
    /* мелочи на улицах */
    const uint8_t col[5] = {RED, BLUE, GREEN, WHITE, YELLOW};
    if (!hwy) {
    if (h & 3) car(w, bx + 5, bz + 36 + (int)(h >> 4) % 70, col[h >> 20 & 3], false);
    int hz = bz + 28 + (int)(h >> 14) % 90;
    hydrant(w, bx + 22, hz);
    if (h >> 9 & 1) { /* электросамокаты и скутер у тротуара: берите и катайтесь */
        int zs = hz >= bz + 46 ? hz - 18 : hz + 4;
        int sc = car_register_type(w, bx + 19, zs, col[(h >> 24) & 3], 0, (h >> 11 & 1) ? VT_MOPED : VT_SCOOTER);
        if (sc >= 0) car_place(w, sc);
    }
    bin(w, bx + 22, bz + 104);
    if (h >> 17 & 1) {
        const int spot[1][2] = {{bx + 50 + (int)(h >> 5) % 60, bz + 22}};
        bots_spawn(w, spot, 1);
    }
    }
    /* край мира: высокая земляная стена */
    if (gcx == CHUNK_X0) F(bx, G, bz, bx + 5, G + 14, bz + CH - 1, EARTH);
    if (gcx == CHUNK_X1 - 1) F(bx + CH - 6, G, bz, bx + CH - 1, G + 14, bz + CH - 1, EARTH);
    if (gcz == CHUNK_Z0) F(bx, G, bz, bx + CH - 1, G + 14, bz + 5, EARTH);
    if (gcz == CHUNK_Z1 - 1) F(bx, G, bz + CH - 6, bx + CH - 1, G + 14, bz + CH - 1, EARTH);
    for (int r = reg0; r < w->nregions; r++) region_seal(w, r);
    gen_mode = false;
}
