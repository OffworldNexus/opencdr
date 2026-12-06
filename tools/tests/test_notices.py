"""Real-cargo tests for tools/notices.py: offline path-crate workspaces, real files, no mocks.

Each test builds a temp directory with `ws/` (the workspace) and `ext/` (crates the workspace depends on from
outside its root). A crate inside the workspace root would become a workspace member, which is not third-party,
so the dependencies that must be checked live in `ext/`. Run with `make tools-test`.
"""

from __future__ import annotations

import contextlib
import io
import shutil
import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path

import notices
import notices_cargo
import notices_config
from notices_render import render

SENTENCE = "This software is based in part on the work of the Independent JPEG Group."
APP_DEPS = "\n[dependencies]\n"


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _crate(
    root: Path,
    name: str,
    licence: str | None,
    *,
    deps: str = "",
    files: dict[str, str] | None = None,
) -> None:
    lines = [
        "[package]",
        f'name = "{name}"',
        'version = "1.0.0"',
        'edition = "2021"',
        'authors = ["Example Author <author@example.invalid>"]',
    ]
    if licence is not None:
        lines.append(f'license = "{licence}"')
    _write(root / "Cargo.toml", "\n".join(lines) + "\n" + deps)
    _write(root / "src" / "lib.rs", "")
    for relative, text in (files or {}).items():
        _write(root / relative, text)


def _workspace(root: Path, members: list[str]) -> None:
    listed = ", ".join(f'"{member}"' for member in members)
    _write(root / "Cargo.toml", f"[workspace]\nmembers = [{listed}]\n")


def _lock(manifest: Path) -> None:
    subprocess.run(
        ["cargo", "generate-lockfile", "--manifest-path", str(manifest)],
        check=True,
        capture_output=True,
    )


def _run(argv: list[str]) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = notices.main(argv)
    return code, out.getvalue(), err.getvalue()


class _Fixture(unittest.TestCase):
    def setUp(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.ws = self.base / "ws"
        self.ext = self.base / "ext"
        self.out = self.base / "out"

    def generate(self, *extra: str) -> tuple[int, str, str]:
        manifest = self.ws / "Cargo.toml"
        _lock(manifest)
        argv = [
            "generate",
            "--manifest-path",
            str(manifest),
            "--out",
            str(self.out),
            *extra,
        ]
        return _run(argv)

    def notice(self, package: str = "crate") -> str:
        return (self.out / package / "THIRD-PARTY-NOTICES.md").read_text(
            encoding="utf-8"
        )

    def depend_on(self, *crates: str) -> None:
        """A member `app` that depends on each named `ext` crate (directory and package name alike)."""
        deps = APP_DEPS + "".join(
            f'{name} = {{ path = "../../ext/{name}" }}\n' for name in crates
        )
        _crate(self.ws / "app", "app", "Apache-2.0", deps=deps)
        _workspace(self.ws, ["app"])


class NoticesTests(_Fixture):
    def test_election_and_permissive_crates_render_the_election_only(self) -> None:
        _crate(
            self.ext / "permissive",
            "permissive",
            "MIT",
            files={"LICENSE": "PERMISSIVE MIT TEXT\n"},
        )
        _crate(
            self.ext / "ittapi",
            "ittapi",
            "GPL-2.0-only OR BSD-3-Clause",
            files={
                "LICENSE-GPL": "GNU GENERAL PUBLIC LICENSE MARKER\n",
                "LICENSE-BSD-3-Clause": "BSD THREE CLAUSE MARKER\n",
            },
        )
        self.depend_on("permissive", "ittapi")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 0, err)
        text = self.notice()
        self.assertIn(
            "| ittapi | 1.0.0 | BSD-3-Clause | elected BSD-3-Clause from GPL-2.0-only OR BSD-3-Clause (#70) |",
            text,
        )
        self.assertIn("| permissive | 1.0.0 | MIT |", text)
        self.assertIn("BSD THREE CLAUSE MARKER", text)
        self.assertIn("PERMISSIVE MIT TEXT", text)
        self.assertNotIn("GNU GENERAL PUBLIC LICENSE MARKER", text)
        self.assertNotIn(SENTENCE, text)

    def test_ijg_crate_adds_the_attribution_sentence_exactly_once(self) -> None:
        _crate(self.ext / "jpeg", "jpeg", "(MIT OR Apache-2.0) AND IJG")
        self.depend_on("jpeg")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 0, err)
        text = self.notice()
        self.assertIn("## Required attribution", text)
        self.assertEqual(text.count(SENTENCE), 1)

    def test_gpl_dependency_exits_3_and_writes_nothing(self) -> None:
        _crate(
            self.ext / "gplcrate",
            "gplcrate",
            "GPL-3.0-only",
            files={"LICENSE": "GPL\n"},
        )
        self.depend_on("gplcrate")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 3)
        self.assertIn("gplcrate 1.0.0", err)
        self.assertIn("GPL-3.0-only", err)
        self.assertFalse((self.out / "crate").exists())

    def test_crate_without_a_licence_file_uses_a_labelled_standard_text(self) -> None:
        _crate(self.ext / "bare", "bare", "MIT")
        self.depend_on("bare")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 0, err)
        text = self.notice()
        self.assertIn("standard text; the crate ships no licence file", text)
        self.assertIn("Example Author", text)
        self.assertIn("Permission is hereby granted", text)

    def test_gpl_dev_dependency_is_not_shipped(self) -> None:
        _crate(
            self.ext / "permissive",
            "permissive",
            "MIT",
            files={"LICENSE": "PERMISSIVE MIT TEXT\n"},
        )
        _crate(self.ext / "gpl-dev", "gpl-dev", "GPL-3.0-only")
        deps = APP_DEPS + 'permissive = { path = "../../ext/permissive" }\n'
        deps += '\n[dev-dependencies]\ngpl-dev = { path = "../../ext/gpl-dev" }\n'
        _crate(self.ws / "app", "app", "Apache-2.0", deps=deps)
        _workspace(self.ws, ["app"])

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 0, err)
        text = self.notice()
        self.assertIn("| permissive | 1.0.0 | MIT |", text)
        self.assertNotIn("gpl-dev", text)

    def test_drifted_election_exits_3_and_asks_for_review(self) -> None:
        _crate(self.ext / "ittapi", "ittapi", "GPL-2.0-only OR MIT")
        self.depend_on("ittapi")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 3)
        self.assertIn("ittapi 1.0.0", err)
        self.assertIn("re-review", err)

    def test_crate_without_a_licence_field_exits_3(self) -> None:
        _crate(self.ext / "nolicence", "nolicence", None)
        self.depend_on("nolicence")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 3)
        self.assertIn("no licence field", err)

    def test_workspace_without_members_exits_4(self) -> None:
        _workspace(self.ws, [])

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 4)
        self.assertIn("no member crate", err)

    def test_ijg_component_selected_by_a_package_adds_the_sentence(self) -> None:
        notices_dir = self.base / "notices"
        for licence in ("IJG", "MIT"):
            _write(
                notices_dir / "spdx" / f"{licence}.txt", f"{licence} STANDARD TEXT\n"
            )
        _write(
            notices_dir / "components" / "jpeg" / "LICENSE.txt", "JPEG COMPONENT TEXT\n"
        )
        config = self.base / "notices.toml"
        _write(
            config,
            f'''ijg_sentence = "{SENTENCE}"
shipped_triples = ["x86_64-unknown-linux-gnu"]

[[component]]
id = "jpeg"
name = "jpeg"
version = "9"
spdx = "IJG"
source = "https://example.invalid/jpeg"
files = ["LICENSE.txt"]
ijg = true
decision = "#70"

[[package]]
name = "crate"
roots = []
components = ["jpeg"]
''',
        )
        _crate(self.ws / "app", "app", "Apache-2.0")
        _workspace(self.ws, ["app"])

        code, _, err = self.generate(
            "--package",
            "crate",
            "--config",
            str(config),
            "--notices-dir",
            str(notices_dir),
        )

        self.assertEqual(code, 0, err)
        text = self.notice()
        self.assertEqual(text.count(SENTENCE), 1)
        self.assertIn("JPEG COMPONENT TEXT", text)
        self.assertIn("## Components", text)

    def test_shipped_components_render_with_the_cc0_note_and_the_ijg_sentence(
        self,
    ) -> None:
        data = tomllib.loads(notices.NOTICES_TOML.read_text(encoding="utf-8"))
        for package in data["package"]:
            if package["name"] == "crate":
                package["components"] = [
                    "libwebp",
                    "libjpeg-turbo",
                    "zlib",
                    "wasi-libc",
                ]
        config = notices_config.notices_from_data(data)
        _crate(self.ws / "app", "app", "Apache-2.0")
        _workspace(self.ws, ["app"])
        manifest = self.ws / "Cargo.toml"
        _lock(manifest)
        graphs = [notices_cargo.load(manifest, triple) for triple in config.triples]
        policy = notices_config.load_policy(notices.DENY_TOML)

        document = notices.build_document(
            config.packages["crate"], graphs, config, policy, notices.NOTICES_DIR
        )
        text = render(document)

        self.assertIn("### wasi-libc wasi-sdk-34", text)
        self.assertIn("Accepted outside cargo-deny (#70): CC0-1.0", text)
        self.assertEqual(text.count(SENTENCE), 1)

    def test_mpl_crate_named_option_ext_is_the_one_named_exception(self) -> None:
        deny = self.base / "deny.toml"
        shutil.copyfile(notices.DENY_TOML, deny)
        _crate(
            self.ext / "option-ext",
            "option-ext",
            "MPL-2.0",
            files={"LICENSE": "MPL TEXT MARKER\n"},
        )
        self.depend_on("option-ext")

        code, _, err = self.generate("--package", "crate", "--deny-toml", str(deny))

        self.assertEqual(code, 0, err)
        text = self.notice()
        self.assertIn("| option-ext | 1.0.0 | MPL-2.0 |", text)
        self.assertIn("MPL TEXT MARKER", text)

    def test_any_other_mpl_crate_exits_3_and_writes_nothing(self) -> None:
        deny = self.base / "deny.toml"
        shutil.copyfile(notices.DENY_TOML, deny)
        _crate(
            self.ext / "mpl-other", "mpl-other", "MPL-2.0", files={"LICENSE": "MPL\n"}
        )
        self.depend_on("mpl-other")

        code, _, err = self.generate("--package", "crate", "--deny-toml", str(deny))

        self.assertEqual(code, 3)
        self.assertIn("mpl-other 1.0.0", err)
        self.assertFalse((self.out / "crate").exists())

    def test_control_character_in_a_licence_text_exits_6_without_echoing_it(
        self,
    ) -> None:
        _crate(
            self.ext / "ctrl",
            "ctrl",
            "MIT",
            files={"LICENSE": "MIT text\x1b[31m red\n"},
        )
        self.depend_on("ctrl")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 6)
        self.assertIn("LICENSE", err)
        self.assertNotIn("\x1b", err)
        self.assertFalse((self.out / "crate").exists())

    def test_markdown_metacharacters_in_file_names_cannot_open_links_or_html(
        self,
    ) -> None:
        name = "LICENSE-[x](y)<b>`c`"
        _crate(self.ext / "meta", "meta", "MIT", files={name: "META MIT TEXT\n"})
        self.depend_on("meta")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 0, err)
        text = self.notice()
        self.assertNotIn("[x](y)", text)
        self.assertNotIn("<b>", text)
        self.assertIn(r"\[x\](y)\<b\>", text)

    def test_unelected_dual_licence_with_a_copyleft_side_exits_3(self) -> None:
        _crate(self.ext / "dual", "dual", "MIT OR GPL-3.0-only")
        self.depend_on("dual")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 3)
        self.assertIn("dual 1.0.0", err)
        self.assertIn("unelected dual licence", err)
        self.assertIn("add an election", err)

    def test_unlisted_permissive_alternative_passes_as_the_allowed_side(self) -> None:
        # cargo-deny passes `Unlicense OR MIT` because MIT is allowed. Only MIT ships; the Unlicense text does not.
        _crate(
            self.ext / "unl",
            "unl",
            "Unlicense OR MIT",
            files={
                "LICENSE-MIT": "MIT FILE MARKER\n",
                "UNLICENSE": "UNLICENSE FILE MARKER\n",
            },
        )
        _crate(self.ext / "unl2", "unl2", "Unlicense OR MIT")
        self.depend_on("unl", "unl2")

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 0, err)
        text = self.notice()
        self.assertIn("| unl | 1.0.0 | MIT (from `Unlicense OR MIT`) |", text)
        self.assertIn("MIT FILE MARKER", text)
        self.assertNotIn("UNLICENSE FILE MARKER", text)
        self.assertIn("| unl2 | 1.0.0 | MIT (from `Unlicense OR MIT`) |", text)
        self.assertIn("Permission is hereby granted", text)

    def test_and_expression_gets_a_text_for_each_id_even_when_a_file_is_missing(
        self,
    ) -> None:
        _crate(
            self.ext / "jpeg",
            "jpeg",
            "(MIT OR Apache-2.0) AND IJG",
            files={
                "LICENSE-MIT": "MIT FILE MARKER\n",
                "LICENSE-APACHE": "APACHE FILE MARKER\n",
            },
        )
        self.depend_on("jpeg")
        ijg_text = (notices.NOTICES_DIR / "spdx" / "IJG.txt").read_text(
            encoding="utf-8"
        )
        marker = next(line for line in ijg_text.splitlines() if line.strip())

        code, _, err = self.generate("--package", "crate")

        self.assertEqual(code, 0, err)
        text = self.notice()
        self.assertIn("MIT FILE MARKER", text)
        self.assertIn("APACHE FILE MARKER", text)
        self.assertIn(marker, text)
        self.assertEqual(text.count(SENTENCE), 1)

    def test_unknown_option_exits_2_and_names_it(self) -> None:
        code, _, err = _run(["generate", "--bogus"])

        self.assertEqual(code, 2)
        self.assertIn("--bogus", err)


if __name__ == "__main__":
    unittest.main()
