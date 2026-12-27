use std::time::Duration;

use kaeso_update::Version;
use kaeso_update::manifest::{self, Manifest};
use kaeso_update::{policy, signature};
use reqwest::{StatusCode, Url};
use sha2::{Digest, Sha256};

use crate::error::{Code, Failure, Outcome, Reason};
use crate::i18n::tr;

const RELEASES: &str = "https://github.com/logicplanes/kaeso/releases";
// The installer reads the same variable; the tests serve releases from this machine with it.
pub(super) const RELEASES_VAR: &str = "KAESO_RELEASES_URL";
const MAX_COMPOSE: usize = 1024 * 1024;
const CONNECT: Duration = Duration::from_secs(15);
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
    .because(Reason::ReleaseUnreachable)
}

fn releases_url(given: Option<&str>) -> Outcome<String> {
    let text = given
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or(RELEASES)
        .trim_end_matches('/');
    match Url::parse(&format!("{text}/")) {
        Ok(url) if crate::upgrade::safe(&url) => Ok(text.to_owned()),
        _ => Err(Failure::usage(tr!(
            "{RELEASES_VAR} is \"{text}\", which is no https address.",
            "{RELEASES_VAR} ist „{text}“ und damit keine https-Adresse.",
            "{RELEASES_VAR} 为“{text}”，不是 https 地址。"
        ))
        .hint(tr!(
            "Set it to the address of a copy of {RELEASES}, or unset it.",
            "Setzen Sie die Adresse einer Kopie von {RELEASES} oder entfernen Sie die Variable.",
            "请将其设为 {RELEASES} 的镜像地址，或取消设置。"
        ))),
    }
}

fn client() -> Outcome<reqwest::Client> {
    kaeso_crypto::tls::install();
    reqwest::Client::builder()
        .user_agent(concat!("kaeso-cli/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(CONNECT)
        .timeout(TIMEOUT)
        .redirect(crate::upgrade::redirects())
        .build()
        .map_err(|e| Failure::failed(e.to_string()))
}

async fn download(http: &reqwest::Client, url: &str, limit: usize) -> Outcome<Option<Vec<u8>>> {
    let mut response = http.get(url).send().await.map_err(|_| unreachable(url))?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if response.status().is_redirection() {
        return Err(Failure::failed(tr!(
            "{url} sends the download on to an address that isn't https, or through too many redirects, so kaeso didn't follow it.",
            "{url} leitet den Download an eine Adresse ohne https oder über zu viele Umleitungen weiter, daher ist kaeso nicht gefolgt.",
            "{url} 将下载转到了非 https 地址，或经过了过多次重定向，因此 kaeso 没有跟随。"
        ))
        .hint(tr!(
            "Set {RELEASES_VAR} to a copy of {RELEASES} that serves its files over https, or unset it.",
            "Setzen Sie {RELEASES_VAR} auf eine Kopie von {RELEASES}, die ihre Dateien über https ausliefert, oder entfernen Sie die Variable.",
            "请将 {RELEASES_VAR} 设为通过 https 提供文件的 {RELEASES} 镜像，或取消设置。"
        )));
    }
    if !response.status().is_success() {
        return Err(unreachable(url));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| unreachable(url))? {
        if body.len() + chunk.len() > limit {
            return Err(mismatch());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

pub(super) fn source() -> Outcome<String> {
    releases_url(std::env::var(RELEASES_VAR).ok().as_deref())
}

// Only which one it is: `fetch` checks a release before anything uses it.
pub(super) async fn newest(source: &str) -> Option<Version> {
    let url = format!("{source}/latest/download/release.json");
    let manifest = download(&client().ok()?, &url, manifest::MAX_BYTES)
        .await
        .ok()??;
    let json: serde_json::Value = serde_json::from_slice(&manifest).ok()?;
    policy::parse_tag(json.get("version")?.as_str()?)
}

pub(super) async fn fetch(wanted: Option<&Version>) -> Outcome<Release> {
    let releases = source()?;
    let http = client()?;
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
        ))
        .because(Reason::ReleaseUnknown)
        .details(serde_json::json!({ "version": version.to_string() })),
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
    fn releases_come_over_https_or_from_this_machine() {
        assert_eq!(releases_url(None).ok().as_deref(), Some(RELEASES));
        assert_eq!(releases_url(Some("  ")).ok().as_deref(), Some(RELEASES));
        assert_eq!(
            releases_url(Some("https://mirror.example.com/kaeso/releases/"))
                .ok()
                .as_deref(),
            Some("https://mirror.example.com/kaeso/releases")
        );
        assert_eq!(
            releases_url(Some("http://127.0.0.1:8080")).ok().as_deref(),
            Some("http://127.0.0.1:8080")
        );
        for refused in [
            "http://mirror.example.com/releases",
            "http://192.0.2.10/releases",
            "ftp://mirror.example.com/releases",
            "mirror.example.com/releases",
        ] {
            let failure = releases_url(Some(refused)).err();
            assert_eq!(
                failure.map(|f| (f.code, f.message)),
                Some((
                    Code::Usage,
                    format!("KAESO_RELEASES_URL is \"{refused}\", which is no https address.")
                )),
                "{refused}"
            );
        }
    }

    async fn serve(app: axum::Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{address}")
    }

    #[tokio::test]
    async fn a_download_stops_reading_at_its_limit() {
        let endless = || async {
            let piece = axum::body::Bytes::from_static(&[b'x'; 4096]);
            axum::body::Body::from_stream(futures::stream::repeat_with(move || {
                Ok::<_, std::io::Error>(piece.clone())
            }))
        };
        let base =
            serve(axum::Router::new().route("/release.json", axum::routing::get(endless))).await;
        let http = client().unwrap();
        let read = tokio::time::timeout(
            Duration::from_secs(20),
            download(&http, &format!("{base}/release.json"), 64 * 1024),
        )
        .await
        .expect("the download ends at its limit instead of reading on");
        assert_eq!(
            read.err().map(|f| f.message).as_deref(),
            Some("The downloaded release doesn't match its manifest, so nothing was changed.")
        );
    }

    #[tokio::test]
    async fn a_redirect_to_plain_http_elsewhere_is_not_followed() {
        let reached = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = reached.clone();
        let target = serve(axum::Router::new().fallback(move || {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            async { "{}" }
        }))
        .await;
        // The same server, by an address the rule doesn't count as this machine.
        let elsewhere = target.replace("127.0.0.1", "[::ffff:127.0.0.1]");
        let base = serve(axum::Router::new().route(
            "/release.json",
            axum::routing::get(move || async move {
                axum::response::Redirect::temporary(&format!("{elsewhere}/release.json"))
            }),
        ))
        .await;
        let read = download(&client().unwrap(), &format!("{base}/release.json"), 1024).await;
        assert_eq!(
            read.err().map(|f| f.message),
            Some(format!(
                "{base}/release.json sends the download on to an address that isn't https, or through too many redirects, so kaeso didn't follow it."
            ))
        );
        assert_eq!(reached.load(std::sync::atomic::Ordering::SeqCst), 0);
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
