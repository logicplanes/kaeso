use std::time::Duration;

use serde_json::{Value, json};

use crate::error::{Code, Failure, Outcome, Reason};
use crate::files;
use crate::i18n::tr;

use super::docker::{self, Engine};
use super::engine::{self, Kind};
use super::install::Install;

const FILE: &str = "docker.json";
const NAMED_WITHIN: Duration = Duration::from_secs(10);

// One of the Dockers a machine can have, each with volumes of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Home {
    // Of the folder with its volumes. Empty when only another Docker is known not to be the one.
    id: String,
    kind: Option<Kind>,
    context: String,
}

impl Home {
    async fn of(engine: &Engine) -> Home {
        let context = engine::context(NAMED_WITHIN).await;
        Home {
            id: engine.id.clone(),
            kind: Some(engine::kind(&context, Some(engine))),
            context: context.name,
        }
    }

    fn unknown() -> Home {
        Home {
            id: String::new(),
            kind: None,
            context: String::new(),
        }
    }

    fn read(file: &[u8]) -> Home {
        let json: Value = serde_json::from_slice(file).unwrap_or(Value::Null);
        let text = |key: &str| json.get(key).and_then(Value::as_str).unwrap_or_default();
        Home {
            id: text("id").to_owned(),
            kind: Kind::named(text("engine")),
            context: text("context").to_owned(),
        }
    }

    fn write(&self, install: &Install) -> Outcome<()> {
        let json = json!({
            "id": self.id,
            "engine": self.kind.map(Kind::name),
            "context": self.context,
        });
        files::replace(&install.dir.join(FILE), json.to_string().as_bytes())
    }

    // Without where it listens, which often holds the name of the account.
    fn names(&self) -> Value {
        match self.kind {
            Some(kind) => json!({ "engine": kind.name(), "context": self.context }),
            None => Value::Null,
        }
    }
}

pub(super) async fn has_data(install: &Install) -> bool {
    let filter = format!("label=com.docker.compose.project={}", install.project());
    docker::run(None, ["volume", "ls", "-q", "--filter", &filter])
        .await
        .is_ok_and(|ran| !ran.ok() || !ran.out.trim().is_empty())
}

pub(super) async fn remember(install: &Install, engine: &Engine) -> Outcome<()> {
    if engine.id.is_empty() {
        return Ok(());
    }
    Home::of(engine).await.write(install)
}

fn other_docker(install: &Install, holds: &Home, answers: &Home) -> Failure {
    let name = &install.name;
    let title = |home: &Home| home.kind.map_or("Docker", Kind::title);
    let (own, now) = (title(holds), title(answers));
    let message = if own == now || holds.kind.is_none() {
        tr!(
            "The data of Kaeso \"{name}\" is in another Docker than the one that answers now, so nothing was started.",
            "Die Daten von Kaeso „{name}“ liegen in einem anderen Docker als dem, das jetzt antwortet; daher wurde nichts gestartet.",
            "Kaeso“{name}”的数据不在当前响应的 Docker 中，因此未启动任何内容。"
        )
    } else {
        tr!(
            "The data of Kaeso \"{name}\" is in {own}, and {now} answers now, so nothing was started.",
            "Die Daten von Kaeso „{name}“ liegen in {own}, und jetzt antwortet {now}; daher wurde nichts gestartet.",
            "Kaeso“{name}”的数据在 {own} 中，而当前响应的是 {now}，因此未启动任何内容。"
        )
    };
    let back = if holds.context.is_empty() || holds.context == answers.context {
        tr!(
            "Start the Docker it was installed in, then run this again.",
            "Starten Sie das Docker, in dem es installiert wurde, und führen Sie den Befehl erneut aus.",
            "请启动当初安装它的 Docker，然后重新运行。"
        )
    } else {
        let context = &holds.context;
        tr!(
            "Choose that Docker with `docker context use {context}`, then run this again.",
            "Wählen Sie dieses Docker mit `docker context use {context}` und führen Sie den Befehl erneut aus.",
            "请用 `docker context use {context}` 选择该 Docker，然后重新运行。"
        )
    };
    let gone = tr!(
        "If it is gone for good, `kaeso local remove {name}` deletes the install, and `kaeso up {name}` makes a new one.",
        "Gibt es dieses Docker nicht mehr, löscht `kaeso local remove {name}` die Installation, und `kaeso up {name}` legt eine neue an.",
        "如果该 Docker 已不存在，可用 `kaeso local remove {name}` 删除此安装，再用 `kaeso up {name}` 重新安装。"
    );
    Failure::new(Code::Conflict, message)
        .hint(format!("{back}\n{gone}"))
        .because(Reason::OtherDocker)
        .details(json!({ "answers": answers.names(), "holds": holds.names() }))
}

// In another Docker than its own an install would start as an empty Kaeso.
pub(super) async fn checked(install: &Install, engine: &Engine) -> Outcome<()> {
    let known = files::read(&install.dir.join(FILE))?.map(|file| Home::read(&file));
    if engine.id.is_empty() || known.as_ref().is_some_and(|home| home.id == engine.id) {
        return Ok(());
    }
    if has_data(install).await {
        return remember(install, engine).await;
    }
    let holds = match known {
        Some(holds) => holds,
        // From before kaeso wrote it down, in the Docker the person chose: as it always was.
        None if !engine::was_started() => return Ok(()),
        // In one that kaeso chose itself. Without a note, the next start would take it for its own.
        None => {
            let holds = Home::unknown();
            holds.write(install)?;
            holds
        }
    };
    Err(other_docker(install, &holds, &Home::of(engine).await))
}
