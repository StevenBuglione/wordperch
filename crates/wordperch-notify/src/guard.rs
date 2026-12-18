//! The one check for every address a device or a reader asks the server to post to: Web Push endpoints and webhooks.
//!
//! Kotlin resolves the name to check it (`PushDevices.checkEndpoint`, `WebhookTarget.checkAddress`) and Java's HTTP
//! client then resolves it again to connect, so a name that changes between the two (DNS rebinding) could reach an
//! address the check refused. Here the name is resolved once, every address is checked by the same rules, and the
//! request is pinned to exactly those addresses. The refusals and their codes are Kotlin's.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use reqwest::{Client, redirect};

/// Which addresses a destination may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// A push endpoint: public addresses only, or with the owner's `WORDPERCH_PUSH_ALLOW_PRIVATE` the home network
    /// too, but never this machine, link-local or multicast addresses.
    Push { allow_private: bool },
    /// A webhook: never this machine, link-local or multicast addresses; the home network only with
    /// `WORDPERCH_AUTOMATION_ALLOW_PRIVATE`.
    Webhook { allow_private: bool },
}

/// Java's view of an address: IPv4-mapped IPv6 addresses are IPv4 addresses (`InetAddress.getAllByName`).
fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 @ IpAddr::V4(_) => v4,
    }
}

fn loopback(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.octets()[0] == 127,
        IpAddr::V6(v6) => v6 == Ipv6Addr::LOCALHOST,
    }
}

fn any_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4 == Ipv4Addr::UNSPECIFIED,
        IpAddr::V6(v6) => v6 == Ipv6Addr::UNSPECIFIED,
    }
}

fn link_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.octets()[..2] == [169, 254],
        IpAddr::V6(v6) => v6.octets()[0] == 0xfe && v6.octets()[1] & 0xc0 == 0x80,
    }
}

fn site_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168)
        }
        IpAddr::V6(v6) => v6.octets()[0] == 0xfe && v6.octets()[1] & 0xc0 == 0xc0,
    }
}

fn multicast(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.octets()[0] & 0xf0 == 0xe0,
        IpAddr::V6(v6) => v6.octets()[0] == 0xff,
    }
}

/// `PushDevices.private`: this machine, the home network, Tailscale or reserved ranges.
pub fn private(ip: IpAddr) -> bool {
    let ip = canonical(ip);
    if loopback(ip) || any_local(ip) || link_local(ip) || site_local(ip) || multicast(ip) {
        return true;
    }
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            // Carrier-grade NAT, which Tailscale uses, and the benchmark and documentation ranges.
            (a == 100 && (64..=127).contains(&b)) || (a == 198 && (18..=19).contains(&b)) || a == 0 || a >= 240
        }
        IpAddr::V6(v6) => v6.octets()[0] & 0xfe == 0xfc,
    }
}

/// Whether `policy` lets the server post to `ip`.
pub fn allowed(policy: Policy, ip: IpAddr) -> bool {
    let ip = canonical(ip);
    match policy {
        Policy::Push { allow_private: false } => !private(ip),
        Policy::Push { allow_private: true } => !(loopback(ip) || any_local(ip) || link_local(ip) || multicast(ip)),
        Policy::Webhook { allow_private } => {
            if loopback(ip) || any_local(ip) || link_local(ip) || multicast(ip) {
                false
            } else {
                !private(ip) || allow_private
            }
        }
    }
}

/// A destination whose every address passed: the host as the URL names it and the addresses to connect to.
#[derive(Debug, Clone)]
pub struct Checked {
    host: String,
    addresses: Vec<SocketAddr>,
}

/// Resolves `host` once (an address literal, bracketed for IPv6, is taken as it is) and checks every address it
/// has, as `InetAddress.getAllByName` and the Kotlin check do; `None` when the name doesn't resolve or any address
/// is refused.
pub async fn check(host: &str, port: u16, policy: Policy) -> Option<Checked> {
    let bare = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
    let addresses: Vec<SocketAddr> = match bare.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => tokio::net::lookup_host((bare, port)).await.ok()?.collect(),
    };
    if addresses.is_empty() || !addresses.iter().all(|a| allowed(policy, a.ip())) {
        return None;
    }
    Some(Checked {
        host: bare.to_owned(),
        addresses,
    })
}

/// The TLS settings every outbound client shares: Mozilla's roots, with *ring*.
pub(crate) fn tls() -> rustls::ClientConfig {
    static TLS: OnceLock<rustls::ClientConfig> = OnceLock::new();
    TLS.get_or_init(|| {
        #[expect(
            deprecated,
            reason = "aws-lc-rs's OpenSSL licence isn't allowed, so ring, without post-quantum exchange"
        )]
        let provider = rustls::crypto::ring::default_provider();
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        rustls::ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .unwrap_or_else(|_| unreachable!("ring supports the default protocol versions"))
            .with_root_certificates(roots)
            .with_no_client_auth()
    })
    .clone()
}

/// A client with Kotlin's limits: `connect` to connect, `timeout` for the whole request, no redirects, no proxy.
pub fn client(connect: Duration, timeout: Duration) -> Option<Client> {
    builder(connect, timeout).build().ok()
}

fn builder(connect: Duration, timeout: Duration) -> reqwest::ClientBuilder {
    Client::builder()
        .tls_backend_preconfigured(tls())
        .redirect(redirect::Policy::none())
        .no_proxy()
        .connect_timeout(connect)
        .timeout(timeout)
}

/// [`client`], connecting only to the addresses `checked` found.
pub fn pinned(checked: &Checked, connect: Duration, timeout: Duration) -> Option<Client> {
    let mut builder = builder(connect, timeout);
    if checked.host.parse::<IpAddr>().is_err() {
        builder = builder.resolve_to_addrs(&checked.host, &checked.addresses);
    }
    builder.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn addresses_are_classed_as_java_and_kotlin_class_them() {
        for private_address in [
            "127.0.0.1",
            "0.0.0.0",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.127.255.255",
            "198.18.0.1",
            "198.19.255.255",
            "0.1.2.3",
            "240.0.0.1",
            "255.255.255.255",
            "224.0.0.1",
            "::1",
            "::",
            "fe80::1",
            "fec0::1",
            "fc00::1",
            "fd12::1",
            "ff02::1",
            "::ffff:10.0.0.1",
        ] {
            assert!(private(ip(private_address)), "{private_address}");
        }
        for public in [
            "8.8.8.8",
            "172.32.0.1",
            "100.128.0.1",
            "198.20.0.1",
            "2001:db8::1",
            "::ffff:8.8.8.8",
        ] {
            assert!(!private(ip(public)), "{public}");
        }
        let home = Policy::Push { allow_private: true };
        assert!(allowed(home, ip("192.168.1.10")) && allowed(home, ip("100.100.1.1")));
        assert!(!allowed(home, ip("127.0.0.1")) && !allowed(home, ip("169.254.1.1")) && !allowed(home, ip("::")));
        assert!(!allowed(Policy::Push { allow_private: false }, ip("192.168.1.10")));
        let hooks = Policy::Webhook { allow_private: false };
        assert!(allowed(hooks, ip("8.8.8.8")) && !allowed(hooks, ip("10.0.0.1")) && !allowed(hooks, ip("::1")));
        let home_hooks = Policy::Webhook { allow_private: true };
        assert!(allowed(home_hooks, ip("10.0.0.1")) && !allowed(home_hooks, ip("127.0.0.2")));
        assert!(!allowed(home_hooks, ip("ff02::1")) && !allowed(home_hooks, ip("::ffff:169.254.0.1")));
    }

    #[tokio::test]
    async fn a_name_is_resolved_once_and_every_address_checked() {
        let home = Policy::Push { allow_private: true };
        assert!(check("localhost", 443, home).await.is_none());
        assert!(check("[::1]", 443, home).await.is_none());
        let checked = check("192.168.1.10", 8080, home).await.unwrap();
        assert_eq!(checked.addresses, vec!["192.168.1.10:8080".parse().unwrap()]);
    }
}
