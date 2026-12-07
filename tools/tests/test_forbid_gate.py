"""Real-cargo tests for tools/forbid_gate.py: temp path crates, real `cargo metadata`, no mocks.

The negative control is a crate whose library root lacks `#![forbid(unsafe_code)]`: the gate must refuse it. The
other cases pin the two checks the gate adds to the forbid check (a build script, and the forbid attribute present).
Run with `make tools-test`.
"""

from __future__ import annotations

import contextlib
import io
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

import forbid_gate

FORBID_LINE = "#![forbid(unsafe_code)]\n"


def make_crate(
    root: Path, name: str, lib_text: str, build_script: bool = False
) -> Path:
    """Writes a dependency-free crate named `name` under `root` and locks it; returns its manifest."""
    (root / "src").mkdir(parents=True, exist_ok=True)
    manifest = root / "Cargo.toml"
    manifest.write_text(
        f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n',
        encoding="utf-8",
    )
    (root / "src" / "lib.rs").write_text(lib_text, encoding="utf-8")
    if build_script:
        (root / "build.rs").write_text("fn main() {}\n", encoding="utf-8")
    subprocess.run(
        ["cargo", "generate-lockfile", "--manifest-path", str(manifest)],
        check=True,
        capture_output=True,
    )
    return manifest


class ForbidGateTest(unittest.TestCase):
    def setUp(self) -> None:
        self.root = Path(tempfile.mkdtemp(prefix="forbid-gate-"))

    def tearDown(self) -> None:
        shutil.rmtree(self.root, ignore_errors=True)

    def problems_of(self, manifest: Path, package: str) -> list[str]:
        tree = forbid_gate.cargo_tree(manifest, package)
        index = forbid_gate.cargo_metadata(manifest)
        locked = forbid_gate.locked_checksums(manifest.parent / "Cargo.lock")
        return forbid_gate.check_tree(index, tree, locked, pins={})

    def test_a_library_root_without_forbid_unsafe_code_is_refused(self) -> None:
        # The negative control: a path crate whose library root does not forbid unsafe code must fail the gate.
        manifest = make_crate(
            self.root / "plain", "gate-plain", "pub fn value() -> u8 { 1 }\n"
        )
        problems = self.problems_of(manifest, "gate-plain")
        self.assertEqual(
            problems,
            ["gate-plain 0.1.0: its library root lacks #![forbid(unsafe_code)]"],
        )

    def test_a_library_root_that_forbids_unsafe_code_passes(self) -> None:
        manifest = make_crate(
            self.root / "forbidden",
            "gate-forbidden",
            FORBID_LINE + "pub fn value() -> u8 { 1 }\n",
        )
        self.assertEqual(self.problems_of(manifest, "gate-forbidden"), [])

    def test_a_build_script_in_the_tree_is_refused(self) -> None:
        manifest = make_crate(
            self.root / "scripted",
            "gate-scripted",
            FORBID_LINE + "pub fn value() -> u8 { 1 }\n",
            build_script=True,
        )
        problems = self.problems_of(manifest, "gate-scripted")
        self.assertEqual(
            problems,
            ["gate-scripted 0.1.0: has a build script, which runs on the host"],
        )

    def test_the_command_line_fails_a_crate_without_forbid_with_status_1(self) -> None:
        manifest = make_crate(
            self.root / "cli", "gate-cli", "pub fn value() -> u8 { 1 }\n"
        )
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            status = forbid_gate.main(
                ["--manifest-path", str(manifest), "--package", "gate-cli"]
            )
        self.assertEqual(status, 1)
        self.assertIn("forbid-gate: FAIL gate-cli 0.1.0", output.getvalue())

    def test_a_missing_package_is_a_gate_error_with_status_2(self) -> None:
        manifest = make_crate(
            self.root / "absent",
            "gate-absent",
            FORBID_LINE + "pub fn value() -> u8 { 1 }\n",
        )
        with (
            contextlib.redirect_stdout(io.StringIO()),
            contextlib.redirect_stderr(io.StringIO()),
        ):
            status = forbid_gate.main(
                ["--manifest-path", str(manifest), "--package", "no-such-crate"]
            )
        self.assertEqual(status, 2)


if __name__ == "__main__":
    unittest.main()
