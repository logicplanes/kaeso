use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures::stream::{FuturesUnordered, StreamExt};
use reqwest::StatusCode;
use secrecy::ExposeSecret;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use url::Url;

use crate::api::{join, unreachable};
use crate::credentials::Credential;
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;

pub const CLIENT_NAME: &str = "Kaeso CLI";
pub const SOFTWARE_ID: &str = "app.kaeso.cli";
pub const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
const REDIRECT: &str = "http://127.0.0.1/callback";
const WAIT: Duration = Duration::from_secs(15 * 60);
const MAX_CALLBACK: usize = 16 * 1024;
// A browser opens a handful of connections; more than this at once is another local process.
const MAX_OPEN: usize = 32;
const CALLBACK_READ: Duration = Duration::from_secs(5);

fn random<const N: usize>() -> String {
    URL_SAFE_NO_PAD.encode(kaeso_crypto::random_bytes::<N>())
}

fn refused(base: &Url, description: Option<String>) -> Failure {
    let host = crate::address::label(base);
    Failure::new(
        Code::InstanceError,
        description.unwrap_or_else(|| {
            tr!(
                "{host} couldn't finish the sign-in.",
                "{host} konnte die Anmeldung nicht abschließen.",
                "{host} 未能完成登录。"
            )
        }),
    )
    .hint(tr!(
        "Start the sign-in again; an instance older than this kaeso may not offer it.",
        "Starten Sie die Anmeldung erneut; eine Instanz, die älter als dieses kaeso ist, bietet sie womöglich nicht an.",
        "请重新开始登录；比此 kaeso 旧的实例可能不支持此登录方式。"
    ))
}

// The instance words its OAuth errors in English only, so this one is said here.
fn limited(base: &Url, reply: &reqwest::Response) -> Failure {
    let host = crate::address::label(base);
    let failure = Failure::new(
        Code::RateLimited,
        tr!(
            "{host} got too many sign-in attempts from your address.",
            "{host} hat zu viele Anmeldeversuche von Ihrer Adresse erhalten.",
            "{host} 收到来自您地址的登录尝试过多。"
        ),
    );
    let seconds = reply
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    match seconds {
        Some(seconds) => {
            let minutes = seconds.div_ceil(60).max(1);
            failure.hint(tr!(
                "Try again in {minutes} min.",
                "Versuchen Sie es in {minutes} Min. erneut.",
                "请在 {minutes} 分钟后重试。"
            ))
        }
        None => failure.hint(tr!(
            "Wait a while, then try again.",
            "Warten Sie eine Weile und versuchen Sie es dann erneut.",
            "请稍候再试。"
        )),
    }
}

#[derive(Deserialize)]
struct OAuthError {
    error: String,
    error_description: Option<String>,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    expires_in: i64,
}

impl Tokens {
    fn credential(self, client_id: &str) -> Credential {
        Credential {
            client_id: client_id.to_owned(),
            access_token: self.access_token.into(),
            refresh_token: self.refresh_token.into(),
            expires_at: OffsetDateTime::now_utc() + time::Duration::seconds(self.expires_in),
        }
    }
}

enum TokenReply {
    Issued(Tokens),
    Refused(OAuthError),
}

async fn post_form(
    http: &reqwest::Client,
    base: &Url,
    path: &str,
    form: &[(&str, &str)],
) -> Outcome<(StatusCode, Vec<u8>)> {
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(form)
        .finish();
    let reply = http
        .post(join(base, path)?)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(body)
        .send()
        .await
        .map_err(|e| unreachable(base, &e))?;
    let status = reply.status();
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(limited(base, &reply));
    }
    let bytes = reply.bytes().await.map_err(|e| unreachable(base, &e))?;
    Ok((status, bytes.to_vec()))
}

async fn token(http: &reqwest::Client, base: &Url, form: &[(&str, &str)]) -> Outcome<TokenReply> {
    let (status, bytes) = post_form(http, base, "oauth/token", form).await?;
    if status.is_success() {
        return serde_json::from_slice(&bytes)
            .map(TokenReply::Issued)
            .map_err(|_| refused(base, None));
    }
    serde_json::from_slice(&bytes)
        .map(TokenReply::Refused)
        .map_err(|_| refused(base, None))
}

async fn register(http: &reqwest::Client, base: &Url) -> Outcome<String> {
    #[derive(Deserialize)]
    struct Registered {
        client_id: String,
    }
    let reply = http
        .post(join(base, "oauth/register")?)
        .json(&serde_json::json!({
            "client_name": CLIENT_NAME,
            "redirect_uris": [REDIRECT],
            "grant_types": ["authorization_code", "refresh_token", DEVICE_GRANT],
            "token_endpoint_auth_method": "none",
            "software_id": SOFTWARE_ID,
            "software_version": env!("CARGO_PKG_VERSION"),
        }))
        .send()
        .await
        .map_err(|e| unreachable(base, &e))?;
    if reply.status() == StatusCode::TOO_MANY_REQUESTS {
        return Err(limited(base, &reply));
    }
    if !reply.status().is_success() {
        let description = reply
            .json::<OAuthError>()
            .await
            .ok()
            .and_then(|e| e.error_description);
        return Err(refused(base, description));
    }
    reply
        .json::<Registered>()
        .await
        .map(|r| r.client_id)
        .map_err(|_| refused(base, None))
}

pub enum RefreshError {
    Ended,
    Failed(Failure),
}

pub async fn refresh(
    http: &reqwest::Client,
    base: &Url,
    stored: &Credential,
) -> Result<Credential, RefreshError> {
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", stored.refresh_token.expose_secret()),
        ("client_id", stored.client_id.as_str()),
    ];
    match token(http, base, &form).await {
        Ok(TokenReply::Issued(tokens)) => Ok(tokens.credential(&stored.client_id)),
        Ok(TokenReply::Refused(e)) if e.error == "invalid_grant" || e.error == "invalid_client" => {
            Err(RefreshError::Ended)
        }
        Ok(TokenReply::Refused(e)) => Err(RefreshError::Failed(refused(base, e.error_description))),
        Err(failure) => Err(RefreshError::Failed(failure)),
    }
}

// RFC 7009: revoking either token ends the whole sign-in; an unknown token still answers 200.
pub async fn revoke(http: &reqwest::Client, base: &Url, stored: &Credential) -> Outcome<()> {
    let form = [("token", stored.refresh_token.expose_secret())];
    let (status, _) = post_form(http, base, "oauth/revoke", &form).await?;
    if status.is_success() {
        Ok(())
    } else {
        Err(refused(base, None))
    }
}

fn denied() -> Failure {
    Failure::new(
        Code::Cancelled,
        tr!(
            "The sign-in was denied in the browser.",
            "Die Anmeldung wurde im Browser abgelehnt.",
            "登录已在浏览器中被拒绝。"
        ),
    )
    .hint(tr!(
        "Nothing was changed; run `kaeso login` again if you meant to allow it.",
        "Nichts wurde geändert; führen Sie `kaeso login` erneut aus, wenn Sie es erlauben wollten.",
        "未作任何更改；如果您本想允许，请再次运行 `kaeso login`。"
    ))
}

fn timed_out() -> Failure {
    Failure::new(
        Code::Cancelled,
        tr!(
            "Nobody confirmed the sign-in within 15 minutes.",
            "Niemand hat die Anmeldung innerhalb von 15 Minuten bestätigt.",
            "15 分钟内无人确认登录。"
        ),
    )
    .hint(tr!(
        "Run `kaeso login` again.",
        "Führen Sie `kaeso login` erneut aus.",
        "请再次运行 `kaeso login`。"
    ))
}

pub struct Browser {
    pub authorize_url: Url,
    listener: TcpListener,
    redirect: String,
    state: String,
    verifier: String,
    client_id: String,
    issuer: String,
}

// An instance names itself by its public address, which may differ from the one it was added by.
async fn issuer(http: &reqwest::Client, base: &Url) -> Outcome<String> {
    #[derive(Deserialize)]
    struct Metadata {
        issuer: String,
    }
    let reply = http
        .get(join(base, ".well-known/oauth-authorization-server")?)
        .send()
        .await
        .map_err(|e| unreachable(base, &e))?;
    let metadata: Metadata = reply.json().await.map_err(|_| refused(base, None))?;
    Ok(metadata.issuer.trim_end_matches('/').to_owned())
}

// RFC 8252: the browser comes back to a loopback port chosen now; PKCE (RFC 7636) binds the
// code to this process, and `state` and `iss` (RFC 9207) bind the answer to this request.
pub async fn browser(http: &reqwest::Client, base: &Url) -> Outcome<Browser> {
    let issuer = issuer(http, base).await?;
    let client_id = register(http, base).await?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| {
        Failure::failed(tr!(
            "Can't listen on this machine for the browser's answer: {e}",
            "Auf diesem Rechner lässt sich nicht auf die Antwort des Browsers warten: {e}",
            "无法在本机监听浏览器的回应：{e}"
        ))
        .hint(tr!(
            "Sign in with `kaeso login --device` instead.",
            "Melden Sie sich stattdessen mit `kaeso login --device` an.",
            "请改用 `kaeso login --device` 登录。"
        ))
    })?;
    let port = listener
        .local_addr()
        .map_err(|e| Failure::failed(e.to_string()))?
        .port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let state = random::<24>();
    let verifier = random::<48>();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut authorize_url = join(base, "oauth/authorize")?;
    authorize_url.query_pairs_mut().extend_pairs([
        ("response_type", "code"),
        ("client_id", client_id.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", state.as_str()),
        ("scope", "kaeso"),
    ]);
    Ok(Browser {
        authorize_url,
        listener,
        redirect,
        state,
        verifier,
        client_id,
        issuer,
    })
}

fn page(title: &str, text: &str) -> String {
    let lang = match crate::i18n::lang() {
        crate::i18n::Lang::En => "en",
        crate::i18n::Lang::De => "de",
        crate::i18n::Lang::Zh => "zh-CN",
    };
    let body = format!(
        "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width,initial-scale=1\"><meta name=\"color-scheme\" \
         content=\"light dark\"><title>{title} · Kaeso</title><style>body{{font:16px/1.5 \
         system-ui,sans-serif;display:grid;place-items:center;min-height:100vh;margin:0}}\
         main{{max-width:28rem;padding:1.5rem}}h1{{font-size:1.25rem;margin:0 0 .5rem}}\
         p{{margin:0;opacity:.75}}</style></head><body><main><h1>{title}</h1><p>{text}</p>\
         </main></body></html>"
    );
    format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\n\
         cache-control: no-store\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

enum Callback {
    Code(String),
    Denied,
    Failed(Option<String>),
    Other,
}

fn callback(request: &str, wanted: &Browser) -> Callback {
    let Some(target) = request
        .strip_prefix("GET ")
        .and_then(|rest| rest.split(' ').next())
    else {
        return Callback::Other;
    };
    let Some(query) = target.strip_prefix("/callback?") else {
        return Callback::Other;
    };
    let get = |name: &str| {
        url::form_urlencoded::parse(query.as_bytes())
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    };
    let same_state = get("state").is_some_and(|s| s == wanted.state);
    let same_issuer = get("iss").is_none_or(|iss| iss.trim_end_matches('/') == wanted.issuer);
    if !same_state || !same_issuer {
        return Callback::Other;
    }
    match (get("code"), get("error")) {
        (Some(code), _) => Callback::Code(code),
        (None, Some(error)) if error == "access_denied" => Callback::Denied,
        (None, error) => Callback::Failed(error),
    }
}

impl Browser {
    pub async fn finish(self, http: &reqwest::Client, base: &Url) -> Outcome<Credential> {
        let code = tokio::time::timeout(WAIT, self.code())
            .await
            .map_err(|_| timed_out())??;
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("code_verifier", self.verifier.as_str()),
            ("client_id", self.client_id.as_str()),
            ("redirect_uri", self.redirect.as_str()),
        ];
        match token(http, base, &form).await? {
            TokenReply::Issued(tokens) => Ok(tokens.credential(&self.client_id)),
            TokenReply::Refused(e) => Err(refused(base, e.error_description)),
        }
    }

    // Connections are answered side by side: any local process can connect, and one that
    // sends nothing must not hold up the browser's own callback.
    async fn code(&self) -> Outcome<String> {
        let mut open = FuturesUnordered::new();
        loop {
            tokio::select! {
                accepted = self.listener.accept(), if open.len() < MAX_OPEN => {
                    let (stream, _) = accepted.map_err(|e| Failure::failed(e.to_string()))?;
                    open.push(self.answer(stream));
                }
                Some(answered) = open.next() => {
                    if let Some(result) = answered {
                        return result;
                    }
                }
            }
        }
    }

    async fn answer(&self, mut stream: TcpStream) -> Option<Outcome<String>> {
        {
            let mut buffer = Vec::new();
            let mut chunk = [0_u8; 2048];
            while !buffer.windows(4).any(|w| w == b"\r\n\r\n") && buffer.len() < MAX_CALLBACK {
                match tokio::time::timeout(CALLBACK_READ, stream.read(&mut chunk)).await {
                    Ok(Ok(n)) if n > 0 => buffer.extend(chunk.iter().take(n)),
                    _ => break,
                }
            }
            let request = String::from_utf8_lossy(&buffer);
            let (answer, result) = match callback(&request, self) {
                Callback::Code(code) => (
                    page(
                        &tr!("You're signed in", "Sie sind angemeldet", "您已登录"),
                        &tr!(
                            "Close this tab and go back to your terminal.",
                            "Schließen Sie diesen Tab und kehren Sie zum Terminal zurück.",
                            "请关闭此标签页并返回终端。"
                        ),
                    ),
                    Some(Ok(code)),
                ),
                Callback::Denied => (
                    page(
                        &tr!("Sign-in denied", "Anmeldung abgelehnt", "登录已拒绝"),
                        &tr!(
                            "The kaeso command got no access. Close this tab.",
                            "Der Befehl kaeso hat keinen Zugriff erhalten. Schließen Sie diesen Tab.",
                            "kaeso 命令未获得访问权限。请关闭此标签页。"
                        ),
                    ),
                    Some(Err(denied())),
                ),
                Callback::Failed(error) => (
                    page(
                        &tr!("Sign-in failed", "Anmeldung fehlgeschlagen", "登录失败"),
                        &tr!(
                            "Go back to your terminal and start the sign-in again.",
                            "Kehren Sie zum Terminal zurück und starten Sie die Anmeldung erneut.",
                            "请返回终端并重新开始登录。"
                        ),
                    ),
                    Some(Err(Failure::new(
                        Code::InstanceError,
                        tr!(
                            "The instance ended the sign-in ({}).",
                            "Die Instanz hat die Anmeldung beendet ({}).",
                            "实例结束了登录（{}）。",
                            error.as_deref().unwrap_or("server_error")
                        ),
                    )
                    .hint(tr!(
                        "Run `kaeso login` again.",
                        "Führen Sie `kaeso login` erneut aus.",
                        "请再次运行 `kaeso login`。"
                    )))),
                ),
                Callback::Other => (
                    "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                        .to_owned(),
                    None,
                ),
            };
            let _ = stream.write_all(answer.as_bytes()).await;
            let _ = stream.shutdown().await;
            result
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct Device {
    device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: String,
    pub expires_in: u64,
    interval: u64,
    #[serde(skip)]
    client_id: String,
}

// RFC 8628: for a machine without a browser. The person opens the address on any device, types
// the code and decides there, while this process asks for the answer at the instance's pace.
pub async fn device(http: &reqwest::Client, base: &Url) -> Outcome<Device> {
    let client_id = register(http, base).await?;
    let form = [("client_id", client_id.as_str()), ("scope", "kaeso")];
    let (status, bytes) = post_form(http, base, "oauth/device_authorization", &form).await?;
    if !status.is_success() {
        let description = serde_json::from_slice::<OAuthError>(&bytes)
            .ok()
            .and_then(|e| e.error_description);
        return Err(refused(base, description));
    }
    let mut device: Device = serde_json::from_slice(&bytes).map_err(|_| refused(base, None))?;
    device.client_id = client_id;
    Ok(device)
}

impl Device {
    pub async fn finish(self, http: &reqwest::Client, base: &Url) -> Outcome<Credential> {
        let mut interval = Duration::from_secs(self.interval.max(1));
        let ends = tokio::time::Instant::now() + Duration::from_secs(self.expires_in);
        let form = [
            ("grant_type", DEVICE_GRANT),
            ("device_code", self.device_code.as_str()),
            ("client_id", self.client_id.as_str()),
        ];
        loop {
            tokio::time::sleep(interval).await;
            if tokio::time::Instant::now() >= ends {
                return Err(timed_out());
            }
            match token(http, base, &form).await? {
                TokenReply::Issued(tokens) => return Ok(tokens.credential(&self.client_id)),
                TokenReply::Refused(e) => match e.error.as_str() {
                    "authorization_pending" => {}
                    // RFC 8628 section 3.5: every `slow_down` adds five seconds for good.
                    "slow_down" => interval += Duration::from_secs(5),
                    "access_denied" => return Err(denied()),
                    "expired_token" => return Err(timed_out()),
                    _ => return Err(refused(base, e.error_description)),
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    async fn waiting() -> Browser {
        Browser {
            authorize_url: Url::parse("https://kaeso.example.com/oauth/authorize").unwrap(),
            listener: TcpListener::bind(("127.0.0.1", 0)).await.unwrap(),
            redirect: String::new(),
            state: "st4te".into(),
            verifier: String::new(),
            client_id: String::new(),
            issuer: "https://kaeso.example.com".into(),
        }
    }

    #[tokio::test]
    async fn only_an_answer_with_this_sign_ins_state_and_issuer_counts() {
        let b = waiting().await;
        let read = |target: &str| callback(&format!("GET {target} HTTP/1.1\r\n\r\n"), &b);
        assert!(matches!(
            read("/callback?code=kso_ac_1&state=st4te&iss=https%3A%2F%2Fkaeso.example.com"),
            Callback::Code(code) if code == "kso_ac_1"
        ));
        assert!(matches!(
            read("/callback?code=c&state=st4te"),
            Callback::Code(_)
        ));
        assert!(matches!(
            read("/callback?code=c&state=other"),
            Callback::Other
        ));
        assert!(matches!(
            read("/callback?code=c&state=st4te&iss=https%3A%2F%2Fevil.example"),
            Callback::Other
        ));
        assert!(matches!(
            read("/callback?error=access_denied&state=st4te"),
            Callback::Denied
        ));
        assert!(matches!(
            read("/callback?error=server_error&state=st4te"),
            Callback::Failed(_)
        ));
        assert!(matches!(read("/favicon.ico"), Callback::Other));
        assert!(matches!(
            callback("POST /callback?code=c&state=st4te HTTP/1.1", &b),
            Callback::Other
        ));
    }
}
