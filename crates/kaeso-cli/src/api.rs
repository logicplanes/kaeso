use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jiff::tz::TimeZone;
use reqwest::{Method, StatusCode, header};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use time::OffsetDateTime;
use url::Url;

use crate::credentials::{Credential, Vault};
use crate::error::{Code, Failure, Outcome};
use crate::i18n::{Lang, lang, tr};
use crate::instances::Instance;
use crate::oauth;
use crate::output::Out;

pub const TOKEN_VAR: &str = "KAESO_TOKEN";
pub const PROBE_PATH: &str = "platform/v1/auth/methods";
const ZONE_FIELD: &str = "time_zone";
const API_BASE: &str = "platform/v1/";
const TIMEOUT: Duration = Duration::from_secs(30);
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
// How long a call may take before the person is told what kaeso waits for.
const SLOW: Duration = Duration::from_secs(3);
const RENEW_BEFORE: time::Duration = time::Duration::seconds(60);
const PAGE: u32 = 100;
/// The rights an instance gives no agent, and a sign-in of the command is one.
pub const NEVER_GRANTED: [&str; 5] = [
    "org.ownership.transfer",
    "security.sso.manage",
    "security.sso.require",
    "webhooks.manage",
    "tools.use",
];

pub fn http() -> Outcome<reqwest::Client> {
    kaeso_crypto::tls::install();
    let language = match lang() {
        Lang::En => "en",
        Lang::De => "de",
        Lang::Zh => "zh-CN",
    };
    let mut headers = header::HeaderMap::new();
    headers.insert(
        header::ACCEPT_LANGUAGE,
        header::HeaderValue::from_static(language),
    );
    headers.insert(
        header::ACCEPT,
        header::HeaderValue::from_static("application/json"),
    );
    reqwest::Client::builder()
        .user_agent(concat!("kaeso-cli/", env!("CARGO_PKG_VERSION")))
        .default_headers(headers)
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| Failure::failed(e.to_string()))
}

pub fn join(base: &Url, path: &str) -> Outcome<Url> {
    base.join(path).map_err(|e| Failure::failed(e.to_string()))
}

pub fn unreachable(base: &Url, e: &reqwest::Error) -> Failure {
    let host = crate::address::label(base);
    let message = if e.is_timeout() {
        tr!(
            "{host} didn't answer in time.",
            "{host} hat nicht rechtzeitig geantwortet.",
            "{host}未及时响应。"
        )
    } else {
        tr!(
            "Can't reach {host}.",
            "{host} ist nicht erreichbar.",
            "无法连接 {host}。"
        )
    };
    Failure::new(Code::Unreachable, message).hint(tr!(
        "Check the address and your network, then try again.",
        "Prüfen Sie die Adresse und Ihr Netzwerk und versuchen Sie es erneut.",
        "请检查地址和网络后重试。"
    ))
}

#[derive(Debug, Deserialize)]
pub struct Methods {
    #[serde(default)]
    pub setup_required: bool,
    #[serde(default)]
    pub demo: bool,
    // An older gateway doesn't name it; its model API has the instance's address.
    #[serde(default)]
    api_url: Option<String>,
}

// Where apps reach the instance's model API: the address it names, or else its own.
pub async fn model_api_origin(http: &reqwest::Client, instance: &Instance) -> Outcome<String> {
    let Some(named) = probe(http, &instance.url).await?.api_url else {
        return Ok(instance.origin());
    };
    match crate::address::normalize(&named) {
        Ok(url) => Ok(crate::address::origin(&url)),
        Err(_) => {
            let host = instance.host();
            Err(Failure::new(
                Code::InstanceError,
                tr!(
                    "{host} names an address for its model API that kaeso can't use: {named}",
                    "{host} nennt für seine Modell-API eine Adresse, die kaeso nicht nutzen kann: {named}",
                    "{host} 给出的模型 API 地址无法使用：{named}"
                ),
            ))
        }
    }
}

// The same check as the desktop apps: an address is Kaeso when its sign-in methods answer 200
// with JSON.
pub async fn probe(http: &reqwest::Client, base: &Url) -> Outcome<Methods> {
    let host = crate::address::label(base);
    let reply = http
        .get(join(base, PROBE_PATH)?)
        .timeout(PROBE_TIMEOUT)
        .send()
        .await
        .map_err(|e| unreachable(base, &e))?;
    let ok = reply.status() == StatusCode::OK;
    crate::zone::learn(reply.headers());
    match reply.json::<Methods>().await {
        Ok(methods) if ok => Ok(methods),
        _ => Err(Failure::new(
            Code::Unreachable,
            tr!(
                "{host} answers, but not as a Kaeso instance.",
                "{host} antwortet, aber nicht als Kaeso-Instanz.",
                "{host}有响应，但不是 Kaeso 实例。"
            ),
        )
        .hint(tr!(
            "Give the address you open the Kaeso console at.",
            "Geben Sie die Adresse an, unter der Sie die Kaeso-Konsole öffnen.",
            "请填写您打开 Kaeso 控制台所用的地址。"
        ))),
    }
}

// Before any tool moves to the model API's own address: without a key, Kaeso answers there with
// 401. An address whose DNS record, certificate or route isn't ready yet would stop the tools.
pub async fn answers_as_model_api(
    http: &reqwest::Client,
    instance: &Instance,
    origin: &str,
) -> Outcome<()> {
    let base = Url::parse(origin).map_err(|e| Failure::failed(e.to_string()))?;
    let reply = http
        .get(join(&base, "v1/models")?)
        .timeout(PROBE_TIMEOUT)
        .send()
        .await
        .map_err(|e| unreachable(&base, &e))?;
    if reply.status() == StatusCode::UNAUTHORIZED {
        return Ok(());
    }
    let (host, status) = (instance.host(), reply.status().as_u16());
    Err(Failure::new(
        Code::Unreachable,
        tr!(
            "{origin}, which {host} names for its model API, doesn't answer as one ({status}); no tool was changed.",
            "{origin}, das {host} für seine Modell-API nennt, antwortet nicht als eine ({status}); kein Tool wurde geändert.",
            "{host} 为其模型 API 指定的 {origin} 没有作为模型 API 响应（{status}）；未更改任何工具。"
        ),
    )
    .hint(tr!(
        "Ask whoever runs the instance to check that address, then run the command again.",
        "Bitten Sie die Person, die die Instanz betreibt, diese Adresse zu prüfen, und rufen Sie den Befehl erneut auf.",
        "请让该实例的运维人员检查此地址，然后重新运行命令。"
    )))
}

pub fn request_id(reply: &reqwest::Response) -> Option<String> {
    reply
        .headers()
        .get("kaeso-request-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

#[derive(Deserialize)]
struct Envelope {
    error: ErrorBody,
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(rename = "type")]
    kind: String,
    message: String,
    right: Option<String>,
    param: Option<String>,
}

fn sign_in_hint(instance: &Instance) -> String {
    let name = &instance.name;
    tr!(
        "Sign in with `kaeso login --instance \"{name}\"`.",
        "Melden Sie sich mit `kaeso login --instance \"{name}\"` an.",
        "请用 `kaeso login --instance \"{name}\"` 登录。"
    )
}

pub fn not_signed_in(instance: &Instance) -> Failure {
    let name = &instance.name;
    Failure::new(
        Code::SignInNeeded,
        tr!(
            "You aren't signed in to {name}.",
            "Sie sind bei {name} nicht angemeldet.",
            "您尚未登录 {name}。"
        ),
    )
    .hint(sign_in_hint(instance))
}

fn sign_in_ended(instance: &Instance) -> Failure {
    let name = &instance.name;
    Failure::new(
        Code::SignInNeeded,
        tr!(
            "Your sign-in to {name} has ended.",
            "Ihre Anmeldung bei {name} ist beendet.",
            "您在 {name} 的登录已结束。"
        ),
    )
    .hint(sign_in_hint(instance))
}

enum Bearer {
    Environment(SecretString),
    Stored,
    // The stored access token while it's valid, never renewed: a caller that may be stopped at
    // any moment, such as a status line, must not spend the refresh token it can't save.
    StoredUnrenewed,
}

pub struct Api {
    http: reqwest::Client,
    instance: Instance,
    vault: Vault,
    bearer: Bearer,
    // Learned from its refusal, so it is asked and told once.
    knows_utc_only: AtomicBool,
}

impl Api {
    pub fn stored(http: reqwest::Client, instance: Instance, vault: Vault) -> Api {
        Api {
            http,
            instance,
            vault,
            bearer: Bearer::Stored,
            knows_utc_only: AtomicBool::new(false),
        }
    }

    pub fn new(http: reqwest::Client, instance: Instance, vault: Vault) -> Api {
        let bearer = std::env::var(TOKEN_VAR)
            .ok()
            .map(|token| token.trim().to_owned())
            .filter(|token| !token.is_empty())
            .map_or(Bearer::Stored, |token| Bearer::Environment(token.into()));
        Api {
            http,
            instance,
            vault,
            bearer,
            knows_utc_only: AtomicBool::new(false),
        }
    }

    pub fn unrenewed(http: reqwest::Client, instance: Instance, vault: Vault) -> Api {
        let mut api = Api::new(http, instance, vault);
        if matches!(api.bearer, Bearer::Stored) {
            api.bearer = Bearer::StoredUnrenewed;
        }
        api
    }

    pub fn instance(&self) -> &Instance {
        &self.instance
    }

    pub fn uses_environment_token(&self) -> bool {
        matches!(self.bearer, Bearer::Environment(_))
    }

    // Kaeso's API keys start with `sk-kso-`; a sign-in's tokens start with `kso_`.
    pub fn uses_api_key(&self) -> bool {
        matches!(&self.bearer, Bearer::Environment(token) if token.expose_secret().starts_with("sk-kso-"))
    }

    async fn renewed(&self, stale: Option<&SecretString>) -> Outcome<Credential> {
        let _lock = self.vault.lock()?;
        let Some((stored, _)) = self.vault.get(self.instance.id)? else {
            return Err(not_signed_in(&self.instance));
        };
        let replaced_meanwhile =
            stale.is_some_and(|stale| stale.expose_secret() != stored.access_token.expose_secret());
        let fresh = stored.expires_at - RENEW_BEFORE > OffsetDateTime::now_utc();
        if replaced_meanwhile || (stale.is_none() && fresh) {
            return Ok(stored);
        }
        match oauth::refresh(&self.http, &self.instance.url, &stored).await {
            Ok(renewed) => {
                self.vault.put(self.instance.id, &renewed)?;
                Ok(renewed)
            }
            Err(oauth::RefreshError::Ended) => {
                self.vault.remove(self.instance.id)?;
                Err(sign_in_ended(&self.instance))
            }
            Err(oauth::RefreshError::Failed(failure)) => Err(failure),
        }
    }

    async fn token(&self) -> Outcome<SecretString> {
        match &self.bearer {
            Bearer::Environment(token) => Ok(token.clone()),
            Bearer::Stored => Ok(self.renewed(None).await?.access_token),
            Bearer::StoredUnrenewed => match self.vault.get(self.instance.id)? {
                Some((stored, _)) if stored.expires_at > OffsetDateTime::now_utc() => {
                    Ok(stored.access_token)
                }
                _ => Err(not_signed_in(&self.instance)),
            },
        }
    }

    async fn once(
        &self,
        method: &Method,
        url: &Url,
        body: Option<&Value>,
        token: &SecretString,
        wait: Option<Duration>,
    ) -> Outcome<reqwest::Response> {
        let mut request = self
            .http
            .request(method.clone(), url.clone())
            .bearer_auth(token.expose_secret());
        if let Some(wait) = wait {
            request = request.timeout(wait);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let sent = request.send();
        tokio::pin!(sent);
        let reply = tokio::select! {
            reply = &mut sent => reply,
            () = tokio::time::sleep(SLOW) => {
                crate::output::still_waiting(&crate::address::label(&self.instance.url));
                sent.await
            }
        };
        reply
            .inspect(|r| crate::zone::learn(r.headers()))
            .map_err(|e| unreachable(&self.instance.url, &e))
    }

    /// The instance's time zone, asked for when no answer has named it yet; UTC for one that
    /// doesn't say.
    pub async fn zone(&self) -> Outcome<TimeZone> {
        if crate::zone::known().is_none() {
            probe(&self.http, &self.instance.url).await?;
        }
        Ok(crate::zone::known().cloned().unwrap_or(TimeZone::UTC))
    }

    /// `ends`, what `--expires` says, with whose day it is when it names one. An instance in UTC
    /// needs no word for that.
    pub async fn dated(&self, ends: &mut Map<String, Value>) -> Outcome<()> {
        if ends.contains_key("expires_on")
            && !self.knows_utc_only.load(Ordering::Relaxed)
            && self.zone().await? != TimeZone::UTC
        {
            ends.insert(ZONE_FIELD.to_owned(), "instance".into());
        }
        Ok(())
    }

    // The answer as it arrives, for the commands that stream it; a refusal is read and told
    // like any other.
    pub async fn open(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&Value>,
        wait: Option<Duration>,
    ) -> Outcome<reqwest::Response> {
        let base = join(&self.instance.url, API_BASE)?;
        let mut url = join(&base, path)?;
        // A path that is an address of its own, or climbs with `..`, would carry the
        // sign-in outside the instance's Platform API.
        if !url.as_str().starts_with(base.as_str()) {
            return Err(Failure::usage(tr!(
                "{path} isn't a path of the Platform API.",
                "{path} ist kein Pfad der Platform API.",
                "{path} 不是 Platform API 的路径。"
            )));
        }
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let token = self.token().await?;
        let mut reply = self.once(&method, &url, body, &token, wait).await?;
        if reply.status() == StatusCode::UNAUTHORIZED && matches!(self.bearer, Bearer::Stored) {
            let renewed = self.renewed(Some(&token)).await?;
            reply = self
                .once(&method, &url, body, &renewed.access_token, wait)
                .await?;
        }
        let status = reply.status();
        if status.is_success() {
            return Ok(reply);
        }
        let request_id = request_id(&reply);
        let bytes = reply
            .bytes()
            .await
            .map_err(|e| unreachable(&self.instance.url, &e))?;
        let mut failure = self.refused(status, &bytes);
        failure.request_id = request_id;
        Err(failure)
    }

    pub async fn send<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&Value>,
    ) -> Outcome<T> {
        let reply = self.open(method, path, query, body, None).await?;
        let bytes = reply
            .bytes()
            .await
            .map_err(|e| unreachable(&self.instance.url, &e))?;
        let content: &[u8] = if bytes.is_empty() { b"null" } else { &bytes };
        serde_json::from_slice(content).map_err(|_| self.unreadable())
    }

    /// As [`Api::send`], for a request that may make a key. An instance from before [`Api::dated`]
    /// refuses its word and has made nothing: it is asked again without it.
    pub async fn send_dated<T: DeserializeOwned>(
        &self,
        out: &Out,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&Value>,
    ) -> Outcome<T> {
        let sent = self.send(method.clone(), path, query, body).await;
        let refused = matches!(&sent, Err(e) if e.param.as_deref() == Some(ZONE_FIELD));
        let Some(Value::Object(fields)) = body.filter(|b| refused && b.get("expires_on").is_some())
        else {
            return sent;
        };
        let mut fields = fields.clone();
        fields.remove(ZONE_FIELD);
        let made = self
            .send(method, path, query, Some(&Value::Object(fields)))
            .await?;
        self.knows_utc_only.store(true, Ordering::Relaxed);
        let host = self.instance.host();
        let message = tr!(
            "{host} is an older version that knows days of UTC only, so a key ends when its day starts in UTC, not in the instance's time zone.",
            "{host} ist eine ältere Version, die nur UTC-Tage kennt; ein Schlüssel endet daher mit dem Beginn seines Tages in UTC, nicht in der Zeitzone der Instanz.",
            "{host} 的版本较旧，只识别 UTC 日期，因此密钥在所选日期按 UTC 开始时失效，而不是按实例时区。"
        );
        out.note(None, &message, None, &Value::Null);
        out.event(&serde_json::json!({ "event": "note", "message": message }));
        Ok(made)
    }

    pub fn unreadable(&self) -> Failure {
        let host = self.instance.host();
        Failure::new(
            Code::InstanceError,
            tr!(
                "{host} sent an answer this kaeso can't read.",
                "{host} hat eine Antwort gesendet, die dieses kaeso nicht lesen kann.",
                "{host} 返回了此 kaeso 无法读取的响应。"
            ),
        )
        .hint(tr!(
            "Update kaeso; the instance may be newer than this version.",
            "Aktualisieren Sie kaeso; die Instanz ist womöglich neuer als diese Version.",
            "请更新 kaeso；实例可能比此版本新。"
        ))
    }

    fn refused(&self, status: StatusCode, bytes: &[u8]) -> Failure {
        let error = serde_json::from_slice::<Envelope>(bytes)
            .ok()
            .map(|e| e.error);
        let kind = error.as_ref().map_or("", |e| e.kind.as_str());
        let code = match (status, kind) {
            (StatusCode::UNAUTHORIZED, _) | (_, "authentication") => Code::SignInNeeded,
            (StatusCode::FORBIDDEN, _) => Code::PermissionDenied,
            (StatusCode::NOT_FOUND, _) => Code::NotFound,
            (StatusCode::CONFLICT, _) => Code::Conflict,
            (StatusCode::TOO_MANY_REQUESTS, _) => Code::RateLimited,
            (s, _) if s.is_server_error() => Code::InstanceError,
            _ => Code::Failed,
        };
        let host = self.instance.host();
        let message = error.as_ref().map_or_else(
            || {
                let status = status.as_u16();
                tr!(
                    "{host} refused the request (HTTP {status}).",
                    "{host} hat die Anfrage abgelehnt (HTTP {status}).",
                    "{host} 拒绝了请求（HTTP {status}）。"
                )
            },
            |e| match (&code, e.right.as_ref()) {
                (Code::PermissionDenied, Some(right)) => tr!(
                    "This sign-in to {host} doesn't have the right {right}.",
                    "Diese Anmeldung bei {host} hat das Recht {right} nicht.",
                    "此 {host} 登录没有权限 {right}。"
                ),
                _ => e.message.clone(),
            },
        );
        let hint = match code {
            Code::SignInNeeded if self.uses_environment_token() => Some(tr!(
                "The token in {TOKEN_VAR} isn't valid for {host}; set a current one or unset it.",
                "Das Token in {TOKEN_VAR} gilt nicht für {host}; setzen Sie ein aktuelles oder entfernen Sie es.",
                "{TOKEN_VAR} 中的Token 对 {host} 无效；请设置有效Token 或取消该变量。"
            )),
            Code::SignInNeeded => Some(sign_in_hint(&self.instance)),
            Code::PermissionDenied => {
                error.as_ref().and_then(|e| e.right.as_ref()).map(|right| {
                    if !self.uses_api_key() && NEVER_GRANTED.contains(&right.as_str()) {
                        return match right.as_str() {
                            "webhooks.manage" => tr!(
                                "No sign-in with `kaeso login` can get {right}; do this in the console or with a platform key in {TOKEN_VAR}.",
                                "Keine Anmeldung mit `kaeso login` kann {right} bekommen; erledigen Sie das in der Konsole oder mit einem Plattform-Schlüssel in {TOKEN_VAR}.",
                                "用 `kaeso login` 登录无法获得 {right}；请在控制台中操作，或在 {TOKEN_VAR} 中使用平台密钥。"
                            ),
                            "tools.use" => tr!(
                                "No sign-in with `kaeso login` can get {right}; call the project's tools through its MCP portal.",
                                "Keine Anmeldung mit `kaeso login` kann {right} bekommen; rufen Sie die Tools des Projekts über sein MCP-Portal auf.",
                                "用 `kaeso login` 登录无法获得 {right}；请通过项目的 MCP 门户调用其工具。"
                            ),
                            _ => tr!(
                                "No sign-in with `kaeso login` can get {right}; do this in the console.",
                                "Keine Anmeldung mit `kaeso login` kann {right} bekommen; erledigen Sie das in der Konsole.",
                                "用 `kaeso login` 登录无法获得 {right}；请在控制台中操作。"
                            ),
                        };
                    }
                    tr!(
                        "Sign in again with `kaeso login` and allow {right}, or ask an admin of the organization.",
                        "Melden Sie sich mit `kaeso login` erneut an und erlauben Sie {right}, oder fragen Sie einen Admin der Organisation.",
                        "请用 `kaeso login` 重新登录并授予 {right}，或联系组织管理员。"
                    )
                })
            }
            Code::InstanceError => Some(tr!(
                "Try again shortly; if it stays, the instance's operator can find the request by its id.",
                "Versuchen Sie es gleich noch einmal; bleibt es dabei, findet der Betreiber der Instanz die Anfrage über ihre ID.",
                "请稍后重试；若问题持续，实例运维人员可凭请求 ID 查找该请求。"
            )),
            Code::NotFound => Some(tr!(
                "Check the name or id; this sign-in sees only what you allowed when you signed in, and `kaeso login` changes that.",
                "Prüfen Sie den Namen oder die ID; diese Anmeldung sieht nur, was Sie beim Anmelden erlaubt haben, und `kaeso login` ändert das.",
                "请检查名称或 ID；此登录只能看到您登录时允许的内容，可用 `kaeso login` 更改。"
            )),
            Code::RateLimited => Some(tr!(
                "Wait a while, then try again.",
                "Warten Sie eine Weile und versuchen Sie es dann erneut.",
                "请稍候再试。"
            )),
            _ => None,
        };
        Failure {
            hint,
            param: error.and_then(|e| e.param),
            ..Failure::new(code, message)
        }
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Outcome<T> {
        self.send(Method::GET, path, &[], None).await
    }

    // Every list of the Platform API pages the same way: `limit` and `after` in, `data`,
    // `has_more` and `next_cursor` out.
    pub async fn list(
        &self,
        path: &str,
        query: &[(&str, String)],
        limit: Option<usize>,
    ) -> Outcome<Vec<Value>> {
        #[derive(Deserialize)]
        struct Page {
            data: Vec<Value>,
            #[serde(default)]
            has_more: bool,
            next_cursor: Option<String>,
        }
        let mut items = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let mut pairs = query.to_vec();
            pairs.push(("limit", PAGE.to_string()));
            if let Some(cursor) = after.take() {
                pairs.push(("after", cursor));
            }
            let page: Page = self.send(Method::GET, path, &pairs, None).await?;
            items.extend(page.data);
            if limit.is_some_and(|limit| items.len() >= limit) {
                items.truncate(limit.unwrap_or(items.len()));
                return Ok(items);
            }
            match page.next_cursor {
                Some(cursor) if page.has_more => after = Some(cursor),
                _ => return Ok(items),
            }
        }
    }
}
