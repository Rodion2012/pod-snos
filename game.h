#pragma once
#include "sys.h"
enum { PHASE_DOWN, PHASE_MOVE, PHASE_UP };
typedef struct { int id, phase; float x, y; } Touch;
typedef struct Game Game;
/* folder — где хранить настройки, можно 0 */
Game *game_new(const char *folder);
void game_touch(Game *, Touch);
void game_update(Game *, float dt);
void game_draw(Game *, uint32_t *buf, int w, int h, int threads);
/* кнопка «назад»: в главном меню её обрабатывает система */
bool game_takes_back(const Game *);
void game_back(Game *);
/* приложение свернули */
void game_suspend(Game *);
/* по изменению числа видно, что интерфейс надо перерисовать */
uint32_t game_hud_stamp(Game *, int w, int h);

/* геймпад (GameSir, DualSense и любой стандартный): платформа раз в кадр передаёт состояние.
   Стики от −1 до 1, ly и ry положительны вниз, как на экране. */
enum { PAD_A = 1, PAD_B = 2, PAD_X = 4, PAD_Y = 8, PAD_LB = 16, PAD_RB = 32, PAD_BACK = 64, PAD_START = 128,
       PAD_LS = 256, PAD_RS = 512, PAD_UP = 1024, PAD_DOWN = 2048, PAD_LEFT = 4096, PAD_RIGHT = 8192 };
typedef struct { bool connected; float lx, ly, rx, ry, lt, rt; uint32_t buttons; } Pad;
void game_pad(Game *, const Pad *, float dt);
bool game_pad_active(const Game *);
