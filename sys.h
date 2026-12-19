/* На телефоне нет заголовков Bionic, поэтому объявляем нужное сами. */
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#ifdef __ANDROID__
void *malloc(size_t), *calloc(size_t, size_t), *realloc(void *, size_t);
void free(void *);
void qsort(void *, size_t, size_t, int (*)(const void *, const void *));
void *memset(void *, int, size_t), *memcpy(void *, const void *, size_t), *memmove(void *, const void *, size_t);
int memcmp(const void *, const void *, size_t);
int snprintf(char *, size_t, const char *, ...);
int usleep(unsigned);
long sysconf(int);
#define NPROC 97 /* _SC_NPROCESSORS_ONLN в Bionic */
typedef long pthread_t;
typedef struct { int32_t p[10]; } pthread_mutex_t;
int pthread_create(pthread_t *, const void *, void *(*)(void *), void *);
int pthread_join(pthread_t, void **);
int pthread_detach(pthread_t);
int pthread_mutex_lock(pthread_mutex_t *), pthread_mutex_unlock(pthread_mutex_t *);
struct timespec { long tv_sec, tv_nsec; };
int clock_gettime(int, struct timespec *);
#define CLOCK_MONOTONIC 1
typedef struct FILE FILE;
FILE *fopen(const char *, const char *);
size_t fread(void *, size_t, size_t, FILE *), fwrite(const void *, size_t, size_t, FILE *);
int fclose(FILE *);
#else
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#define NPROC _SC_NPROCESSORS_ONLN
#endif
float sinf(float), cosf(float), sqrtf(float), floorf(float), ceilf(float), expf(float), atan2f(float, float), fmodf(float, float), fabsf(float), exp2f(float);
