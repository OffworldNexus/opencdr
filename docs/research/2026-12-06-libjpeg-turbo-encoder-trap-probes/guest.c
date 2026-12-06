/* Probe guest (research only, not shipped). libjpeg-turbo encoder and decoder on synthetic RGB.
 * wasm exports: guest_encode(w,h,quality,mode,image) -> len; guest_out_ptr(); guest_out_len();
 *   guest_decode_self() -> FNV-1a of the decoded pixels of the last encode; guest_msg_code().
 * mode: 1 optimise, 2 progressive, 4 arithmetic, 8 grayscale, 16 float DCT, 32 IFAST DCT,
 *   64 restart interval 1, 128 luma sampling 1x1 (not a full 4:4:4 test), 256 no JFIF.
 * image: 0 integer gradient, 1 xorshift32 noise (seed 0x2545F491), 2 random saturated 0/255,
 *   3 alternating 0/255.
 * error_exit records msg_code, then traps (wasm) or aborts (native). Native: main() below. */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <jpeglib.h>

unsigned char *out_buf = NULL;
unsigned long out_len = 0;
int last_msg_code = -1;
static uint32_t rng;

#ifdef __wasi__
#define EXPORT(n) __attribute__((export_name(#n)))
#define FAIL() __builtin_trap()
#else
#define EXPORT(n)
#define FAIL() abort()
#endif

static void on_error_exit(j_common_ptr c) { last_msg_code = c->err->msg_code; FAIL(); }
static void on_output(j_common_ptr c) { (void)c; }
static struct jpeg_error_mgr *set_err(struct jpeg_error_mgr *e) {
    jpeg_std_error(e);
    e->error_exit = on_error_exit;
    e->output_message = on_output;
    return e;
}
static uint32_t next(void) { rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5; return rng; }
static JSAMPLE sample(uint32_t image, uint32_t x, uint32_t y, uint32_t c) {
    switch (image) {
    case 1: return (JSAMPLE)(next() & 255u);
    case 2: return (next() & 0x80000000u) ? 255 : 0;
    case 3: return ((x + y + c) & 1u) ? 255 : 0;
    default: return (JSAMPLE)((x * 7u + y * 13u + c * 37u + ((x * y) >> 5)) & 255u);
    }
}

EXPORT(guest_encode)
uint32_t guest_encode(uint32_t w, uint32_t h, uint32_t quality, uint32_t mode, uint32_t image) {
    struct jpeg_compress_struct ci;
    struct jpeg_error_mgr jerr;
    JSAMPLE *row;
    uint32_t x, y, c, n;
    free(out_buf);
    out_buf = NULL;
    out_len = 0;
    rng = 0x2545F491u;
    ci.err = set_err(&jerr);
    jpeg_create_compress(&ci);
    jpeg_mem_dest(&ci, &out_buf, &out_len);
    n = (mode & 8) ? 1 : 3;
    ci.image_width = w;
    ci.image_height = h;
    ci.input_components = (int)n;
    ci.in_color_space = (mode & 8) ? JCS_GRAYSCALE : JCS_RGB;
    jpeg_set_defaults(&ci);
    jpeg_set_quality(&ci, (int)quality, TRUE);
    ci.optimize_coding = (mode & 1) != 0;
    if (mode & 2) jpeg_simple_progression(&ci);
    ci.arith_code = (mode & 4) != 0;
    if (mode & 16) ci.dct_method = JDCT_FLOAT;
    if (mode & 32) ci.dct_method = JDCT_IFAST;
    if (mode & 64) ci.restart_interval = 1;
    if ((mode & 128) && n == 3) { ci.comp_info[0].h_samp_factor = 1; ci.comp_info[0].v_samp_factor = 1; }
    if (mode & 256) ci.write_JFIF_header = FALSE;
    jpeg_start_compress(&ci, TRUE);
    row = (JSAMPLE *)malloc((size_t)w * n);
    for (y = 0; y < h; y++) {
        JSAMPROW rp[1];
        for (x = 0; x < w; x++)
            for (c = 0; c < n; c++) row[x * n + c] = sample(image, x, y, c);
        rp[0] = row;
        jpeg_write_scanlines(&ci, rp, 1);
    }
    jpeg_finish_compress(&ci);
    jpeg_destroy_compress(&ci);
    free(row);
    return (uint32_t)out_len;
}

EXPORT(guest_decode_self)
uint32_t guest_decode_self(void) {
    struct jpeg_decompress_struct d;
    struct jpeg_error_mgr jerr;
    JSAMPARRAY buf;
    uint32_t hash = 2166136261u, i, stride;
    d.err = set_err(&jerr);
    jpeg_create_decompress(&d);
    jpeg_mem_src(&d, out_buf, out_len);
    jpeg_read_header(&d, TRUE);
    jpeg_start_decompress(&d);
    stride = d.output_width * d.output_components;
    buf = (*d.mem->alloc_sarray)((j_common_ptr)&d, JPOOL_IMAGE, stride, 1);
    while (d.output_scanline < d.output_height) {
        jpeg_read_scanlines(&d, buf, 1);
        for (i = 0; i < stride; i++) hash = (hash ^ buf[0][i]) * 16777619u;
    }
    jpeg_finish_decompress(&d);
    jpeg_destroy_decompress(&d);
    return hash;
}

EXPORT(guest_out_ptr)
uint32_t guest_out_ptr(void) { return (uint32_t)(uintptr_t)out_buf; }

EXPORT(guest_out_len)
uint32_t guest_out_len(void) { return (uint32_t)out_len; }

EXPORT(guest_msg_code)
int32_t guest_msg_code(void) { return last_msg_code; }

#ifndef __wasi__
/* native reference: native-enc OUT W H QUALITY MODE IMAGE; prints "len=N dec=HEX" */
int main(int argc, char **argv) {
    FILE *f;
    unsigned int n;
    if (argc != 7) return 2;
    n = guest_encode((uint32_t)atoi(argv[2]), (uint32_t)atoi(argv[3]), (uint32_t)atoi(argv[4]),
                     (uint32_t)atoi(argv[5]), (uint32_t)atoi(argv[6]));
    f = fopen(argv[1], "wb");
    if (!f) return 3;
    fwrite(out_buf, 1, out_len, f);
    fclose(f);
    printf("len=%u dec=%08x\n", n, guest_decode_self());
    return 0;
}
#endif
