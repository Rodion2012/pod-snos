/* Рисование интерфейса: сглаженные фигуры и шрифт на прозрачном слое. */
#pragma once
#include "sys.h"
typedef struct { uint32_t *px; int w, h; } Canvas;
/* цвет 0xRRGGBB, alpha 0..1 */
void ui_rect(Canvas, float x, float y, float w, float h, float radius, uint32_t top, uint32_t bottom, float alpha);
void ui_frame(Canvas, float x, float y, float w, float h, float radius, float thick, uint32_t color, float alpha);
void ui_circle(Canvas, float cx, float cy, float r, uint32_t color, float alpha);
void ui_ring(Canvas, float cx, float cy, float r, float thick, uint32_t color, float alpha);
void ui_line(Canvas, float x0, float y0, float x1, float y1, float thick, uint32_t color, float alpha);
void ui_triangle(Canvas, float ax, float ay, float bx, float by, float cx, float cy, uint32_t color, float alpha);
void ui_shade(Canvas, float left, float right, uint32_t color); /* затемнение с градиентом по ширине */
/* size — высота заглавной буквы в пикселях; align: 0 слева, 1 по центру, 2 справа; y — середина строки */
float ui_text(Canvas, float x, float y, float size, int align, uint32_t color, float alpha, const char *);
float ui_title(Canvas, float x, float y, float size, int align, uint32_t top, uint32_t bottom, float alpha, const char *);
float ui_width(float size, const char *);
void ui_image(Canvas, float x, float y, float w, float h, float radius, const uint16_t *rgb565, int iw, int ih, float alpha);
/* готовая картинка с прозрачностью (цвет уже умножен на неё), x,y — левый верхний угол */
void ui_sprite(Canvas, float x, float y, float scale, const uint32_t *, int w, int h);
