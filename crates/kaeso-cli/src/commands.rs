use std::io::{BufRead, Write};
use unicode_width::UnicodeWidthStr;

use clap::ArgMatches;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::api::{self, Api, TOKEN_VAR};
use crate::credentials::{Place, Vault, keyring_name};
use crate::error::{Code, Failure, Outcome};
use crate::i18n::tr;
use crate::instances::{INSTANCE_VAR, Instance, List, Named, Store, valid_name};
use crate::output::{Cut, Out, Reply, ago};
use crate::{address, cli, oauth};

pub struct Ctx {
    pub out: Out,
    pub store: Store,
    pub vault: Vault,
    pub http: reqwest::Client,
    pub chosen: Option<String>,
    pub stop: crate::stop::Stop,
    pub steps: crate::local::Steps,
}

fn no_instances() -> Failure {
    Failure::new(
        Code::NoInstance,
        tr!(
            "Your instance list is empty.",
            "Ihre Instanzliste ist leer.",
            "您的实例列表为空。"
        ),
    )
    .hint(tr!(
        "Add one with `kaeso instance add <address>`, or sign in right away with `kaeso login <address>`.",
        "Fügen Sie eine mit `kaeso instance add <Adresse>` hinzu oder melden Sie sich gleich mit `kaeso login <Adresse>` an.",
        "用 `kaeso instance add <地址>` 添加，或直接用 `kaeso login <地址>` 登录。"
    ))
}

impl Ctx {
    // --instance or KAESO_INSTANCE first, then the list's current instance.
    pub fn target(&self, list: &List) -> Outcome<Instance> {
        if let Some(wanted) = &self.chosen {
            return list.find(wanted).cloned();
        }
        if let Some(current) = list.current() {
            return Ok(current.clone());
        }
        if list.instances.is_empty() {
            return Err(no_instances());
        }
        Err(Failure::new(
            Code::NoInstance,
            tr!(
                "No instance is the current one.",
                "Keine Instanz ist die aktuelle.",
                "尚未设置当前实例。"
            ),
        )
        .hint(tr!(
            "Choose one with `kaeso instance use <instance>`, or name one with --instance or {INSTANCE_VAR}.",
            "Wählen Sie eine mit `kaeso instance use <Instanz>` oder nennen Sie eine mit --instance oder {INSTANCE_VAR}.",
            "用 `kaeso instance use <实例>` 选择，或通过 --instance 或 {INSTANCE_VAR} 指定。"
        )))
    }

    pub fn api(&self) -> Outcome<Api> {
        let instance = self.target(&self.store.load()?)?;
        Ok(Api::new(self.http.clone(), instance, self.vault.clone()))
    }

    fn signed_in(&self, instance: &Instance) -> Outcome<bool> {
        Ok(self.vault.get(instance.id)?.is_some())
    }
}

// An instance nobody named is called after its host, which is then said once.
fn titled(instance: &Instance) -> String {
    let host = instance.host();
    if instance.name == host {
        host
    } else {
        format!("{} ({host})", instance.name)
    }
}

fn instance_json(instance: &Instance, current: Option<Uuid>, signed_in: bool) -> Value {
    json!({
        "id": instance.id,
        "name": instance.name,
        "url": instance.origin(),
        "current": current == Some(instance.id),
        "signed_in": signed_in,
        "added_at": instance.added_at.format(&time::format_description::well_known::Rfc3339).ok(),
        "last_opened_at": instance
            .last_opened_at
            .and_then(|t| t.format(&time::format_description::well_known::Rfc3339).ok()),
    })
}

fn string<'a>(matches: &'a ArgMatches, name: &str) -> &'a str {
    matches.get_one::<String>(name).map_or("", String::as_str)
}

async fn add_instance(
    ctx: &Ctx,
    raw: &str,
    name: Option<&str>,
    switch: bool,
) -> Outcome<(Instance, bool)> {
    let url = address::normalize(raw)?;
    let name = name.map(valid_name).transpose()?;
    if let Some(known) = ctx.store.load()?.of_origin(&url).cloned() {
        return Ok((known, false));
    }
    let methods = api::probe(&ctx.http, &url).await?;
    if methods.setup_required {
        let origin = address::origin(&url);
        ctx.out.progress(&tr!(
            "This instance isn't set up yet; open {origin} to create its first account.",
            "Diese Instanz ist noch nicht eingerichtet; öffnen Sie {origin}, um ihr erstes Konto anzulegen.",
            "此实例尚未完成设置；请打开 {origin} 创建第一个账户。"
        ));
    }
    ctx.store.change(|list| {
        if let Some(known) = list.of_origin(&url).cloned() {
            return Ok((known, false));
        }
        let used = |name: &str| {
            let lower = name.to_lowercase();
            list.instances
                .iter()
                .any(|i| i.name.to_lowercase() == lower)
        };
        let name = match name {
            Some(name) if used(&name) => return Err(taken(&name)),
            Some(name) => name,
            None => {
                let suggested = address::suggested_name(&url);
                let label = address::label(&url);
                match (used(&suggested), used(&label)) {
                    (false, _) => suggested,
                    (true, false) => label,
                    (true, true) => return Err(taken(&label)),
                }
            }
        };
        let instance = Instance {
            id: Uuid::now_v7(),
            name,
            url: url.clone(),
            added_at: OffsetDateTime::now_utc()
                .replace_nanosecond(0)
                .unwrap_or_else(|_| OffsetDateTime::now_utc()),
            last_opened_at: None,
            extra: serde_json::Map::new(),
        };
        // With nothing chosen before, there is no choice to keep.
        if switch || list.instances.is_empty() {
            list.current = Some(instance.id);
        }
        list.instances.push(instance.clone());
        Ok((instance, true))
    })
}

async fn instance_add(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let name = matches.get_one::<String>("name").map(String::as_str);
    let switch = !matches.get_flag("no-use");
    let (instance, added) = add_instance(ctx, string(matches, "address"), name, switch).await?;
    let list = ctx.store.load()?;
    let (name, it) = (&instance.name, titled(&instance));
    let first = if added {
        tr!("Added {it}.", "{it} hinzugefügt.", "已添加 {it}。")
    } else {
        tr!(
            "{it} is already in your list.",
            "{it} steht bereits in Ihrer Liste.",
            "{it}已在您的列表中。"
        )
    };
    let signed_in = ctx.signed_in(&instance)?;
    let mut text = ctx.out.done(&first);
    if !signed_in {
        text.push('\n');
        text.push_str(&tr!(
            "Sign in with `kaeso login`.",
            "Melden Sie sich mit `kaeso login` an.",
            "请用 `kaeso login` 登录。"
        ));
        if list.current != Some(instance.id) {
            text = text.replace("`kaeso login`", &format!("`kaeso login \"{name}\"`"));
        }
    }
    let mut data = instance_json(&instance, list.current, signed_in);
    if let Some(object) = data.as_object_mut() {
        object.insert("added".into(), json!(added));
    }
    Ok(Reply { data, text })
}

fn instance_list(ctx: &Ctx) -> Outcome<Reply> {
    let list = ctx.store.load()?;
    let now = OffsetDateTime::now_utc();
    let mut rows = Vec::new();
    let mut data = Vec::new();
    for instance in &list.instances {
        let signed_in = ctx.signed_in(instance)?;
        let current = list.current == Some(instance.id);
        rows.push(vec![
            if current {
                "*".to_owned()
            } else {
                String::new()
            },
            instance.name.clone(),
            instance.origin(),
            if signed_in {
                tr!("yes", "ja", "是")
            } else {
                tr!("no", "nein", "否")
            },
            instance
                .last_opened_at
                .map_or_else(|| "-".to_owned(), |t| ago(t, now)),
        ]);
        data.push(instance_json(instance, list.current, signed_in));
    }
    let text = if rows.is_empty() {
        tr!(
            "Your instance list is empty. Add one with `kaeso instance add <address>`.",
            "Ihre Instanzliste ist leer. Fügen Sie eine mit `kaeso instance add <Adresse>` hinzu.",
            "您的实例列表为空。请用 `kaeso instance add <地址>` 添加。"
        )
    } else {
        ctx.out.table(
            &[
                String::new(),
                tr!("NAME", "NAME", "名称"),
                tr!("ADDRESS", "ADRESSE", "地址"),
                tr!("SIGNED IN", "ANGEMELDET", "已登录"),
                tr!("LAST USED", "ZULETZT GENUTZT", "上次使用"),
            ],
            &rows,
            &Cut::name_at(1, 5),
        )
    };
    Ok(Reply {
        data: json!({ "instances": data, "file": ctx.store.path() }),
        text,
    })
}

fn instance_use(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let instance = ctx.store.change(|list| {
        let id = list.find(string(matches, "target"))?.id;
        list.current = Some(id);
        let opened = OffsetDateTime::now_utc().replace_nanosecond(0).ok();
        for instance in &mut list.instances {
            if instance.id == id {
                instance.last_opened_at = opened;
            }
        }
        list.find(&id.to_string()).cloned()
    })?;
    let it = titled(&instance);
    Ok(Reply {
        data: instance_json(&instance, Some(instance.id), ctx.signed_in(&instance)?),
        text: ctx.out.done(&tr!(
            "Now using {it}.",
            "Jetzt aktiv: {it}.",
            "当前实例已切换为 {it}。"
        )),
    })
}

fn instance_rename(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let name = valid_name(string(matches, "name"))?;
    let (instance, old, current) = ctx.store.change(|list| {
        let id = list.find(string(matches, "target"))?.id;
        let lower = name.to_lowercase();
        if list
            .instances
            .iter()
            .any(|i| i.id != id && i.name.to_lowercase() == lower)
        {
            return Err(taken(&name));
        }
        let current = list.current;
        let Some(found) = list.instances.iter_mut().find(|i| i.id == id) else {
            return Err(Failure::failed(String::new()));
        };
        let old = std::mem::replace(&mut found.name, name.clone());
        Ok((found.clone(), old, current))
    })?;
    Ok(Reply {
        data: instance_json(&instance, current, ctx.signed_in(&instance)?),
        text: ctx.out.done(&tr!(
            "{old} is now called {name}.",
            "{old} heißt jetzt {name}.",
            "{old} 已重命名为 {name}。"
        )),
    })
}

fn taken(name: &str) -> Failure {
    Failure::new(
        Code::Conflict,
        tr!(
            "Another instance is already called \"{name}\".",
            "Eine andere Instanz heißt bereits „{name}“.",
            "已有另一个实例名为“{name}”。"
        ),
    )
    .hint(tr!(
        "Choose another name; `kaeso instance list` shows the ones in use.",
        "Wählen Sie einen anderen Namen; `kaeso instance list` zeigt die vergebenen.",
        "请换一个名称；`kaeso instance list` 可查看已用名称。"
    ))
}

// An agent's sign-in reaches only the organizations its person allowed; a person in none needs
// an invitation.
fn no_org_hint() -> String {
    tr!(
        "Sign in again with `kaeso login` and allow an organization, or ask to be invited to one.",
        "Melden Sie sich mit `kaeso login` neu an und erlauben Sie eine Organisation, oder lassen Sie sich in eine einladen.",
        "请用 `kaeso login` 重新登录并允许访问某个组织，或请求被邀请加入一个组织。"
    )
}

pub(crate) fn confirmed(question: &str) -> Outcome<bool> {
    let mut stderr = std::io::stderr();
    let choices = tr!("[y/N]", "[j/N]", "[y/N]");
    let _ = write!(stderr, "{question} {choices} ");
    let _ = stderr.flush();
    let mut answer = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(|e| Failure::failed(e.to_string()))?;
    Ok(matches!(
        answer.trim().to_lowercase().as_str(),
        "y" | "yes" | "j" | "ja" | "是" | "shi"
    ))
}

async fn end_sign_in(ctx: &Ctx, instance: &Instance) -> Outcome<bool> {
    let _lock = ctx.vault.lock()?;
    let Some((stored, _)) = ctx.vault.get(instance.id)? else {
        return Ok(false);
    };
    ctx.vault.remove(instance.id)?;
    // The sign-in is gone from this machine either way; an instance that can't be reached keeps
    // it until it expires, which the person can end in the console under Agents.
    if oauth::revoke(&ctx.http, &instance.url, &stored)
        .await
        .is_err()
    {
        let host = instance.host();
        ctx.out.progress(&tr!(
            "{host} couldn't be told; the sign-in is removed here and ends there on its own, or under Agents in the console.",
            "{host} war nicht erreichbar; die Anmeldung ist hier entfernt und endet dort von selbst oder in der Konsole unter Agenten.",
            "未能通知 {host}；登录信息已从本机移除，该登录会在实例上自行过期，也可在控制台的“智能体”中结束。"
        ));
    }
    Ok(true)
}

async fn instance_remove(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let instance = ctx.store.load()?.find(string(matches, "target"))?.clone();
    let it = titled(&instance);
    if ctx.out.interactive && !matches.get_flag("yes") {
        let question = tr!(
            "Remove {it} from your list and sign out of it?",
            "{it} von Ihrer Liste nehmen und sich dort abmelden?",
            "要从列表中移除 {it}并退出登录吗？"
        );
        if !confirmed(&question)? {
            return Err(Failure::new(
                Code::Cancelled,
                tr!(
                    "Nothing was removed.",
                    "Nichts wurde entfernt.",
                    "未移除任何内容。"
                ),
            )
            .hint(tr!(
                "Answer y to remove it, or pass --yes to skip the question.",
                "Antworten Sie mit j, um sie zu entfernen, oder übergeben Sie --yes, um die Frage zu überspringen.",
                "输入 y 即可移除，或传入 --yes 跳过询问。"
            )));
        }
    }
    end_sign_in(ctx, &instance).await?;
    ctx.store.change(|list| {
        list.instances.retain(|i| i.id != instance.id);
        if list.current == Some(instance.id) {
            list.current = None;
        }
        Ok(())
    })?;
    let list = ctx.store.load()?;
    let mut text = ctx
        .out
        .done(&tr!("Removed {it}.", "{it} entfernt.", "已移除 {it}。"));
    if list.current.is_none() && !list.instances.is_empty() {
        text.push('\n');
        text.push_str(&tr!(
            "No instance is the current one now; choose one with `kaeso instance use <instance>`.",
            "Jetzt ist keine Instanz die aktuelle; wählen Sie eine mit `kaeso instance use <Instanz>`.",
            "现在没有当前实例；请用 `kaeso instance use <实例>` 选择一个。"
        ));
    }
    Ok(Reply {
        data: json!({ "removed": instance_json(&instance, None, false) }),
        text,
    })
}

fn instance_current(ctx: &Ctx) -> Outcome<Reply> {
    let list = ctx.store.load()?;
    let instance = ctx.target(&list)?;
    let signed_in = ctx.signed_in(&instance)?;
    let state = if signed_in {
        tr!("signed in", "angemeldet", "已登录")
    } else {
        tr!("not signed in", "nicht angemeldet", "未登录")
    };
    Ok(Reply {
        data: instance_json(&instance, list.current, signed_in),
        text: format!(
            "{} {}\n{}",
            ctx.out.bold(&instance.name),
            ctx.out.dim(&format!("({state})")),
            instance.origin()
        ),
    })
}

fn place_name(place: Place) -> String {
    match place {
        Place::Keyring => keyring_name(),
        Place::File => tr!(
            "a file only you can read",
            "einer nur für Sie lesbaren Datei",
            "仅您可读的文件"
        ),
    }
}

async fn login(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let (instance, place) = sign_in(
        ctx,
        matches.get_one::<String>("target").map(String::as_str),
        matches.get_flag("device"),
        matches.get_flag("no-browser"),
    )
    .await?;
    let named = matches.contains_id("target");
    let instance = ctx.store.change(|list| {
        let Some(found) = list.instances.iter_mut().find(|i| i.id == instance.id) else {
            return Ok(instance.clone());
        };
        found.last_opened_at = OffsetDateTime::now_utc().replace_nanosecond(0).ok();
        let found = found.clone();
        if named {
            list.current = Some(found.id);
        }
        Ok(found)
    })?;
    let api = Api::stored(ctx.http.clone(), instance.clone(), ctx.vault.clone());
    let me: Value = api.get("me").await?;
    let who = person(&me);
    let it = titled(&instance);
    let kept = place_name(place);
    Ok(Reply {
        data: json!({
            "instance": instance_json(&instance, ctx.store.load()?.current, true),
            "user": user_json(&me),
            "credential_store": place.name(),
        }),
        text: format!(
            "{}\n{}",
            ctx.out.done(&tr!(
                "Signed in to {it} as {who}.",
                "Bei {it} als {who} angemeldet.",
                "已以 {who} 的身份登录 {it}。"
            )),
            ctx.out.dim(&tr!(
                "The sign-in is kept in {kept}.",
                "Die Anmeldung liegt in {kept}.",
                "登录信息保存在{kept}中。"
            ))
        ),
    })
}

// Signs in to `wanted`, an instance of the list or the address of a new one that is added
// first, or to the current one, and keeps the sign-in.
pub(crate) async fn sign_in(
    ctx: &Ctx,
    wanted: Option<&str>,
    device: bool,
    no_browser: bool,
) -> Outcome<(Instance, Place)> {
    let list = ctx.store.load()?;
    let instance = match wanted {
        Some(wanted) => match list.find(wanted) {
            Ok(found) => found.clone(),
            Err(unknown) => match address::normalize(wanted) {
                Ok(_) if wanted.contains(['.', ':']) || wanted == "localhost" => {
                    add_instance(ctx, wanted, None, true).await?.0
                }
                // A single word is a host on the local network only if Kaeso answers there.
                Ok(_) => {
                    add_instance(ctx, wanted, None, true)
                        .await
                        .map_err(|_| unknown)?
                        .0
                }
                Err(_) => return Err(unknown),
            },
        },
        None => ctx.target(&list)?,
    };
    let name = instance.name.clone();
    // A demo refuses every change, and with it the sign-in of a command. An instance that
    // doesn't answer here is for the sign-in itself to report.
    if api::probe(&ctx.http, &instance.url)
        .await
        .is_ok_and(|methods| methods.demo)
    {
        let origin = instance.origin();
        return Err(Failure::new(
            Code::PermissionDenied,
            tr!(
                "{name} is a read-only demo, which kaeso can't sign in to.",
                "{name} ist eine schreibgeschützte Demo, bei der sich kaeso nicht anmelden kann.",
                "{name} 是只读演示，kaeso 无法登录。"
            ),
        )
        .hint(tr!(
            "Open {origin} in a browser to look around, or start a Kaeso of your own with `kaeso up`.",
            "Öffnen Sie {origin} im Browser, um sich umzusehen, oder starten Sie mit `kaeso up` ein eigenes Kaeso.",
            "请在浏览器中打开 {origin} 浏览，或用 `kaeso up` 启动您自己的 Kaeso。"
        )));
    }
    let credential = if device {
        let device = oauth::device(&ctx.http, &instance.url).await?;
        let (address, code) = (&device.verification_uri, &device.user_code);
        ctx.out.progress(&tr!(
            "To sign in to {name}, open {address} on any device and enter this code:\n\n    {code}\n\nWaiting for you to confirm there…",
            "Um sich bei {name} anzumelden, öffnen Sie {address} auf einem beliebigen Gerät und geben Sie diesen Code ein:\n\n    {code}\n\nWarte auf Ihre Bestätigung dort …",
            "要登录 {name}，请在任意设备上打开 {address} 并输入此验证码：\n\n    {code}\n\n正在等待您在该页面确认…"
        ));
        ctx.out.event(&json!({
            "event": "device_code",
            "user_code": device.user_code,
            "verification_uri": device.verification_uri,
            "verification_uri_complete": device.verification_uri_complete,
            "expires_in": device.expires_in,
        }));
        device.finish(&ctx.http, &instance.url).await?
    } else {
        let browser = oauth::browser(&ctx.http, &instance.url).await?;
        let address = browser.authorize_url.to_string();
        let opened = !no_browser && ctx.out.interactive && crate::browser::open(&address);
        if opened {
            ctx.out.progress(&tr!(
                "Your browser opens to sign in to {name}. If it doesn't, open this address:\n\n    {address}\n\nWaiting for you to confirm there…",
                "Ihr Browser öffnet sich für die Anmeldung bei {name}. Falls nicht, öffnen Sie diese Adresse:\n\n    {address}\n\nWarte auf Ihre Bestätigung dort …",
                "浏览器即将打开以登录 {name}。如未打开，请访问此地址：\n\n    {address}\n\n正在等待您在该页面确认…"
            ));
        } else {
            ctx.out.progress(&tr!(
                "To sign in to {name}, open this address in a browser on this machine:\n\n    {address}\n\nWaiting for you to confirm there… On another machine, use `kaeso login --device`.",
                "Um sich bei {name} anzumelden, öffnen Sie diese Adresse in einem Browser auf diesem Rechner:\n\n    {address}\n\nWarte auf Ihre Bestätigung dort … Auf einem anderen Rechner nutzen Sie `kaeso login --device`.",
                "要登录 {name}，请在本机浏览器中打开此地址：\n\n    {address}\n\n正在等待您在该页面确认…如在其他机器上，请使用 `kaeso login --device`。"
            ));
        }
        ctx.out
            .event(&json!({ "event": "authorize_url", "url": address }));
        browser.finish(&ctx.http, &instance.url).await?
    };
    let place = {
        let _lock = ctx.vault.lock()?;
        let earlier = ctx.vault.get(instance.id)?;
        let place = ctx.vault.put(instance.id, &credential)?;
        if let Some((earlier, _)) = earlier {
            let _ = oauth::revoke(&ctx.http, &instance.url, &earlier).await;
        }
        place
    };
    Ok((instance, place))
}

async fn logout(ctx: &Ctx) -> Outcome<Reply> {
    let instance = ctx.target(&ctx.store.load()?)?;
    let was = end_sign_in(ctx, &instance).await?;
    let it = titled(&instance);
    let text = if was {
        ctx.out.done(&tr!(
            "Signed out of {it}.",
            "Bei {it} abgemeldet.",
            "已退出 {it}。"
        ))
    } else {
        tr!(
            "You weren't signed in to {it}.",
            "Sie waren bei {it} nicht angemeldet.",
            "您本来就未登录 {it}。"
        )
    };
    Ok(Reply {
        data: json!({ "instance": instance_json(&instance, ctx.store.load()?.current, false), "signed_out": was }),
        text,
    })
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn person(me: &Value) -> String {
    match (text(me, "name"), text(me, "email")) {
        (name, "") => name.to_owned(),
        ("", email) => email.to_owned(),
        (name, email) => format!("{name} <{email}>"),
    }
}

fn user_json(me: &Value) -> Value {
    json!({
        "id": me.get("id"),
        "name": me.get("name"),
        "email": me.get("email"),
        "is_instance_admin": me.get("is_instance_admin"),
    })
}

pub(crate) async fn memberships(api: &Api) -> Outcome<Vec<Value>> {
    // The gateway refuses an API key here in its own words; a key has no account to list.
    let reply: Value = api.get("me/memberships").await.map_err(|e| {
        if !api.uses_api_key() || e.code != Code::PermissionDenied {
            return e;
        }
        let name = &api.instance().name;
        Failure {
            message: tr!(
                "The key in {TOKEN_VAR} belongs to one organization and can't list the organizations of an account.",
                "Der Schlüssel in {TOKEN_VAR} gehört zu einer Organisation und kann die Organisationen eines Kontos nicht auflisten.",
                "{TOKEN_VAR} 中的密钥属于单个组织，无法列出账户的组织。"
            ),
            hint: Some(tr!(
                "Unset {TOKEN_VAR} and sign in with `kaeso login --instance \"{name}\"` to see your organizations.",
                "Entfernen Sie {TOKEN_VAR} und melden Sie sich mit `kaeso login --instance \"{name}\"` an, um Ihre Organisationen zu sehen.",
                "请取消 {TOKEN_VAR} 并用 `kaeso login --instance \"{name}\"` 登录，以查看您的组织。"
            )),
            ..e
        }
    })?;
    Ok(reply
        .get("data")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

// The built-in roles are named as the console names them; a custom role keeps the name it was given.
fn role(membership: &Value) -> String {
    let Some(role) = membership.get("role") else {
        return String::new();
    };
    if text(role, "kind") != "builtin" {
        return text(role, "name").to_owned();
    }
    match text(role, "id") {
        "owner" => tr!("Owner", "Inhaber", "所有者"),
        "admin" => tr!("Admin", "Admin", "管理员"),
        "member" => tr!("Member", "Mitglied", "成员"),
        "developer" => tr!("Developer", "Entwickler", "开发者"),
        "billing" => tr!("Billing", "Abrechnung", "财务"),
        "auditor" => tr!("Auditor", "Prüfer", "审计员"),
        _ => text(role, "name").to_owned(),
    }
}

async fn whoami(ctx: &Ctx) -> Outcome<Reply> {
    let api = ctx.api()?;
    let instance = api.instance().clone();
    let place = if api.uses_environment_token() {
        None
    } else {
        match ctx.vault.get(instance.id)? {
            Some((_, place)) => Some(place),
            None => return Err(api::not_signed_in(&instance)),
        }
    };
    let me: Value = api.get("me").await?;
    let orgs = memberships(&api).await?;
    let through = place.map_or_else(|| TOKEN_VAR.to_owned(), place_name);
    let mut rows = vec![
        (tr!("Instance", "Instanz", "实例"), titled(&instance)),
        (
            tr!("Sign-in kept in", "Anmeldung liegt in", "登录信息保存于"),
            through,
        ),
    ];
    if !orgs.is_empty() {
        let names: Vec<String> = orgs
            .iter()
            .map(|m| format!("{} ({})", text(m, "org_name"), role(m)))
            .collect();
        rows.push((
            tr!("Organizations", "Organisationen", "组织"),
            names.join(", "),
        ));
    }
    let widest = rows
        .iter()
        .map(|(label, _)| label.width())
        .max()
        .unwrap_or(0);
    let mut lines = vec![ctx.out.bold(&person(&me))];
    for (label, value) in rows {
        let gap = " ".repeat(widest.saturating_sub(label.width()) + 2);
        lines.push(format!("{}{gap}{value}", ctx.out.dim(&label)));
    }
    Ok(Reply {
        data: json!({
            "instance": instance_json(&instance, ctx.store.load()?.current, true),
            "user": user_json(&me),
            "credential_store": place.map_or("environment", Place::name),
            "organizations": orgs.iter().map(org_json).collect::<Vec<_>>(),
        }),
        text: lines.join("\n"),
    })
}

fn org_json(membership: &Value) -> Value {
    json!({
        "id": membership.get("org_id"),
        "name": membership.get("org_name"),
        "state": membership.get("org_state"),
        "role": membership.get("role"),
    })
}

async fn org_list(ctx: &Ctx) -> Outcome<Reply> {
    let api = ctx.api()?;
    let orgs = memberships(&api).await?;
    let rows: Vec<Vec<String>> = orgs
        .iter()
        .map(|m| {
            let mut name = text(m, "org_name").to_owned();
            if text(m, "org_state") == "scheduled_for_deletion" {
                name.push_str(&tr!(
                    " (scheduled for deletion)",
                    " (zur Löschung vorgesehen)",
                    "（已计划删除）"
                ));
            }
            vec![name, role(m), text(m, "org_id").to_owned()]
        })
        .collect();
    let name = &api.instance().name;
    let text = if rows.is_empty() {
        let hint = no_org_hint();
        tr!(
            "This sign-in sees no organization on {name}.\n{hint}",
            "Diese Anmeldung sieht auf {name} keine Organisation.\n{hint}",
            "此登录在 {name} 上看不到任何组织。\n{hint}"
        )
    } else {
        ctx.out.table(
            &[
                tr!("NAME", "NAME", "名称"),
                tr!("ROLE", "ROLLE", "角色"),
                "ID".to_owned(),
            ],
            &rows,
            &Cut::name_at(0, 3),
        )
    };
    Ok(Reply {
        data: json!({ "organizations": orgs.iter().map(org_json).collect::<Vec<_>>() }),
        text,
    })
}

// A resource in an organization is named with --org, by name or id; someone in one
// organization never has to say which.
fn is_id(orgs: &[Value], id: &str) -> bool {
    orgs.iter().any(|m| text(m, "org_id") == id)
        || !orgs
            .iter()
            .any(|m| text(m, "org_name").to_lowercase() == id.to_lowercase())
}

pub async fn org_id(api: &Api, wanted: Option<&str>) -> Outcome<String> {
    // A platform key or a narrow sign-in may list projects without seeing memberships, so
    // an id is taken as given unless it is only the name of another organization.
    let id = wanted.filter(|w| w.starts_with("org_"));
    let orgs = match (memberships(api).await, id) {
        (Ok(orgs), _) => orgs,
        (Err(_), Some(id)) => return Ok(id.to_owned()),
        (Err(e), None)
            if api.uses_api_key() && e.code == Code::PermissionDenied && wanted.is_some() =>
        {
            return Err(Failure {
                hint: Some(tr!(
                    "Name the organization by its id, as in `--org org_…`.",
                    "Nennen Sie die Organisation über ihre ID, etwa `--org org_…`.",
                    "请按 ID 指定组织，例如 `--org org_…`。"
                )),
                ..e
            });
        }
        (Err(e), None) => return Err(e),
    };
    if let Some(id) = id
        && is_id(&orgs, id)
    {
        return Ok(id.to_owned());
    }
    let list_hint = tr!(
        "`kaeso org list` shows the organizations and their ids.",
        "`kaeso org list` zeigt die Organisationen und ihre IDs.",
        "`kaeso org list` 可查看组织及其 ID。"
    );
    let found: Vec<&Value> = match wanted {
        Some(wanted) => orgs
            .iter()
            .filter(|m| text(m, "org_name").to_lowercase() == wanted.to_lowercase())
            .collect(),
        None => orgs.iter().collect(),
    };
    match (found.as_slice(), wanted) {
        ([one], _) => Ok(text(one, "org_id").to_owned()),
        ([], Some(wanted)) => Err(Failure::new(
            Code::NotFound,
            tr!(
                "No organization is called \"{wanted}\" here.",
                "Keine Organisation heißt hier „{wanted}“.",
                "这里没有名为“{wanted}”的组织。"
            ),
        )
        .hint(list_hint)),
        ([], None) => Err(Failure::new(
            Code::NotFound,
            tr!(
                "This sign-in sees no organization.",
                "Diese Anmeldung sieht keine Organisation.",
                "此登录看不到任何组织。"
            ),
        )
        .hint(no_org_hint())),
        (_, Some(wanted)) => Err(Failure::usage(tr!(
            "More than one organization is called \"{wanted}\".",
            "Mehr als eine Organisation heißt „{wanted}“.",
            "有多个组织名为“{wanted}”。"
        ))
        .hint(tr!(
            "Pass its id to --org. {list_hint}",
            "Übergeben Sie --org ihre ID. {list_hint}",
            "请将其 ID 传给 --org。{list_hint}"
        ))),
        (_, None) => Err(Failure::usage(tr!(
            "You belong to more than one organization; say which with --org.",
            "Sie gehören mehreren Organisationen an; nennen Sie mit --org die gewünschte.",
            "您属于多个组织；请用 --org 指定。"
        ))
        .hint(list_hint)),
    }
}

async fn project_list(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let api = ctx.api()?;
    let org = org_id(&api, matches.get_one::<String>("org").map(String::as_str)).await?;
    let mut query = Vec::new();
    if matches.get_flag("archived") {
        query.push(("include_archived", "true".to_owned()));
    }
    let limit = matches.get_one::<usize>("limit").copied();
    let projects = api
        .list(&format!("orgs/{org}/projects"), &query, limit)
        .await?;
    let rows: Vec<Vec<String>> = projects
        .iter()
        .map(|p| {
            let mut name = text(p, "name").to_owned();
            if p.get("archived_at").is_some_and(|at| !at.is_null()) {
                name.push_str(&tr!(" (archived)", " (archiviert)", "（已归档）"));
            }
            vec![
                name,
                text(p, "created_at").chars().take(10).collect(),
                text(p, "id").to_owned(),
            ]
        })
        .collect();
    let text = if rows.is_empty() {
        tr!(
            "This organization has no projects you can see.",
            "Diese Organisation hat keine Projekte, die Sie sehen können.",
            "此组织中没有您可见的项目。"
        )
    } else {
        ctx.out.table(
            &[
                tr!("NAME", "NAME", "名称"),
                tr!("CREATED", "ERSTELLT", "创建时间"),
                "ID".to_owned(),
            ],
            &rows,
            &Cut::name_at(0, 3),
        )
    };
    Ok(Reply {
        data: json!({ "organization": org, "projects": projects }),
        text,
    })
}

fn completions(matches: &ArgMatches) -> Reply {
    let mut script = Vec::new();
    if let Some(shell) = matches.get_one::<clap_complete::Shell>("shell") {
        clap_complete::generate(*shell, &mut cli::build(), "kaeso", &mut script);
    }
    let script = String::from_utf8_lossy(&script).trim_end().to_owned();
    Reply {
        data: json!({ "script": script }),
        text: script,
    }
}

async fn resource(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    match crate::resources::run(ctx, matches).await {
        Some(reply) => reply,
        None => Err(Failure::usage(String::new())),
    }
}

pub async fn run(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    match matches.subcommand() {
        Some(("instance", sub)) => match sub.subcommand() {
            Some(("add", m)) => instance_add(ctx, m).await,
            Some(("list", _)) => instance_list(ctx),
            Some(("use", m)) => instance_use(ctx, m),
            Some(("rename", m)) => instance_rename(ctx, m),
            Some(("remove", m)) => instance_remove(ctx, m).await,
            _ => instance_current(ctx),
        },
        Some(("login", m)) => login(ctx, m).await,
        Some(("logout", _)) => logout(ctx).await,
        Some(("whoami", _)) => whoami(ctx).await,
        Some(("setup", m)) => crate::setup::run(ctx, m).await,
        Some(("org", sub)) if sub.subcommand_name() == Some("list") => org_list(ctx).await,
        Some(("project", sub)) => match sub.subcommand() {
            Some(("list", m)) => project_list(ctx, m).await,
            _ => resource(ctx, matches).await,
        },
        Some(("completions", m)) => Ok(completions(m)),
        Some(("upgrade", m)) => crate::upgrade::run(ctx, m).await,
        Some(("man", m)) => crate::release::man(m),
        Some((name, m)) if crate::local::handles(name) => crate::local::run(ctx, name, m).await,
        _ => resource(ctx, matches).await,
    }
}

#[cfg(test)]
mod tests {
    use super::is_id;
    use serde_json::json;

    #[test]
    fn an_id_among_the_memberships_wins_over_an_organization_named_like_it() {
        let orgs = [
            json!({ "org_id": "org_a", "org_name": "Northwind" }),
            json!({ "org_id": "org_b", "org_name": "ORG_A" }),
        ];
        assert!(is_id(&orgs, "org_a"));
        assert!(is_id(&orgs, "org_unseen"));
        assert!(!is_id(&orgs[1..], "org_a"));
    }
}
