use serde_json::Value;
use url::Url;

pub const EVENT: &str = "kaeso:shell";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Linux,
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellMessage {
    Theme(Option<Theme>),
    SwitchInstance,
    BrowserSignIn { recent: bool },
    OpenLink(Url),
}

impl ShellMessage {
    pub fn read(body: &Value) -> Option<Self> {
        match body.get("type")?.as_str()? {
            "theme" => Some(Self::Theme(
                match body.get("value").and_then(Value::as_str) {
                    Some("light") => Some(Theme::Light),
                    Some("dark") => Some(Theme::Dark),
                    _ => None,
                },
            )),
            "switch-instance" => Some(Self::SwitchInstance),
            "browser-sign-in" => Some(Self::BrowserSignIn {
                recent: body.get("recent").and_then(Value::as_bool).unwrap_or(false),
            }),
            "open-link" => Url::parse(body.get("url")?.as_str()?)
                .ok()
                .map(Self::OpenLink),
            _ => None,
        }
    }

    // Only the instance's own pages may steer the app; any page, a sign-in included, may set the window's colors.
    pub const fn needs_instance_origin(&self) -> bool {
        !matches!(self, Self::Theme(_))
    }
}

// Runs before the page's own code, in the main frame only: a frame inside the console never gets the bridge.
pub fn script(platform: Platform) -> String {
    include_str!("shell.js")
        .replace("__PLATFORM__", platform.name())
        .replace("__EVENT__", EVENT)
}

fn dispatch(detail: &Value) -> String {
    format!("window.dispatchEvent(new CustomEvent(\"{EVENT}\", {{ detail: {detail} }}));")
}

pub fn toggle_sidebar_event() -> String {
    dispatch(&serde_json::json!({ "type": "toggle-sidebar" }))
}

pub fn sign_in_code_event(code: &str, verifier: &str) -> String {
    dispatch(&serde_json::json!({ "type": "sign-in-code", "code": code, "verifier": verifier }))
}

pub fn show_path(path: &str) -> String {
    format!("window.location.assign({});", Value::from(path))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_what_the_page_may_send() {
        assert_eq!(
            ShellMessage::read(&json!({ "type": "theme", "value": "dark" })),
            Some(ShellMessage::Theme(Some(Theme::Dark)))
        );
        assert_eq!(
            ShellMessage::read(&json!({ "type": "theme", "value": "blue" })),
            Some(ShellMessage::Theme(None))
        );
        assert_eq!(
            ShellMessage::read(&json!({ "type": "theme" })),
            Some(ShellMessage::Theme(None))
        );
        assert_eq!(
            ShellMessage::read(&json!({ "type": "switch-instance" })),
            Some(ShellMessage::SwitchInstance)
        );
        assert_eq!(
            ShellMessage::read(&json!({ "type": "browser-sign-in" })),
            Some(ShellMessage::BrowserSignIn { recent: false })
        );
        assert_eq!(
            ShellMessage::read(&json!({ "type": "browser-sign-in", "recent": true })),
            Some(ShellMessage::BrowserSignIn { recent: true })
        );
        assert_eq!(
            ShellMessage::read(
                &json!({ "type": "open-link", "url": "https://docs.kaeso.app/console" })
            ),
            Some(ShellMessage::OpenLink(
                Url::parse("https://docs.kaeso.app/console").unwrap()
            ))
        );
    }

    #[test]
    fn ignores_anything_else() {
        for body in [
            json!(null),
            json!("theme"),
            json!({}),
            json!({ "type": 1 }),
            json!({ "type": "quit" }),
            json!({ "type": "open-link" }),
            json!({ "type": "open-link", "url": "docs" }),
        ] {
            assert_eq!(ShellMessage::read(&body), None, "{body}");
        }
    }

    #[test]
    fn only_the_windows_colors_are_open_to_every_page() {
        assert!(!ShellMessage::Theme(None).needs_instance_origin());
        assert!(ShellMessage::SwitchInstance.needs_instance_origin());
        assert!(ShellMessage::BrowserSignIn { recent: false }.needs_instance_origin());
        assert!(
            ShellMessage::OpenLink(Url::parse("https://example.com").unwrap())
                .needs_instance_origin()
        );
    }

    #[test]
    fn the_script_names_its_platform() {
        let script = script(Platform::Windows);
        assert!(script.contains(r#"root.setAttribute("data-shell", "windows")"#));
        assert!(script.contains(r#"platform: "windows""#));
        assert!(script.contains(r#"window.addEventListener("kaeso:shell""#));
        assert!(!script.contains("__PLATFORM__") && !script.contains("__EVENT__"));
        assert!(super::script(Platform::Linux).contains(r#"platform: "linux""#));
    }

    #[test]
    fn events_carry_their_values_as_json() {
        assert_eq!(
            toggle_sidebar_event(),
            r#"window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: {"type":"toggle-sidebar"} }));"#
        );
        let event = sign_in_code_event("c\"ode", "verifier");
        assert!(
            event.contains(r#""code":"c\"ode""#) && event.contains(r#""verifier":"verifier""#),
            "{event}"
        );
        assert_eq!(
            show_path("/settings/account/appearance"),
            r#"window.location.assign("/settings/account/appearance");"#
        );
    }
}
