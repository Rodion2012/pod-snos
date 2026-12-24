/* Проверка сети (rs/src/netjni.rs) на настоящей Java: номера JNI сверяются с jni.h, запрос идёт на локальный сервер.
   Сборка: (cd rs && cargo build --release --features jni), затем gcc net_jvm_test.c rs/target/release/libpodsnos_rs.a -Wl,--gc-sections -I$JAVA_HOME/include -I$JAVA_HOME/include/linux -L$JAVA_HOME/lib/server -ljvm */
#include <jni.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>
#include <stdlib.h>
#include <pthread.h>
#include <dlfcn.h>
#include "net.h"
#include "jni_idx.h"
#define SLOT(T, m) ((int)(offsetof(struct T, m) / sizeof(void *)))
#define NEED(cond, what) do { if (!(cond)) { printf("ОШИБКА: %s\n", what); fails++; } } while (0)
static int fails;
static void *vm_global;
static void *other_thread(void *arg) {
    char body[512];
    bool ok = net_get((const char *)arg, body, sizeof body);
    printf("из чужого потока: %d, %.40s\n", ok, body);
    NEED(ok && strstr(body, "tag_name"), "запрос из потока, не привязанного к Java");
    return 0;
}
int main(int argc, char **argv) {
    NEED(SLOT(JNINativeInterface_, FindClass) == JI_FindClass, "FindClass");
    NEED(SLOT(JNINativeInterface_, ExceptionClear) == JI_ExceptionClear, "ExceptionClear");
    NEED(SLOT(JNINativeInterface_, DeleteLocalRef) == JI_DeleteLocalRef, "DeleteLocalRef");
    NEED(SLOT(JNINativeInterface_, NewObject) == JI_NewObject, "NewObject");
    NEED(SLOT(JNINativeInterface_, GetObjectClass) == JI_GetObjectClass, "GetObjectClass");
    NEED(SLOT(JNINativeInterface_, GetMethodID) == JI_GetMethodID, "GetMethodID");
    NEED(SLOT(JNINativeInterface_, CallObjectMethod) == JI_CallObjectMethod, "CallObjectMethod");
    NEED(SLOT(JNINativeInterface_, CallIntMethod) == JI_CallIntMethod, "CallIntMethod");
    NEED(SLOT(JNINativeInterface_, CallVoidMethod) == JI_CallVoidMethod, "CallVoidMethod");
    NEED(SLOT(JNINativeInterface_, GetStaticMethodID) == JI_GetStaticMethodID, "GetStaticMethodID");
    NEED(SLOT(JNINativeInterface_, CallStaticObjectMethod) == JI_CallStaticObjectMethod, "CallStaticObjectMethod");
    NEED(SLOT(JNINativeInterface_, NewStringUTF) == JI_NewStringUTF, "NewStringUTF");
    NEED(SLOT(JNINativeInterface_, NewByteArray) == JI_NewByteArray, "NewByteArray");
    NEED(SLOT(JNINativeInterface_, GetByteArrayRegion) == JI_GetByteArrayRegion, "GetByteArrayRegion");
    NEED(SLOT(JNINativeInterface_, ExceptionCheck) == JI_ExceptionCheck, "ExceptionCheck");
    NEED(SLOT(JNIInvokeInterface_, AttachCurrentThread) == JV_AttachCurrentThread, "AttachCurrentThread");
    NEED(SLOT(JNIInvokeInterface_, DetachCurrentThread) == JV_DetachCurrentThread, "DetachCurrentThread");
    NEED(SLOT(JNIInvokeInterface_, GetEnv) == JV_GetEnv, "GetEnv");
    if (fails) return 1;
    printf("номера JNI совпадают с jni.h\n");
    void *lib = dlopen("/usr/lib/jvm/java-21-openjdk-amd64/lib/server/libjvm.so", RTLD_NOW | RTLD_GLOBAL);
    if (!lib) { printf("нет libjvm: %s\n", dlerror()); return 2; }
    jint (*create)(JavaVM **, void **, void *) = dlsym(lib, "JNI_CreateJavaVM");
    JavaVM *vm; JNIEnv *env;
    JavaVMInitArgs args = {JNI_VERSION_1_6, 0, 0, 0};
    if (create(&vm, (void **)&env, &args) != 0) { printf("JVM не создалась\n"); return 2; }
    net_set_activity(vm, 0);
    const char *url = argc > 1 ? argv[1] : "http://127.0.0.1:8765/release.json";
    char body[512];
    bool ok = net_get(url, body, sizeof body);
    printf("из потока Java: %d, %.40s\n", ok, body);
    NEED(ok && strstr(body, "tag_name"), "запрос из потока Java");
    char tag[24];
    NEED(update_parse(body, tag) && !strcmp(tag, "0.17"), "разбор tag_name");
    pthread_t t; pthread_create(&t, 0, other_thread, (void *)url); pthread_join(t, 0);
    char bad[64];
    NEED(!net_get("http://127.0.0.1:8765/missing", bad, sizeof bad), "ответ 404 должен быть ошибкой");
    NEED(!net_get("http://127.0.0.1:9/x", bad, sizeof bad), "закрытый порт должен быть ошибкой");
    /* после ошибок среда Java в порядке */
    NEED(net_get(url, body, sizeof body), "повторный запрос после ошибок");
    printf(fails ? "net: ЕСТЬ ОШИБКИ\n" : "net: все пройдено\n");
    return fails != 0;
}
