use std::collections::HashSet;

use url::Url;

use kaeso_instances::address::same_origin;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Navigation {
    Allow,
    OpenExternally,
    AskBeforeOpening,
    SignInInBrowser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewWindow {
    OpenInApp,
    OpenExternally,
    AskBeforeOpening,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstPage {
    NotYet,
    OpenInApp,
    OpenInBrowser,
}

// A page can navigate without a click, so another app's address would otherwise open by itself: a file, a share or any
// installed app. Mail and the app's own sign-in callback open as before; every other app waits for the person's yes.
const OPENED_WITHOUT_ASKING: [&str; 2] = ["mailto", "kaeso"];

pub fn opens_without_asking(url: &Url) -> bool {
    OPENED_WITHOUT_ASKING.contains(&url.scheme())
}

// A page that asks again and again would stack one dialog behind another; while a window shows one, further asks are dropped.
#[derive(Debug, Default)]
pub struct Asking(HashSet<String>);

impl Asking {
    pub fn begin(&mut self, window: &str) -> bool {
        self.0.insert(window.to_owned())
    }

    pub fn end(&mut self, window: &str) {
        self.0.remove(window);
    }
}

pub const PAGE_SCHEMES: [&str; 4] = ["about", "blob", "data", "javascript"];
const SIGN_IN_PATHS: [&str; 5] = [
    "/sign-in",
    "/sign-up",
    "/invite",
    "/auth",
    "/platform/v1/auth",
];

fn is_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// The instance's own pages stay in the window, and so do the redirects of a single sign-on, which leave its origin and come back.
/// On an install that hands sessions to the app, a sign-in page leaving for its identity provider signs in through the browser
/// instead, where passkeys and the provider's own checks work.
pub fn navigation(to: &Url, from: Option<&Url>, instance: &Url, app_handoff: bool) -> Navigation {
    if PAGE_SCHEMES.contains(&to.scheme()) {
        return Navigation::Allow;
    }
    if !is_web(to) {
        return if opens_without_asking(to) {
            Navigation::OpenExternally
        } else {
            Navigation::AskBeforeOpening
        };
    }
    if same_origin(to, instance) {
        return Navigation::Allow;
    }
    if app_handoff && is_sign_in_page(from, instance) {
        Navigation::SignInInBrowser
    } else {
        Navigation::Allow
    }
}

pub fn is_sign_in_page(page: Option<&Url>, instance: &Url) -> bool {
    page.is_some_and(|page| {
        same_origin(page, instance)
            && SIGN_IN_PATHS.iter().any(|path| {
                page.path() == *path
                    || page
                        .path()
                        .strip_prefix(path)
                        .is_some_and(|rest| rest.starts_with('/'))
            })
    })
}

/// A window that is open keeps every web address and page scheme; other apps' addresses follow the same rule as the
/// console's page.
pub fn popup_navigation(to: &Url) -> Navigation {
    if PAGE_SCHEMES.contains(&to.scheme()) || is_web(to) {
        Navigation::Allow
    } else if opens_without_asking(to) {
        Navigation::OpenExternally
    } else {
        Navigation::AskBeforeOpening
    }
}

/// A link to another site that the person clicks in the console opens in their browser; the bridge reports the click, since
/// neither web view tells a clicked link from a redirect. The console sends the sign-in to another service the same way.
pub fn opens_in_browser(link: &Url, page: Option<&Url>, instance: &Url) -> bool {
    page.is_some_and(|page| same_origin(page, instance))
        && !same_origin(link, instance)
        && matches!(link.scheme(), "http" | "https" | "mailto")
}

/// A page the console opens itself stays in the app, and one it opens empty is decided by its first page; a link to another
/// site opens in the person's browser.
pub fn new_window(url: &Url, instance: &Url) -> NewWindow {
    if PAGE_SCHEMES.contains(&url.scheme()) || same_origin(url, instance) {
        NewWindow::OpenInApp
    } else if is_web(url) || opens_without_asking(url) {
        NewWindow::OpenExternally
    } else {
        NewWindow::AskBeforeOpening
    }
}

pub fn starts_empty(url: &Url) -> bool {
    url.scheme() == "about"
}

/// An older console opens the sign-in to another service in a window that is empty at first. Passkeys and saved passwords
/// work only in the person's browser, so it goes there, unless it ends at the instance, which knows the person only here.
pub fn first_page(to: &Url, instance: &Url) -> FirstPage {
    if starts_empty(to) {
        FirstPage::NotYet
    } else if !is_web(to) || same_origin(to, instance) || comes_back(to, instance) {
        FirstPage::OpenInApp
    } else {
        FirstPage::OpenInBrowser
    }
}

// OAuth and OpenID Connect name the page they end at; a SAML request always ends at whoever made it.
fn comes_back(to: &Url, instance: &Url) -> bool {
    to.query_pairs().any(|(name, value)| match name.as_ref() {
        "SAMLRequest" => true,
        "redirect_uri" => Url::parse(&value).is_ok_and(|back| same_origin(&back, instance)),
        _ => false,
    })
}

/// A window the console opened is named after the page in it, and after its instance while that page has no title.
pub fn popup_title<'a>(page: &'a str, instance: &'a str) -> &'a str {
    let page = page.trim();
    if page.is_empty() || page == "about:blank" {
        instance
    } else {
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opened_window_is_named_after_its_page_once_the_page_has_a_title() {
        assert_eq!(popup_title("Sign in", "Work"), "Sign in");
        assert_eq!(popup_title("", "Work"), "Work");
        assert_eq!(popup_title("  ", "Work"), "Work");
        assert_eq!(popup_title("about:blank", "Work"), "Work");
    }

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    fn instance() -> Url {
        url("https://kaeso.example.com/")
    }

    #[test]
    fn the_instances_own_pages_and_page_schemes_stay_in_the_window() {
        for to in [
            "https://kaeso.example.com/orgs/acme",
            "about:blank",
            "blob:https://kaeso.example.com/1",
            "data:text/plain,hello",
        ] {
            assert_eq!(
                navigation(&url(to), None, &instance(), true),
                Navigation::Allow,
                "{to}"
            );
        }
    }

    #[test]
    fn mail_and_the_apps_own_sign_in_leave_the_app() {
        for to in [
            "mailto:owner@example.com",
            "MAILTO:owner@example.com",
            "kaeso://sign-in?code=c&state=s",
        ] {
            assert_eq!(
                navigation(
                    &url(to),
                    Some(&url("https://kaeso.example.com/")),
                    &instance(),
                    false
                ),
                Navigation::OpenExternally,
                "{to}"
            );
            assert_eq!(
                new_window(&url(to), &instance()),
                NewWindow::OpenExternally,
                "{to}"
            );
        }
    }

    #[test]
    fn another_apps_address_opens_only_after_the_person_agrees() {
        for to in [
            "file:///etc/passwd",
            "file://192.0.2.10/share/run.exe",
            "smb://192.0.2.10/share",
            "search-ms:query=x",
            "ms-msdt:/id",
            "tel:+15550100",
            "vscode:mcp/install?%7B%7D",
            "cursor://anysphere.cursor-deeplink/mcp/install",
            "otpauth://totp/Kaeso:owner@example.com?secret=JBSWY3DPEHPK3PXP",
        ] {
            for from in [
                Some(url("https://kaeso.example.com/")),
                Some(url("https://sso.example.com/")),
                None,
            ] {
                for handoff in [false, true] {
                    assert_eq!(
                        navigation(&url(to), from.as_ref(), &instance(), handoff),
                        Navigation::AskBeforeOpening,
                        "{to} from {from:?}"
                    );
                }
            }
            assert_eq!(
                new_window(&url(to), &instance()),
                NewWindow::AskBeforeOpening,
                "{to}"
            );
        }
    }

    #[test]
    fn a_popup_keeps_web_pages_and_asks_before_another_apps_address() {
        for to in [
            "https://accounts.example.com/o/oauth2/auth",
            "http://sso.example.com/callback",
            "about:blank",
            "javascript:void(0)",
        ] {
            assert_eq!(popup_navigation(&url(to)), Navigation::Allow, "{to}");
        }
        for to in ["mailto:owner@example.com", "kaeso://sign-in?code=c&state=s"] {
            assert_eq!(
                popup_navigation(&url(to)),
                Navigation::OpenExternally,
                "{to}"
            );
        }
        for to in [
            "file:///etc/passwd",
            "smb://192.0.2.10/share",
            "otpauth://totp/Kaeso:owner@example.com?secret=JBSWY3DPEHPK3PXP",
        ] {
            assert_eq!(
                popup_navigation(&url(to)),
                Navigation::AskBeforeOpening,
                "{to}"
            );
        }
    }

    #[test]
    fn a_window_shows_one_ask_at_a_time_and_drops_the_rest() {
        let mut asking = Asking::default();
        assert!(asking.begin("main"));
        assert!(!asking.begin("main"));
        assert!(!asking.begin("main"));
        assert!(asking.begin("opened-1"));
        asking.end("main");
        assert!(asking.begin("main"));
        assert!(!asking.begin("opened-1"));
    }

    #[test]
    fn single_sign_on_stays_in_the_window_on_an_install_without_the_handoff() {
        let from = url("https://kaeso.example.com/sign-in");
        assert_eq!(
            navigation(
                &url("https://sso.example.com/authorize"),
                Some(&from),
                &instance(),
                false
            ),
            Navigation::Allow
        );
    }

    #[test]
    fn a_sign_in_page_that_leaves_for_another_site_signs_in_through_the_browser_when_the_install_hands_sessions_over()
     {
        for from in [
            "https://kaeso.example.com/sign-in",
            "https://kaeso.example.com/sign-in/sso",
            "https://kaeso.example.com/invite/abc",
            "https://kaeso.example.com/platform/v1/auth/sso/start",
        ] {
            assert_eq!(
                navigation(
                    &url("https://sso.example.com/authorize"),
                    Some(&url(from)),
                    &instance(),
                    true
                ),
                Navigation::SignInInBrowser,
                "{from}"
            );
        }
        for from in [
            "https://kaeso.example.com/settings/account",
            "https://kaeso.example.com/sign-insight",
            "https://sso.example.com/sign-in",
        ] {
            assert_eq!(
                navigation(
                    &url("https://sso.example.com/authorize"),
                    Some(&url(from)),
                    &instance(),
                    true
                ),
                Navigation::Allow,
                "{from}"
            );
        }
        assert_eq!(
            navigation(
                &url("https://sso.example.com/authorize"),
                None,
                &instance(),
                true
            ),
            Navigation::Allow
        );
    }

    #[test]
    fn a_clicked_link_to_another_site_opens_in_the_browser_only_from_the_instances_page() {
        let page = url("https://kaeso.example.com/settings/about");
        assert!(opens_in_browser(
            &url("https://docs.kaeso.app/"),
            Some(&page),
            &instance()
        ));
        assert!(opens_in_browser(
            &url("mailto:owner@example.com"),
            Some(&page),
            &instance()
        ));
        assert!(!opens_in_browser(
            &url("https://kaeso.example.com/orgs"),
            Some(&page),
            &instance()
        ));
        assert!(!opens_in_browser(
            &url("file:///etc/hosts"),
            Some(&page),
            &instance()
        ));
        assert!(!opens_in_browser(
            &url("https://docs.kaeso.app/"),
            Some(&url("https://sso.example.com/")),
            &instance()
        ));
        assert!(!opens_in_browser(
            &url("https://docs.kaeso.app/"),
            None,
            &instance()
        ));
    }

    #[test]
    fn an_empty_windows_first_page_decides_where_it_opens() {
        assert!(starts_empty(&url("about:blank")));
        assert!(!starts_empty(&instance()));
        assert_eq!(
            first_page(&url("about:blank"), &instance()),
            FirstPage::NotYet
        );
        for to in [
            "https://auth.example.com/authorize?redirect_uri=http%3A%2F%2Flocalhost%3A1455%2Fauth%2Fcallback&state=s",
            "http://accounts.example.com/device",
            "https://auth.example.com/authorize?redirect_uri=https%3A%2F%2Fkaeso.example.com.evil.example%2Fcallback",
        ] {
            assert_eq!(
                first_page(&url(to), &instance()),
                FirstPage::OpenInBrowser,
                "{to}"
            );
        }
        for to in [
            "https://kaeso.example.com/orgs",
            "https://auth.example.com/authorize?redirect_uri=https%3A%2F%2Fkaeso.example.com%2Foauth%2Fupstream%2Fcallback&state=s",
            "https://sso.example.com/saml?SAMLRequest=fZ&RelayState=s",
            "blob:https://kaeso.example.com/1",
            "mailto:owner@example.com",
            "vscode:mcp/install",
            "file:///etc/hosts",
        ] {
            assert_eq!(
                first_page(&url(to), &instance()),
                FirstPage::OpenInApp,
                "{to}"
            );
        }
    }

    #[test]
    fn a_page_the_console_opens_itself_stays_in_the_app_and_another_site_opens_in_the_browser() {
        assert_eq!(
            new_window(&url("about:blank"), &instance()),
            NewWindow::OpenInApp
        );
        assert_eq!(
            new_window(
                &url("https://kaeso.example.com/settings/account/connections"),
                &instance()
            ),
            NewWindow::OpenInApp
        );
        assert_eq!(
            new_window(&url("https://docs.kaeso.app/"), &instance()),
            NewWindow::OpenExternally
        );
        assert_eq!(
            new_window(&url("mailto:owner@example.com"), &instance()),
            NewWindow::OpenExternally
        );
    }
}
