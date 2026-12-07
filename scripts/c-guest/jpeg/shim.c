/*
 * The C shim of the JPEG decoder (scripts/c-guest/jpeg; docs/design/c-guest-build.md; ADR-0001 decision 9). It replaces
 * libjpeg-turbo's error manager (jerror.c) and its source managers (jdatasrc.c): both reach stdio, which a guest does not
 * have. Everything else of the decoder is the library's own code, compiled from the pinned tarball.
 *
 * Errors: libjpeg's ERREXIT stores the message code in err->msg_code and calls error_exit, which executes __builtin_trap().
 * The engine reports the trap as `unreachable`, and the host maps that trap to malformed-input (docs/design/images-ir.md
 * section 4.3). Messages are never formatted, so no byte of the input reaches a string, and the shim keeps no state of its
 * own: the code, if a diagnostic ever needs it, is in the codec's err struct.
 *
 * Input: the source manager asks the Rust glue for the bytes at an offset (opencdr_jpeg_read, defined in
 * crates/opencdr-guest-jpeg/src/decode/ffi.rs), at most OPENCDR_JPEG_BUFFER at a time. At the end of the input it
 * inserts libjpeg's own fake end-of-image marker, as jdatasrc.c does.
 *
 * Memory: libjpeg allocates through malloc, calloc and free, which the Rust glue defines. max_memory_to_use is 0,
 * so libjpeg sets no cap of its own; the host caps the run.
 *
 * Rust never sees a struct layout: it holds one opaque codec pointer and calls the wrappers at the end of this file.
 */
#include <stddef.h>
#include <stdint.h>
#include <stdio.h> /* jpeglib.h declares jpeg_stdio_src with FILE: the declaration only, no stdio call is made */
#include <stdlib.h>
#include <string.h>

#include "jpeglib.h"
#include "jerror.h"

/* The input chunk the source manager pulls at a time. The Rust glue refuses a longer request (READ_CHUNK there). */
#define OPENCDR_JPEG_BUFFER 4096

/* Defined by the Rust glue: the bytes [offset, offset + len) of the input into buf; the count, 0 at the end, or -1. */
extern int64_t opencdr_jpeg_read(void *ctx, int64_t offset, JOCTET *buf, int64_t len);

typedef struct {
    struct jpeg_source_mgr pub; /* first: libjpeg holds cinfo->src as a pointer to this member */
    void *ctx;                  /* the Rust reader, passed back to opencdr_jpeg_read */
    int64_t offset;             /* the next input byte to read */
    int64_t input_len;          /* the input's length: the reader never asks past it */
    JOCTET buffer[OPENCDR_JPEG_BUFFER];
} opencdr_source;

typedef struct {
    struct jpeg_decompress_struct cinfo;
    struct jpeg_error_mgr err;
    opencdr_source src;
} opencdr_codec;

static void error_exit(j_common_ptr cinfo) {
    (void)cinfo; /* the message code is already in cinfo->err->msg_code */
    __builtin_trap();
}

static void emit_message(j_common_ptr cinfo, int msg_level) {
    (void)cinfo;
    (void)msg_level;
}

static void output_message(j_common_ptr cinfo) {
    (void)cinfo;
}

static void format_message(j_common_ptr cinfo, char *buffer) {
    (void)cinfo;
    buffer[0] = '\0';
}

static void reset_error_mgr(j_common_ptr cinfo) {
    cinfo->err->num_warnings = 0;
    cinfo->err->msg_code = 0;
}

/* The replacement of libjpeg's jpeg_std_error: the same fields, every message path empty, errors trap. */
GLOBAL(struct jpeg_error_mgr *)
jpeg_std_error(struct jpeg_error_mgr *err) {
    err->error_exit = error_exit;
    err->emit_message = emit_message;
    err->output_message = output_message;
    err->format_message = format_message;
    err->reset_error_mgr = reset_error_mgr;
    err->trace_level = 0;
    err->num_warnings = 0;
    err->msg_code = 0;
    err->jpeg_message_table = NULL;
    err->last_jpeg_message = 0;
    err->addon_message_table = NULL;
    err->first_addon_message = 0;
    err->last_addon_message = 0;
    return err;
}

static void init_source(j_decompress_ptr cinfo) {
    (void)cinfo;
}

static boolean fill_input_buffer(j_decompress_ptr cinfo) {
    opencdr_source *src = (opencdr_source *)cinfo->src;
    int64_t want = src->input_len - src->offset;
    int64_t got = 0;

    if (want > OPENCDR_JPEG_BUFFER) {
        want = OPENCDR_JPEG_BUFFER;
    }
    if (want > 0) {
        got = opencdr_jpeg_read(src->ctx, src->offset, src->buffer, want);
        if (got < 0 || got > want) {
            ERREXIT(cinfo, JERR_FILE_READ);
        }
    }
    if (got > 0) {
        src->offset += got;
    } else {
        /* The end of the input: libjpeg's own fake end-of-image marker, as jdatasrc.c inserts it. */
        WARNMS(cinfo, JWRN_JPEG_EOF);
        src->buffer[0] = (JOCTET)0xFF;
        src->buffer[1] = (JOCTET)JPEG_EOI;
        got = 2;
    }
    src->pub.next_input_byte = src->buffer;
    src->pub.bytes_in_buffer = (size_t)got;
    return TRUE;
}

static void skip_input_data(j_decompress_ptr cinfo, long num_bytes) {
    struct jpeg_source_mgr *src = cinfo->src;

    if (num_bytes > 0) {
        while (num_bytes > (long)src->bytes_in_buffer) {
            num_bytes -= (long)src->bytes_in_buffer;
            (void)fill_input_buffer(cinfo);
        }
        src->next_input_byte += num_bytes;
        src->bytes_in_buffer -= (size_t)num_bytes;
    }
}

static void term_source(j_decompress_ptr cinfo) {
    (void)cinfo;
}

static opencdr_codec *as_codec(void *codec) {
    return (opencdr_codec *)codec;
}

/* Wrappers the Rust glue calls. Each takes the opaque codec from opencdr_jpeg_open. */

void *opencdr_jpeg_open(void *ctx, int64_t input_len) {
    opencdr_codec *codec;

    if (input_len < 0) {
        return NULL;
    }
    codec = malloc(sizeof *codec);
    if (codec == NULL) {
        return NULL;
    }
    memset(codec, 0, sizeof *codec);
    codec->src.ctx = ctx;
    codec->src.input_len = input_len;
    codec->src.pub.init_source = init_source;
    codec->src.pub.fill_input_buffer = fill_input_buffer;
    codec->src.pub.skip_input_data = skip_input_data;
    codec->src.pub.resync_to_restart = jpeg_resync_to_restart;
    codec->src.pub.term_source = term_source;
    codec->cinfo.err = jpeg_std_error(&codec->err);
    jpeg_create_decompress(&codec->cinfo);
    codec->cinfo.src = &codec->src.pub;
    codec->cinfo.mem->max_memory_to_use = 0;
    return codec;
}

void opencdr_jpeg_close(void *codec) {
    if (codec == NULL) {
        return;
    }
    jpeg_destroy_decompress(&as_codec(codec)->cinfo);
    free(codec);
}

/*
 * Returns libjpeg's status (1 header read, 2 tables only), or 3 for a file whose precision is not 8. libjpeg picks its
 * 12- and 16-bit code by the precision at run time, so the refusal here keeps every such path from running.
 */
int32_t opencdr_jpeg_read_header(void *codec) {
    j_decompress_ptr cinfo = &as_codec(codec)->cinfo;
    int status = jpeg_read_header(cinfo, TRUE);

    if (status != JPEG_HEADER_OK && status != JPEG_HEADER_TABLES_ONLY) {
        return (int32_t)status;
    }
    if (cinfo->data_precision != 8) {
        return 3;
    }
    return (int32_t)status;
}

uint32_t opencdr_jpeg_image_width(void *codec) {
    return (uint32_t)as_codec(codec)->cinfo.image_width;
}

uint32_t opencdr_jpeg_image_height(void *codec) {
    return (uint32_t)as_codec(codec)->cinfo.image_height;
}

int32_t opencdr_jpeg_num_components(void *codec) {
    return (int32_t)as_codec(codec)->cinfo.num_components;
}

int32_t opencdr_jpeg_color_space(void *codec) {
    return (int32_t)as_codec(codec)->cinfo.jpeg_color_space;
}

int32_t opencdr_jpeg_progressive(void *codec) {
    return (int32_t)as_codec(codec)->cinfo.progressive_mode;
}

int32_t opencdr_jpeg_arithmetic(void *codec) {
    return (int32_t)as_codec(codec)->cinfo.arith_code;
}

/* The scale is num/denom; libjpeg takes 1/8 to 16/8 of the image (the decoder passes M/8). */
void opencdr_jpeg_set_scale(void *codec, uint32_t num, uint32_t denom) {
    as_codec(codec)->cinfo.scale_num = num;
    as_codec(codec)->cinfo.scale_denom = denom;
}

void opencdr_jpeg_set_out_color_space(void *codec, int32_t space) {
    as_codec(codec)->cinfo.out_color_space = (J_COLOR_SPACE)space;
}

int32_t opencdr_jpeg_start(void *codec) {
    return (int32_t)jpeg_start_decompress(&as_codec(codec)->cinfo);
}

uint32_t opencdr_jpeg_out_width(void *codec) {
    return (uint32_t)as_codec(codec)->cinfo.output_width;
}

uint32_t opencdr_jpeg_out_height(void *codec) {
    return (uint32_t)as_codec(codec)->cinfo.output_height;
}

int32_t opencdr_jpeg_out_components(void *codec) {
    return (int32_t)as_codec(codec)->cinfo.output_components;
}

/* Reads one scanline into row (out_components bytes per pixel, out_width pixels); returns the lines read, 0 or 1. */
int32_t opencdr_jpeg_read_scanline(void *codec, JSAMPLE *row) {
    JSAMPROW rows[1];

    rows[0] = row;
    return (int32_t)jpeg_read_scanlines(&as_codec(codec)->cinfo, rows, 1);
}

int32_t opencdr_jpeg_finish(void *codec) {
    return (int32_t)jpeg_finish_decompress(&as_codec(codec)->cinfo);
}
