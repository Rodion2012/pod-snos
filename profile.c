/* Нагрузка: взрывы, обломки, машины, солдаты. Меряет время кадра игры (без видеочипа). */
#include "game_internal.h"
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <string.h>
extern bool FIXED_WORLD;
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }
static int nbodies(World *w){int n=0;for(int i=0;i<MAX_BODIES;i++)n+=w->body[i].used;return n;}
int main(int argc, char **argv) {
    int level = argc > 1 ? atoi(argv[1]) : 0;
    int secs = argc > 2 ? atoi(argv[2]) : 30;
    FIXED_WORLD = true;
    Game *g = game_new(0);
    World *w = &g->world;
    game_load(g, level);
    screens_go(g, SCR_PLAY);
    if (!level) g->cam = (Camera){{96, GROUND + 5, 55}, -1.5708f, 0.05f};
    else g->cam.yaw = level == 1 ? 0.15f : 0.3f;
    double worst = 0, total = 0; int n = 0, slow = 0;
    double phase[4] = {0}; int pn[4] = {0};
    for (int f = 0; f < secs * 30; f++) {
        int ph = f < 60 ? 0 : (f / 60) % 3 + 1; /* 0 тихо, потом залпы/гранатомёт/шахед по кругу */
        if (f > 60 && f % 90 == 0) { g->tool = (f / 90) % 3 == 0 ? SALVO : (f / 90) % 3 == 1 ? LAUNCHER : SHAHED; g->cooldown = 0; g->rockets = 99; g->salvos = 99; g->shaheds = 99; game_use_tool(g); }
        double a = now();
        game_update(g, 1.0f / 30);
        double d = now() - a;
        total += d; n++; if (d > worst) worst = d; if (d > 16.7) slow++;
        phase[ph] += d; pn[ph]++;
        if (f % 150 == 0) printf("  t=%ds мокрых клеток %d, источников %d, обломков %d, дыма %d, горит %d, тел %d\n", f / 30, w->nwet, w->nsource, w->ndebris, w->nsmoke, w->nburn, nbodies(w));
    }
    int nb = 0, nbot = 0;
    for (int i = 0; i < MAX_BODIES; i++) nb += w->body[i].used;
    printf("уровень %d: кадров %d, среднее %.2f мс, худший %.1f мс, медленнее 16.7 мс: %d, тел %d\n", level, n, total / n, worst, slow, nb);
    for (int i = 0; i < 4; i++) if (pn[i]) printf("  фаза %d: %.2f мс\n", i, phase[i] / pn[i]);
    (void)nbot;
    return 0;
}
