//! Conservative address classes for explicitly reviewed HTTPS imports.
//! The transport never resolves DNS or follows HTTP redirects.
use serde_json::Value;
use std::net::IpAddr;

pub(super) fn classify(ip: IpAddr) -> Option<&'static str> {
    // Do not accept alternate mapped/compatible spellings in approvals.
    if ip != ip.to_canonical() {
        return None;
    }
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, d] = ip.octets();
            if (a, b, c, d) == (100, 100, 100, 200) {
                return None;
            }
            if ip.is_private() || ip.is_loopback() || (a == 100 && (64..=127).contains(&b)) {
                return Some("private");
            }
            if a == 0
                || a >= 224
                || (a == 169 && b == 254)
                || (a == 192 && b == 0)
                || (a == 192 && b == 88 && c == 99)
                || (a == 198 && matches!(b, 18 | 19))
                || (a == 198 && b == 51 && c == 100)
                || (a == 203 && b == 0 && c == 113)
            {
                return None;
            }
            Some("public")
        }
        IpAddr::V6(ip) => {
            let s = ip.segments();
            if ip.is_loopback() {
                return Some("private");
            }
            if s[0] & 0xfe00 == 0xfc00 {
                return (ip
                    != "fd00:ec2::254"
                        .parse::<std::net::Ipv6Addr>()
                        .expect("constant"))
                .then_some("private");
            }
            // Global unicast only; exclude special transition and documentation space.
            if s[0] & 0xe000 != 0x2000
                || s[0] == 0x2002
                || s[0] == 0x3fff
                || (s[0] == 0x2001 && (s[1] <= 0x01ff || s[1] == 0x0db8))
            {
                return None;
            }
            Some("public")
        }
    }
}

pub(super) fn valid(
    url: &str,
    ip: &str,
    trust: &str,
    private_ca: bool,
    oauth: Option<&Value>,
) -> bool {
    if url.len() > 600 || (private_ca && trust != "private") {
        return false;
    }
    let Ok((uri, route)) = super::http::endpoint(url, Some(ip)) else {
        return false;
    };
    if uri.scheme_str() != Some("https") || classify(route.ip()) != Some(trust) {
        return false;
    }
    let Some(host) = uri.host() else {
        return false;
    };
    if host
        .trim_matches(['[', ']'])
        .parse::<IpAddr>()
        .is_ok_and(|literal| literal != route.ip())
    {
        return false;
    }
    let Some(raw) = oauth else {
        return true;
    };
    if super::oauth::Config::parse(raw).is_err() {
        return false;
    }
    // Restrict this initial reviewed OAuth profile to one HTTPS authority
    // and one pinned route. The interactive authorization URL is presented
    // to the operator; external browser DNS is not controlled by Veyl.
    for key in ["issuer", "authorization_endpoint", "token_endpoint"] {
        let Some(s) = raw[key].as_str() else {
            return false;
        };
        let Ok((endpoint, endpoint_route)) = super::http::endpoint(s, Some(ip)) else {
            return false;
        };
        if endpoint.scheme_str() != Some("https")
            || endpoint.authority() != uri.authority()
            || endpoint_route != route
        {
            return false;
        }
    }
    raw["token_connect_ip"].as_str() == Some(ip)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reviewed_addresses_fail_closed() {
        for ip in [
            "0.0.0.0",
            "169.254.169.254",
            "100.100.100.200",
            "192.0.2.1",
            "198.18.0.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "::ffff:8.8.8.8",
            "fe80::1",
            "fd00:ec2::254",
            "2001:db8::1",
            "2002::1",
            "::",
        ] {
            for trust in ["public", "private"] {
                assert!(
                    !valid("https://example.org/mcp", ip, trust, false, None),
                    "{ip} {trust}"
                );
            }
        }
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.1.2",
            "192.168.0.1",
            "100.64.1.1",
            "fd00::1",
            "::1",
        ] {
            assert!(
                valid("https://example.org/mcp", ip, "private", true, None),
                "{ip}"
            );
            assert!(
                !valid("https://example.org/mcp", ip, "public", false, None),
                "{ip}"
            );
        }
        assert!(valid(
            "https://example.org/mcp",
            "8.8.8.8",
            "public",
            false,
            None
        ));
        assert!(!valid(
            "https://example.org/mcp",
            "8.8.8.8",
            "public",
            true,
            None
        ));
    }
}
