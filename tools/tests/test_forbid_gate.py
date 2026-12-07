"""Real-cargo tests for tools/forbid_gate.py: temp path crates, real `cargo metadata`, no mocks.

The negative controls are a crate whose library root lacks `#![forbid(unsafe_code)]`, a build script, a feature the trust gate
turns off, and an exempt root whose sources contain `unsafe`: the gate must refuse each. The last test runs the gate on the
two real writers of this repository. Run with `make tools-test`.
"""

from __future__ import annotations

import contextlib
import io
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import forbid_gate

FORBID_LINE = "#![forbid(unsafe_code)]\n"
REPO_MANIFEST = Path(__file__).resolve().parents[2] / "Cargo.toml"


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


def make_dependent(
    root: Path, name: str, dep_dir: Path, dep_name: str, features: list[str]
) -> Path:
    """Writes a crate `name` that depends on the path crate `dep_dir` with `features`, and locks it."""
    (root / "src").mkdir(parents=True, exist_ok=True)
    manifest = root / "Cargo.toml"
    listed = ", ".join(f'"{feature}"' for feature in features)
    manifest.write_text(
        f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n\n'
        f'[dependencies]\n{dep_name} = {{ path = "{dep_dir}", features = [{listed}] }}\n',
        encoding="utf-8",
    )
    (root / "src" / "lib.rs").write_text(
        FORBID_LINE + "pub fn value() -> u8 { 1 }\n", encoding="utf-8"
    )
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

    def problems_of(
        self, manifest: Path, package: str, policy: forbid_gate.Policy | None = None
    ) -> list[str]:
        tree = forbid_gate.cargo_tree(manifest, package)
        index = forbid_gate.cargo_metadata(manifest)
        locked = forbid_gate.locked_checksums(manifest.parent / "Cargo.lock")
        return forbid_gate.check_tree(
            index, tree, locked, policy or forbid_gate.Policy()
        )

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

    def test_an_exempt_root_passes_only_while_no_source_file_says_unsafe(self) -> None:
        # The exemption is pinned to a name and version, and it holds only for a crate with no `unsafe` token in its source.
        manifest = make_crate(
            self.root / "exempt", "gate-exempt", "pub fn value() -> u8 { 1 }\n"
        )
        exempt = forbid_gate.Policy(no_attribute={"gate-exempt": "0.1.0"})
        self.assertEqual(self.problems_of(manifest, "gate-exempt", exempt), [])
        (self.root / "exempt" / "src" / "raw.rs").write_text(
            "pub fn raw() -> u8 { unsafe { 1 } }\n", encoding="utf-8"
        )
        self.assertEqual(
            self.problems_of(manifest, "gate-exempt", exempt),
            ["gate-exempt 0.1.0: its library root lacks #![forbid(unsafe_code)]"],
        )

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

    def test_a_forbidden_feature_that_is_on_is_refused(self) -> None:
        # The negative control: the dependency's `simd` feature is requested, so the tree has it on and the gate refuses.
        dep_dir = self.root / "dep"
        (dep_dir / "src").mkdir(parents=True)
        (dep_dir / "Cargo.toml").write_text(
            '[package]\nname = "gate-feat-dep"\nversion = "0.1.0"\nedition = "2021"\n\n'
            "[features]\nsimd = []\n",
            encoding="utf-8",
        )
        (dep_dir / "src" / "lib.rs").write_text(
            FORBID_LINE + "pub fn value() -> u8 { 1 }\n", encoding="utf-8"
        )
        forbidden = {"gate-feat-dep": ("simd",)}
        on = make_dependent(
            self.root / "on", "gate-feat-on", dep_dir, "gate-feat-dep", ["simd"]
        )
        self.assertEqual(
            forbid_gate.feature_problems(on, "gate-feat-on", forbidden),
            ['gate-feat-dep feature "simd" is on, the trust gate turns it off'],
        )
        off = make_dependent(
            self.root / "off", "gate-feat-off", dep_dir, "gate-feat-dep", []
        )
        self.assertEqual(
            forbid_gate.feature_problems(off, "gate-feat-off", forbidden), []
        )

    def test_the_command_line_fails_a_crate_without_forbid_with_status_1(self) -> None:
        manifest = make_crate(
            self.root / "cli", "gate-cli", "pub fn value() -> u8 { 1 }\n"
        )
        output = io.StringIO()
        # The package needs a policy to be checked at all; an empty one registers it for this test only.
        with (
            mock.patch.dict(forbid_gate.POLICIES, {"gate-cli": forbid_gate.Policy()}),
            contextlib.redirect_stdout(output),
        ):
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

    def test_an_unknown_package_is_a_gate_error_not_an_empty_policy(self) -> None:
        # A package without a policy must never pass the gate on an empty policy: it is a gate error, before any cargo query.
        with self.assertRaises(forbid_gate.GateError):
            forbid_gate.policy_for("no-such-crate")
        with (
            contextlib.redirect_stdout(io.StringIO()),
            contextlib.redirect_stderr(io.StringIO()) as stderr,
        ):
            status = forbid_gate.main(["--package", "no-such-crate"])
        self.assertEqual(status, 2)
        self.assertIn("no forbid policy for package no-such-crate", stderr.getvalue())

    def test_only_the_webp_writer_exempts_a_library_root_from_the_attribute(
        self,
    ) -> None:
        # quick-error 2.0.1 is exempt in the WebP writer's policy only; the TIFF writer's tree needs no exemption.
        self.assertEqual(
            forbid_gate.policy_for("opencdr-webp-writer").no_attribute,
            {"quick-error": "2.0.1"},
        )
        self.assertEqual(forbid_gate.policy_for("opencdr-tiff-writer").no_attribute, {})

    def test_both_writers_pass_the_gate_on_this_tree(self) -> None:
        # The real trees: the TIFF writer's Deflate tree and the WebP writer's codec tree, pins and features as pinned.
        for package in ("opencdr-tiff-writer", "opencdr-webp-writer"):
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                status = forbid_gate.main(
                    ["--manifest-path", str(REPO_MANIFEST), "--package", package]
                )
            self.assertEqual(status, 0, output.getvalue())


if __name__ == "__main__":
    unittest.main()
