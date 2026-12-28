#![allow(clippy::unwrap_used)]

use kaeso_desktop::commands::COMMANDS;
use kaeso_desktop::shell;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use uuid::Uuid;

const OWN_PAGE: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};
const LOGS: [&str; 3] = ["local_follow_log", "local_log_read", "local_save_log"];
const REACHED: &str = "reached the app";

// The app's own capabilities, with every command answering, so an answer means that nothing stood in the way.
fn app() -> App<MockRuntime> {
    mock_builder()
        .invoke_handler(|invoke| {
            invoke.resolver.resolve(REACHED);
            true
        })
        .build(tauri::generate_context!())
        .unwrap()
}

fn page(app: &App<MockRuntime>, label: &str, url: WebviewUrl) -> WebviewWindow<MockRuntime> {
    WebviewWindowBuilder::new(app, label, url).build().unwrap()
}

fn reaches(page: &WebviewWindow<MockRuntime>, from: &str, command: &str) -> bool {
    let answer = get_ipc_response(
        page,
        InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: from.parse().unwrap(),
            body: InvokeBody::default(),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        },
    );
    answer.is_ok_and(|body| {
        body.deserialize::<String>()
            .is_ok_and(|text| text == REACHED)
    })
}

#[test]
fn an_instances_page_reaches_shell_post_and_nothing_else() {
    let app = app();
    let id = Uuid::new_v4();
    // An install on this computer is no exception: its page is a page like any other.
    let own = Url::parse("http://localhost:8080/").unwrap();
    let label = format!("instance-{id}");
    app.add_capability(shell::bridge(id, &label, &own).unwrap())
        .unwrap();
    let instance = page(&app, &label, WebviewUrl::External(own));

    assert!(COMMANDS.iter().any(|command| command.starts_with("local_")));
    for command in COMMANDS {
        let own = reaches(&instance, "http://localhost:8080/orgs", command);
        assert_eq!(own, *command == "shell_post", "{command}");
        for elsewhere in ["https://login.example.org/", "http://localhost:8081/"] {
            assert!(
                !reaches(&instance, elsewhere, command),
                "{command} from {elsewhere}"
            );
        }
    }
}

#[test]
fn the_apps_own_page_reaches_everything_but_the_bridge_and_the_logs() {
    let app = app();
    let ui = page(&app, "ui", WebviewUrl::App("index.html".into()));
    for command in COMMANDS {
        assert_eq!(
            reaches(&ui, OWN_PAGE, command),
            // Those of the logs belong to their own window.
            *command != "shell_post" && !LOGS.contains(command),
            "{command}"
        );
        assert!(
            !reaches(&ui, "http://localhost:8080/", command),
            "{command} from an instance's address"
        );
    }
}

#[test]
fn a_window_with_logs_reads_and_saves_them_and_nothing_else() {
    let app = app();
    let logs = page(&app, "log-local", WebviewUrl::App("index.html".into()));
    for command in COMMANDS {
        assert_eq!(
            reaches(&logs, OWN_PAGE, command),
            *command == "snapshot" || LOGS.contains(command),
            "{command}"
        );
        assert!(!reaches(&logs, "http://localhost:8080/", command));
    }
}

#[test]
fn a_window_that_a_page_opened_reaches_nothing() {
    let app = app();
    let opened = page(&app, "opened-0", WebviewUrl::App("index.html".into()));
    for command in COMMANDS {
        for from in [OWN_PAGE, "http://localhost:8080/"] {
            assert!(!reaches(&opened, from, command), "{command} from {from}");
        }
    }
}
