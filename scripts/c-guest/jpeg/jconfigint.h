/*
 * libjpeg-turbo 3.2.1, src/jconfigint.h.in with the values the CMake build gives for the wasm32 decoder
 * (scripts/c-guest/jpeg; docs/design/c-guest-build.md). Internal to the library: no SIMD, no profiling, no
 * CPU-intrinsic builtins (the portable code paths are the ones compiled).
 */
#define BUILD  "opencdr-wasm32"
#define HIDDEN  __attribute__((visibility("hidden")))
#undef inline
#define INLINE  __inline__
#define THREAD_LOCAL
#define PACKAGE_NAME  "libjpeg-turbo"
#define VERSION  "3.2.1"
#define SIZEOF_SIZE_T  4

#if defined(__has_attribute)
#if __has_attribute(fallthrough)
#define FALLTHROUGH  __attribute__((fallthrough));
#else
#define FALLTHROUGH
#endif
#else
#define FALLTHROUGH
#endif

#ifndef BITS_IN_JSAMPLE
#define BITS_IN_JSAMPLE  8      /* use 8 or 12 */
#endif

#undef C_ARITH_CODING_SUPPORTED
#undef D_ARITH_CODING_SUPPORTED
#undef WITH_SIMD

#define SIMD_ARCHITECTURE  NONE
