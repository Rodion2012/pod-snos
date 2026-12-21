/* заглушки сети: на телефонах их заменяют настоящие (они «сильнее» при сборке) */
#include "net.h"
__attribute__((weak)) bool net_get(const char *url, char *out, int cap) { (void)url; if (cap > 0) out[0] = 0; return false; }
__attribute__((weak)) void net_open(const char *url) { (void)url; }
__attribute__((weak)) void net_set_activity(void *vm, void *activity) { (void)vm; (void)activity; }
