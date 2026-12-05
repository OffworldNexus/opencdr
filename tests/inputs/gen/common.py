# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Shared pieces of the test-input generators: the fixed seed, the Item record and the synthetic samples.

Every generator is deterministic. `random.Random(SEED)` is the only randomness; nothing reads the clock, the
environment or the network. Content is synthetic, and every metadata string is invented.
"""

from __future__ import annotations

import random
from dataclasses import dataclass
from pathlib import Path

SEED = 0
GEN_DIR = Path(__file__).resolve().parent
INPUTS_DIR = GEN_DIR.parent
VALID_DIR = INPUTS_DIR / "valid"
SYNTHETIC_TEXT = "SYNTHETIC: test value 合成テスト 🙂 Ελληνικά"


@dataclass(frozen=True, slots=True)
class Item:
    """One generated file: its path under tests/inputs/, its bytes and the facts its manifest entry records."""

    path: str
    data: bytes
    kind: str
    features: tuple[str, ...]
    generator: str
    decoder: str = "Pillow 13.0.0 (decode check)"


def rng() -> random.Random:
    """A fresh generator seeded with SEED, so each file's bytes do not depend on the order files are built."""
    return random.Random(SEED)


def ramp(count: int) -> tuple[tuple[int, int, int], ...]:
    """A deterministic palette of `count` colours."""
    return tuple(
        ((i * 37) & 0xFF, (i * 91) & 0xFF, (i * 53 + 17) & 0xFF) for i in range(count)
    )


def synth(width: int, height: int, channels: int, noise: int = 16) -> bytes:
    """Interleaved 8-bit samples: a gradient per channel plus seeded jitter (noise 0 gives pure gradients)."""
    r = rng()
    out = bytearray()
    for y in range(height):
        for x in range(width):
            for c in range(channels):
                jitter = r.randrange(noise) if noise else 0
                out.append((x * (c + 3) * 11 + y * (c + 5) * 7 + jitter) & 0xFF)
    return bytes(out)
