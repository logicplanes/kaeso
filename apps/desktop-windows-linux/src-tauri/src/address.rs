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

/// https unless the host is on this computer or the local network, where an install often answers over plain http.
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
    let local = url
        .host_str()
        .is_some_and(|host| !host.is_empty() && is_local(host));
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

pub fn label(url: &Url) -> String {
    let Some(host) = url.host_str() else {
        return url.as_str().to_owned();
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

/// A readable name for a new instance: the organization's part of the host, so a row isn't the host twice.
pub fn suggested_name(url: &Url) -> String {
    let Some(Host::Domain(host)) = url.host() else {
        return label(url);
    };
    if host == "localhost" || host.ends_with(".localhost") {
        return label(url);
    }
    let mut labels: Vec<&str> = host.split('.').filter(|label| !label.is_empty()).collect();
    if labels.first() == Some(&"www") {
        labels.remove(0);
    }
    let name = match labels.as_slice() {
        [] => return label(url),
        [only] => only,
        [.., third, second, top]
            if SHORT_SUFFIXES.contains(&format!("{second}.{top}").as_str()) =>
        {
            third
        }
        [.., second, _] => second,
    };
    name.split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn same_origin(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme()
        && a.host_str().is_some()
        && a.host() == b.host()
        && a.port_or_known_default() == b.port_or_known_default()
}

pub fn is_local(host: &str) -> bool {
    let name = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if name == "localhost"
        || [".localhost", ".local", ".internal"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
    {
        return true;
    }
    if !name.contains('.') && !name.contains(':') {
        return true;
    }
    if name == "::1" || name.starts_with("fe80:") || name.starts_with("fd") && name.contains(':') {
        return true;
    }
    let octets: Vec<Option<u8>> = name.split('.').map(|part| part.parse().ok()).collect();
    match octets.as_slice() {
        [Some(a), Some(b), Some(_), Some(_)] => matches!(
            (a, b),
            (10 | 127, _) | (192, 168) | (169, 254) | (172, 16..=31) | (100, 64..=127)
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> String {
        normalize(text).map(String::from).unwrap()
    }

    #[test]
    fn a_bare_host_on_the_internet_is_read_as_https() {
        assert_eq!(read("kaeso.example.com"), "https://kaeso.example.com/");
        assert_eq!(
            read("  Kaeso.Example.com/orgs/acme?tab=1#top "),
            "https://kaeso.example.com/"
        );
        assert_eq!(
            read("https://owner:secret@kaeso.example.com:443/x"),
            "https://kaeso.example.com/"
        );
        assert_eq!(
            read("HTTPS://kaeso.example.com:8443"),
            "https://kaeso.example.com:8443/"
        );
    }

    #[test]
    fn a_host_on_this_computer_or_the_local_network_is_read_as_http() {
        assert_eq!(read("localhost:3000"), "http://localhost:3000/");
        assert_eq!(read("localhost"), "http://localhost/");
        assert_eq!(read("localhost:443"), "http://localhost:443/");
        assert_eq!(read("192.168.1.20:8080"), "http://192.168.1.20:8080/");
        assert_eq!(read("kaeso.local"), "http://kaeso.local/");
        assert_eq!(read("gateway"), "http://gateway/");
        assert_eq!(read("[::1]:3000"), "http://[::1]:3000/");
        assert_eq!(read("https://localhost:3000"), "https://localhost:3000/");
        assert_eq!(read("http://10.0.0.5"), "http://10.0.0.5/");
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
            "fe80::1",
            "fd12:3456::1",
        ] {
            assert!(is_local(host), "{host}");
        }
        for host in [
            "kaeso.example.com",
            "8.8.8.8",
            "172.32.0.1",
            "100.128.0.1",
            "2001:db8::1",
            "1.2.3",
            "256.1.1.1",
        ] {
            assert!(!is_local(host), "{host}");
        }
    }
}
