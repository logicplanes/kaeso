use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use kaeso_server::config::{Config, SmtpTls};
use kaeso_upstream::tls::{Probe, ProbeError, probe};
use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject as _;
use secrecy::ExposeSecret as _;
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Target {
    host: String,
    port: u16,
}

impl Target {
    // Only the host and the port are kept: the ClickHouse and Valkey URLs carry passwords.
    fn of(url: &Url) -> Option<Target> {
        let port = match url.scheme() {
            "https" => url.port().unwrap_or(443),
            "rediss" => url.port().unwrap_or(6379),
            _ => return None,
        };
        Some(Target {
            host: url.host_str()?.to_owned(),
            port,
        })
    }

    pub(crate) fn parse(address: &str) -> Result<Target> {
        let url = if address.contains("://") {
            Url::parse(address)
        } else {
            Url::parse(&format!("https://{address}"))
        };
        let url = url
            .ok()
            .with_context(|| format!("`{address}` is not an address"))?;
        Target::of(&url).with_context(|| {
            format!("`{address}` is not a TLS address; give an https:// or rediss:// address, or a host with its port")
        })
    }

    fn label(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

// Every address the settings make Kaeso open TLS to. PostgreSQL and STARTTLS mail start in
// plain text, so they are left out; `openssl s_client -starttls` checks them.
pub(crate) fn configured(config: &Config) -> Vec<Target> {
    let mut urls: Vec<Url> = Vec::new();
    if config.kpmr.sync {
        urls.push(config.kpmr.url.clone());
    }
    if config.updates.check {
        urls.push(config.updates.releases_url.clone());
    }
    urls.extend(config.otel.endpoint.clone());
    urls.extend(
        config
            .clickhouse
            .url
            .as_ref()
            .and_then(|u| Url::parse(u.expose_secret()).ok()),
    );
    urls.extend(Url::parse(config.valkey.url.expose_secret()).ok());
    urls.extend(config.providers.iter().map(|(_, p)| p.base_url.clone()));
    let mut targets: Vec<Target> = urls.iter().filter_map(Target::of).collect();
    if config.smtp.tls == SmtpTls::Tls
        && let Some(host) = &config.smtp.host
    {
        targets.push(Target {
            host: host.clone(),
            port: config.smtp.port,
        });
    }
    let mut seen = std::collections::HashSet::new();
    targets.retain(|t| seen.insert(t.clone()));
    targets
}

fn roots(pem: &[u8], from: &str) -> Result<Vec<CertificateDer<'static>>> {
    let roots = CertificateDer::pem_slice_iter(pem)
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .filter(|r| !r.is_empty())
        .with_context(|| format!("{from} holds no PEM certificate"))?;
    Ok(roots)
}

pub(crate) async fn check(
    targets: Vec<Target>,
    roots: Vec<CertificateDer<'static>>,
    timeout: Duration,
) -> Vec<(Target, Result<Probe, ProbeError>)> {
    let roots = Arc::new(roots);
    let mut probes = tokio::task::JoinSet::new();
    for (i, target) in targets.into_iter().enumerate() {
        let roots = roots.clone();
        probes.spawn(async move {
            let probed = probe(&target.host, target.port, &roots, timeout).await;
            (i, target, probed)
        });
    }
    let mut done = probes.join_all().await;
    done.sort_by_key(|(i, _, _)| *i);
    done.into_iter().map(|(_, t, p)| (t, p)).collect()
}

pub(crate) struct Report {
    pub table: String,
    pub failures: Vec<String>,
    pub summary: String,
    pub all_post_quantum: bool,
}

// Tab-separated like `user list`, so it reads in a terminal and splits with `cut -f`.
pub(crate) fn report(results: &[(Target, Result<Probe, ProbeError>)]) -> Report {
    let mut lines = vec!["ADDRESS\tTLS\tKEY EXCHANGE\tPOST-QUANTUM\tCERTIFICATE".to_owned()];
    let mut failures = Vec::new();
    let mut post_quantum = 0;
    for (target, probed) in results {
        match probed {
            Ok(p) => {
                post_quantum += usize::from(p.post_quantum);
                lines.push(format!(
                    "{}\t{}\t{}\t{}\t{}",
                    target.label(),
                    p.version,
                    p.group,
                    if p.post_quantum { "yes" } else { "no" },
                    p.certificate
                ));
            }
            Err(e) => failures.push(format!("{}: {e}", target.label())),
        }
    }
    let checked = results.len() - failures.len();
    let mut summary = format!(
        "{post_quantum} of {checked} {} a post-quantum key exchange.",
        if checked == 1 {
            "address settled on"
        } else {
            "addresses settled on"
        }
    );
    if !failures.is_empty() {
        summary.push_str(&format!(" {} could not be checked.", failures.len()));
    }
    Report {
        table: lines.join("\n"),
        failures,
        summary,
        all_post_quantum: checked > 0 && post_quantum == checked && results.len() == checked,
    }
}

pub(crate) async fn targets_and_roots(
    addresses: &[String],
    ca: Option<&Path>,
    config: impl FnOnce() -> Result<Config>,
) -> Result<(Vec<Target>, Vec<CertificateDer<'static>>, Duration)> {
    let mut extra = match ca {
        Some(path) => {
            let pem = tokio::fs::read(path)
                .await
                .with_context(|| format!("cannot read {}", path.display()))?;
            roots(&pem, &path.display().to_string())?
        }
        None => Vec::new(),
    };
    if !addresses.is_empty() {
        let targets = addresses
            .iter()
            .map(|a| Target::parse(a))
            .collect::<Result<Vec<_>>>()?;
        return Ok((targets, extra, TIMEOUT));
    }
    let config = config()?;
    if let Some(pem) = config.valkey.ca() {
        extra.extend(roots(pem.as_bytes(), "KAESO_VALKEY_CA")?);
    }
    Ok((configured(&config), extra, config.upstream.connect_timeout))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn addresses_keep_only_their_host_and_port() {
        let t = |a| Target::parse(a).unwrap().label();
        assert_eq!(t("https://api.example.com/v1"), "api.example.com:443");
        assert_eq!(t("kaeso.example.com"), "kaeso.example.com:443");
        assert_eq!(t("kaeso.example.com:8443"), "kaeso.example.com:8443");
        assert_eq!(
            t("rediss://default:s3cret@valkey.example.com"),
            "valkey.example.com:6379"
        );
        assert_eq!(t("https://[2001:db8::1]:8443"), "[2001:db8::1]:8443");
        assert_eq!(
            Target::parse("http://kaeso.example.com")
                .unwrap_err()
                .to_string(),
            "`http://kaeso.example.com` is not a TLS address; give an https:// or rediss:// address, or a host with its port"
        );
        assert!(Target::parse("https://").is_err());
    }

    #[test]
    fn without_addresses_it_checks_every_tls_address_the_settings_name_once() {
        let source = kaeso_server::config::MapSource::new()
            .set("KAESO_PUBLIC_URL", "https://kaeso.example.com")
            .set(
                "KAESO_MASTER_KEYS",
                "k1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            )
            .set(
                "KAESO_POSTGRES_URL",
                "postgres://kaeso:secret@db.example.com/kaeso",
            )
            .set(
                "KAESO_VALKEY_URL",
                "rediss://default:secret@valkey.example.com:6380",
            )
            .set(
                "KAESO_CLICKHOUSE_URL",
                "https://kaeso:secret@clickhouse.example.com:8443",
            )
            .set("KAESO_OTEL_ENDPOINT", "http://otel-collector:4318")
            .set("KAESO_SMTP_HOST", "smtp.example.com")
            .set("KAESO_SMTP_PORT", "465")
            .set("KAESO_SMTP_TLS", "tls")
            .set("KAESO_PROVIDERS_OPENAI_BASE_URL", "http://mock:8080")
            .set(
                "KAESO_PROVIDERS_ANTHROPIC_BASE_URL",
                "https://kpmr.kaeso.app",
            );
        let config = kaeso_server::config::load(&source).unwrap();
        let labels: Vec<String> = configured(&config).iter().map(Target::label).collect();
        let first: Vec<&str> = labels.iter().take(4).map(String::as_str).collect();
        assert_eq!(
            first,
            [
                "kpmr.kaeso.app:443",
                "update.kaeso.app:443",
                "clickhouse.example.com:8443",
                "valkey.example.com:6380",
            ]
        );
        assert_eq!(labels.last().unwrap(), "smtp.example.com:465");
        assert!(labels.contains(&"api.deepseek.com:443".to_owned()));
        assert!(!labels.iter().any(|l| l.starts_with("mock")
            || l.starts_with("otel-collector")
            || l.starts_with("db.")));
        assert_eq!(
            labels.iter().filter(|l| *l == "kpmr.kaeso.app:443").count(),
            1,
            "an address named twice is checked once"
        );
        assert!(labels.iter().all(|l| !l.contains("secret")));
    }

    #[test]
    fn a_report_lists_each_address_and_counts_the_post_quantum_ones() {
        let probe = |group: &'static str, pq: bool| Probe {
            version: "TLS 1.3",
            group,
            post_quantum: pq,
            cipher_suite: "TLS13_AES_256_GCM_SHA384".to_owned(),
            certificate: "ECDSA P-256".to_owned(),
        };
        let target = |h: &str| Target {
            host: h.to_owned(),
            port: 443,
        };
        let results = [
            (target("a.example.com"), Ok(probe("X25519MLKEM768", true))),
            (target("b.example.com"), Ok(probe("x25519", false))),
            (target("c.example.com"), Err(ProbeError::Timeout(10))),
        ];
        let r = report(&results);
        assert_eq!(
            r.table,
            "ADDRESS\tTLS\tKEY EXCHANGE\tPOST-QUANTUM\tCERTIFICATE\n\
             a.example.com:443\tTLS 1.3\tX25519MLKEM768\tyes\tECDSA P-256\n\
             b.example.com:443\tTLS 1.3\tx25519\tno\tECDSA P-256"
        );
        assert_eq!(r.failures, ["c.example.com:443: no answer within 10 s"]);
        assert_eq!(
            r.summary,
            "1 of 2 addresses settled on a post-quantum key exchange. 1 could not be checked."
        );
        assert!(!r.all_post_quantum);
        let all = report(&results[..1]);
        assert!(all.all_post_quantum);
        assert_eq!(
            all.summary,
            "1 of 1 address settled on a post-quantum key exchange."
        );
    }
}
