use url::Url;

use kaeso_instances::address::same_origin;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Navigation {
    Allow,
    OpenExternally,
    SignInInBrowser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewWindow {
    OpenInApp,
    OpenExternally,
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
        return Navigation::OpenExternally;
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

/// A link to another site that the person clicks in the console opens in their browser; the bridge reports the click, since
/// neither web view tells a clicked link from a redirect.
pub fn opens_in_browser(link: &Url, page: Option<&Url>, instance: &Url) -> bool {
    page.is_some_and(|page| same_origin(page, instance))
        && !same_origin(link, instance)
        && matches!(link.scheme(), "http" | "https" | "mailto")
}

/// A page the console opens itself, empty at first for a provider's or an MCP server's sign-in, stays in the app so it can
/// report back; a link to another site opens in the person's browser.
pub fn new_window(url: &Url, instance: &Url) -> NewWindow {
    if PAGE_SCHEMES.contains(&url.scheme()) || same_origin(url, instance) {
        NewWindow::OpenInApp
    } else {
        NewWindow::OpenExternally
    }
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
    fn mail_and_other_apps_links_leave_the_app() {
        for to in [
            "mailto:owner@example.com",
            "tel:+15550100",
            "cursor://anysphere.cursor-deeplink/mcp/install",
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
        }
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
