#pragma once
/* Номера функций в таблицах JNI (JNIEnv и JavaVM). Заголовков Android здесь нет, поэтому номера записаны руками;
   тест net_jvm_test.c сверяет их с настоящим jni.h. */
enum {
    JI_FindClass = 6, JI_ExceptionClear = 17, JI_DeleteLocalRef = 23, JI_NewObject = 28, JI_GetObjectClass = 31,
    JI_GetMethodID = 33, JI_CallObjectMethod = 34, JI_CallIntMethod = 49, JI_CallVoidMethod = 61,
    JI_GetStaticMethodID = 113, JI_CallStaticObjectMethod = 114, JI_NewStringUTF = 167,
    JI_NewByteArray = 176, JI_GetByteArrayRegion = 200, JI_ExceptionCheck = 228,
    JV_AttachCurrentThread = 4, JV_DetachCurrentThread = 5, JV_GetEnv = 6
};
