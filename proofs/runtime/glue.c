/*
 * The verifier module's glue (ADR-0001 decision 6, images-ir.md §4.2; #166).
 *
 * Owns the fixed window block and the four wasm exports. The host writes the 32 parameter bytes (four
 * little-endian words: the last one is `meta_fields`, ADR-0001 decision 6 as amended by #181), the 64
 * state bytes and the frame into the block at `opencdr_window()`; `opencdr_verify_step`
 * turns them into Lean objects, calls the Lean verifier (`runtime/OpenCDRWasm.lean`) and writes the
 * next state back. Nothing here decides acceptance.
 *
 * ABI, beyond images-ir.md §4.2:
 *   - the parameters are re-read on every call, so the host must pass identical parameter bytes for
 *     every step and end call of one document (a changed byte is a different policy, not a stream);
 *   - each call starts from the state the host last wrote, and the transient arena is emptied when
 *     the call ends (runtime.c), so a call's memory does not depend on earlier calls;
 *   - `opencdr_verify_step` refuses any length outside [8, 8 + BAND_BYTES] before doing any work.
 */
#include <lean/lean.h>

/* The window (images-ir.md §4.2, ADR-0001 decision 6 as amended by #181): params at 0, state at
 * PARAMS_BYTES, frame at PARAMS_BYTES + STATE_BYTES. The host core and the smoke script use the same
 * offsets (`opencdr-ir` owns them; `scripts/verifier-smoke.py` mirrors them with a comment). */
#define OPENCDR_PARAMS_BYTES 32u /* four u64 words: w3 holds meta_fields in bits 0-15 */
#define OPENCDR_PARAM_WORDS (OPENCDR_PARAMS_BYTES / 8u)
#define OPENCDR_STATE_BYTES 64u
#define OPENCDR_STATE_WORDS (OPENCDR_STATE_BYTES / 8u)
#define OPENCDR_FRAME_BYTES 4096u
#define OPENCDR_FRAME_HEADER 8u
#define OPENCDR_MAX_FRAME_BYTES (8u + 524288u) /* 8 + BAND_BYTES (ADR-0004 decision 8) */
#define OPENCDR_STATE_AT OPENCDR_PARAMS_BYTES
#define OPENCDR_FRAME_AT (OPENCDR_PARAMS_BYTES + OPENCDR_STATE_BYTES)
#define OPENCDR_WINDOW_BYTES (OPENCDR_PARAMS_BYTES + OPENCDR_STATE_BYTES + OPENCDR_FRAME_BYTES)
#define OPENCDR_WINDOW_CAP 4096u

/* params | state | frame: the layout the host checks once per instance (4,192 bytes). */
static _Alignas(8) uint8_t g_block[OPENCDR_WINDOW_BYTES];
static int g_ready;

/* `Init`'s module initialiser. The closure's initialisers call `initialize_Init`, defined here as a
 * no-op, so Init's own code never links: the verifier's imports of `Init` are compiled out of the
 * source (the link map check in scripts/verifier-build.sh enforces it). */
lean_object *initialize_Init(uint8_t builtin) {
    (void)builtin;
    return lean_io_result_mk_ok(lean_box(0));
}

/* The module initialiser of `OpenCDRWasm` (package-mangled name) and the two `@[export]` wrappers. */
lean_object *initialize_opencdr_x2dproofs_OpenCDRWasm(uint8_t builtin);
lean_object *opencdr_lean_step(lean_object *raw, lean_object *state, uint64_t len, lean_object *window);
uint8_t opencdr_lean_finish(lean_object *raw, lean_object *state);
void opencdr_runtime_reset_transient(void);
void opencdr_runtime_persistent_begin(void);
void opencdr_runtime_persistent_end(void);

static uint64_t load_le64(const uint8_t *p) {
    uint64_t v = 0;
    for (unsigned i = 8; i > 0; i--) {
        v = (v << 8) | p[i - 1];
    }
    return v;
}

static void store_le64(uint8_t *p, uint64_t v) {
    for (unsigned i = 0; i < 8; i++) {
        p[i] = (uint8_t)(v >> (8 * i));
    }
}

static void ensure_ready(void) {
    if (!g_ready) {
        opencdr_runtime_persistent_begin();
        lean_object *r = initialize_opencdr_x2dproofs_OpenCDRWasm(0);
        opencdr_runtime_persistent_end();
        if (lean_io_result_is_error(r)) {
            __builtin_trap();
        }
        lean_dec_ref(r);
        g_ready = 1;
    }
}

/* RawParams: four little-endian u64 words (32 bytes), a constructor with no object fields. */
static lean_object *raw_params(void) {
    lean_object *o = lean_alloc_ctor(0, 0, OPENCDR_PARAMS_BYTES);
    for (unsigned i = 0; i < OPENCDR_PARAM_WORDS; i++) {
        lean_ctor_set_uint64(o, 8 * i, load_le64(g_block + 8 * i));
    }
    return o;
}

/* State: eight little-endian u64 words, a constructor with no object fields. */
static lean_object *state_object(void) {
    lean_object *o = lean_alloc_ctor(0, 0, OPENCDR_STATE_BYTES);
    for (unsigned i = 0; i < OPENCDR_STATE_WORDS; i++) {
        lean_ctor_set_uint64(o, 8 * i, load_le64(g_block + OPENCDR_STATE_AT + 8 * i));
    }
    return o;
}

/* Address of the window block. The host checks that it fits the memory once per instance. */
__attribute__((export_name("opencdr_window"))) int32_t opencdr_window(void) {
    return (int32_t)(uintptr_t)g_block;
}

/* Returns 0 and writes the next state when the Lean verifier accepts the frame; any other value
 * refuses it. `frame_len` is the frame length; the window holds its first min(len, 4096) bytes. */
__attribute__((export_name("opencdr_verify_step"))) int32_t opencdr_verify_step(int64_t frame_len) {
    if (frame_len < (int64_t)OPENCDR_FRAME_HEADER || frame_len > (int64_t)OPENCDR_MAX_FRAME_BYTES) {
        return 1;
    }
    ensure_ready();
    uint64_t len = (uint64_t)frame_len;
    size_t n = len < OPENCDR_FRAME_BYTES ? (size_t)len : OPENCDR_FRAME_BYTES;
    /* The capacity is fixed so that the window's size class does not depend on the frame length. */
    lean_object *window = lean_alloc_sarray(1, n, OPENCDR_WINDOW_CAP);
    uint8_t *dst = lean_sarray_cptr(window);
    for (size_t i = 0; i < n; i++) {
        dst[i] = g_block[OPENCDR_FRAME_AT + i];
    }
    int32_t result = 0;
    lean_object *next = opencdr_lean_step(raw_params(), state_object(), len, window);
    if (lean_is_scalar(next)) {
        result = 1;
    } else {
        lean_object *state = lean_ctor_get(next, 0);
        for (unsigned i = 0; i < OPENCDR_STATE_WORDS; i++) {
            store_le64(g_block + OPENCDR_STATE_AT + 8 * i, lean_ctor_get_uint64(state, 8 * i));
        }
        lean_dec_ref(next);
    }
    opencdr_runtime_reset_transient();
    return result;
}

/* Returns 0 iff the parameters are valid and the stream is complete. */
__attribute__((export_name("opencdr_verify_end"))) int32_t opencdr_verify_end(void) {
    ensure_ready();
    int32_t result = opencdr_lean_finish(raw_params(), state_object()) ? 0 : 1;
    opencdr_runtime_reset_transient();
    return result;
}
