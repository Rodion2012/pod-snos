/* Сеть на Android без SDK: зовём Java (HttpURLConnection) через JNI по номерам функций. */
#include "net.h"
#include "jni_idx.h"

static void *the_vm, *the_activity;
void net_set_activity(void *vm, void *activity) { the_vm = vm; the_activity = activity; }

typedef void *(*FnFind)(void *, const char *);
typedef void *(*FnMethod)(void *, void *, const char *, const char *);
typedef void *(*FnStr)(void *, const char *);
typedef void *(*FnObj)(void *, void *, void *, ...);
typedef int (*FnInt)(void *, void *, void *, ...);
typedef void (*FnVoid)(void *, void *, void *, ...);
typedef void *(*FnClassOf)(void *, void *);
typedef void (*FnDel)(void *, void *);
typedef unsigned char (*FnCheck)(void *);
typedef void (*FnClear)(void *);
typedef void *(*FnBytes)(void *, int);
typedef void (*FnRegion)(void *, void *, int, int, void *);
typedef int (*FnEnv)(void *, void **, void *);
typedef int (*FnDetach)(void *);
typedef int (*FnGetEnv)(void *, void **, int);

#define TAB(env) (*(void ***)(env))
#define F(env, i, T) ((T)TAB(env)[i])

/* привязываем текущий поток к Java; возвращает среду или 0 */
static void *enter(int *attached) {
    void *env = 0;
    *attached = 0;
    if (!the_vm) return 0;
    void **vt = *(void ***)the_vm;
    int r = ((FnGetEnv)vt[JV_GetEnv])(the_vm, &env, 0x10006);
    if (r == 0) return env;
    if (r != -2) return 0;
    if (((FnEnv)vt[JV_AttachCurrentThread])(the_vm, &env, 0) != 0) return 0;
    *attached = 1;
    return env;
}
static void leave(int attached) {
    if (attached) ((FnDetach)(*(void ***)the_vm)[JV_DetachCurrentThread])(the_vm);
}
static bool failed(void *env) {
    if (F(env, JI_ExceptionCheck, FnCheck)(env)) { F(env, JI_ExceptionClear, FnClear)(env); return true; }
    return false;
}

bool net_get(const char *url, char *out, int cap) {
    if (cap < 2) return false;
    out[0] = 0;
    int attached;
    void *env = enter(&attached);
    if (!env) return false;
    bool ok = false;
    int len = 0;
    do {
        void *cu = F(env, JI_FindClass, FnFind)(env, "java/net/URL");
        if (!cu || failed(env)) break;
        void *init = F(env, JI_GetMethodID, FnMethod)(env, cu, "<init>", "(Ljava/lang/String;)V");
        if (!init || failed(env)) break;
        void *js = F(env, JI_NewStringUTF, FnStr)(env, url);
        void *u = F(env, JI_NewObject, FnObj)(env, cu, init, js);
        if (!u || failed(env)) break;
        void *open = F(env, JI_GetMethodID, FnMethod)(env, cu, "openConnection", "()Ljava/net/URLConnection;");
        if (!open || failed(env)) break;
        void *conn = F(env, JI_CallObjectMethod, FnObj)(env, u, open);
        if (!conn || failed(env)) break;
        void *cc = F(env, JI_FindClass, FnFind)(env, "java/net/URLConnection");
        if (!cc || failed(env)) break;
        void *set_conn = F(env, JI_GetMethodID, FnMethod)(env, cc, "setConnectTimeout", "(I)V");
        void *set_read = F(env, JI_GetMethodID, FnMethod)(env, cc, "setReadTimeout", "(I)V");
        void *set_prop = F(env, JI_GetMethodID, FnMethod)(env, cc, "setRequestProperty", "(Ljava/lang/String;Ljava/lang/String;)V");
        void *get_in = F(env, JI_GetMethodID, FnMethod)(env, cc, "getInputStream", "()Ljava/io/InputStream;");
        if (!set_conn || !set_read || !set_prop || !get_in || failed(env)) break;
        F(env, JI_CallVoidMethod, FnVoid)(env, conn, set_conn, 8000);
        F(env, JI_CallVoidMethod, FnVoid)(env, conn, set_read, 8000);
        F(env, JI_CallVoidMethod, FnVoid)(env, conn, set_prop, F(env, JI_NewStringUTF, FnStr)(env, "User-Agent"), F(env, JI_NewStringUTF, FnStr)(env, "pod-snos"));
        F(env, JI_CallVoidMethod, FnVoid)(env, conn, set_prop, F(env, JI_NewStringUTF, FnStr)(env, "Accept"), F(env, JI_NewStringUTF, FnStr)(env, "application/vnd.github+json"));
        if (failed(env)) break;
        void *in = F(env, JI_CallObjectMethod, FnObj)(env, conn, get_in); /* для кода не 200 бросает IOException */
        if (!in || failed(env)) break;
        void *ci = F(env, JI_FindClass, FnFind)(env, "java/io/InputStream");
        if (!ci || failed(env)) break;
        void *read = F(env, JI_GetMethodID, FnMethod)(env, ci, "read", "([B)I");
        void *close = F(env, JI_GetMethodID, FnMethod)(env, ci, "close", "()V");
        void *arr = F(env, JI_NewByteArray, FnBytes)(env, 4096);
        if (!read || !close || !arr || failed(env)) break;
        char chunk[4096];
        bool good = true;
        for (;;) {
            int n = F(env, JI_CallIntMethod, FnInt)(env, in, read, arr);
            if (failed(env)) { good = false; break; }
            if (n < 0) break;
            if (n > 4096) n = 4096;
            F(env, JI_GetByteArrayRegion, FnRegion)(env, arr, 0, n, chunk);
            for (int i = 0; i < n && len < cap - 1; i++) out[len++] = chunk[i];
            if (len >= cap - 1) break;
        }
        F(env, JI_CallVoidMethod, FnVoid)(env, in, close);
        failed(env);
        ok = good && len > 0;
    } while (0);
    out[len] = 0;
    leave(attached);
    return ok;
}

void net_open(const char *url) {
    int attached;
    void *env = enter(&attached);
    if (!env || !the_activity) { leave(attached); return; }
    do {
        void *curi = F(env, JI_FindClass, FnFind)(env, "android/net/Uri");
        if (!curi || failed(env)) break;
        void *parse = F(env, JI_GetStaticMethodID, FnMethod)(env, curi, "parse", "(Ljava/lang/String;)Landroid/net/Uri;");
        if (!parse || failed(env)) break;
        void *uri = F(env, JI_CallStaticObjectMethod, FnObj)(env, curi, parse, F(env, JI_NewStringUTF, FnStr)(env, url));
        if (!uri || failed(env)) break;
        void *ci = F(env, JI_FindClass, FnFind)(env, "android/content/Intent");
        if (!ci || failed(env)) break;
        void *init = F(env, JI_GetMethodID, FnMethod)(env, ci, "<init>", "(Ljava/lang/String;Landroid/net/Uri;)V");
        void *flags = F(env, JI_GetMethodID, FnMethod)(env, ci, "addFlags", "(I)Landroid/content/Intent;");
        if (!init || !flags || failed(env)) break;
        void *intent = F(env, JI_NewObject, FnObj)(env, ci, init, F(env, JI_NewStringUTF, FnStr)(env, "android.intent.action.VIEW"), uri);
        if (!intent || failed(env)) break;
        F(env, JI_CallObjectMethod, FnObj)(env, intent, flags, 0x10000000 /* NEW_TASK */);
        void *ca = F(env, JI_GetObjectClass, FnClassOf)(env, the_activity);
        void *start = ca ? F(env, JI_GetMethodID, FnMethod)(env, ca, "startActivity", "(Landroid/content/Intent;)V") : 0;
        if (!start || failed(env)) break;
        F(env, JI_CallVoidMethod, FnVoid)(env, the_activity, start, intent);
        failed(env);
    } while (0);
    leave(attached);
}
