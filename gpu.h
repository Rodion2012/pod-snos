#pragma once
#include "game.h"
/* 0 — видеочип готов, иначе номер шага, на котором не получилось */
int gpu_init(void);
/* формат пикселей, который нужен окну */
int gpu_visual(void);
bool gpu_attach(void *window);
void gpu_detach(void);
void gpu_shutdown(void);
bool gpu_size(int *w, int *h);
/* hud_w x hud_h — размер слоя с кнопками; false — контекст потерян */
bool gpu_frame(Game *, uint32_t *hud, int hud_w, int hud_h, float dt);
void gpu_force_upload(void);
