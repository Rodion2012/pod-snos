/* Проверка обновлений: спрашиваем у GitHub последний релиз и сравниваем с нашей версией. */
#include "net.h"
#include "sys.h"

static int state = UPD_IDLE;
static char latest[24];
static int running;

bool update_version_newer(const char *tag, const char *mine) {
    int a[3] = {0, 0, 0}, b[3] = {0, 0, 0};
    const char *s[2] = {tag, mine};
    int *v[2] = {a, b};
    for (int k = 0; k < 2; k++) {
        const char *p = s[k];
        while (*p == 'v' || *p == 'V' || *p == ' ') p++;
        for (int i = 0; i < 3; i++) {
            int n = 0, digits = 0;
            while (*p >= '0' && *p <= '9') { if (n < 100000) n = n * 10 + (*p - '0'); p++; digits++; }
            v[k][i] = n;
            if (*p == '.' && digits) p++; else break;
        }
    }
    for (int i = 0; i < 3; i++) {
        if (a[i] != b[i]) return a[i] > b[i];
    }
    return false;
}

/* ищем "tag_name":"..." без полноценного разбора JSON: ответ GitHub мы знаем */
bool update_parse(const char *json, char tag[24]) {
    const char *key = "\"tag_name\"";
    const char *p = json;
    int kl = 10;
    for (; *p; p++) {
        int i = 0;
        while (i < kl && p[i] == key[i]) i++;
        if (i == kl) break;
    }
    if (!*p) return false;
    p += kl;
    while (*p == ' ' || *p == ':' || *p == '\t' || *p == '\n' || *p == '\r') p++;
    if (*p != '"') return false;
    p++;
    int n = 0;
    while (*p && *p != '"' && n < 23) {
        char c = *p++;
        if (!((c >= '0' && c <= '9') || c == '.' || c == 'v' || c == 'V' || c == '-' || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'))) return false;
        tag[n++] = c;
    }
    tag[n] = 0;
    while (n && (tag[0] == 'v' || tag[0] == 'V')) { /* "v0.17" -> "0.17" */
        for (int i = 0; i < n; i++) tag[i] = tag[i + 1];
        n--;
    }
    return n > 0 && tag[0] >= '0' && tag[0] <= '9';
}

static void *worker(void *arg) {
    static char body[24576];
    char tag[24] = {0};
    int result = UPD_FAIL;
    if (net_get(UPDATE_API, body, sizeof body) && update_parse(body, tag)) {
        result = update_version_newer(tag, GAME_VERSION) ? UPD_NEW : UPD_CURRENT;
        memcpy(latest, tag, sizeof latest);
    }
    __atomic_store_n(&state, result, __ATOMIC_SEQ_CST);
    __atomic_store_n(&running, 0, __ATOMIC_SEQ_CST);
    return 0;
}

void update_check(void) {
    int expected = 0;
    if (!__atomic_compare_exchange_n(&running, &expected, 1, false, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST)) return;
    __atomic_store_n(&state, UPD_BUSY, __ATOMIC_SEQ_CST);
    pthread_t t;
    if (pthread_create(&t, 0, worker, 0) != 0) {
        __atomic_store_n(&state, UPD_FAIL, __ATOMIC_SEQ_CST);
        __atomic_store_n(&running, 0, __ATOMIC_SEQ_CST);
        return;
    }
    pthread_detach(t);
}
int update_state(char tag[24]) {
    int s = __atomic_load_n(&state, __ATOMIC_SEQ_CST);
    if (tag) { if (s == UPD_NEW || s == UPD_CURRENT) memcpy(tag, latest, 24); else tag[0] = 0; }
    return s;
}
void update_open(void) { net_open(UPDATE_PAGE); }

/* заглушки: на телефонах их заменяют настоящие (они «сильнее» при сборке) */
__attribute__((weak)) bool net_get(const char *url, char *out, int cap) { if (cap > 0) out[0] = 0; return false; }
__attribute__((weak)) void net_open(const char *url) {}
__attribute__((weak)) void net_set_activity(void *vm, void *activity) {}
