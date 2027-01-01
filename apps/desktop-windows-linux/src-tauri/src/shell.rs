use serde::Serialize;
use serde_json::Value;
use tauri::ipc::CapabilityBuilder;
use url::Url;
use uuid::Uuid;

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
    Updates { automatic: bool },
    CheckForUpdates,
    Install { automatic: bool },
    UpdateInstall,
}

// Only a copy that installs its own updates hands these to the page; the console's Desktop page shows its choice from them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShellUpdates {
    pub automatic: bool,
    pub version: String,
}

// An install the app runs here and updates itself, as it has no updater of its own; the console's Updates page then
// offers what the updater would.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ShellInstall {
    pub automatic: bool,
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
            "updates" => Some(Self::Updates {
                automatic: body.get("automatic")?.as_bool()?,
            }),
            "check-for-updates" => Some(Self::CheckForUpdates),
            "install" => Some(Self::Install {
                automatic: body.get("automatic")?.as_bool()?,
            }),
            "update-install" => Some(Self::UpdateInstall),
            _ => None,
        }
    }

    // Only the instance's own pages reach the bridge (its capability names their origin); coloring the window needs nothing
    // more, steering the app also needs the main frame.
    pub const fn needs_instance_origin(&self) -> bool {
        !matches!(self, Self::Theme(_))
    }
}

// All an instance's web view may ever call, and only from its own origin.
pub fn bridge(id: Uuid, webview: &str, instance: &Url) -> Option<CapabilityBuilder> {
    let pattern = bridge_pattern(instance);
    // Tauri panics on a pattern it can't parse while it holds the lock every IPC call takes, which would end the whole
    // app's bridge, its own page's included; such an instance goes without the bridge instead.
    pattern.parse::<tauri::utils::url::UrlPattern>().ok()?;
    Some(
        CapabilityBuilder::new(format!("bridge-{id}"))
            .local(false)
            .remote(pattern)
            .webview(webview)
            .permission("allow-shell-post"),
    )
}

// The capability that lets the instance's pages use the bridge names them as a URL pattern, where an IPv6 host's colons
// would start a named group and a `*` in a host would match every subdomain.
pub fn bridge_pattern(instance: &Url) -> String {
    let host: String = instance
        .host_str()
        .unwrap_or_default()
        .chars()
        .flat_map(|c| {
            let special = matches!(c, ':' | '*' | '?' | '+' | '(' | ')' | '{' | '}' | '\\');
            special.then_some('\\').into_iter().chain([c])
        })
        .collect();
    let port = instance
        .port()
        .map(|port| format!(":{port}"))
        .unwrap_or_default();
    format!("{}://{host}{port}/*", instance.scheme())
}

// Runs before the page's own code, in the main frame only: a frame inside the console never gets the bridge.
pub fn script(
    platform: Platform,
    origin: &Url,
    updates: Option<&ShellUpdates>,
    install: Option<ShellInstall>,
) -> String {
    let updates = serde_json::to_string(&updates).unwrap_or_else(|_| "null".into());
    let install = serde_json::to_string(&install).unwrap_or_else(|_| "null".into());
    let origin = Value::from(origin.origin().ascii_serialization()).to_string();
    include_str!("shell.js")
        .replace("__PLATFORM__", platform.name())
        .replace("__EVENT__", EVENT)
        .replace("__ORIGIN__", &origin)
        .replace("__UPDATES__", &updates)
        .replace("__INSTALL__", &install)
}

fn dispatch(detail: &Value) -> String {
    format!("window.dispatchEvent(new CustomEvent(\"{EVENT}\", {{ detail: {detail} }}));")
}

pub fn toggle_sidebar_event() -> String {
    dispatch(&serde_json::json!({ "type": "toggle-sidebar" }))
}

// The app checks the page's address before it sends, but a navigation can commit before the script runs, so the page checks
// its own origin again; the url crate serializes an origin as the browser does.
fn at_instance(instance: &Url, script: &str) -> String {
    let origin = Value::from(instance.origin().ascii_serialization());
    format!("if (window.location.origin === {origin}) {{ {script} }}")
}

pub fn updates_event(updates: &ShellUpdates, instance: &Url) -> String {
    at_instance(
        instance,
        &dispatch(&serde_json::json!({
            "type": "updates",
            "automatic": updates.automatic,
            "version": updates.version,
        })),
    )
}

// Without a choice once the app no longer updates it, such as after an updater of its own was turned on.
pub fn install_event(install: Option<ShellInstall>, instance: &Url) -> String {
    at_instance(
        instance,
        &dispatch(&serde_json::json!({
            "type": "install",
            "automatic": install.map(|install| install.automatic),
        })),
    )
}

pub fn sign_in_code_event(code: &str, verifier: &str, instance: &Url) -> String {
    at_instance(
        instance,
        &dispatch(
            &serde_json::json!({ "type": "sign-in-code", "code": code, "verifier": verifier }),
        ),
    )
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
            json!({ "type": "updates" }),
            json!({ "type": "updates", "automatic": "true" }),
            json!({ "type": "updates", "automatic": 1 }),
            json!({ "type": "updates", "automatic": null }),
        ] {
            assert_eq!(ShellMessage::read(&body), None, "{body}");
        }
    }

    #[test]
    fn reads_the_update_choice_and_the_check() {
        assert_eq!(
            ShellMessage::read(&json!({ "type": "updates", "automatic": false })),
            Some(ShellMessage::Updates { automatic: false })
        );
        assert_eq!(
            ShellMessage::read(&json!({ "type": "updates", "automatic": true })),
            Some(ShellMessage::Updates { automatic: true })
        );
        assert_eq!(
            ShellMessage::read(&json!({ "type": "check-for-updates" })),
            Some(ShellMessage::CheckForUpdates)
        );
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
        assert!(ShellMessage::Updates { automatic: true }.needs_instance_origin());
        assert!(ShellMessage::CheckForUpdates.needs_instance_origin());
    }

    #[test]
    fn the_script_names_its_platform() {
        let origin = Url::parse("https://kaeso.example.com/console").unwrap();
        let script = script(Platform::Windows, &origin, None, None);
        assert!(script.contains(r#"root.setAttribute("data-shell", "windows")"#));
        assert!(script.contains(r#"platform: "windows""#));
        assert!(script.contains(r#"window.addEventListener("kaeso:shell""#));
        assert!(
            script
                .contains(r#"const own = window.location.origin === "https://kaeso.example.com";"#)
        );
        assert!(
            !script.contains("__PLATFORM__")
                && !script.contains("__EVENT__")
                && !script.contains("__ORIGIN__")
                && !script.contains("__UPDATES__")
        );
        assert!(
            super::script(Platform::Linux, &origin, None, None).contains(r#"platform: "linux""#)
        );
    }

    #[test]
    fn a_copy_that_updates_itself_hands_the_page_its_choice_and_version() {
        let updates = ShellUpdates {
            automatic: false,
            version: "1.4.2".into(),
        };
        let origin = Url::parse("http://127.0.0.1:8080/").unwrap();
        let script = script(
            Platform::Linux,
            &origin,
            Some(&updates),
            Some(ShellInstall { automatic: true }),
        );
        assert!(
            script
                .contains(r#"const initial = own ? {"automatic":false,"version":"1.4.2"} : null;"#),
            "{script}"
        );
        assert!(
            script.contains(r#"if (own) keep({"automatic":true});"#),
            "{script}"
        );
        assert_eq!(
            updates_event(&updates, &origin),
            r#"if (window.location.origin === "http://127.0.0.1:8080") { window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: {"automatic":false,"type":"updates","version":"1.4.2"} })); }"#
        );
    }

    #[test]
    fn an_install_the_app_updates_is_asked_for_by_its_own_page_without_a_name_or_version() {
        assert_eq!(
            ShellMessage::read(&json!({ "type": "install", "automatic": true })),
            Some(ShellMessage::Install { automatic: true })
        );
        assert_eq!(
            ShellMessage::read(&json!({ "type": "install", "automatic": 1 })),
            None
        );
        let asked = ShellMessage::read(
            &json!({ "type": "update-install", "name": "work", "version": "0.1.0" }),
        );
        assert_eq!(asked, Some(ShellMessage::UpdateInstall));
        assert!(asked.unwrap().needs_instance_origin());
        let origin = Url::parse("http://localhost:8080").unwrap();
        assert!(install_event(None, &origin).contains(r#""automatic":null"#));
        assert!(
            install_event(Some(ShellInstall { automatic: false }), &origin)
                .starts_with(r#"if (window.location.origin === "http://localhost:8080") {"#)
        );
    }

    #[test]
    fn what_the_app_tells_about_itself_reaches_only_the_instances_own_origin() {
        let updates = ShellUpdates {
            automatic: true,
            version: "1.4.2".into(),
        };
        for (address, origin) in [
            ("https://kaeso.example.com/", "https://kaeso.example.com"),
            (
                "HTTPS://Kaeso.Example.com:443/orgs",
                "https://kaeso.example.com",
            ),
            (
                "https://kaeso.example.com:8443",
                "https://kaeso.example.com:8443",
            ),
            ("http://localhost:80/", "http://localhost"),
            ("http://192.168.1.20:8080", "http://192.168.1.20:8080"),
            ("http://[::1]:8080/", "http://[::1]:8080"),
            (
                "https://[2001:DB8:0:0:1:0:0:1]:8443",
                "https://[2001:db8::1:0:0:1]:8443",
            ),
            ("https://bücher.example/", "https://xn--bcher-kva.example"),
        ] {
            let instance = Url::parse(address).unwrap();
            let guard = format!("if (window.location.origin === \"{origin}\") {{ ");
            assert!(
                updates_event(&updates, &instance).starts_with(&guard),
                "{address}"
            );
            assert!(
                sign_in_code_event("c", "v", &instance).starts_with(&guard),
                "{address}"
            );
        }
    }

    #[test]
    fn the_bridge_takes_every_page_of_the_instance_and_no_other_origin() {
        use std::str::FromStr;
        use tauri::utils::url::UrlPattern;

        for address in [
            "kaeso.example.com",
            "https://kaeso.example.com:8443",
            "localhost:8080",
            "http://192.168.1.20:3000",
            "[::1]:8080",
            "http://[fd12:3456::1]",
            "https://[2001:db8::1:0:0:1]:8443",
            "https://bücher.example",
            "kaeso.local",
            "https://*.example.com",
        ] {
            let instance = kaeso_instances::address::normalize(address).unwrap();
            let pattern = bridge_pattern(&instance);
            let allowed = UrlPattern::from_str(&pattern)
                .unwrap_or_else(|e| panic!("{address}: {pattern} is no URL pattern: {e}"));
            for page in [
                "/",
                "/orgs/org_1/projects/proj_2/logs?period=7d#top",
                "/sign-in",
            ] {
                assert!(
                    allowed.test(&instance.join(page).unwrap()),
                    "{address}: {page}"
                );
            }
            let mut elsewhere = instance.clone();
            elsewhere.set_port(Some(9)).unwrap();
            assert!(
                !allowed.test(&elsewhere.join("/").unwrap()),
                "{address}: another port"
            );
            let identity_provider = Url::parse("https://login.example.org/authorize").unwrap();
            assert!(!allowed.test(&identity_provider), "{address}: another site");
            let sibling = Url::parse("https://kaeso.example.com/").unwrap();
            assert!(
                instance.host_str() == sibling.host_str() || !allowed.test(&sibling),
                "{address}: another host of the same domain"
            );
            let mut other_scheme = instance.join("/").unwrap();
            let scheme = if instance.scheme() == "https" {
                "http"
            } else {
                "https"
            };
            other_scheme.set_scheme(scheme).unwrap();
            assert!(!allowed.test(&other_scheme), "{address}: another scheme");
        }
    }

    #[test]
    fn events_carry_their_values_as_json() {
        assert_eq!(
            toggle_sidebar_event(),
            r#"window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: {"type":"toggle-sidebar"} }));"#
        );
        let instance = Url::parse("https://kaeso.example.com/orgs").unwrap();
        let event = sign_in_code_event("c\"ode", "verifier", &instance);
        assert!(
            event.contains(r#""code":"c\"ode""#) && event.contains(r#""verifier":"verifier""#),
            "{event}"
        );
        assert!(
            event.starts_with(r#"if (window.location.origin === "https://kaeso.example.com") { window.dispatchEvent("#),
            "{event}"
        );
        assert_eq!(
            show_path("/settings/account/appearance"),
            r#"window.location.assign("/settings/account/appearance");"#
        );
    }
}
