use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::Url;

/// What a stream URL is allowed to point at.
///
/// `allow_lan` relaxes exactly the private-LAN ranges (RFC 1918, IPv6 unique-local, `.local`
/// names). Loopback, link-local, cloud metadata, CGNAT, multicast, reserved and documentation
/// ranges stay blocked under every policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StreamPolicy {
    pub allow_lan: bool,
}

static ALLOW_LAN_STREAMS: AtomicBool = AtomicBool::new(false);

/// Process-wide "Allow local-network radio streams" switch (default off), set from `config.toml`.
pub fn set_allow_lan_streams(allow: bool) {
    ALLOW_LAN_STREAMS.store(allow, Ordering::Relaxed);
}

/// Policy currently selected by [`set_allow_lan_streams`].
#[must_use]
pub fn current_stream_policy() -> StreamPolicy {
    StreamPolicy {
        allow_lan: ALLOW_LAN_STREAMS.load(Ordering::Relaxed),
    }
}

/// Reject non-HTTP(S) schemes, localhost/internal hostnames, and private/loopback/link-local IPs.
///
/// Used as an SSRF guard for user-supplied radio stream URLs and station favicons (Task 27.2 / 27.5).
pub fn validate_public_http_url(raw: &str) -> Result<Url, String> {
    validate_stream_url_with(raw, StreamPolicy::default())
}

/// Like [`validate_public_http_url`] but honouring the process-wide LAN switch. Used for radio
/// stream URLs (import and playback); station artwork keeps the strict check.
pub fn validate_stream_url(raw: &str) -> Result<Url, String> {
    validate_stream_url_with(raw, current_stream_policy())
}

/// Static (no DNS) validation of a stream URL under an explicit `policy`.
pub fn validate_stream_url_with(raw: &str, policy: StreamPolicy) -> Result<Url, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL is empty".to_string());
    }
    let url = Url::parse(trimmed).map_err(|e| format!("Invalid URL: {e}"))?;
    match url.scheme() {
        "http" | "https" => {}
        other => return Err(format!("Unsupported URL scheme: {other}")),
    }
    let Some(host) = url.host_str() else {
        return Err("URL missing host".to_string());
    };
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    if lower.is_empty()
        || lower == "localhost"
        || lower.ends_with(".localhost")
        || (lower.ends_with(".local") && !policy.allow_lan)
        || lower.ends_with(".internal")
        || lower == "metadata.google.internal"
    {
        return Err(format!("Blocked local/internal host: {host}"));
    }
    let ip_candidate = lower.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = ip_candidate.parse::<IpAddr>()
        && is_blocked_ip(ip, policy)
    {
        return Err(format!("Blocked non-public IP address: {ip}"));
    }
    Ok(url)
}

/// Whether `ip` is off limits under `policy`.
#[must_use]
pub fn is_blocked_ip(ip: IpAddr, policy: StreamPolicy) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_v4(v4, policy),
        IpAddr::V6(v6) => is_blocked_v6(v6, policy),
    }
}

/// Resolve the stream host and reject the URL when **any** resolved address is blocked.
///
/// IP-literal hosts need no lookup (the static check already judged them). This narrows, but does
/// not close, the DNS-rebinding window: mpv resolves the name again when it connects, follows HTTP
/// redirects, and may fetch playlist segments from other hosts, none of which are vetted here.
pub async fn check_resolved_host(url: &Url, policy: StreamPolicy) -> Result<(), String> {
    let Some(host) = url.host_str() else {
        return Err("URL missing host".to_string());
    };
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if bare.parse::<IpAddr>().is_ok() {
        return Ok(());
    }
    let port = url.port_or_known_default().unwrap_or(80);
    let lookup = tokio::net::lookup_host((bare.to_string(), port));
    let addrs = tokio::time::timeout(Duration::from_secs(5), lookup)
        .await
        .map_err(|_| format!("Host lookup timed out: {host}"))?
        .map_err(|e| format!("Host lookup failed for {host}: {e}"))?;
    judge_addresses(host, addrs.map(|a| a.ip()), policy)
}

/// Pure verdict over everything a hostname resolved to: one blocked address rejects the host.
fn judge_addresses(
    host: &str,
    addrs: impl Iterator<Item = IpAddr>,
    policy: StreamPolicy,
) -> Result<(), String> {
    let mut any = false;
    for ip in addrs {
        any = true;
        if is_blocked_ip(ip, policy) {
            return Err(format!(
                "Blocked: {host} resolves to non-public address {ip}"
            ));
        }
    }
    if any {
        Ok(())
    } else {
        Err(format!("Host did not resolve: {host}"))
    }
}

const fn is_blocked_v4(ip: Ipv4Addr, policy: StreamPolicy) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || (ip.is_private() && !policy.allow_lan)
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        // Shared CGNAT 100.64.0.0/10
        || (o[0] == 100 && (o[1] & 0b1100_0000) == 64)
        // "This network" 0.0.0.0/8 and reserved 240.0.0.0/4
        || o[0] == 0
        || o[0] >= 240
        // IETF protocol assignments 192.0.0.0/24
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)
        // Benchmarking 198.18.0.0/15
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
        // Documentation (TEST-NET-1/2/3)
        || (o[0] == 192 && o[1] == 0 && o[2] == 2)
        || (o[0] == 198 && o[1] == 51 && o[2] == 100)
        || (o[0] == 203 && o[1] == 0 && o[2] == 113)
}

fn is_blocked_v6(ip: Ipv6Addr, policy: StreamPolicy) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_blocked_v4(mapped, policy);
    }
    let seg = ip.segments();
    let seg0 = seg[0];
    // NAT64 64:ff9b::/96 and 6to4 2002::/16 embed an IPv4 address that decides reachability.
    if seg0 == 0x0064 && seg[1] == 0xff9b && seg[2..6].iter().all(|s| *s == 0) {
        return is_blocked_v4(embedded_v4(seg[6], seg[7]), policy);
    }
    if seg0 == 0x2002 {
        return is_blocked_v4(embedded_v4(seg[1], seg[2]), policy);
    }
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // Unique local fc00::/7
        || ((seg0 & 0xfe00) == 0xfc00 && !policy.allow_lan)
        // Link-local fe80::/10
        || (seg0 & 0xffc0) == 0xfe80
        // Documentation 2001:db8::/32
        || (seg0 == 0x2001 && seg[1] == 0x0db8)
}

const fn embedded_v4(hi: u16, lo: u16) -> Ipv4Addr {
    Ipv4Addr::new((hi >> 8) as u8, hi as u8, (lo >> 8) as u8, lo as u8)
}

#[cfg(test)]
mod tests {
    use super::validate_public_http_url;

    #[test]
    fn reserved_and_embedded_ranges_are_blocked() {
        for host in [
            "0.0.0.0",
            "0.1.2.3",
            "192.0.0.8",
            "192.0.2.10",
            "198.51.100.7",
            "203.0.113.9",
            "240.0.0.1",
            "255.255.255.254",
            "[64:ff9b::7f00:1]",
            "[64:ff9b::a9fe:a9fe]",
            "[2002:7f00:1::1]",
            "[2002:a9fe:a9fe::1]",
            "[2001:db8::1]",
            "[::ffff:169.254.169.254]",
        ] {
            assert!(
                validate_public_http_url(&format!("http://{host}/stream")).is_err(),
                "{host} must be blocked"
            );
        }
    }

    #[test]
    fn ordinary_public_addresses_stay_allowed() {
        for host in [
            "8.8.8.8",
            "1.1.1.1",
            "93.184.216.34",
            "[2606:4700:4700::1111]",
            "[64:ff9b::808:808]",
            "[2002:808:808::1]",
            "radio.example.org",
        ] {
            assert!(
                validate_public_http_url(&format!("https://{host}/live")).is_ok(),
                "{host} must stay allowed"
            );
        }
    }

    use super::{StreamPolicy, check_resolved_host, is_blocked_ip, judge_addresses};
    use std::net::IpAddr;

    const LAN: StreamPolicy = StreamPolicy { allow_lan: true };

    fn ip(s: &str) -> IpAddr {
        s.parse().expect("ip")
    }

    #[test]
    fn lan_policy_relaxes_only_private_lan_ranges() {
        for lan in ["10.1.2.3", "172.16.0.9", "192.168.1.20", "fd12:3456::1"] {
            assert!(
                is_blocked_ip(ip(lan), StreamPolicy::default()),
                "{lan} default"
            );
            assert!(!is_blocked_ip(ip(lan), LAN), "{lan} with LAN allowed");
        }
        for never in [
            "127.0.0.1",
            "::1",
            "169.254.169.254",
            "fe80::1",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "240.0.0.1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::a9fe:a9fe",
        ] {
            assert!(
                is_blocked_ip(ip(never), LAN),
                "{never} must stay blocked under LAN policy"
            );
        }
        // Mapped private addresses follow the LAN switch like their IPv4 form.
        assert!(!is_blocked_ip(ip("::ffff:192.168.1.5"), LAN));
    }

    #[test]
    fn local_names_need_the_lan_switch_but_loopback_names_never_pass() {
        use super::validate_stream_url_with;
        assert!(
            validate_stream_url_with("http://nas.local:8000/radio", StreamPolicy::default())
                .is_err()
        );
        assert!(validate_stream_url_with("http://nas.local:8000/radio", LAN).is_ok());
        assert!(validate_stream_url_with("http://192.168.1.20:8000/radio", LAN).is_ok());
        for bad in [
            "http://localhost/x",
            "http://127.0.0.1/x",
            "http://metadata.google.internal/x",
            "http://169.254.169.254/x",
            "http://home.internal/x",
        ] {
            assert!(validate_stream_url_with(bad, LAN).is_err(), "{bad}");
        }
    }

    #[test]
    fn one_blocked_address_rejects_a_host_that_also_resolves_publicly() {
        let mixed = [ip("93.184.216.34"), ip("10.0.0.7")];
        assert!(
            judge_addresses("evil.example", mixed.into_iter(), StreamPolicy::default()).is_err()
        );
        assert!(judge_addresses("evil.example", mixed.into_iter(), LAN).is_ok());
        let meta = [ip("93.184.216.34"), ip("169.254.169.254")];
        assert!(judge_addresses("evil.example", meta.into_iter(), LAN).is_err());
        assert!(judge_addresses("empty.example", std::iter::empty(), LAN).is_err());
        assert!(
            judge_addresses(
                "ok.example",
                [ip("8.8.8.8")].into_iter(),
                StreamPolicy::default()
            )
            .is_ok()
        );
    }

    #[tokio::test]
    async fn localhost_resolves_to_loopback_and_is_rejected_at_lookup_time() {
        let url = reqwest::Url::parse("http://localhost:8000/x").expect("url");
        assert!(check_resolved_host(&url, LAN).await.is_err());
        let literal = reqwest::Url::parse("http://8.8.8.8/x").expect("url");
        assert!(
            check_resolved_host(&literal, StreamPolicy::default())
                .await
                .is_ok()
        );
    }
}
