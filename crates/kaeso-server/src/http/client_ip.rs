use std::net::{IpAddr, SocketAddr};

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;
use ipnet::IpNet;

use crate::state::{AppState, CoreState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientIp(pub Option<IpAddr>);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip());
        Ok(ClientIp(of(state, peer, &parts.headers)))
    }
}

/// The caller's address: the peer's, or what the trusted proxies say in `X-Forwarded-For`.
pub fn of(state: &CoreState, peer: Option<IpAddr>, headers: &HeaderMap) -> Option<IpAddr> {
    let forwarded = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect::<Vec<_>>()
        .join(",");
    let seen = walk(peer, &forwarded, &state.config.trusted_proxies)?;
    if seen.passes_on {
        state.note_proxy(seen.client);
    }
    Some(seen.client)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    client: IpAddr,
    /// Whether the client says in turn whom it asks for, as a proxy that isn't trusted does.
    passes_on: bool,
}

// A dual-stack listener reports an IPv4 peer as ::ffff:a.b.c.d, which no IPv4 network of the
// trusted proxies contains and which would count apart from the same client's other requests.
fn walk(peer: Option<IpAddr>, forwarded: &str, trusted: &[IpNet]) -> Option<Seen> {
    let is_trusted = |ip: &IpAddr| trusted.iter().any(|n| n.contains(ip));
    let mut hops = forwarded
        .rsplit(',')
        .map(str::trim)
        .filter(|h| !h.is_empty());
    let mut client = peer?.to_canonical();
    while is_trusted(&client) {
        let Some(Ok(ip)) = hops.next().map(str::parse::<IpAddr>) else {
            return Some(Seen {
                client,
                passes_on: false,
            });
        };
        client = ip.to_canonical();
    }
    Some(Seen {
        client,
        passes_on: hops.next().is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(peer: Option<IpAddr>, forwarded: &str, trusted: &[IpNet]) -> Option<IpAddr> {
        walk(peer, forwarded, trusted).map(|seen| seen.client)
    }

    fn nets() -> Vec<IpNet> {
        vec![
            "10.0.0.0/8".parse().unwrap(),
            "127.0.0.1/32".parse().unwrap(),
        ]
    }

    fn ip(s: &str) -> Option<IpAddr> {
        Some(s.parse().unwrap())
    }

    #[test]
    fn untrusted_peers_cannot_choose_their_address() {
        assert_eq!(
            resolve(ip("203.0.113.9"), "1.2.3.4", &nets()),
            ip("203.0.113.9")
        );
    }

    #[test]
    fn trusted_proxies_are_skipped_from_the_right() {
        assert_eq!(
            resolve(ip("10.0.0.2"), "198.51.100.7", &nets()),
            ip("198.51.100.7")
        );
        assert_eq!(
            resolve(ip("10.0.0.2"), "6.6.6.6, 198.51.100.7, 10.0.0.3", &nets()),
            ip("198.51.100.7")
        );
        assert_eq!(resolve(ip("10.0.0.2"), "", &nets()), ip("10.0.0.2"));
        assert_eq!(
            resolve(ip("10.0.0.2"), "x, 10.0.0.9", &nets()),
            ip("10.0.0.9")
        );
        assert_eq!(resolve(None, "1.2.3.4", &nets()), None);
    }

    #[test]
    fn a_client_that_names_another_one_passes_requests_on() {
        let passes_on = |peer: &str, forwarded: &str| {
            walk(ip(peer), forwarded, &nets()).is_some_and(|seen| seen.passes_on)
        };
        assert!(passes_on("172.18.0.5", "198.51.100.7"), "the peer itself");
        assert!(
            passes_on("10.0.0.2", "198.51.100.7, 192.168.1.10"),
            "a proxy behind a trusted one"
        );
        assert!(!passes_on("172.18.0.5", ""));
        assert!(!passes_on("172.18.0.5", " , "));
        assert!(!passes_on("10.0.0.2", "198.51.100.7"));
        assert!(!passes_on("10.0.0.2", "198.51.100.7, 10.0.0.3"));
        assert!(!passes_on("10.0.0.2", ""));
        assert!(!passes_on("10.0.0.2", "198.51.100.7, unknown"));
    }

    #[test]
    fn ipv4_mapped_addresses_are_the_ipv4_address() {
        assert_eq!(
            resolve(ip("::ffff:10.0.0.2"), "::ffff:198.51.100.7", &nets()),
            ip("198.51.100.7"),
            "a trusted proxy on a dual-stack socket is still trusted"
        );
        assert_eq!(
            resolve(ip("::ffff:203.0.113.9"), "1.2.3.4", &nets()),
            ip("203.0.113.9")
        );
        assert_eq!(
            resolve(
                ip("10.0.0.2"),
                "::ffff:10.0.0.3, ::ffff:198.51.100.7, 10.0.0.4",
                &nets()
            ),
            ip("198.51.100.7")
        );
        assert_eq!(resolve(ip("2001:db8::1"), "", &nets()), ip("2001:db8::1"));
    }

    use proptest::prelude::*;

    fn hop() -> impl Strategy<Value = String> {
        prop_oneof![
            any::<u32>().prop_map(|v| std::net::Ipv4Addr::from(v).to_string()),
            any::<u128>().prop_map(|v| std::net::Ipv6Addr::from(v).to_string()),
            (0u32..256).prop_map(|v| format!("10.0.0.{v}")),
            Just("127.0.0.1".to_owned()),
            Just("::ffff:10.0.0.1".to_owned()),
            Just("unknown".to_owned()),
            Just("[2001:db8::1]:443".to_owned()),
            Just(String::new()),
        ]
    }

    proptest! {
        #[test]
        fn what_a_caller_writes_before_an_untrusted_hop_never_matters(
            sent in prop::collection::vec(hop(), 0..6),
            appended in prop::collection::vec(hop(), 0..4),
            client in any::<u32>().prop_map(|v| std::net::Ipv4Addr::from(v).to_string()),
        ) {
            let peer = ip("10.0.0.1");
            let honest = [vec![client.clone()], appended.clone()].concat().join(",");
            let forged = [sent, vec![client], appended].concat().join(",");
            let untrusted_first = honest
                .rsplit(',')
                .map(str::trim)
                .filter(|h| !h.is_empty())
                .map(|h| h.parse::<IpAddr>().map(|ip| ip.to_canonical()))
                .find(|h| !h.as_ref().is_ok_and(|ip| nets().iter().any(|n| n.contains(ip))));
            if untrusted_first.is_some() {
                prop_assert_eq!(
                    resolve(peer, &forged, &nets()),
                    resolve(peer, &honest, &nets()),
                    "{} vs {}",
                    forged,
                    honest
                );
            }
        }

        #[test]
        fn a_peer_outside_the_trusted_proxies_is_the_address(
            peer in any::<u32>().prop_map(std::net::Ipv4Addr::from),
            mapped in any::<bool>(),
            forwarded in prop::collection::vec(hop(), 0..6),
        ) {
            let v4 = IpAddr::V4(peer);
            prop_assume!(!nets().iter().any(|n| n.contains(&v4)));
            let seen = if mapped { IpAddr::V6(peer.to_ipv6_mapped()) } else { v4 };
            prop_assert_eq!(resolve(Some(seen), &forwarded.join(","), &nets()), Some(v4));
        }

        #[test]
        fn a_trusted_proxy_written_as_ipv6_is_still_trusted(
            client in any::<u32>().prop_map(std::net::Ipv4Addr::from),
            last in 0u8..=255,
        ) {
            let client = IpAddr::V4(client);
            prop_assume!(!nets().iter().any(|n| n.contains(&client)));
            let proxy = IpAddr::V6(std::net::Ipv4Addr::new(10, 0, 0, last).to_ipv6_mapped());
            prop_assert_eq!(resolve(Some(proxy), &client.to_string(), &nets()), Some(client));
        }
    }
}
