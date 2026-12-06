"""Exit codes and the one error type of the notices generator.

Each subclass of NoticesError maps to the exit status `notices.py` returns for it. Messages name what failed
(a crate, a version, a component, a file's name, a licence expression); they never carry the bytes of a file.
"""

from __future__ import annotations

EXIT_OK = 0
EXIT_USAGE = 2
EXIT_POLICY = 3
EXIT_NOTHING = 4
EXIT_CARGO = 5
EXIT_TEXT = 6
EXIT_WRITE = 7


class NoticesError(Exception):
    """Base of every expected failure; `code` is the process exit status."""

    code: int = EXIT_USAGE


class ConfigError(NoticesError):
    """deny.toml or tools/notices.toml is invalid, or an option names a package that does not exist."""

    code = EXIT_USAGE


class PolicyViolation(NoticesError):
    """A crate or component is not allowed by deny.toml, or an election no longer matches its manifest."""

    code = EXIT_POLICY


class NothingToDo(NoticesError):
    """No package to notice: the workspace has no member crate, or a package names a root that is not one."""

    code = EXIT_NOTHING


class CargoError(NoticesError):
    """cargo metadata could not answer for a target triple."""

    code = EXIT_CARGO


class TextError(NoticesError):
    """A licence text is missing, unreadable, too large or not vendored."""

    code = EXIT_TEXT


class WriteError(NoticesError):
    """The notices file cannot be written."""

    code = EXIT_WRITE
