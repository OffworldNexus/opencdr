/*
 * The stdio and environment stubs every C guest of this recipe links (ADR-0001 decision 9; docs/design/c-guest-build.md).
 * A guest has no files, no terminal and no environment: every stdio call fails and getenv finds nothing. Defining the
 * symbols here keeps wasi-libc's own stdio and environment members out of the link, because a defined symbol is never
 * pulled from the archive, and those members import fd_write, clock_time_get and the like.
 */
#include <stdarg.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>

FILE *const stderr = NULL;
FILE *const stdout = NULL;

char *getenv(const char *name) {
    (void)name;
    return NULL;
}

FILE *fopen(const char *path, const char *mode) {
    (void)path;
    (void)mode;
    return NULL;
}

int fclose(FILE *stream) {
    (void)stream;
    return EOF;
}

size_t fwrite(const void *ptr, size_t size, size_t count, FILE *stream) {
    (void)ptr;
    (void)size;
    (void)count;
    (void)stream;
    return 0;
}

int fputs(const char *text, FILE *stream) {
    (void)text;
    (void)stream;
    return EOF;
}

int fputc(int ch, FILE *stream) {
    (void)ch;
    (void)stream;
    return EOF;
}

int fflush(FILE *stream) {
    (void)stream;
    return EOF;
}

int fprintf(FILE *stream, const char *format, ...) {
    va_list ap;

    (void)stream;
    (void)format;
    va_start(ap, format);
    va_end(ap);
    return -1;
}
