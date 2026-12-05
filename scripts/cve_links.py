# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Source-link check of the CVE ledger (`make cve-links`): the only network code in the tool.

Policy, applied to the URL and to every redirect target:
- only http and https, and no userinfo (`user:pass@host`);
- every host must resolve only to globally routable addresses (loopback, RFC 1918, link-local
  and other non-global targets are refused, IP literals included);
- no proxy (environment proxies are ignored), at most 3 redirects, a 10 s timeout per request
  and a 30 s wall-clock deadline per URL.

A URL that answers 400, 403 or 429, or fails at the network layer, is retried once with a
browser-like User-Agent. Success there is listed as CVE_LINK_BROWSER_UA_ONLY (not failing);
otherwise the URL is CVE_LINK_REFUSED (400/403/429) or CVE_LINK_BROKEN.
"""

from __future__ import annotations

import http.client
import ipaddress
import socket
import time
import urllib.error
import urllib.parse
import urllib.request
from collections.abc import Sequence
from dataclasses import dataclass
from typing import TextIO

from cve_model import Row

USER_AGENT = "opencdr-cve-ledger"
BROWSER_USER_AGENT = (
    "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0"
)
SCHEMES = ("http", "https")
REDIRECT_LIMIT = 3
REQUEST_TIMEOUT_S = 10.0
URL_DEADLINE_S = 30.0
DELAY_S = 0.5
REFUSED_CODES = frozenset({400, 403, 429})


class BlockedRedirect(urllib.error.URLError):
    """A redirect, hop count or deadline refused by policy before any request was made."""


@dataclass(frozen=True, slots=True)
class Outcome:
    """One fetch: the HTTP code (None when there was no answer) or the policy that blocked it."""

    code: int | None
    blocked: str = ""


@dataclass(frozen=True, slots=True)
class LinkResult:
    verdict: str  # ok | browser | refused | broken
    status: str


def _global_address(text: str) -> bool:
    try:
        return ipaddress.ip_address(text.split("%", 1)[0]).is_global
    except ValueError:
        return False


def private_target(host: str) -> bool:
    """True when the host is, or resolves to, a non-global address. Unresolvable hosts are not
    refused here: the request then fails as a network error."""
    try:
        return not ipaddress.ip_address(host).is_global
    except ValueError:
        pass
    try:
        infos = socket.getaddrinfo(host, None)
    except OSError:
        return False
    return any(not _global_address(info[4][0]) for info in infos)


def refusal(url: str) -> str:
    """Why `url` may not be fetched, or '' when it may."""
    try:
        parts = urllib.parse.urlsplit(url)
        host = parts.hostname
    except ValueError:
        return "malformed URL"
    if parts.scheme not in SCHEMES:
        return "scheme is not http(s)"
    if "@" in parts.netloc:
        return "userinfo in URL"
    if not host:
        return "no host"
    if private_target(host):
        return "non-public address"
    return ""


class _PolicyRedirects(urllib.request.HTTPRedirectHandler):
    """Redirect handler that applies the URL policy to every hop and enforces the deadline."""

    def __init__(self, deadline: float) -> None:
        super().__init__()
        self.deadline = deadline
        self.hops = 0

    def redirect_request(
        self,
        req: urllib.request.Request,
        fp: object,
        code: int,
        msg: str,
        headers: http.client.HTTPMessage,
        newurl: str,
    ) -> urllib.request.Request | None:
        self.hops += 1
        if self.hops > REDIRECT_LIMIT:
            raise BlockedRedirect("too many redirects")
        if time.monotonic() > self.deadline:
            raise BlockedRedirect("deadline reached")
        reason = refusal(newurl)
        if reason:
            raise BlockedRedirect(f"redirect refused: {reason}")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def _fetch(url: str, user_agent: str, deadline: float) -> Outcome:
    reason = refusal(url)
    if reason:
        return Outcome(None, reason)
    opener = urllib.request.build_opener(
        urllib.request.ProxyHandler({}), _PolicyRedirects(deadline)
    )
    for method in ("HEAD", "GET"):
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            return Outcome(None, "deadline reached")
        request = urllib.request.Request(
            url, method=method, headers={"User-Agent": user_agent}
        )
        try:
            with opener.open(
                request, timeout=min(REQUEST_TIMEOUT_S, remaining)
            ) as response:
                return Outcome(int(response.status))
        except urllib.error.HTTPError as error:
            error.close()
            if method == "GET":
                return Outcome(error.code)
        except BlockedRedirect as error:
            return Outcome(None, str(error.reason))
        except (OSError, http.client.HTTPException):
            return Outcome(None)
    return Outcome(None)


def _answered_ok(outcome: Outcome) -> bool:
    return outcome.code is not None and outcome.code < 400


def _retry_worthy(outcome: Outcome) -> bool:
    """Retry once with a browser User-Agent only when the default one was refused or reset."""
    return not outcome.blocked and (
        outcome.code is None or outcome.code in REFUSED_CODES
    )


def _status_text(outcome: Outcome) -> str:
    if outcome.blocked:
        return f"blocked ({outcome.blocked})"
    return "network" if outcome.code is None else str(outcome.code)


def check_url(url: str) -> LinkResult:
    deadline = time.monotonic() + URL_DEADLINE_S
    first = _fetch(url, USER_AGENT, deadline)
    if _answered_ok(first):
        return LinkResult("ok", _status_text(first))
    if not _retry_worthy(first):
        return LinkResult("broken", _status_text(first))
    second = _fetch(url, BROWSER_USER_AGENT, deadline)
    if _answered_ok(second):
        return LinkResult("browser", _status_text(second))
    verdict = "refused" if second.code in REFUSED_CODES else "broken"
    return LinkResult(verdict, _status_text(second))


def check_links(rows: Sequence[Row], out: TextIO, err: TextIO) -> int:
    """Check each unique Source URL once. Returns 1 when any link is broken."""
    cache: dict[str, LinkResult] = {}
    counts = {"broken": 0, "refused": 0, "browser": 0}
    for row in rows:
        for url in row.sources:
            if url not in cache:
                if cache:
                    time.sleep(DELAY_S)
                cache[url] = check_url(url)
            result = cache[url]
            if result.verdict == "ok":
                continue
            counts[result.verdict] += 1
            if result.verdict == "browser":
                print(f"CVE_LINK_BROWSER_UA_ONLY {row.ref} {url}", file=out)
            elif result.verdict == "refused":
                print(f"CVE_LINK_REFUSED {row.ref} {result.status} {url}", file=out)
            else:
                print(f"CVE_LINK_BROKEN {row.ref} {result.status} {url}", file=err)
    print(
        f"links: {len(cache)} unique URL(s) checked, {counts['broken']} broken, "
        f"{counts['refused']} refused, {counts['browser']} browser-UA-only",
        file=out,
    )
    return 1 if counts["broken"] else 0
