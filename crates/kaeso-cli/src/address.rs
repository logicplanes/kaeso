use std::net::IpAddr;

use url::{Host, Url};

use crate::error::{Failure, Outcome};
use crate::i18n::tr;

fn has_scheme(text: &str) -> bool {
    text.split_once("://").is_some_and(|(scheme, _)| {
        let mut chars = scheme.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    })
}

fn invalid(raw: &str) -> Failure {
    Failure::usage(tr!(
        "\"{raw}\" isn't an address kaeso can read.",
        "„{raw}“ ist keine Adresse, die kaeso lesen kann.",
        "kaeso 无法读取地址“{raw}”。"
    ))
    .hint(tr!(
        "Give the address you open the console at, such as kaeso.example.com.",
        "Geben Sie die Adresse an, unter der Sie die Konsole öffnen, etwa kaeso.example.com.",
        "请填写您打开控制台所用的地址，例如 kaeso.example.com。"
    ))
}

// https unless the host is on this machine or the local network, where an install often answers
// over plain http; the same rule as the desktop apps, so one address reads the same everywhere.
pub fn normalize(raw: &str) -> Outcome<Url> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(invalid(raw));
    }
    let explicit = has_scheme(text);
    let parsed = if explicit {
        Url::parse(text)
    } else {
        Url::parse(&format!("https://{text}"))
    };
    let mut url = parsed.map_err(|_| invalid(raw))?;
    if !matches!(url.scheme(), "https" | "http") {
        return Err(invalid(raw));
    }
    let local = url.host().is_some_and(|host| is_local(&host));
    if !explicit && local && url.set_scheme("http").is_err() {
        return Err(invalid(raw));
    }
    if url.scheme() == "http" && !local {
        return Err(Failure::usage(tr!(
            "\"{raw}\" would send your sign-in over plain http.",
            "„{raw}“ würde Ihre Anmeldung über unverschlüsseltes http senden.",
            "“{raw}”会通过未加密的 http 发送您的登录信息。"
        ))
        .hint(tr!(
            "Use the https address; plain http only works on this machine and the local network.",
            "Nutzen Sie die https-Adresse; http geht nur auf diesem Rechner und im lokalen Netz.",
            "请使用 https 地址；http 仅适用于本机和本地网络。"
        )));
    }
    Url::parse(&url.origin().ascii_serialization()).map_err(|_| invalid(raw))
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
    fn plain_http_to_a_public_host_and_unreadable_addresses_are_refused() {
        let insecure = normalize("http://kaeso.example.com").unwrap_err();
        assert!(
            insecure.message.contains("plain http"),
            "{}",
            insecure.message
        );
        for bad in [
            "",
            "   ",
            "ftp://kaeso.example.com",
            "https://",
            "exa mple.com",
            "kaeso.example.com:99999",
        ] {
            let e = normalize(bad).unwrap_err();
            assert_eq!(e.code, crate::error::Code::Usage, "{bad}");
            assert!(e.hint.is_some(), "{bad}");
        }
        assert!(normalize("http://8.8.8.8").is_err());
        assert!(normalize("http://172.32.0.1").is_err());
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
}
