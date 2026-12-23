use std::time::Duration;

use kaeso_update::Version;
use kaeso_update::manifest::Image;
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, RETRY_AFTER};
use serde_json::Value;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use url::Url;

use crate::verify::{Limit, VerifyError, hex};

const API_VERSION: &str = "2026-03-10";
// Answers with the bundles in the list itself, which API_VERSION keeps on a host of their own that an install's firewall
// may not let through. GitHub answers this version until 10 March 2028.
const API_VERSION_WITH_BUNDLES: &str = "2022-11-28";
const MAX_ATTESTATIONS: usize = 4 << 20;
const MAX_BUNDLES: usize = 30;
const MAX_BUNDLE: usize = 1 << 20;
const MAX_INDEX: usize = 1 << 20;
const INDEX_TYPES: &str = "application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json";
const REGISTRY_HOST: &str = "ghcr.io";

#[derive(Clone, Debug)]
pub struct Endpoints {
    pub releases: Url,
    pub attestations: Url,
    pub registry: Url,
}

impl Endpoints {
    pub fn github() -> Result<Endpoints, url::ParseError> {
        Ok(Endpoints {
            releases: Url::parse(kaeso_update::DOWNLOADS)?,
            attestations: Url::parse(
                "https://api.github.com/repos/logicplanes/kaeso/attestations/",
            )?,
            registry: Url::parse("https://ghcr.io/")?,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("{0} cannot be fetched ({1})")]
    Unreachable(String, &'static str),
    #[error("{0} answered {1}")]
    Status(String, u16),
    #[error("{0} is larger than expected")]
    TooLarge(String),
    #[error("{0} does not match its digest")]
    Mismatch(String),
    #[error("{0} is not a valid address")]
    Address(String),
    #[error("{0} cannot be read")]
    Unreadable(String),
}

/// GitHub's list of attestations, each with its bundle; `lacks` says why one couldn't be fetched.
#[derive(Debug)]
pub struct Attestations {
    pub list: Vec<u8>,
    pub lacks: Option<String>,
}

impl Attestations {
    fn any(&self) -> bool {
        serde_json::from_slice::<Value>(&self.list)
            .is_ok_and(|doc| attestations_of(&doc).any(has_bundle))
    }
}

fn attestations_of(doc: &Value) -> impl Iterator<Item = &Value> {
    doc.get("attestations")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn complete(list: &[u8]) -> bool {
    serde_json::from_slice::<Value>(list).is_ok_and(|doc| attestations_of(&doc).all(has_bundle))
}

fn has_bundle(attestation: &Value) -> bool {
    attestation.get("bundle").is_some_and(|b| !b.is_null())
}

// "sha256:…" alone would be read as an absolute URL with the scheme `sha256`, so the
// digest joins as a relative path. GitHub also attests every release itself, which says nothing about the workflow.
fn attestations_url(endpoints: &Endpoints, sha256: &str) -> Result<Url, url::ParseError> {
    endpoints
        .attestations
        .join(&format!("./sha256:{sha256}?predicate_type=provenance"))
}

struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

// GitHub refuses with 403 or 429. A 403 is about the number of requests only when none are left or it says how long to wait.
fn limit(status: StatusCode, headers: &HeaderMap, now: OffsetDateTime) -> Option<Limit> {
    let number =
        |name: &str| -> Option<i64> { headers.get(name)?.to_str().ok()?.trim().parse().ok() };
    let wait =
        number(RETRY_AFTER.as_str()).map(|seconds| now.unix_timestamp().saturating_add(seconds));
    let none_left = number("x-ratelimit-remaining") == Some(0);
    let refused = status == StatusCode::TOO_MANY_REQUESTS
        || (status == StatusCode::FORBIDDEN && (none_left || wait.is_some()));
    let reset = || number("x-ratelimit-reset").filter(|_| none_left);
    refused.then(|| Limit {
        until: wait
            .or_else(reset)
            .and_then(|at| OffsetDateTime::from_unix_timestamp(at).ok()),
    })
}

// As GitHub stores them: JSON in Snappy's block format, whose first bytes name its size.
fn unpack(packed: &[u8], max: usize) -> Option<(Value, usize)> {
    if snap::raw::decompress_len(packed).ok()? > max {
        return None;
    }
    let bundle = snap::raw::Decoder::new().decompress_vec(packed).ok()?;
    Some((serde_json::from_slice(&bundle).ok()?, bundle.len()))
}

#[derive(Clone, Debug)]
pub struct Source {
    http: reqwest::Client,
    endpoints: Endpoints,
}

fn kind(e: &reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "timed out"
    } else if e.is_connect() {
        "no connection"
    } else if e.is_redirect() {
        "redirected away from HTTPS"
    } else {
        "request failed"
    }
}

impl Source {
    pub fn new(endpoints: Endpoints) -> Result<Source, reqwest::Error> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(concat!("kaeso-updater/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                let downgrade = attempt.url().scheme() != "https"
                    && attempt.previous().iter().any(|u| u.scheme() == "https");
                if downgrade || attempt.previous().len() > 5 {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .build()?;
        Ok(Source { http, endpoints })
    }

    async fn get(
        &self,
        what: &str,
        req: reqwest::RequestBuilder,
        max: usize,
    ) -> Result<Answer, SourceError> {
        let mut resp = req
            .send()
            .await
            .map_err(|e| SourceError::Unreachable(what.to_owned(), kind(&e)))?;
        let status = resp.status();
        let headers = resp.headers().clone();
        let mut body = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| SourceError::Unreachable(what.to_owned(), kind(&e)))?
        {
            if body.len() + chunk.len() > max {
                return Err(SourceError::TooLarge(what.to_owned()));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Answer {
            status,
            headers,
            body,
        })
    }

    pub async fn asset(
        &self,
        version: &Version,
        name: &str,
        max: usize,
    ) -> Result<Vec<u8>, SourceError> {
        let what = format!("{name} of {version}");
        let url = self
            .endpoints
            .releases
            .join(&format!("v{version}/{name}"))
            .map_err(|_| SourceError::Address(what.clone()))?;
        let Answer { status, body, .. } = self
            .get(
                &what,
                self.http
                    .get(url)
                    .header(ACCEPT, "application/octet-stream"),
                max,
            )
            .await?;
        if !status.is_success() {
            return Err(SourceError::Status(what, status.as_u16()));
        }
        Ok(body)
    }

    pub async fn attestations(&self, sha256: &str) -> Result<Attestations, VerifyError> {
        let what = format!("sha256:{sha256}");
        let list = self
            .attestation_list(&what, sha256, API_VERSION, "application/vnd.github+json")
            .await?;
        let found = self.with_bundles(&what, list).await;
        let Some(why) = &found.lacks else {
            return Ok(found);
        };
        tracing::warn!(error = %why, "asking GitHub for the attestations with their bundles in the answer");
        // GitHub's caches keep an answer for a minute by its Accept header but not by the version, so the same header could
        // bring the first list again.
        let older = self
            .attestation_list(&what, sha256, API_VERSION_WITH_BUNDLES, "application/json")
            .await;
        match older {
            Ok(list) if complete(&list) => Ok(Attestations { list, lacks: None }),
            Err(e @ VerifyError::Limited(_)) if !found.any() => Err(e),
            _ => Ok(found),
        }
    }

    async fn attestation_list(
        &self,
        what: &str,
        sha256: &str,
        version: &str,
        accept: &str,
    ) -> Result<Vec<u8>, VerifyError> {
        let fetch = |e: SourceError| VerifyError::Fetch(what.to_owned(), e.to_string());
        let url = attestations_url(&self.endpoints, sha256)
            .map_err(|_| fetch(SourceError::Address(what.to_owned())))?;
        let req = self
            .http
            .get(url)
            .header(ACCEPT, accept)
            .header("X-GitHub-Api-Version", version);
        let answer = self.get(what, req, MAX_ATTESTATIONS).await.map_err(fetch)?;
        if let Some(limit) = limit(answer.status, &answer.headers, OffsetDateTime::now_utc()) {
            return Err(VerifyError::Limited(limit));
        }
        match answer.status {
            StatusCode::NOT_FOUND => Err(VerifyError::Missing(what.to_owned())),
            s if s.is_success() => Ok(answer.body),
            s => Err(fetch(SourceError::Status(what.to_owned(), s.as_u16()))),
        }
    }

    /// The list with every bundle in it that could be fetched from where the list says GitHub keeps it.
    async fn with_bundles(&self, what: &str, list: Vec<u8>) -> Attestations {
        let mut lacks = None;
        // What doesn't parse, or names no bundle, is refused where the attestations are checked.
        let Ok(mut doc) = serde_json::from_slice::<Value>(&list) else {
            return Attestations { list, lacks };
        };
        let Some(attestations) = doc.get_mut("attestations").and_then(Value::as_array_mut) else {
            return Attestations { list, lacks };
        };
        attestations.truncate(MAX_BUNDLES);
        let mut left = MAX_ATTESTATIONS;
        for attestation in attestations {
            if has_bundle(attestation) {
                continue;
            }
            let Some(attestation) = attestation.as_object_mut() else {
                continue;
            };
            let Some(url) = attestation.get("bundle_url").and_then(Value::as_str) else {
                continue;
            };
            match self.bundle(what, url, left.min(MAX_BUNDLE)).await {
                Ok((bundle, size)) => {
                    left -= size;
                    attestation.insert("bundle".into(), bundle);
                }
                Err(e) => lacks = Some(e.to_string()),
            }
        }
        Attestations {
            list: serde_json::to_vec(&doc).unwrap_or(list),
            lacks,
        }
    }

    async fn bundle(
        &self,
        what: &str,
        url: &str,
        max: usize,
    ) -> Result<(Value, usize), SourceError> {
        // The address carries a signature that opens the file, so errors name only its host.
        let url = Url::parse(url)
            .ok()
            .filter(|url| url.scheme() == self.endpoints.attestations.scheme())
            .ok_or_else(|| SourceError::Address(format!("the bundle's address for {what}")))?;
        let name = format!(
            "the attestation bundle of {what} on {}",
            url.host_str().unwrap_or("no host")
        );
        let answer = self.get(&name, self.http.get(url), max).await?;
        if !answer.status.is_success() {
            return Err(SourceError::Status(name, answer.status.as_u16()));
        }
        unpack(&answer.body, max).ok_or(SourceError::Unreadable(name))
    }

    pub async fn index(&self, image: &Image) -> Result<Vec<u8>, SourceError> {
        let what = image.reference();
        let repository = image
            .name
            .strip_prefix(REGISTRY_HOST)
            .and_then(|r| r.strip_prefix('/'))
            .ok_or_else(|| SourceError::Address(what.clone()))?;
        let mut token_url = self
            .endpoints
            .registry
            .join("token")
            .map_err(|_| SourceError::Address(what.clone()))?;
        token_url
            .query_pairs_mut()
            .append_pair("scope", &format!("repository:{repository}:pull"))
            .append_pair("service", REGISTRY_HOST);
        let Answer { status, body, .. } =
            self.get(&what, self.http.get(token_url), 64 << 10).await?;
        if !status.is_success() {
            return Err(SourceError::Status(
                format!("the registry token for {what}"),
                status.as_u16(),
            ));
        }
        let token = serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|v| v.get("token").and_then(Value::as_str).map(str::to_owned))
            .ok_or_else(|| {
                SourceError::Status(format!("the registry token for {what}"), status.as_u16())
            })?;
        let url = self
            .endpoints
            .registry
            .join(&format!("v2/{repository}/manifests/{}", image.digest))
            .map_err(|_| SourceError::Address(what.clone()))?;
        let req = self
            .http
            .get(url)
            .header(ACCEPT, INDEX_TYPES)
            .header(AUTHORIZATION, format!("Bearer {token}"));
        let Answer { status, body, .. } = self.get(&what, req, MAX_INDEX).await?;
        if !status.is_success() {
            return Err(SourceError::Status(what, status.as_u16()));
        }
        if hex(&Sha256::digest(&body)) != image.hex() {
            return Err(SourceError::Mismatch(what));
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attestations_are_asked_for_on_the_repository_by_digest() {
        let url = attestations_url(&Endpoints::github().unwrap(), "ebafa65").unwrap();
        assert_eq!(
            url.as_str(),
            "https://api.github.com/repos/logicplanes/kaeso/attestations/sha256:ebafa65?predicate_type=provenance"
        );
        let joined = Endpoints::github()
            .unwrap()
            .attestations
            .join("sha256:ebafa65")
            .unwrap();
        assert_eq!(joined.scheme(), "sha256", "why the digest needs `./`");
    }
}
