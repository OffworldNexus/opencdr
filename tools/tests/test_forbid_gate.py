"""Real-cargo tests for tools/forbid_gate.py: temp path crates, real `cargo metadata` and `cargo tree`, no mocks.

The negative controls are crates and trees the gate must refuse: a library root without `#![forbid(unsafe_code)]`, a build
script, a feature on the bare crate, a tree that differs from its allow-list, a guest unsafe site that is not allowed, and an
unknown package. The positive controls run the gate on the repository's own packages. Run with `make tools-test`.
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

REPO = Path(__file__).resolve().parents[2]
FORBID_LINE = "#![forbid(unsafe_code)]\n"
SIMD_GATED_LINE = '#![cfg_attr(not(feature = "simd"), forbid(unsafe_code))]\n'
DENY_LINE = "#![deny(unsafe_code)]\n"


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


def write_crate(root: Path, name: str, lib_text: str, extra: str = "") -> Path:
    """Writes a crate named `name` under `root` with `extra` appended to its manifest, and locks it; returns the manifest.
    Unlike `make_crate` it lets a test add dependencies or features to the manifest."""
    (root / "src").mkdir(parents=True, exist_ok=True)
    manifest = root / "Cargo.toml"
    manifest.write_text(
        f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n{extra}',
        encoding="utf-8",
    )
    (root / "src" / "lib.rs").write_text(lib_text, encoding="utf-8")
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
        tree, features = forbid_gate.cargo_tree_features(manifest, package)
        index = forbid_gate.cargo_metadata(manifest)
        locked = forbid_gate.locked_checksums(manifest.parent / "Cargo.lock")
        return forbid_gate.check_tree(index, tree, locked, pins={}, features=features)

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

    def test_an_unknown_package_fails_closed_with_status_2(self) -> None:
        # A package the gate does not know is refused, never passed, even when it has a clean forbid root.
        manifest = make_crate(
            self.root / "cli", "gate-cli", FORBID_LINE + "pub fn value() -> u8 { 1 }\n"
        )
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            status = forbid_gate.main(
                ["--manifest-path", str(manifest), "--package", "gate-cli"]
            )
        self.assertEqual(status, 2)
        self.assertIn("FAIL unknown package gate-cli", output.getvalue())
        self.assertNotIn("PASS", output.getvalue())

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

    def test_a_simd_gated_root_passes_while_simd_is_off(self) -> None:
        # jpeg-encoder's form: unsafe code is forbidden unless the crate's `simd` feature is on, and here it is off.
        manifest = write_crate(
            self.root / "gated",
            "gate-gated",
            SIMD_GATED_LINE + "pub fn value() -> u8 { 1 }\n",
            extra="[features]\nsimd = []\n",
        )
        self.assertEqual(self.problems_of(manifest, "gate-gated"), [])

    def test_a_simd_gated_root_is_refused_when_a_dependant_enables_simd(self) -> None:
        lib = write_crate(
            self.root / "simd-lib",
            "gate-simd-lib",
            SIMD_GATED_LINE + "pub fn value() -> u8 { 1 }\n",
            extra="[features]\nsimd = []\n",
        )
        top = write_crate(
            self.root / "simd-top",
            "gate-simd-top",
            FORBID_LINE + "pub fn value() -> u8 { 1 }\n",
            extra=(
                f'[dependencies]\ngate-simd-lib = {{ path = "{lib.parent}", features = ["simd"] }}\n'
            ),
        )
        self.assertEqual(
            self.problems_of(top, "gate-simd-top"),
            [
                "gate-simd-lib 0.1.0: its library root lacks #![forbid(unsafe_code)] (simd is resolved)"
            ],
        )

    def test_a_pinned_package_missing_from_the_tree_is_refused(self) -> None:
        manifest = make_crate(
            self.root / "unpinned",
            "gate-unpinned",
            FORBID_LINE + "pub fn value() -> u8 { 1 }\n",
        )
        tree = forbid_gate.cargo_tree(manifest, "gate-unpinned")
        index = forbid_gate.cargo_metadata(manifest)
        locked = forbid_gate.locked_checksums(manifest.parent / "Cargo.lock")
        problems = forbid_gate.check_tree(
            index, tree, locked, pins={"jpeg-encoder": ("0.7.1", "00")}
        )
        self.assertEqual(problems, ["jpeg-encoder is not in the tree"])

    def test_a_deny_root_passes_when_its_only_allow_sites_are_the_named_files(
        self,
    ) -> None:
        # The guest's shape: the root denies unsafe code and the named sites (the wasm entry and the decoder's FFI) allow it.
        manifest = write_crate(
            self.root / "guest",
            "opencdr-guest-jpeg",
            DENY_LINE + "pub fn value() -> u8 { 1 }\n",
        )
        (self.root / "guest" / "src" / "decode").mkdir()
        (self.root / "guest" / "src" / "entry.rs").write_text(
            "#![allow(unsafe_code)]\n", encoding="utf-8"
        )
        (self.root / "guest" / "src" / "decode" / "ffi.rs").write_text(
            "#![allow(unsafe_code)]\n", encoding="utf-8"
        )
        self.assertEqual(self.problems_of(manifest, "opencdr-guest-jpeg"), [])

    def test_a_deny_root_is_refused_when_another_file_allows_unsafe_code(self) -> None:
        # The negative control: a third file that allows unsafe code is not one of the named sites.
        manifest = write_crate(
            self.root / "guest-extra",
            "opencdr-guest-jpeg",
            DENY_LINE + "pub fn value() -> u8 { 1 }\n",
        )
        (self.root / "guest-extra" / "src" / "decode").mkdir()
        (self.root / "guest-extra" / "src" / "entry.rs").write_text(
            "#![allow(unsafe_code)]\n", encoding="utf-8"
        )
        (self.root / "guest-extra" / "src" / "decode" / "ffi.rs").write_text(
            "#![allow(unsafe_code)]\n", encoding="utf-8"
        )
        (self.root / "guest-extra" / "src" / "other.rs").write_text(
            "#![allow(unsafe_code)]\n", encoding="utf-8"
        )
        self.assertEqual(
            self.problems_of(manifest, "opencdr-guest-jpeg"),
            [
                "opencdr-guest-jpeg 0.1.0: src/other.rs allows unsafe code, and it is not an allowed unsafe site"
            ],
        )

    def test_unsafe_in_the_decoder_codec_is_refused_beside_the_carve_out(self) -> None:
        # The negative control: the carve-out is one file. Unsafe code in the codec, beside it, is not an allowed site.
        manifest = write_crate(
            self.root / "guest-codec",
            "opencdr-guest-jpeg",
            DENY_LINE + "pub fn value() -> u8 { 1 }\n",
        )
        (self.root / "guest-codec" / "src" / "decode").mkdir()
        (self.root / "guest-codec" / "src" / "entry.rs").write_text(
            "#![allow(unsafe_code)]\n", encoding="utf-8"
        )
        (self.root / "guest-codec" / "src" / "decode" / "ffi.rs").write_text(
            "#![allow(unsafe_code)]\n", encoding="utf-8"
        )
        (self.root / "guest-codec" / "src" / "decode" / "codec.rs").write_text(
            "#![allow(unsafe_code)]\n", encoding="utf-8"
        )
        self.assertEqual(
            self.problems_of(manifest, "opencdr-guest-jpeg"),
            [
                "opencdr-guest-jpeg 0.1.0: src/decode/codec.rs allows unsafe code, and it is not an allowed unsafe site"
            ],
        )

    def test_a_deny_root_is_refused_for_a_crate_the_gate_does_not_name(self) -> None:
        manifest = write_crate(
            self.root / "deny-other",
            "gate-deny-other",
            DENY_LINE + "pub fn value() -> u8 { 1 }\n",
        )
        self.assertEqual(
            self.problems_of(manifest, "gate-deny-other"),
            ["gate-deny-other 0.1.0: its library root lacks #![forbid(unsafe_code)]"],
        )

    def test_an_added_crate_breaks_the_allow_list(self) -> None:
        # The negative control of the allow-list: a dependency added after the list was written is a difference.
        leaf = write_crate(
            self.root / "leaf", "gate-leaf", FORBID_LINE + "pub fn leaf() {}\n"
        )
        top = write_crate(
            self.root / "top", "gate-top", FORBID_LINE + "pub fn top() {}\n"
        )
        expected = forbid_gate.tree_lines(top, "gate-top")
        top = write_crate(
            self.root / "top",
            "gate-top",
            FORBID_LINE + "pub fn top() {}\n",
            extra=f'[dependencies]\ngate-leaf = {{ path = "{leaf.parent}" }}\n',
        )
        actual = forbid_gate.tree_lines(top, "gate-top")
        problems = forbid_gate.allowlist_problems(actual, expected, "gate-top.txt")
        self.assertIn(
            "the tree differs from gate-top.txt: + gate-leaf v0.1.0 []", problems
        )

    def test_a_feature_on_the_guest_manifest_breaks_the_allow_list(self) -> None:
        # The guest's tree with jpeg-encoder's simd feature resolved, against the committed list: a difference.
        allow = forbid_gate.read_allowlist(
            forbid_gate.ALLOWLIST_DIR / "opencdr-guest-jpeg.txt"
        )
        changed = [
            line.replace("jpeg-encoder v0.7.1 []", "jpeg-encoder v0.7.1 [simd]")
            for line in allow
        ]
        self.assertNotEqual(changed, allow)
        problems = forbid_gate.allowlist_problems(
            changed, allow, "opencdr-guest-jpeg.txt"
        )
        self.assertTrue(problems, "a simd feature on the guest was not refused")

    def test_the_bare_crate_must_resolve_no_feature(self) -> None:
        # The negative control on the real writer tree: jpeg-encoder with simd resolved is refused as bare.
        manifest = REPO / "Cargo.toml"
        tree, features = forbid_gate.cargo_tree_features(
            manifest, "opencdr-jpeg-writer"
        )
        key = next(found for found in tree if found[0] == "jpeg-encoder")
        features[key] = {"simd"}
        problems = forbid_gate.check_tree(
            forbid_gate.cargo_metadata(manifest),
            tree,
            forbid_gate.locked_checksums(REPO / "Cargo.lock"),
            pins=forbid_gate.PINS_JPEG,
            features=features,
            bare=frozenset({"jpeg-encoder"}),
        )
        # Resolving simd also turns off jpeg-encoder's own root (its root forbids unsafe code only while simd is off).
        self.assertEqual(
            problems,
            [
                "jpeg-encoder 0.7.1: its library root lacks #![forbid(unsafe_code)] (simd is resolved)",
                "jpeg-encoder resolves features ['simd']; it must resolve none (std and simd off)",
            ],
        )

    def test_the_repository_gates_pass(self) -> None:
        # The positive controls: the TIFF writer, the JPEG writer and the JPEG guest pass on the repository's own trees.
        for package in (
            "opencdr-tiff-writer",
            "opencdr-jpeg-writer",
            "opencdr-guest-jpeg",
            "opencdr-guest-jpeg-decoder",
        ):
            with self.subTest(package=package):
                output = io.StringIO()
                with contextlib.redirect_stdout(output):
                    status = forbid_gate.main(
                        [
                            "--manifest-path",
                            str(REPO / "Cargo.toml"),
                            "--package",
                            package,
                        ]
                    )
                self.assertEqual(status, 0, output.getvalue())
                self.assertIn("PASS", output.getvalue())


if __name__ == "__main__":
    unittest.main()
