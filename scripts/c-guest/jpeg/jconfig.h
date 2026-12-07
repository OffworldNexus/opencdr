/*
 * libjpeg-turbo 3.2.1, src/jconfig.h.in with the values the CMake build gives for the wasm32 decoder
 * (scripts/c-guest/jpeg; docs/design/c-guest-build.md). Hand-written from the pinned template, so the
 * generated header is committed: no configure step runs in the build.
 *   WITH_SIMD, WITH_ARITH_DEC, WITH_ARITH_ENC, RIGHT_SHIFT_IS_UNSIGNED: off (not defined).
 *   JPEG_LIB_VERSION 62: the libjpeg API of CMake's default (WITH_JPEG8 off).
 */
#define JPEG_LIB_VERSION  62

/* libjpeg-turbo version in integer form */
#define LIBJPEG_TURBO_VERSION_NUMBER  3002001

/* Support in-memory source/destination managers */
#define MEM_SRCDST_SUPPORTED  1

/* This version of libjpeg-turbo supports run-time selection of data precision, so 8-bit samples: */
#ifndef BITS_IN_JSAMPLE
#define BITS_IN_JSAMPLE  8
#endif
