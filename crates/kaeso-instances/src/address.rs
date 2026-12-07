use std::net::IpAddr;

use url::{Host, Url};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddressProblem {
    #[error("the address is empty")]
    Empty,
    #[error("the address is not a web address")]
    Invalid,
    #[error("an address on the internet needs https")]
    Insecure,
}

fn has_scheme(text: &str) -> bool {
    let Some((scheme, _)) = text.split_once("://") else {
        return false;
    };
    let mut letters = scheme.chars();
    letters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && letters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

// https unless the host is on this machine or the local network, where an install often answers
// over plain http. The result is the origin alone: no sign-in, path, query or fragment.
pub fn normalize(raw: &str) -> Result<Url, AddressProblem> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(AddressProblem::Empty);
    }
    let written = has_scheme(text);
    if written
        && !["http://", "https://"].iter().any(|scheme| {
            text.get(..scheme.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
        })
    {
        return Err(AddressProblem::Invalid);
    }
    let parse = |text: &str| Url::parse(text).map_err(|_| AddressProblem::Invalid);
    let mut url = parse(&if written {
        text.to_owned()
    } else {
        format!("https://{text}")
    })?;
    let local = url.host().is_some_and(|host| is_local(&host));
    if !written && local {
        url = parse(&format!("http://{text}"))?;
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(AddressProblem::Invalid);
    }
    if url.scheme() != "https" && !local {
        return Err(AddressProblem::Insecure);
    }
    if url.port() == Some(0) {
        return Err(AddressProblem::Invalid);
    }
    url.set_username("").map_err(|()| AddressProblem::Invalid)?;
    url.set_password(None)
        .map_err(|()| AddressProblem::Invalid)?;
    url.set_path("");
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}

pub fn same_origin(a: &Url, b: &Url) -> bool {
    a.host_str().is_some() && a.origin() == b.origin()
}

pub fn origin(url: &Url) -> String {
    url.origin().ascii_serialization()
}

pub fn label(url: &Url) -> String {
    let Some(host) = url.host_str() else {
        return origin(url);
    };
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

// Two-part public suffixes under which the organization's name is the third label from the end.
const SHORT_SUFFIXES: [&str; 22] = [
    "co.uk", "org.uk", "ac.uk", "gov.uk", "com.au", "net.au", "org.au", "co.nz", "co.jp", "ne.jp",
    "or.jp", "com.br", "com.cn", "net.cn", "org.cn", "com.tw", "com.hk", "co.in", "co.kr", "co.za",
    "com.mx", "com.tr",
];

// A readable name for a new instance: the organization's part of the host, as the desktop apps
// suggest it.
pub fn suggested_name(url: &Url) -> String {
    let Some(Host::Domain(host)) = url.host() else {
        return label(url);
    };
    if host == "localhost" || host.ends_with(".localhost") {
        return label(url);
    }
    let mut labels: Vec<&str> = host.split('.').filter(|l| !l.is_empty()).collect();
    if labels.first() == Some(&"www") {
        labels.remove(0);
    }
    let second_level = labels.len() >= 3
        && labels
            .get(labels.len() - 2..)
            .is_some_and(|pair| SHORT_SUFFIXES.contains(&pair.join(".").as_str()));
    let back = if labels.len() == 1 {
        1
    } else if second_level {
        3
    } else {
        2
    };
    let Some(name) = labels.len().checked_sub(back).and_then(|i| labels.get(i)) else {
        return label(url);
    };
    name.split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn is_local(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => {
            let name = name.to_ascii_lowercase();
            name == "localhost"
                || name.ends_with(".localhost")
                || name.ends_with(".local")
                || name.ends_with(".internal")
                || !name.contains('.')
        }
        Host::Ipv4(ip) => {
            let [a, b, ..] = ip.octets();
            matches!(
                (a, b),
                (10 | 127, _) | (192, 168) | (169, 254) | (172, 16..=31) | (100, 64..=127)
            )
        }
        Host::Ipv6(ip) => {
            let first = ip.segments().first().copied().unwrap_or_default();
            IpAddr::V6(*ip).is_loopback() || first & 0xffc0 == 0xfe80 || first & 0xfe00 == 0xfc00
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn read(raw: &str) -> String {
        origin(&normalize(raw).unwrap())
    }

    #[test]
    fn an_address_becomes_its_origin_with_https_unless_it_is_local() {
        assert_eq!(read("kaeso.example.com"), "https://kaeso.example.com");
        assert_eq!(
            read("  Kaeso.Example.com/orgs?x=1#y "),
            "https://kaeso.example.com"
        );
        assert_eq!(
            read("https://user:pw@kaeso.example.com:443/"),
            "https://kaeso.example.com"
        );
        assert_eq!(
            read("https://kaeso.example.com:8443"),
            "https://kaeso.example.com:8443"
        );
        assert_eq!(read("localhost:8080"), "http://localhost:8080");
        assert_eq!(read("http://localhost:80"), "http://localhost");
        assert_eq!(read("https://localhost:8080"), "https://localhost:8080");
        assert_eq!(read("192.168.1.20:8080"), "http://192.168.1.20:8080");
        assert_eq!(read("kaeso.internal"), "http://kaeso.internal");
        assert_eq!(read("gateway"), "http://gateway");
        assert_eq!(read("[::1]:8080"), "http://[::1]:8080");
        assert_eq!(read("[fd12::1]"), "http://[fd12::1]");
        assert_eq!(read("100.64.0.9"), "http://100.64.0.9");
    }

    #[test]
    fn a_new_instance_is_named_after_the_organization_in_its_host() {
        let name = |raw: &str| suggested_name(&normalize(raw).unwrap());
        assert_eq!(name("kaeso.example.com"), "Example");
        assert_eq!(name("www.acme-labs.co.uk"), "Acme Labs");
        assert_eq!(name("ai.acme.com.au"), "Acme");
        assert_eq!(name("gateway"), "Gateway");
        assert_eq!(name("localhost:8080"), "localhost:8080");
        assert_eq!(name("10.0.0.5:8080"), "10.0.0.5:8080");
        assert_eq!(name("[::1]:8080"), "[::1]:8080");
        assert_eq!(name("example.com"), "Example");
    }

    #[test]
    fn a_bare_host_on_the_internet_is_read_as_https() {
        assert_eq!(read("kaeso.example.com"), "https://kaeso.example.com");
        assert_eq!(
            read("  Kaeso.Example.com/orgs/acme?tab=1#top "),
            "https://kaeso.example.com"
        );
        assert_eq!(
            read("https://owner:secret@kaeso.example.com:443/x"),
            "https://kaeso.example.com"
        );
        assert_eq!(
            read("HTTPS://kaeso.example.com:8443"),
            "https://kaeso.example.com:8443"
        );
    }

    #[test]
    fn a_host_on_this_computer_or_the_local_network_is_read_as_http() {
        assert_eq!(read("localhost:3000"), "http://localhost:3000");
        assert_eq!(read("localhost"), "http://localhost");
        assert_eq!(read("localhost:443"), "http://localhost:443");
        assert_eq!(read("192.168.1.20:8080"), "http://192.168.1.20:8080");
        assert_eq!(read("kaeso.local"), "http://kaeso.local");
        assert_eq!(read("gateway"), "http://gateway");
        assert_eq!(read("[::1]:3000"), "http://[::1]:3000");
        assert_eq!(read("https://localhost:3000"), "https://localhost:3000");
        assert_eq!(read("http://10.0.0.5"), "http://10.0.0.5");
    }

    #[test]
    fn plain_http_on_the_internet_is_refused() {
        assert_eq!(
            normalize("http://kaeso.example.com"),
            Err(AddressProblem::Insecure)
        );
        assert_eq!(normalize("http://8.8.8.8"), Err(AddressProblem::Insecure));
        assert_eq!(
            normalize("http://172.32.0.1"),
            Err(AddressProblem::Insecure)
        );
    }

    #[test]
    fn what_is_no_web_address_is_refused() {
        assert_eq!(normalize("   "), Err(AddressProblem::Empty));
        for text in [
            "ftp://kaeso.example.com",
            "kaeso://sign-in",
            "https://",
            "kaeso example.com",
            "kaeso.example.com:0",
            "kaeso.example.com:70000",
            "file:///etc/hosts",
        ] {
            assert_eq!(normalize(text), Err(AddressProblem::Invalid), "{text}");
        }
    }

    #[test]
    fn the_label_is_the_host_and_a_port_only_when_it_is_not_the_default() {
        let label_of = |text: &str| label(&normalize(text).unwrap());
        assert_eq!(label_of("https://kaeso.example.com"), "kaeso.example.com");
        assert_eq!(
            label_of("https://kaeso.example.com:8443"),
            "kaeso.example.com:8443"
        );
        assert_eq!(label_of("localhost:3000"), "localhost:3000");
        assert_eq!(label_of("[::1]:3000"), "[::1]:3000");
    }

    #[test]
    fn the_suggested_name_is_the_organizations_part_of_the_host() {
        let name_of = |text: &str| suggested_name(&normalize(text).unwrap());
        assert_eq!(name_of("kaeso.example.com"), "Example");
        assert_eq!(name_of("www.acme-labs.co.uk"), "Acme Labs");
        assert_eq!(name_of("demo.kaeso.app"), "Kaeso");
        assert_eq!(name_of("gateway"), "Gateway");
        assert_eq!(name_of("localhost:3000"), "localhost:3000");
        assert_eq!(name_of("192.168.1.20:8080"), "192.168.1.20:8080");
        assert_eq!(name_of("[::1]:3000"), "[::1]:3000");
    }

    #[test]
    fn two_addresses_share_an_origin_only_with_the_same_scheme_host_and_port() {
        let url = |text: &str| Url::parse(text).unwrap();
        assert!(same_origin(
            &url("https://kaeso.example.com/a"),
            &url("https://KAESO.example.com:443/b?c#d")
        ));
        assert!(!same_origin(
            &url("https://kaeso.example.com"),
            &url("http://kaeso.example.com")
        ));
        assert!(!same_origin(
            &url("https://kaeso.example.com"),
            &url("https://kaeso.example.com:8443")
        ));
        assert!(!same_origin(
            &url("https://kaeso.example.com"),
            &url("https://sso.example.com")
        ));
        assert!(!same_origin(&url("about:blank"), &url("about:blank")));
    }

    #[test]
    fn local_hosts_are_this_computer_private_networks_and_single_names() {
        let local = |host: &str| {
            Url::parse(&format!("http://{host}"))
                .unwrap()
                .host()
                .is_some_and(|host| is_local(&host))
        };
        for host in [
            "localhost",
            "kaeso.localhost",
            "kaeso.local",
            "kaeso.internal",
            "gateway",
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.0.1",
            "169.254.1.1",
            "100.64.0.1",
            "[::1]",
            "[fe80::1]",
            "[fd12:3456::1]",
        ] {
            assert!(local(host), "{host}");
        }
        for host in [
            "kaeso.example.com",
            "8.8.8.8",
            "172.32.0.1",
            "100.128.0.1",
            "[2001:db8::1]",
        ] {
            assert!(!local(host), "{host}");
        }
    }
}
