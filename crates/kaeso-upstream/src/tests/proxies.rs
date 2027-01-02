// What the environment decides: which calls go through a proxy, and whose certificates count. It is
// a process's own, so each case runs in a process that makes one call.

use std::process::{Command, Output};
use std::time::Duration;

use url::Url;

use crate::client::Client;
use crate::wire::{Log, http1, request, send_guarded};
use crate::{Guard, Upstream, guard};

const VARIABLES: [&str; 9] = [
    "HTTP_PROXY",
    "http_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "ALL_PROXY",
    "all_proxy",
    "NO_PROXY",
    "no_proxy",
    "REQUEST_METHOD",
];
const BASE: &str = "KAESO_TEST_BASE";
const GUARDED: &str = "KAESO_TEST_GUARDED";

#[tokio::test]
#[ignore = "one call for the tests below, in the environment they give it"]
async fn one_call() {
    let Ok(base) = std::env::var(BASE) else {
        return;
    };
    let guard = match std::env::var(GUARDED) {
        Ok(_) => Guard::Install,
        Err(_) => Guard::Off,
    };
    let opened = vec!["127.0.0.0/8".parse().unwrap(), "::1/128".parse().unwrap()];
    let upstream = Upstream::new(Duration::from_secs(5), "kaeso-test")
        .guarding(guard::Reach::networks(opened));
    let base = Url::parse(&base).unwrap();
    let lease = upstream.lease(&base, guard).await.unwrap();
    println!("straight: {}", matches!(lease.client, Client::Direct(_)));
    let get = request("GET", "/v1/models", &[], "");
    let _ = send_guarded(&upstream, &base, guard, None, get).await;
}

// Makes one call to `base` in `environment` and nothing else of these tests' variables.
async fn run(base: String, guarded: bool, environment: Vec<(String, String)>) -> Output {
    let mut call = Command::new(std::env::current_exe().unwrap());
    call.args(["proxies::one_call", "--exact", "--ignored", "--nocapture"]);
    for name in VARIABLES {
        call.env_remove(name);
    }
    call.env(BASE, base).envs(environment);
    if guarded {
        call.env(GUARDED, "1");
    }
    let ran = tokio::task::spawn_blocking(move || call.output().unwrap())
        .await
        .unwrap();
    assert!(ran.status.success(), "{ran:?}");
    ran
}

// What the proxy and the provider got of one call in `environment`, where `{proxy}` is the
// proxy's host and port.
async fn call(
    host: &str,
    scheme: &str,
    guarded: bool,
    environment: &[(&str, &str)],
) -> (Vec<String>, Vec<String>) {
    let (proxy, at_proxy) = http1().await;
    let (provider, at_provider) = http1().await;
    let port = provider.port().unwrap();
    let proxy = format!("127.0.0.1:{}", proxy.port().unwrap());
    let environment_of_call = environment
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.replace("{proxy}", &proxy)))
        .collect();
    let ran = run(
        format!("{scheme}://{host}:{port}"),
        guarded,
        environment_of_call,
    )
    .await;
    let got = |log: Log<(usize, String)>| {
        let log = log.lock().unwrap();
        log.iter()
            .map(|(_, text)| text.replace(&port.to_string(), "{port}"))
            .collect::<Vec<_>>()
    };
    let (proxied, direct) = (got(at_proxy), got(at_provider));
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(
        said.contains(&format!("straight: {}", proxied.is_empty())),
        "{environment:?}: {said}"
    );
    (proxied, direct)
}

#[tokio::test]
async fn a_proxy_carries_the_calls_its_variable_is_for() {
    let proxy = "http://{proxy}";
    for name in ["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
        let (proxied, direct) = call("localhost", "http", false, &[(name, proxy)]).await;
        assert!(direct.is_empty(), "{name}");
        assert_eq!(
            proxied,
            [
                "GET http://localhost:{port}/v1/models HTTP/1.1\r\naccept: */*\r\nuser-agent: kaeso-test\r\nhost: localhost:{port}\r\n\r\n"
            ],
            "{name}"
        );
    }
    for name in ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"] {
        let (proxied, direct) = call("localhost", "https", false, &[(name, proxy)]).await;
        assert!(direct.is_empty(), "{name}");
        assert!(
            proxied[0].starts_with("CONNECT localhost:{port} HTTP/1.1\r\n"),
            "{name}: {proxied:?}"
        );
    }
    let (proxied, _) = call("localhost", "http", false, &[("HTTP_PROXY", "{proxy}")]).await;
    assert_eq!(proxied.len(), 1, "a proxy without a scheme");
    let with_password = [("HTTP_PROXY", "http://us:pw@{proxy}")];
    let (proxied, _) = call("localhost", "http", false, &with_password).await;
    assert!(
        proxied[0].contains("\r\nproxy-authorization: Basic dXM6cHc=\r\n"),
        "{proxied:?}"
    );
}

#[tokio::test]
async fn every_other_call_goes_straight_to_the_provider() {
    let proxy = ("ALL_PROXY", "http://{proxy}");
    for (host, environment) in [
        ("localhost", &[][..]),
        ("localhost", &[("HTTPS_PROXY", "http://{proxy}")]),
        // A web server hands a CGI program the `Proxy` header of a request in this variable.
        (
            "localhost",
            &[("HTTP_PROXY", "http://{proxy}"), ("REQUEST_METHOD", "GET")],
        ),
        ("localhost", &[proxy, ("NO_PROXY", "localhost")]),
        ("localhost", &[proxy, ("no_proxy", "localhost")]),
        (
            "localhost",
            &[proxy, ("NO_PROXY", "example.com, .localhost")],
        ),
        ("localhost", &[proxy, ("NO_PROXY", "*")]),
        ("127.0.0.1", &[proxy, ("NO_PROXY", "127.0.0.1")]),
        ("127.0.0.1", &[proxy, ("NO_PROXY", "127.0.0.0/8")]),
    ] {
        let (proxied, direct) = call(host, "http", false, environment).await;
        assert!(proxied.is_empty(), "{environment:?}: {proxied:?}");
        assert_eq!(direct.len(), 1, "{environment:?}");
        assert!(direct[0].starts_with("GET /v1/models HTTP/1.1\r\n"));
    }
    let elsewhere = [proxy, ("NO_PROXY", "example.com,10.0.0.0/8")];
    let (proxied, direct) = call("localhost", "http", false, &elsewhere).await;
    assert_eq!((proxied.len(), direct.len()), (1, 0));
}

#[tokio::test]
async fn a_custom_providers_call_never_goes_through_a_proxy() {
    for host in ["localhost", "127.0.0.1"] {
        let proxy = [("ALL_PROXY", "http://{proxy}")];
        let (proxied, direct) = call(host, "http", true, &proxy).await;
        assert!(proxied.is_empty(), "{proxied:?}");
        assert_eq!(direct.len(), 1);
    }
}

// A mirror or a provider in one's own network has a certificate its owner signed. The machine's
// list of trusted ones names it, which on Linux this variable may point to.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_certificate_counts_when_the_machine_trusts_its_issuer() {
    use base64::Engine as _;
    let (base, own, visits) = crate::wire::tls("http/1.1").await;
    let (other, _) = crate::wire::identity();
    for (case, trusted, calls) in [("other", other, 0), ("own", own, 1)] {
        let encoded = base64::engine::general_purpose::STANDARD.encode(&trusted);
        let list = std::env::temp_dir().join(format!("kaeso-{case}-{}.pem", std::process::id()));
        let pem = format!("-----BEGIN CERTIFICATE-----\n{encoded}\n-----END CERTIFICATE-----\n");
        std::fs::write(&list, pem).unwrap();
        let environment = vec![("SSL_CERT_FILE".to_owned(), list.display().to_string())];
        run(base.to_string(), false, environment).await;
        std::fs::remove_file(&list).unwrap();
        let visits = visits.lock().unwrap();
        let got: usize = visits
            .iter()
            .map(|v| v.requests.lock().unwrap().len())
            .sum();
        assert_eq!(got, calls, "{case}");
    }
}
