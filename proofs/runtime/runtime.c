/*
 * The verifier's Lean runtime (ADR-0004 decisions 4, 5 and 7; #166).
 *
 * Replaces libleanrt for the verifier module only. It defines the non-inline `lean.h` functions that
 * the verifier's emitted C references and nothing else:
 *
 *   - memory: one fixed arena of two regions. The persistent region holds module constants and
 *     closed terms (`lean_mark_persistent`), allocated only while the module initialisers run and
 *     never released. The transient region holds everything a call makes; `opencdr_runtime_reset_
 *     transient` returns it to empty when the glue's call ends. A request the arena cannot serve
 *     traps: there is no heap to grow into. Size classes are coarse above 256 bytes, so the number
 *     of classes is fixed;
 *   - release: `lean_dec_ref_cold` frees iteratively (a 4096-element list must not recurse);
 *   - bignums: every `Nat` entry point that could produce one traps (ADR-0004 decision 4);
 *   - closed terms: `lean_obj_once_cold` evaluates once, in the persistent region, and marks the
 *     value persistent.
 *
 * Single-threaded, no WASI, no libc: this file uses only `lean.h` and `__builtin_trap`.
 */
#include <lean/lean.h>

/* The arena: the persistent region (module initialisers and closed terms) then the transient region (one
 * call). The sizes are measured by scripts/verifier-smoke.py, which reads the words named in this file from
 * the link map. The sizes are task C of #178: 640 KiB arena, 160 KiB persistent region (was 512 and 128 KiB,
 * #245). The range trees of `Tables.v1` (#245, #178) are persistent objects built at initialisation, from the
 * literal constructor terms of `proofs/OpenCDR/IR/Tables/V1Trees.lean`: 2,786 nodes (allowed 810, ccc 422,
 * joining 533, emojiVsBases 183, hardDeny 27, maybe 49, decomposable 202, composing 560). Each node is a
 * 40-byte object (8-byte header, two 4-byte pointers, three 8-byte words) in a 48-byte block (the 8-byte block
 * prefix): 2,786 x 48 = 133,728 bytes. The measured persistent top after initialisation is 137,512 bytes, 83.9 %
 * of the region; the other 1,592 bytes are not attributed per block. Init fuel is 589,588 (#245 measured
 * 3,255,649 with the trees built from the row lists). The trees are built at run time, not emitted as static
 * data: `Tables/V1Trees.lean` sets `compiler.extract_closed false`, because lean.h writes a `UInt64` field of a
 * static constructor as a pointer-width literal unless `LEAN_EMSCRIPTEN` is defined, and this build does not
 * define it.
 * The transient region is 480 KiB; its peak is 123,736 bytes (25.2 %), one 1,024-byte ASCII frame.
 * `g_transient_peak` is the highest transient top of the instance (an offset from the arena start), read by
 * the smoke test. */
#define OPENCDR_ARENA_BYTES (640u * 1024u)
#define OPENCDR_PERSISTENT_BYTES (160u * 1024u)
#define OPENCDR_TRANSIENT_START OPENCDR_PERSISTENT_BYTES
/* The largest object is the window array of 4096 boxed bytes: 16 + 4 * 4096 = 16400 bytes on wasm32
 * (pointers are 4 bytes). Anything above this is a bug and traps. */
#define OPENCDR_WINDOW_CAP 4096u
#define OPENCDR_MAX_PAYLOAD 20480u
#define OPENCDR_PREFIX 8u
#define OPENCDR_SMALL_LIMIT 256u
#define OPENCDR_SMALL_CLASSES (OPENCDR_SMALL_LIMIT / 8u)
#define OPENCDR_BIG_STEP 2048u
#define OPENCDR_CLASSES (OPENCDR_SMALL_CLASSES + OPENCDR_MAX_PAYLOAD / OPENCDR_BIG_STEP + 1u)
#define OPENCDR_PERSIST_STACK 4096u

_Static_assert(sizeof(void *) == 4, "the verifier module is wasm32: pointers are 32-bit");
_Static_assert(OPENCDR_MAX_PAYLOAD >= 16u + 4u * OPENCDR_WINDOW_CAP, "the window array must fit");

/* Blocks: an 8-byte prefix holding the size class, then the object. Offset 0 is never a block, so a
 * free-list link of 0 means "none". A free block keeps its link in the object's first word. */
static _Alignas(8) uint8_t g_arena[OPENCDR_ARENA_BYTES];
static uint32_t g_persist_top = OPENCDR_PREFIX;
static uint32_t g_transient_top = OPENCDR_TRANSIENT_START;
static uint32_t g_transient_peak;
static uint32_t g_free_persist[OPENCDR_CLASSES];
static uint32_t g_free_transient[OPENCDR_CLASSES];
static uint32_t g_persist_depth;
static lean_object *g_persist[OPENCDR_PERSIST_STACK];

/* Payload sizes up to 256 bytes use 8-byte classes; above, 2 KiB classes. */
static uint32_t class_of(size_t payload) {
    if (payload <= OPENCDR_SMALL_LIMIT) {
        return payload == 0 ? 1u : (uint32_t)((payload + 7u) / 8u);
    }
    return OPENCDR_SMALL_CLASSES + (uint32_t)((payload + OPENCDR_BIG_STEP - 1u) / OPENCDR_BIG_STEP);
}

static uint32_t class_bytes(uint32_t cls) {
    return cls <= OPENCDR_SMALL_CLASSES ? cls * 8u : (cls - OPENCDR_SMALL_CLASSES) * OPENCDR_BIG_STEP;
}

static uint32_t block_offset(const lean_object *o) {
    return (uint32_t)((uintptr_t)o - (uintptr_t)g_arena) - OPENCDR_PREFIX;
}

static lean_object *block_alloc(size_t payload) {
    if (payload > OPENCDR_MAX_PAYLOAD) {
        __builtin_trap();
    }
    uint32_t cls = class_of(payload);
    int persist = g_persist_depth > 0;
    uint32_t *free_list = persist ? g_free_persist : g_free_transient;
    uint32_t b = free_list[cls];
    if (b != 0) {
        free_list[cls] = *(uint32_t *)(g_arena + b + OPENCDR_PREFIX);
    } else {
        uint32_t total = class_bytes(cls) + OPENCDR_PREFIX;
        uint32_t *top = persist ? &g_persist_top : &g_transient_top;
        uint32_t limit = persist ? OPENCDR_PERSISTENT_BYTES : OPENCDR_ARENA_BYTES;
        if (total > limit - *top) {
            __builtin_trap();
        }
        b = *top;
        *top += total;
        if (!persist && *top > g_transient_peak) {
            g_transient_peak = *top;
        }
        *(uint32_t *)(g_arena + b) = cls;
    }
    return (lean_object *)(g_arena + b + OPENCDR_PREFIX);
}

static void block_free(lean_object *o) {
    uint32_t b = block_offset(o);
    uint32_t cls = *(uint32_t *)(g_arena + b);
    uint32_t *free_list = b < OPENCDR_PERSISTENT_BYTES ? g_free_persist : g_free_transient;
    *(uint32_t *)(g_arena + b + OPENCDR_PREFIX) = free_list[cls];
    free_list[cls] = b;
}

/* Called by the glue: the transient region becomes empty at the end of every call. Nothing of a call
 * survives it (the state and params travel in the window block as bytes). */
void opencdr_runtime_reset_transient(void) {
    g_transient_top = OPENCDR_TRANSIENT_START;
    for (uint32_t i = 0; i < OPENCDR_CLASSES; i++) {
        g_free_transient[i] = 0;
    }
}

/* Called by the glue around the module initialisers, and by `lean_obj_once_cold` around each closed
 * term: allocations in between go to the persistent region. */
void opencdr_runtime_persistent_begin(void) { g_persist_depth++; }

void opencdr_runtime_persistent_end(void) {
    if (g_persist_depth == 0) {
        __builtin_trap();
    }
    g_persist_depth--;
}

lean_object *lean_alloc_small_object_core(unsigned sz) {
    lean_object *o = block_alloc(sz);
    o->m_cs_sz = (uint16_t)sz;
    return o;
}

lean_object *lean_alloc_object(size_t sz) { return block_alloc(sz); }

void lean_free_object(lean_object *o) { block_free(o); }

/* Release is iterative. A freed object waiting on the work list keeps the next link in its `m_rc`
 * word: at rc 1 nothing else reads that word. */
static void push_dead(lean_object **todo, lean_object *o) {
    o->m_rc = (int)(uint32_t)(uintptr_t)*todo;
    *todo = o;
}

static void release_child(lean_object *c, lean_object **todo) {
    if (lean_is_scalar(c)) {
        return;
    }
    if (c->m_rc > 1) {
        c->m_rc--;
    } else if (c->m_rc == 1) {
        push_dead(todo, c);
    } else if (c->m_rc < 0) {
        __builtin_trap(); /* multi-threaded objects do not occur in the verifier */
    }
    /* m_rc == 0: persistent, never freed */
}

static void release_children(lean_object *o, lean_object **todo) {
    unsigned tag = lean_ptr_tag(o);
    if (tag <= LeanMaxCtorTag) {
        unsigned n = lean_ctor_num_objs(o);
        for (unsigned i = 0; i < n; i++) {
            release_child(lean_ctor_get(o, i), todo);
        }
    } else if (tag == LeanArray) {
        size_t n = lean_array_size(o);
        lean_object **items = lean_array_cptr(o);
        for (size_t i = 0; i < n; i++) {
            release_child(items[i], todo);
        }
    } else if (tag != LeanScalarArray) {
        __builtin_trap(); /* closures, strings, thunks, refs, tasks, externals: not in the verifier */
    }
}

void lean_dec_ref_cold(lean_object *o) {
    if (o->m_rc != 1) {
        __builtin_trap();
    }
    lean_object *todo = NULL;
    push_dead(&todo, o);
    while (todo != NULL) {
        lean_object *x = todo;
        todo = (lean_object *)(uintptr_t)(uint32_t)x->m_rc;
        release_children(x, &todo);
        block_free(x);
    }
}

/* Persistent values (closed terms) are never freed, and every object they reach must be marked too,
 * or a later in-place update of an "exclusive" child would change the constant. */
static void mark_child(lean_object *c, lean_object **stack, uint32_t *top) {
    if (lean_is_scalar(c) || c->m_rc == 0) {
        return;
    }
    if (c->m_rc < 0 || *top >= OPENCDR_PERSIST_STACK) {
        __builtin_trap();
    }
    c->m_rc = 0;
    stack[(*top)++] = c;
}

void lean_mark_persistent(lean_object *o) {
    if (lean_is_scalar(o) || o->m_rc == 0) {
        return;
    }
    uint32_t top = 0;
    o->m_rc = 0;
    g_persist[top++] = o;
    while (top > 0) {
        lean_object *x = g_persist[--top];
        unsigned tag = lean_ptr_tag(x);
        if (tag <= LeanMaxCtorTag) {
            unsigned n = lean_ctor_num_objs(x);
            for (unsigned i = 0; i < n; i++) {
                mark_child(lean_ctor_get(x, i), g_persist, &top);
            }
        } else if (tag == LeanArray) {
            size_t n = lean_array_size(x);
            lean_object **items = lean_array_cptr(x);
            for (size_t i = 0; i < n; i++) {
                mark_child(items[i], g_persist, &top);
            }
        } else if (tag != LeanScalarArray) {
            __builtin_trap();
        }
    }
}

lean_object *lean_obj_once_cold(lean_object **loc, lean_once_cell_t *tok, lean_object *(*init)(void)) {
    if (tok->state != 1) {
        opencdr_runtime_persistent_begin();
        lean_object *v = init();
        lean_mark_persistent(v);
        opencdr_runtime_persistent_end();
        *loc = v;
        tok->state = 1;
    }
    return *loc;
}

/* ByteArray -> Array UInt8 (boxed), consuming the byte array. The array's capacity is always the
 * window cap, so its size class does not depend on the frame length. */
lean_object *lean_byte_array_data(lean_object *a) {
    size_t n = lean_sarray_size(a);
    if (n > OPENCDR_WINDOW_CAP) {
        __builtin_trap();
    }
    const uint8_t *src = lean_sarray_cptr(a);
    lean_object *r = lean_alloc_array(n, OPENCDR_WINDOW_CAP);
    lean_object **dst = lean_array_cptr(r);
    for (size_t i = 0; i < n; i++) {
        dst[i] = lean_box(src[i]);
    }
    lean_dec(a);
    return r;
}

/* Array -> List, consuming the array. Built back to front; the elements are shared, not copied. */
lean_object *lean_array_to_list(lean_object *a) {
    size_t n = lean_array_size(a);
    lean_object **items = lean_array_cptr(a);
    lean_object *l = lean_box(0);
    for (size_t i = n; i > 0; i--) {
        lean_object *x = items[i - 1];
        lean_inc(x);
        lean_object *cell = lean_alloc_ctor(1, 2, 0);
        lean_ctor_set(cell, 0, x);
        lean_ctor_set(cell, 1, l);
        l = cell;
    }
    lean_dec(a);
    return l;
}

/* Bignum entry points: the verifier never produces a `Nat` above the scalar range (the audit refuses
 * 32/64-bit to `Nat` roads, ADR-0004 decision 4), so reaching one is a bug, and it traps. */
uint64_t lean_uint64_of_big_nat(b_lean_obj_arg a) {
    (void)a;
    __builtin_trap();
}

void lean_initialize_runtime_module(void) {
    /* The arena is static and zeroed: nothing to set up. */
}

/* Panics that `lean.h` reaches from inline checks (overflow, out of memory, unreachable code): a
 * trap, like every other fault of the module. The message is never built. */
void lean_internal_panic(char const *msg) {
    (void)msg;
    __builtin_trap();
}

void lean_internal_panic_out_of_memory(void) { __builtin_trap(); }

void lean_internal_panic_unreachable(void) { __builtin_trap(); }

void lean_internal_panic_rc_overflow(void) { __builtin_trap(); }

void lean_internal_panic_overflow(void) { __builtin_trap(); }
