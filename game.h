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
