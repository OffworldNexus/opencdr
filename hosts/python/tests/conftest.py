"""Shared fixtures: real files written once by `scripts/e2e/inputs.py` into `dist/fixtures`, and one engine per module."""

from __future__ import annotations

from pathlib import Path

import pytest
from opencdr import Engine, Policy

FIXTURES = Path(__file__).resolve().parents[3] / "dist" / "fixtures"


@pytest.fixture(scope="session")
def fixture() -> Path:
    """The directory of the fixture files; `make fixtures` writes them."""
    if not (FIXTURES / "gray8.png").is_file():
        pytest.fail("dist/fixtures is missing: run `make fixtures`")
    return FIXTURES


@pytest.fixture(scope="module")
def engine() -> Engine:
    """One engine for the module: building it is the expensive step, disarming is not."""
    return Engine()


@pytest.fixture(scope="session")
def png_policy() -> Policy:
    return Policy(kind="image", output_format="png")
