"""Story CVE-2: the link check follows only public http(s) targets and never a private one.

Every test here is offline: the refused targets are syntactic, IP literals, or `localhost`
(resolved locally), so no request leaves the machine.
"""

from __future__ import annotations

import io
import time
import unittest
import urllib.request

import cve_links as links
from cve_model import Row


def link_row(sources: tuple[str, ...]) -> Row:
    return Row(
        cls="image",
        ref="P01",
        row_id="CVE-2099-0001-synthetic",
        bug_class="heap-out-of-bounds-write",
        sources=sources,
        reason="",
        variants=("png",),
        deferred=False,
    )


class CveLinksStoryTest(unittest.TestCase):
    def test_CVE_2_link_policy_refuses_userinfo_and_non_http_schemes(self) -> None:
        self.assertEqual(
            links.refusal("https://user:secret@example.org/a"), "userinfo in URL"
        )
        self.assertEqual(links.refusal("file:///etc/passwd"), "scheme is not http(s)")
        self.assertEqual(links.refusal("ftp://example.org/a"), "scheme is not http(s)")
        self.assertEqual(links.refusal("http://[::1"), "malformed URL")

    def test_CVE_2_link_policy_refuses_non_public_literal_addresses(self) -> None:
        for url in (
            "http://127.0.0.1/",
            "http://10.0.0.1/",
            "http://192.168.1.1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://[::1]/",
        ):
            self.assertEqual(links.refusal(url), "non-public address", url)

    def test_CVE_2_redirect_policy_refuses_private_targets_including_localhost(
        self,
    ) -> None:
        handler = links._PolicyRedirects(time.monotonic() + 60)
        request = urllib.request.Request("http://8.8.8.8/")
        for newurl in (
            "http://127.0.0.1/admin",
            "http://localhost/admin",
            "http://10.0.0.5/",
        ):
            with self.assertRaises(links.BlockedRedirect, msg=newurl):
                handler.redirect_request(request, None, 302, "Found", {}, newurl)

    def test_CVE_2_redirect_policy_caps_the_hop_count(self) -> None:
        handler = links._PolicyRedirects(time.monotonic() + 60)
        request = urllib.request.Request("http://8.8.8.8/")
        for _ in range(links.REDIRECT_LIMIT):
            self.assertIsNotNone(
                handler.redirect_request(
                    request, None, 302, "Found", {}, "http://8.8.8.8/next"
                )
            )
        with self.assertRaises(links.BlockedRedirect) as caught:
            handler.redirect_request(
                request, None, 302, "Found", {}, "http://8.8.8.8/one-too-many"
            )
        self.assertEqual(str(caught.exception.reason), "too many redirects")

    def test_CVE_2_redirect_policy_honours_the_per_url_deadline(self) -> None:
        handler = links._PolicyRedirects(time.monotonic() - 1)
        request = urllib.request.Request("http://8.8.8.8/")
        with self.assertRaises(links.BlockedRedirect) as caught:
            handler.redirect_request(
                request, None, 302, "Found", {}, "http://8.8.8.8/next"
            )
        self.assertEqual(str(caught.exception.reason), "deadline reached")

    def test_CVE_2_blocked_source_is_reported_broken_without_a_request(self) -> None:
        out, err = io.StringIO(), io.StringIO()
        code = links.check_links([link_row(("http://10.1.2.3/x",))], out, err)
        self.assertEqual(code, 1)
        self.assertIn(
            "CVE_LINK_BROKEN P01 blocked (non-public address) http://10.1.2.3/x",
            err.getvalue(),
        )
        self.assertIn("1 broken", out.getvalue())

    def test_CVE_2_only_refused_or_reset_answers_are_retried_with_a_browser_agent(
        self,
    ) -> None:
        self.assertTrue(links._retry_worthy(links.Outcome(403)))
        self.assertTrue(links._retry_worthy(links.Outcome(429)))
        self.assertTrue(links._retry_worthy(links.Outcome(None)))
        self.assertFalse(links._retry_worthy(links.Outcome(404)))
        self.assertFalse(links._retry_worthy(links.Outcome(None, "non-public address")))


if __name__ == "__main__":
    unittest.main()
