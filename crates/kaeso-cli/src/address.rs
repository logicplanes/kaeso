use kaeso_instances::address::AddressProblem;
pub use kaeso_instances::address::{label, origin, suggested_name};
use url::Url;

use crate::error::{Failure, Outcome};
use crate::i18n::tr;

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

pub fn normalize(raw: &str) -> Outcome<Url> {
    kaeso_instances::address::normalize(raw).map_err(|problem| match problem {
        AddressProblem::Empty | AddressProblem::Invalid => invalid(raw),
        AddressProblem::Insecure => Failure::usage(tr!(
            "\"{raw}\" would send your sign-in over plain http.",
            "„{raw}“ würde Ihre Anmeldung über unverschlüsseltes http senden.",
            "“{raw}”会通过未加密的 http 发送您的登录信息。"
        ))
        .hint(tr!(
            "Use the https address; plain http only works on this machine and the local network.",
            "Nutzen Sie die https-Adresse; http geht nur auf diesem Rechner und im lokalen Netz.",
            "请使用 https 地址；http 仅适用于本机和本地网络。"
        )),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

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
}
