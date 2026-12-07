/* Freestanding Lean runtime subset for the wasm spike.
 *
 * Memory: ONE static arena (HEAP_BYTES) with first-fit reuse and no coalescing.
 * malloc/calloc are overflow-checked; every request above HEAP_BYTES traps (also in lean_alloc_object and
 * lean_alloc_small_object_core). The lean.h INLINE size
 * products (sizeof + elem_size * capacity in lean_alloc_sarray / lean_alloc_array) are NOT checked here;
 * the subset rule that bans input-sized allocation (review only) is what covers them.
 * No WASI, no imports, no threads, no I/O, no bignums (lean_nat_big_* trap).
 * Every trap is an unreachable instruction; the host reports it as a rejection and drops the instance.
 *
 * This file is trusted code. Its line count is a lower bound: it covers only the object kinds the
 * spike's verifier produces (constructors and scalar arrays). See the note, section "Runtime".
 */
#include <stddef.h>
#include <stdint.h>
#include <lean/lean.h>

#define HEAP_BYTES (256u * 1024u)
#define HDR 16u
#define MAX_DEC_DEPTH 64u /* recursion bound of dec_children_and_free (subset rule: data depth < 64) */

static unsigned char heap[HEAP_BYTES] __attribute__((aligned(16)));
static size_t heap_top = 0;
typedef struct free_blk { size_t total; struct free_blk *next; } free_blk;
static free_blk *free_list = 0;
static unsigned dec_depth = 0;

__attribute__((noreturn)) static void trap(void) { __builtin_trap(); }

void *malloc(size_t n) {
    if (n > HEAP_BYTES) trap();
    size_t sum, total;
    if (__builtin_add_overflow(n, (size_t)(HDR + 15u), &sum)) trap();
    total = sum & ~(size_t)15u;
    if (total > HEAP_BYTES) trap();
    free_blk **link = &free_list;
    for (free_blk *b = free_list; b; b = b->next) {
        if (b->total >= total) { *link = b->next; return (unsigned char *)b + HDR; }
        link = &b->next;
    }
    size_t next_top;
    if (__builtin_add_overflow(heap_top, total, &next_top) || next_top > HEAP_BYTES) trap();
    free_blk *blk = (free_blk *)(heap + heap_top);
    heap_top = next_top;
    blk->total = total;
    return (unsigned char *)blk + HDR;
}

void free(void *p) {
    if (!p) return;
    free_blk *blk = (free_blk *)((unsigned char *)p - HDR);
    blk->next = free_list;
    free_list = blk;
}

void *calloc(size_t n, size_t m) {
    size_t k;
    if (__builtin_mul_overflow(n, m, &k)) trap();
    unsigned char *p = malloc(k);
    for (size_t i = 0; i < k; i++) p[i] = 0;
    return p;
}

void *realloc(void *p, size_t n) { (void)p; (void)n; trap(); }
void abort(void) { trap(); }
void exit(int code) { (void)code; trap(); }
void free_sized(void *p, size_t n) { (void)n; free(p); }

/* string.h subset (compiled with -fno-builtin so the loops are not turned into calls to themselves) */
void *memcpy(void *d, const void *s, size_t n) { unsigned char *a = d; const unsigned char *b = s; for (size_t i = 0; i < n; i++) a[i] = b[i]; return d; }
void *memmove(void *d, const void *s, size_t n) {
    unsigned char *a = d; const unsigned char *b = s;
    if (a < b) { for (size_t i = 0; i < n; i++) a[i] = b[i]; }
    else { for (size_t i = n; i > 0; i--) a[i - 1] = b[i - 1]; }
    return d;
}
void *memset(void *d, int c, size_t n) { unsigned char *a = d; for (size_t i = 0; i < n; i++) a[i] = (unsigned char)c; return d; }
int memcmp(const void *x, const void *y, size_t n) { const unsigned char *a = x, *b = y; for (size_t i = 0; i < n; i++) if (a[i] != b[i]) return a[i] < b[i] ? -1 : 1; return 0; }
size_t strlen(const char *s) { size_t n = 0; while (s[n]) n++; return n; }

/* lean runtime entry points referenced by the generated C (see the note for the list). */
/* The header addition sizeof(size_t) + sz cannot wrap once sz is checked against HEAP_BYTES. */
static lean_object *alloc_with_header(size_t sz) {
    if (sz > HEAP_BYTES) trap();
    size_t *m = malloc(sizeof(size_t) + sz); *m = sz; return (lean_object *)(m + 1);
}
lean_object *lean_alloc_small_object_core(unsigned sz) { return alloc_with_header(sz); }
lean_object *lean_alloc_object(size_t sz) { return alloc_with_header(sz); }
void lean_free_object(lean_object *o) { free((size_t *)o - 1); }

static void dec_children_and_free(lean_object *o) {
    if (lean_is_scalar(o)) return;
    if (o->m_rc == 1) {
        if (++dec_depth > MAX_DEC_DEPTH) trap();
        if (lean_ptr_tag(o) <= LeanMaxCtorTag) {
            unsigned n = lean_ctor_num_objs(o);
            for (unsigned i = 0; i < n; i++) lean_dec(lean_ctor_get(o, i));
        } else if (lean_ptr_tag(o) != LeanScalarArray) {
            trap(); /* closures, arrays, strings, thunks: not in the spike's object set */
        }
        lean_free_object(o);
        --dec_depth;
    }
}
void lean_dec_ref_cold(lean_object *o) { dec_children_and_free(o); }

/* Out-of-line functions that must never run on the verifier path: trap if reached. */
lean_object *lean_nat_big_add(lean_object *a, lean_object *b) { (void)a; (void)b; trap(); }
lean_object *lean_nat_big_sub(lean_object *a, lean_object *b) { (void)a; (void)b; trap(); }
bool lean_nat_big_eq(lean_object *a, lean_object *b) { (void)a; (void)b; trap(); }
bool lean_nat_big_le(lean_object *a, lean_object *b) { (void)a; (void)b; trap(); }
bool lean_nat_big_lt(lean_object *a, lean_object *b) { (void)a; (void)b; trap(); }
lean_object *lean_nat_overflow_mul(size_t a, size_t b) { (void)a; (void)b; trap(); }
lean_object *lean_big_usize_to_nat(size_t n) { (void)n; trap(); }
void lean_notify_assert(const char *f, int l, const char *c) { (void)f; (void)l; (void)c; trap(); }
void lean_inc_heartbeat(void) {}
void lean_internal_panic_out_of_memory(void) { trap(); }

/* Module-system hooks: the verifier has no runtime initialisation beyond closed terms. */
void lean_initialize_runtime_module(void) {}
void lean_mark_persistent(lean_object *o) { (void)o; } /* no-op: objects are never shared across instances */
lean_object *initialize_Init(uint8_t builtin) { (void)builtin; return lean_box(0); }

#ifdef OPENCDR_MEASURE
/* Measurement builds only (not shipped): bytes bumped from the arena in this instance. */
__attribute__((export_name("opencdr_heap_used"))) uint32_t opencdr_heap_used(void) { return (uint32_t)heap_top; }
#endif

#ifdef OPENCDR_TEST
/* Test builds only (not shipped): allocator requests that must trap or succeed. */
__attribute__((export_name("opencdr_test_alloc"))) uint32_t opencdr_test_alloc(uint32_t kind) {
    switch (kind) {
    case 0: return malloc((size_t)0xFFFFFFFFu) != 0;           /* must trap: request larger than the arena */
    case 1: return calloc((size_t)0x80000000u, 4) != 0;        /* must trap: n*m overflows */
    case 2: return malloc((size_t)HEAP_BYTES + 1u) != 0;       /* must trap: one byte over the arena */
    case 3: return malloc(16) != 0;                            /* must succeed */
    case 4: return lean_alloc_object((size_t)0xFFFFFFFCu) != 0;        /* must trap: header add would wrap */
    case 5: return lean_alloc_small_object_core(0xFFFFFFFCu) != 0;     /* must trap: header add would wrap */
    default: return 0;
    }
}
#endif
