/*
 * The C recipe's probe (scripts/c-guest.sh; docs/design/c-guest-build.md). It is a decoder-role module that links the
 * libc subset a codec uses (malloc, free, qsort, fwrite) and imports the two ABI functions, and nothing else. It is not
 * a decoder and it is never run: it reads at most PROBE_MAX_BYTES input bytes, sorts them and writes them back as one
 * frame. What it demonstrates is the link: the build flags, stubs.c and the libc members link to the decoder ABI's
 * imports and export, and nothing else (ADR-0001 decisions 2, 3 and 9).
 *
 * Failures are status codes; the one diagnostic is a fixed string, so no input byte reaches an error.
 */
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#define OPENCDR_IMPORT(name) __attribute__((import_module("opencdr"), import_name(name)))

/* The decoder role's imports (ADR-0001 decision 2): every argument a u64 on the wire; `read` returns the byte count. */
OPENCDR_IMPORT("read") extern int64_t opencdr_read(int64_t offset, int64_t ptr, int64_t len);
OPENCDR_IMPORT("write") extern int64_t opencdr_write(int64_t ptr, int64_t len);

#define PROBE_MAX_BYTES 16

static int compare_bytes(const void *a, const void *b) {
    const uint8_t x = *(const uint8_t *)a;
    const uint8_t y = *(const uint8_t *)b;
    return (x > y) - (x < y);
}

static void report_refusal(void) {
    static const char message[] = "probe: read refused\n";
    fwrite(message, 1, sizeof message - 1, stderr);
}

/* The decoder entry point (ADR-0001 decision 3). */
__attribute__((export_name("opencdr_decode"))) int32_t opencdr_decode(
    int64_t input_len, int32_t max_width, int32_t max_height, int64_t max_pixels, int64_t options, int32_t meta_fields) {
    uint8_t *buf;
    int64_t got;

    (void)max_height;
    (void)max_pixels;
    (void)options;
    (void)meta_fields;
    if (input_len < 0 || max_width < 0) {
        return 2;
    }
    buf = malloc(PROBE_MAX_BYTES);
    if (buf == NULL) {
        return 1;
    }
    got = opencdr_read(0, (int64_t)(uintptr_t)buf, (int64_t)PROBE_MAX_BYTES);
    if (got < 0 || got > PROBE_MAX_BYTES) {
        report_refusal();
        free(buf);
        return 4;
    }
    qsort(buf, (size_t)got, 1, compare_bytes);
    if (opencdr_write((int64_t)(uintptr_t)buf, got) < 0) {
        free(buf);
        return 5;
    }
    free(buf);
    return 0;
}
