/* Guest ABI for the spike: bare core wasm, no imports, two exports (plus memory).
 *
 * opencdr_input()     -> address of a 64 KiB input buffer; the host writes the document there.
 * opencdr_verify(len) -> one i32 outcome, in these disjoint ranges:
 *     n >= 0          accepted; n is the frame count
 *     -1 .. -99       verifier Reject: outcome = -1 - tag  (tag 0..4: truncated, tooManyFrames,
 *                     badTag, nonCanonical, trailingBytes)
 *     -1000           host-level: len exceeds the input buffer (the verifier never ran)
 * Traps are not outcomes: the host maps any trap (allocator, bignum path, fuel, stack, OOM)
 * to a rejection and drops the instance. A fresh instance is used for every document.
 */
#include <stdint.h>
#include <string.h>
#include <lean/lean.h>

lean_object *initialize_lean__first_Verify_Core(uint8_t builtin);
lean_object *lp_lean__first_verify(lean_object *input);

#define INBUF (64u * 1024u)
#define OUT_INPUT_TOO_LARGE (-1000)
static uint8_t inbuf[INBUF] __attribute__((aligned(16)));

__attribute__((export_name("opencdr_input"))) uint8_t *opencdr_input(void) { return inbuf; }

__attribute__((export_name("opencdr_verify"))) int32_t opencdr_verify(uint32_t len) {
    static int initialised = 0;
    if (len > INBUF) return OUT_INPUT_TOO_LARGE;
    if (!initialised) {
        initialised = 1;
        lean_dec(initialize_lean__first_Verify_Core(1));
    }
    lean_object *arr = lean_alloc_sarray(1, len, len);
    memcpy(lean_sarray_cptr(arr), inbuf, len);
    lean_object *res = lp_lean__first_verify(arr);
    int32_t payload = (int32_t)lean_unbox(lean_ctor_get(res, 0));
    int32_t out = lean_obj_tag(res) == 0 ? -1 - payload : payload;
    lean_dec(res);
    return out;
}
