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
        as its own network. An empty list removes this list; the lists above it still apply."]
    #[schema(example = json!(["203.0.113.0/24", "2001:db8::/32"]), max_items = 50)]
    pub allowed_networks: Vec<String>,
}

// Callers' addresses are compared in canonical form, so an IPv4-mapped network is stored as the
// IPv4 network it means. One shorter than /96 reaches beyond the mapped range and means no IPv4
// network, so it is refused rather than kept as an IPv6 range no IPv4 caller would ever match.
fn canonical(net: IpNet) -> Option<IpNet> {
    let IpNet::V6(v6) = net else {
        return Some(net.trunc());
    };
    let Some(v4) = v6.addr().to_ipv4_mapped() else {
        return Some(net.trunc());
    };
    let prefix = v6.prefix_len().checked_sub(96)?;
    Ipv4Net::new(v4, prefix).ok().map(|n| IpNet::V4(n.trunc()))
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
                    "Every entry of `allowed_networks` must be a network such as `203.0.113.0/24`.",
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

// A list allows the union of its networks, so a network two neighbours cover together is inside
// it even when neither covers it alone.
fn outside<'a>(inner: &'a [IpNet], outer: &[IpNet]) -> Option<&'a IpNet> {
    if outer.is_empty() {
        return None;
    }
    let outer = IpNet::aggregate(&outer.to_vec());
    inner
        .iter()
        .find(|n| !outer.iter().any(|o| o.contains(*n)))
}

// Whether `inner` reaches no further than `outer` when both restrict a key: an empty `inner`
// would lift the restriction, so it is inside only an empty `outer`.
pub fn within(inner: &[IpNet], outer: &[IpNet]) -> bool {
    outer.is_empty() || (!inner.is_empty() && outside(inner, outer).is_none())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parent {
    Org,
    Project,
}

// A lower list narrows the lists above it and never widens them; a network outside them would
// never let a caller in, so it is refused when the list is set.
pub fn inside(nets: &[IpNet], parents: &[(Parent, &[IpNet])]) -> ApiResult<()> {
    for (parent, outer) in parents {
        if let Some(net) = outside(nets, outer) {
            let message = match parent {
                Parent::Org => format!("`{net}` is outside the organization's allowed networks."),
                Parent::Project => format!("`{net}` is outside the project's allowed networks."),
            };
            return Err(ApiError::invalid(FIELD, message));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(entries: &[&str]) -> ApiResult<Vec<String>> {
        let entries: Vec<String> = entries.iter().map(|e| (*e).to_owned()).collect();
        parse(&entries).map(|n| shown(&n))
    }

    fn nets(l: &[&str]) -> Vec<IpNet> {
        l.iter().map(|n| n.parse().unwrap()).collect()
    }

    fn message(r: ApiResult<()>) -> String {
        match r {
            Err(ApiError::InvalidRequest { message, param }) => {
                assert_eq!(param.as_deref(), Some(FIELD));
                message
            }
            other => panic!("{other:?}"),
        }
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
                "::ffff:198.51.100.9",
                "::ffff:203.0.113.77/120",
                "203.0.113.0/24",
                "::/0",
            ])
            .unwrap(),
            [
                "203.0.113.0/24",
                "198.51.100.7/32",
                "2001:db8::/32",
                "2001:db8::5/128",
                "192.0.2.0/24",
                "198.51.100.9/32",
                "::/0",
            ]
        );
        assert_eq!(list(&["::ffff:0.0.0.0/96"]).unwrap(), ["0.0.0.0/0"]);
        assert!(list(&[]).unwrap().is_empty());
    }

    #[test]
    fn bad_entries_and_long_lists_are_refused() {
        for bad in [
            "",
            "office",
            "203.0.113.0/33",
            "2001:db8::/129",
            "203.0.113.0/-1",
            "[2001:db8::1]",
            "203.0.113.7:443",
            "::ffff:0.0.0.0/64",
            "::ffff:192.0.2.0/95",
            "::ffff:192.0.2.0/129",
        ] {
            assert!(list(&[bad]).is_err(), "{bad}");
        }
        let many: Vec<String> = (0..=50).map(|i| format!("10.0.{i}.0/24")).collect();
        assert!(parse(&many).is_err());
        assert_eq!(parse(&many[..50]).unwrap().len(), 50);
    }

    #[test]
    fn a_list_is_within_another_when_every_network_is() {
        let outer = nets(&["10.0.0.0/8", "2001:db8::/32"]);
        assert!(within(&nets(&["10.1.0.0/16", "2001:db8:1::/48"]), &outer));
        assert!(!within(&nets(&["10.1.0.0/16", "192.0.2.0/24"]), &outer));
        assert!(!within(&[], &outer));
        assert!(within(&[], &[]));
        assert!(within(&outer, &[]));
        assert!(!within(&nets(&["0.0.0.0/0"]), &outer));
    }

    #[test]
    fn neighbours_cover_a_network_together() {
        let halves = nets(&["203.0.113.0/25", "203.0.113.128/25"]);
        assert!(within(&nets(&["203.0.113.0/24"]), &halves));
        assert!(within(&nets(&["203.0.113.64/26"]), &halves));
        let gap = nets(&["203.0.113.0/26", "203.0.113.128/25"]);
        assert!(!within(&nets(&["203.0.113.0/24"]), &gap));
        let quarters = nets(&[
            "2001:db8::/34",
            "2001:db8:4000::/34",
            "2001:db8:8000::/33",
        ]);
        assert!(within(&nets(&["2001:db8::/32"]), &quarters));
        assert!(!within(&nets(&["2001:db8::/31"]), &quarters));
    }

    #[test]
    fn a_lower_list_must_lie_inside_the_lists_above() {
        let org = nets(&["203.0.113.0/24", "2001:db8::/32"]);
        let project = nets(&["203.0.113.0/28"]);
        let parents = [(Parent::Org, &org[..]), (Parent::Project, &project[..])];
        assert!(inside(&nets(&["203.0.113.7/32"]), &parents).is_ok());
        assert!(inside(&[], &parents).is_ok());
        assert!(inside(&nets(&["198.51.100.0/24"]), &[(Parent::Org, &[][..])]).is_ok());
        assert_eq!(
            message(inside(&nets(&["198.51.100.0/24"]), &parents)),
            "`198.51.100.0/24` is outside the organization's allowed networks."
        );
        assert_eq!(
            message(inside(&nets(&["203.0.113.64/26"]), &parents)),
            "`203.0.113.64/26` is outside the project's allowed networks."
        );
        assert_eq!(
            message(inside(&nets(&["2001:db8::/32"]), &parents)),
            "`2001:db8::/32` is outside the project's allowed networks."
        );
    }
}
