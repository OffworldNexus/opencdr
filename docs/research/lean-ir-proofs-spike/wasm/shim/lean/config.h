/* spike shim: freestanding build, no mimalloc, no GMP, single-threaded */
#pragma once
#define LEAN_IS_STAGE0 0
#define LEAN_VERSION_MAJOR 4
#define LEAN_VERSION_MINOR 36
#define LEAN_VERSION_PATCH 0
#include <lean/version.h>
