#pragma once
#include "core.h"
/* Сеть для проверки обновлений. Реализация своя на каждой платформе:
   Android — Java HttpURLConnection через JNI (net_android.c), iPhone — NSURLSession (ios/net_ios.m).
   В тестах и на компьютере стоят заглушки из update.c. Вызывать только не из потока отрисовки. */
bool net_get(const char *url, char *out, int cap); /* тело ответа в out; true, только если пришёл код 200 */
void net_open(const char *url);                    /* открыть страницу в браузере */

#define GAME_VERSION "0.23"

/* проверка версии */
enum { UPD_IDLE, UPD_BUSY, UPD_NEW, UPD_CURRENT, UPD_FAIL };
#define UPDATE_API "https://api.github.com/repos/Rodion2012/pod-snos/releases/latest"
#define UPDATE_PAGE "https://github.com/Rodion2012/pod-snos/releases/latest"
void update_check(void);                    /* запускает проверку в своём потоке; повторно, пока идёт, не запускает */
int update_state(char tag[24]);             /* состояние и номер последней версии ("0.17") */
bool update_version_newer(const char *tag, const char *mine); /* "v0.17" новее "0.16"? */
bool update_parse(const char *json, char tag[24]);            /* достаёт tag_name из ответа GitHub */
void update_open(void);                     /* открыть страницу релизов */

void net_set_activity(void *java_vm, void *activity); /* Android: нужен для вызова Java */
