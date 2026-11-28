#!/usr/bin/env python3
"""Real ChatGPT authorization parameter shape; no live state or credentials."""
import unittest
import urllib.parse
import shared_oauth

class ChatGPTLocale(shared_oauth.SharedOAuth):
    def proxy_request(self, mcp_addr, authority, method, path, body=None, headers=None, cf=False):
        base = super().proxy_request
        if method == "GET" and path.startswith("/oauth/authorize?"):
            query = urllib.parse.parse_qs(urllib.parse.urlsplit(path).query)
            if query.get("response_type") == ["code"]:
                path += "&ui_locales=en-US"
                if query.get("resource") == ["https://" + authority + "/veyl-oauth/mcp"]:
                    for suffix in ("&ui_locales=fr", "&unexpected_parameter=1"):
                        status, _, raw = base(mcp_addr, authority, method, path + suffix, body, headers, cf)
                        self.assertEqual(status, 400, raw)
                    self.locale_positive_seen = True
        return base(mcp_addr, authority, method, path, body, headers, cf)

    def test_chatgpt_locale_roundtrip(self):
        self.locale_positive_seen = False
        super().test_shared_roundtrip()
        self.assertTrue(self.locale_positive_seen)

if __name__ == "__main__":
    unittest.main(argv=["chatgpt_oauth_locales.py", "ChatGPTLocale.test_chatgpt_locale_roundtrip"], verbosity=2)
