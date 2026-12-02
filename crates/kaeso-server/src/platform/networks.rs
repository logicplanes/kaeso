use std::net::IpAddr;

use ipnet::{IpNet, Ipv4Net};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::platform::error::{ApiError, ApiResult};

pub const MAX_NETWORKS: usize = 50;
pub const FIELD: &str = "allowed_networks";

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "The networks API keys may be used from.")]
pub struct AllowedNetworks {
    #[doc = "At most 50 IPv4 or IPv6 networks in CIDR notation; a single address counts\n\
        as its own network. An empty list allows every address."]
    #[schema(example = json!(["203.0.113.0/24", "2001:db8::/32"]), max_items = 50)]
    pub allowed_networks: Vec<String>,
}

// An IPv4-mapped network is stored as the IPv4 network it means, since callers' addresses are
// compared in canonical form and would never match the mapped one.
fn canonical(net: IpNet) -> Option<IpNet> {
    let net = net.trunc();
    let IpNet::V6(v6) = net else {
        return Some(net);
    };
    let Some(v4) = v6.addr().to_ipv4_mapped() else {
        return Some(net);
    };
    let prefix = v6.prefix_len().checked_sub(96)?;
    Ipv4Net::new(v4, prefix).ok().map(IpNet::V4)
}

pub fn parse(entries: &[String]) -> ApiResult<Vec<IpNet>> {
    if entries.len() > MAX_NETWORKS {
        return Err(ApiError::invalid(
            FIELD,
            "`allowed_networks` takes at most 50 networks.",
        ));
    }
    let mut nets: Vec<IpNet> = Vec::with_capacity(entries.len());
    for entry in entries {
        let entry = entry.trim();
        let net = entry
            .parse::<IpNet>()
            .ok()
            .or_else(|| entry.parse::<IpAddr>().ok().map(IpNet::from))
            .and_then(canonical)
            .ok_or_else(|| {
                ApiError::invalid(
                    FIELD,
                    "Every entry of `allowed_networks` must be an IPv4 or IPv6 network such as `203.0.113.0/24`.",
                )
            })?;
        if !nets.contains(&net) {
            nets.push(net);
        }
    }
    Ok(nets)
}

pub fn shown(nets: &[IpNet]) -> Vec<String> {
    nets.iter().map(ToString::to_string).collect()
}

pub fn within(inner: &[IpNet], outer: &[IpNet]) -> bool {
    outer.is_empty()
        || (!inner.is_empty() && inner.iter().all(|n| outer.iter().any(|o| o.contains(n))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(entries: &[&str]) -> ApiResult<Vec<String>> {
        let entries: Vec<String> = entries.iter().map(|e| (*e).to_owned()).collect();
        parse(&entries).map(|n| shown(&n))
    }

    #[test]
    fn networks_are_stored_in_canonical_form() {
        assert_eq!(
            list(&[
                " 203.0.113.9/24",
                "198.51.100.7",
                "2001:DB8::1/32",
                "2001:db8::5",
                "::ffff:192.0.2.0/120",
                "203.0.113.0/24",
            ])
            .unwrap(),
            [
                "203.0.113.0/24",
                "198.51.100.7/32",
                "2001:db8::/32",
                "2001:db8::5/128",
                "192.0.2.0/24",
            ]
        );
        assert!(list(&[]).unwrap().is_empty());
    }

    #[test]
    fn bad_entries_and_long_lists_are_refused() {
        for bad in [
            "",
            "office",
            "203.0.113.0/33",
            "2001:db8::/129",
            "::ffff:0.0.0.0/64",
        ] {
            assert!(list(&[bad]).is_err(), "{bad}");
        }
        let many: Vec<String> = (0..=50).map(|i| format!("10.0.{i}.0/24")).collect();
        assert!(parse(&many).is_err());
        assert_eq!(parse(&many[..50]).unwrap().len(), 50);
    }

    #[test]
    fn a_list_is_within_another_when_every_network_is() {
        let nets = |l: &[&str]| -> Vec<IpNet> { l.iter().map(|n| n.parse().unwrap()).collect() };
        let outer = nets(&["10.0.0.0/8", "2001:db8::/32"]);
        assert!(within(&nets(&["10.1.0.0/16", "2001:db8:1::/48"]), &outer));
        assert!(!within(&nets(&["10.1.0.0/16", "192.0.2.0/24"]), &outer));
        assert!(!within(&[], &outer));
        assert!(within(&[], &[]));
        assert!(within(&outer, &[]));
    }
}
