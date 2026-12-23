use std::io::Write;

use clap::{Arg, ArgAction, ArgMatches, Command};
use reqwest::Method;
use serde_json::Value;

use super::engine::parsed;
use crate::api::unreachable;
use crate::cli;
use crate::commands::Ctx;
use crate::error::{Failure, Outcome};
use crate::i18n::tr;
use crate::output::Reply;

const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];
// What the help names as examples of a path.
pub const PATHS: [&str; 2] = ["me", "me/keys"];

pub fn command() -> Command {
    cli::command(
        "api",
        tr!(
            "Call any Platform API endpoint of the instance, signed in as you",
            "Einen beliebigen Endpunkt der Platform API der Instanz aufrufen, mit Ihrer Anmeldung",
            "以您的登录身份调用实例的任意 Platform API 端点"
        ),
    )
    .arg(
        cli::positional(
            "method",
            tr!("METHOD", "METHODE", "方法"),
            tr!(
                "The HTTP method: get, post, put, patch or delete",
                "Die HTTP-Methode: get, post, put, patch oder delete",
                "HTTP 方法：get、post、put、patch 或 delete"
            ),
        )
        .required(true)
        .ignore_case(true)
        .value_parser(METHODS),
    )
    .arg(
        cli::positional(
            "path",
            tr!("PATH", "PFAD", "路径"),
            tr!(
                "The path below /platform/v1, such as {a} or {b}",
                "Der Pfad unterhalb von /platform/v1, etwa {a} oder {b}",
                "/platform/v1 之下的路径，如 {a} 或 {b}",
                a = PATHS[0],
                b = PATHS[1]
            ),
        )
        .required(true),
    )
    .arg(
        Arg::new("query")
            .long("query")
            .short('q')
            .value_name(tr!("NAME=VALUE", "NAME=WERT", "名称=值"))
            .action(ArgAction::Append)
            .help_heading(cli::options())
            .help(tr!(
                "A query parameter; repeat it for more",
                "Ein Abfrageparameter; für weitere wiederholen",
                "查询参数；可重复使用"
            )),
    )
    .arg(
        Arg::new("body")
            .long("body")
            .value_name("JSON")
            .help_heading(cli::options())
            .help(tr!(
                "The JSON to send: text, @FILE for a file or - for standard input",
                "Das JSON, das gesendet wird: Text, @DATEI für eine Datei oder - für die Standardeingabe",
                "要发送的 JSON：文本、@文件 或 -（标准输入）"
            )),
    )
    .arg(
        Arg::new("output")
            .long("output")
            .short('o')
            .value_name(tr!("FILE", "DATEI", "文件"))
            .help_heading(cli::options())
            .help(tr!(
                "Write the answer to this file instead of printing it",
                "Die Antwort in diese Datei schreiben, statt sie auszugeben",
                "将响应写入此文件而不是打印"
            )),
    )
}

// The path as the API client joins it: below `platform/v1/`, however it was written.
pub fn below(path: &str) -> &str {
    let path = path.trim_start_matches('/');
    path.strip_prefix("platform/v1/").unwrap_or(path)
}

pub fn pair(text: &str) -> Outcome<(&str, String)> {
    match text.split_once('=') {
        Some((name, value)) if !name.is_empty() => Ok((name, value.to_owned())),
        _ => Err(Failure::usage(tr!(
            "--query takes NAME=VALUE, not {text}.",
            "--query erwartet NAME=WERT, nicht {text}.",
            "--query 需要 名称=值 的形式，而不是 {text}。"
        ))),
    }
}

pub async fn run(ctx: &Ctx, matches: &ArgMatches) -> Outcome<Reply> {
    let method = matches
        .get_one::<String>("method")
        .and_then(|m| Method::from_bytes(m.to_ascii_uppercase().as_bytes()).ok())
        .unwrap_or(Method::GET);
    let path = matches
        .get_one::<String>("path")
        .map(|p| below(p))
        .unwrap_or_default();
    let query = matches
        .get_many::<String>("query")
        .into_iter()
        .flatten()
        .map(|q| pair(q))
        .collect::<Outcome<Vec<_>>>()?;
    let body = match matches.get_one::<String>("body") {
        Some(text) => Some(parsed("body", text)?),
        None => None,
    };
    let api = ctx.api()?;
    let reply = api.open(method, path, &query, body.as_ref(), None).await?;
    let bytes = reply
        .bytes()
        .await
        .map_err(|e| unreachable(&api.instance().url, &e))?;
    if let Some(file) = matches.get_one::<String>("output") {
        let to = std::path::Path::new(file);
        std::fs::write(to, &bytes).map_err(|e| Failure::file(to, &e))?;
        let count = bytes.len();
        return Ok(Reply {
            data: serde_json::json!({ "output": file, "bytes": count }),
            text: ctx.out.done(&tr!(
                "Wrote {count} bytes to {file}.",
                "{count} Bytes nach {file} geschrieben.",
                "已将 {count} 字节写入 {file}。"
            )),
        });
    }
    if bytes.is_empty() {
        return Ok(Reply {
            data: Value::Null,
            text: ctx.out.done(&tr!("Done.", "Erledigt.", "已完成。")),
        });
    }
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(data) => Ok(Reply {
            text: crate::output::json_text(&format!("{data:#}")).into_owned(),
            data,
        }),
        // Exports are JSON Lines or CSV; they go out as they came, in --json too.
        Err(_) => {
            let mut stdout = crate::output::raw_stdout();
            stdout
                .write_all(&bytes)
                .and_then(|()| stdout.flush())
                .map_err(|e| Failure::failed(e.to_string()))?;
            Ok(Reply {
                data: Value::Null,
                text: String::new(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{below, pair};

    #[test]
    fn a_path_is_taken_with_or_without_the_api_prefix() {
        assert_eq!(below("orgs"), "orgs");
        assert_eq!(below("/orgs/org_1"), "orgs/org_1");
        assert_eq!(below("/platform/v1/me/keys"), "me/keys");
    }

    #[test]
    fn a_query_parameter_is_a_name_and_a_value() {
        assert_eq!(pair("limit=5").ok(), Some(("limit", "5".to_owned())));
        assert_eq!(pair("search=a=b").ok(), Some(("search", "a=b".to_owned())));
        assert_eq!(pair("limit").err().map(|f| f.code.exit()), Some(2));
    }
}
