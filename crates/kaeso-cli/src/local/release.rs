use std::time::Duration;

use kaeso_update::Version;
use kaeso_update::manifest::{self, Manifest};
use kaeso_update::{policy, signature};
use reqwest::StatusCode;
use sha2::{Digest, Sha256};

use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;

const RELEASES: &str = "https://github.com/logicplanes/kaeso/releases";
// The installer reads the same variable; the tests serve releases from this machine with it.
pub(super) const RELEASES_VAR: &str = "KAESO_RELEASES_URL";
const MAX_COMPOSE: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug)]
pub(super) struct Release {
    pub(super) version: Version,
    pub(super) manifest: Manifest,
    pub(super) compose: Vec<u8>,
}

pub(super) fn notes(version: &Version) -> String {
    format!("{RELEASES}/tag/v{version}")
}

pub(super) fn wanted(raw: Option<&String>) -> Outcome<Option<Version>> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    policy::parse_tag(raw.trim()).map(Some).ok_or_else(|| {
        Failure::usage(tr!(
            "\"{raw}\" isn't a version of Kaeso; give one such as 1.2.3.",
            "„{raw}“ ist keine Version von Kaeso; geben Sie eine wie 1.2.3 an.",
            "“{raw}”不是 Kaeso 的版本号；请使用类似 1.2.3 的形式。"
        ))
    })
}

fn mismatch() -> Failure {
    Failure::failed(tr!(
        "The downloaded release doesn't match its manifest, so nothing was changed.",
        "Das heruntergeladene Release passt nicht zu seinem Manifest; nichts wurde geändert.",
        "下载的版本与其清单不符，因此未做任何更改。"
    ))
    .hint(tr!(
        "Run this again; if it keeps happening, check what stands between this machine and github.com.",
        "Führen Sie den Befehl erneut aus; bleibt es dabei, prüfen Sie, was zwischen diesem Rechner und github.com steht.",
        "请重新运行；如仍然出现，请检查本机与 github.com 之间的网络设备。"
    ))
}

// What the installer and the updater check before a compose.yaml is used: the manifest is the
// release's own and carries the release keys' signature when Kaeso ships with keys, and
// compose.yaml has the hash the manifest names.
pub(super) fn checked(
    manifest: &[u8],
    compose: Vec<u8>,
    signed: Option<&[u8]>,
    expected: Option<&Version>,
) -> Outcome<Release> {
    let named = serde_json::from_slice::<serde_json::Value>(manifest)
        .ok()
        .and_then(|json| json.get("version")?.as_str().and_then(policy::parse_tag));
    let version = expected.cloned().or(named).ok_or_else(mismatch)?;
    let manifest_read = Manifest::parse(manifest, &version).map_err(|_| mismatch())?;
    signature::verify(manifest, signed, &signature::built_in_keys()).map_err(|_| mismatch())?;
    let hash: String = Sha256::digest(&compose)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if hash != manifest_read.compose.sha256 {
        return Err(mismatch());
    }
    Ok(Release {
        manifest: manifest_read,
        version,
        compose,
    })
}

fn unreachable(url: &str) -> Failure {
    Failure::new(
        Code::Unreachable,
        tr!(
            "Couldn't download {url}.",
            "{url} ließ sich nicht herunterladen.",
            "无法下载 {url}。"
        ),
    )
    .hint(tr!(
        "Check the connection, then run this again.",
        "Prüfen Sie die Verbindung und führen Sie den Befehl erneut aus.",
        "请检查网络连接，然后重新运行。"
    ))
}

async fn download(http: &reqwest::Client, url: &str, limit: usize) -> Outcome<Option<Vec<u8>>> {
    let response = http.get(url).send().await.map_err(|_| unreachable(url))?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(unreachable(url));
    }
    let bytes = response.bytes().await.map_err(|_| unreachable(url))?;
    if bytes.len() > limit {
        return Err(mismatch());
    }
    Ok(Some(bytes.to_vec()))
}

pub(super) async fn fetch(wanted: Option<&Version>) -> Outcome<Release> {
    kaeso_crypto::tls::install();
    let http = reqwest::Client::builder()
        .user_agent(concat!("kaeso-cli/", env!("CARGO_PKG_VERSION")))
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| Failure::failed(e.to_string()))?;
    let releases = std::env::var(RELEASES_VAR)
        .ok()
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| RELEASES.to_owned());
    let from = match wanted {
        Some(version) => format!("{releases}/download/v{version}"),
        None => format!("{releases}/latest/download"),
    };
    let missing = || match wanted {
        Some(version) => Failure::new(
            Code::NotFound,
            tr!(
                "Kaeso has no release {version}.",
                "Kaeso hat kein Release {version}.",
                "Kaeso 没有 {version} 版本。"
            ),
        )
        .hint(tr!(
            "The releases are listed at {RELEASES}.",
            "Die Releases stehen unter {RELEASES}.",
            "所有版本见 {RELEASES}。"
        )),
        None => unreachable(&from),
    };
    let manifest = download(&http, &format!("{from}/release.json"), manifest::MAX_BYTES)
        .await?
        .ok_or_else(missing)?;
    let compose = download(&http, &format!("{from}/compose.yaml"), MAX_COMPOSE)
        .await?
        .ok_or_else(missing)?;
    let signed = download(
        &http,
        &format!("{from}/{}", signature::ASSET),
        signature::MAX_BYTES,
    )
    .await?;
    checked(&manifest, compose, signed.as_deref(), wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(version: &str, compose: &[u8]) -> Vec<u8> {
        let hash: String = Sha256::digest(compose)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let digest = format!("sha256:{}", "a".repeat(64));
        serde_json::json!({
            "schema": 1, "version": version, "commit": "f".repeat(40), "manual": false,
            "manual_since": null, "updater_protocol": 2,
            "images": {
                "gateway": { "name": "ghcr.io/logicplanes/kaeso-gateway", "digest": digest },
                "console": { "name": "ghcr.io/logicplanes/kaeso-console", "digest": digest },
                "updater": { "name": "ghcr.io/logicplanes/kaeso-updater", "digest": digest },
            },
            "compose": { "name": "compose.yaml", "sha256": hash },
            "migrations": { "postgres": "20260101000000_first", "clickhouse": "0001_first" },
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn a_release_is_taken_when_compose_has_the_hash_its_manifest_names() {
        let compose = b"services: {}\n".to_vec();
        let release = checked(&manifest("1.2.3", &compose), compose.clone(), None, None).ok();
        assert_eq!(
            release.as_ref().map(|r| r.version.to_string()).as_deref(),
            Some("1.2.3")
        );
        assert_eq!(release.map(|r| r.compose), Some(compose));
    }

    #[test]
    fn another_file_another_version_or_no_manifest_is_refused() {
        let compose = b"services: {}\n".to_vec();
        let refused = "The downloaded release doesn't match its manifest, so nothing was changed.";
        let other = checked(
            &manifest("1.2.3", &compose),
            b"services: {evil: {}}\n".to_vec(),
            None,
            None,
        );
        assert_eq!(other.err().map(|f| f.message).as_deref(), Some(refused));
        let asked = Version::new(1, 2, 4);
        let version = checked(
            &manifest("1.2.3", &compose),
            compose.clone(),
            None,
            Some(&asked),
        );
        assert_eq!(version.err().map(|f| f.message).as_deref(), Some(refused));
        let junk = checked(b"<html>", compose, None, None);
        assert_eq!(junk.err().map(|f| f.message).as_deref(), Some(refused));
    }

    #[test]
    fn a_version_is_a_release_number_with_or_without_its_v() {
        assert_eq!(wanted(None).ok(), Some(None));
        assert_eq!(
            wanted(Some(&"v1.2.3".to_owned())).ok(),
            Some(Some(Version::new(1, 2, 3)))
        );
        let wrong = wanted(Some(&"latest".to_owned())).err();
        assert_eq!(
            wrong.map(|f| (f.code, f.message)),
            Some((
                Code::Usage,
                "\"latest\" isn't a version of Kaeso; give one such as 1.2.3.".to_owned()
            ))
        );
        assert_eq!(
            notes(&Version::new(1, 2, 3)),
            "https://github.com/logicplanes/kaeso/releases/tag/v1.2.3"
        );
    }
}
