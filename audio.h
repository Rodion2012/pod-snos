#pragma once
#include "sys.h"
enum {
    S_HIT, S_BOOM, S_CRASH, S_GLASS, S_METAL, S_WOOD, S_SWING, S_THROW, S_PLACE, S_STEP, S_JUMP, S_LAND,
    S_CLICK, S_CONFIRM, S_WIN, S_SLOW, S_LAUNCH, S_SPLASH, S_SIREN, S_RIFLE, S_KINDS
};
void audio_init(int rate);
/* volume 0..1, pan -1..1, muffle 0..1 (даль и преграды), delay — секунды до начала */
void audio_play(int kind, float volume, float pan, float muffle, float delay);
/* общий фон: сила грохота и огня, насколько мы в помещении, играет ли меню */
void audio_mood(float rumble, float fire, float indoor, bool menu, float slow);
void audio_options(bool sound, bool music);
/* мотор машины игрока: громкость 0..1 и обороты 0..1 */
void audio_engine(float level, float revs);
/* жужжание дрона: громкость 0..1 и тон 0..1 */
void audio_drone(float level, float pitch);
void audio_uav(float level, float pitch); /* двигатель дрона-камикадзе */
void audio_render(float *stereo, int frames);
/* вывод на телефоне (AAudio); на компьютере пусто */
void audio_open(void);
void audio_close(void);
void audio_pause(bool);
void audio_check(void);
