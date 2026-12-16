import Foundation

struct ShellGeometry: Equatable, Sendable {
    var titlebar: CGFloat
    var leading: CGFloat
    // How tall every control on the title band is, the window's buttons and the console's tabs alike.
    var control: CGFloat = Titlebar.buttonSize

    var json: String { "{\"titlebar\":\(Int(titlebar)),\"leading\":\(Int(leading)),\"control\":\(Int(control))}" }
}

// The tabs a window kept for the console and the instance's origin, the only one that gets them: the script runs in every
// page the window shows, an identity provider's sign-in page too, and the tabs name the console's pages.
struct ShellTabs: Equatable, Sendable {
    var saved: String
    var origin: String
}

struct ShellAppearance: Equatable, Sendable {
    var sidebar: String
    var transparency: Double
    var styles: [String]

    var json: String {
        let styles = self.styles.map(ShellScript.literal).joined(separator: ",")
        let amount = String(format: "%.2f", locale: Locale(identifier: "en_US_POSIX"), transparency)
        return "{\"sidebar\":\(ShellScript.literal(sidebar)),\"transparency\":\(amount),\"styles\":[\(styles)]}"
    }
}

struct ShellUpdates: Equatable, Sendable {
    var automatic: Bool
    var version = ""

    var json: String { "{\"automatic\":\(automatic),\"version\":\(ShellScript.literal(version))}" }
}

struct ShellFrame: Equatable, Sendable {
    var present = false
    var collapsed = false
    var sidebarWidth: Double = 0
    var panel: String?
    // Where the content of the sidebar's first row starts and ends, the organization's picture and the row's last symbol, in
    // CSS pixels from the page's left edge; nil while the sidebar is hidden.
    var contentLeft: Double?
    var contentRight: Double?
}

enum ShellMessage: Equatable, Sendable {
    case drag
    case theme(String?)
    case frame(ShellFrame)
    case switchInstance
    case appearance(sidebar: String?, transparency: Double?)
    case updates(automatic: Bool)
    case checkForUpdates
    case browserSignIn(recent: Bool)
    case tabs(WindowTabs)
    case closeWindow

    init?(_ body: Any) {
        guard let body = body as? [String: Any], let type = body["type"] as? String else { return nil }
        switch type {
        case "drag": self = .drag
        case "theme":
            let value = body["value"] as? String
            self = .theme(value == "light" || value == "dark" ? value : nil)
        case "frame":
            let width = (body["width"] as? NSNumber)?.doubleValue ?? 0
            let content = (body["content"] as? [NSNumber])?.map(\.doubleValue) ?? []
            let edges = content.count == 2 && content.allSatisfy(\.isFinite) && content[0] >= 0 && content[0] < content[1] ? content : nil
            self = .frame(ShellFrame(
                present: body["present"] as? Bool ?? false,
                collapsed: body["collapsed"] as? Bool ?? false,
                sidebarWidth: width.isFinite ? max(0, width) : 0,
                panel: body["panel"] as? String,
                contentLeft: edges?[0],
                contentRight: edges?[1]
            ))
        case "switch-instance": self = .switchInstance
        case "appearance":
            let sidebar = body["sidebar"] as? String
            let amount = (body["transparency"] as? NSNumber).map(\.doubleValue).flatMap { $0.isFinite ? min(1, max(0, $0)) : nil }
            guard sidebar != nil || amount != nil else { return nil }
            self = .appearance(sidebar: sidebar, transparency: amount)
        case "updates":
            // A JavaScript boolean arrives as a CFBoolean; a number or a string isn't a choice.
            guard let value = body["automatic"] as? NSNumber, CFGetTypeID(value) == CFBooleanGetTypeID() else { return nil }
            self = .updates(automatic: value.boolValue)
        case "check-for-updates": self = .checkForUpdates
        case "browser-sign-in": self = .browserSignIn(recent: body["recent"] as? Bool ?? false)
        case "tabs":
            guard let tabs = WindowTabs(body) else { return nil }
            self = .tabs(tabs)
        case "close-window": self = .closeWindow
        default: return nil
        }
    }

    // Only the instance's own pages may steer the app; any page, a sign-in included, may move the window or set its colors.
    var needsInstanceOrigin: Bool {
        switch self {
        case .drag, .theme: false
        case .frame, .switchInstance, .appearance, .updates, .checkForUpdates, .browserSignIn, .tabs, .closeWindow: true
        }
    }
}

enum ShellScript {
    static let handlerName = "kaesoShell"
    static let event = "kaeso:shell"

    static let stylesheet: String = {
        guard let url = Bundle.main.url(forResource: "shell", withExtension: "css"), let css = try? String(contentsOf: url, encoding: .utf8) else { return "" }
        return css
    }()

    // Runs before the page's own code, so the console's first paint already sits in the window.
    // The console's policy allows styles only from its own origin; a constructed sheet is outside that rule.
    // The script runs in every page the window shows, a single sign-on's included; only the instance's own pages learn the
    // app's version and update choice. Without an instance no page is its own.
    static func source(geometry: ShellGeometry, appearance: ShellAppearance, updates: ShellUpdates? = nil, tabs: ShellTabs? = nil, instance: URL? = nil, stylesheet: String = stylesheet) -> String {
        """
        (() => {
          if (window.kaesoShell) return;
          const own = \(isOrigin(instance));
          const root = document.documentElement;
          const handler = window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.\(handlerName);
          const post = (message) => { try { handler && handler.postMessage(message); } catch (_) {} };
          let band = 0;
          let appearance = \(appearance.json);
          const style = (a) => {
            appearance = Object.freeze({ sidebar: a.sidebar, transparency: a.transparency, styles: Object.freeze([...a.styles]) });
            root.setAttribute("data-shell-sidebar", a.sidebar);
          };
          style(appearance);
          let updates;
          const choose = (u) => { updates = Object.freeze({ automatic: u.automatic === true, version: String(u.version) }); };
          \(updates.map { "if (own) choose(\($0.json));" } ?? "")
          const place = (g) => {
            band = g.titlebar;
            root.style.setProperty("--k-shell-titlebar", g.titlebar + "px");
            root.style.setProperty("--k-shell-leading", g.leading + "px");
            if (g.control) root.style.setProperty("--k-shell-control", g.control + "px");
          };
          root.setAttribute("data-shell", "macos");
          place(\(geometry.json));
          try {
            const sheet = new CSSStyleSheet();
            sheet.replaceSync(\(literal(stylesheet)));
            document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
          } catch (_) {}
          Object.defineProperty(window, "kaesoShell", {
            value: Object.freeze({
              platform: "macos",
              post: (message) => post(message),
              get appearance() { return appearance; },
              get updates() { return updates; },
              \(tabs.map { "...(location.origin === \(literal($0.origin)) ? { tabs: Object.freeze({ saved: JSON.parse(\(literal($0.saved))) }) } : {})," } ?? "")
            }),
            enumerable: false,
            configurable: false,
            writable: false,
          });
          const wide = () => window.matchMedia("(min-width: 1024px)").matches;
          const toggleSidebar = () => {
            const button = wide()
              ? document.querySelector("[data-sidebar-root] [data-sidebar-collapse]") || document.querySelector("[data-sidebar-expand]")
              : document.querySelector('[data-phone-bar] button[aria-haspopup="dialog"]');
            if (button) button.click();
          };
          window.addEventListener("\(event)", (e) => {
            if (!e.detail) return;
            if (e.detail.type === "geometry") place(e.detail);
            if (e.detail.type === "appearance") style(e.detail);
            if (e.detail.type === "updates" && updates) choose(e.detail);
            if (e.detail.type === "toggle-sidebar") toggleSidebar();
            if (e.detail.type === "measure") sendFrame();
          });
          const INTERACTIVE = 'a[href],button,input,textarea,select,label,summary,video,audio,[contenteditable]:not([contenteditable="false"]),[role="button"],[role="link"],[role="tab"],[role="switch"],[role="checkbox"],[role="radio"],[role="slider"],[role="separator"],[role="combobox"],[role="textbox"],[role="option"],[role^="menuitem"],[tabindex]:not([tabindex="-1"]),[draggable="true"],[data-no-window-drag]';
          const LAYER = '[role="dialog"],[role="alertdialog"],[role="menu"],[role="listbox"],[role="tooltip"],[aria-modal="true"]';
          document.addEventListener("mousedown", (e) => {
            if (e.button !== 0 || e.clientY >= band || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
            const target = e.target instanceof Element ? e.target : e.target && e.target.parentElement;
            if (!target || target.closest(INTERACTIVE) || target.closest(LAYER) || document.querySelector('[aria-modal="true"]')) return;
            post({ type: "drag" });
          }, true);
          let theme;
          const sendTheme = () => {
            const chosen = root.getAttribute("data-theme");
            const value = chosen === "light" || chosen === "dark" ? chosen : null;
            if (value === theme) return;
            theme = value;
            post({ type: "theme", value });
          };
          new MutationObserver(sendTheme).observe(root, { attributes: true, attributeFilter: ["data-theme"] });
          sendTheme();
          let frame = "";
          let queued = false;
          let watched = null;
          const sizes = new ResizeObserver(() => queueFrame());
          // The visible parts of the sidebar's first row, its picture, name and symbols, from the leftmost to the rightmost.
          const edges = (row) => {
            if (!row) return null;
            let left = Infinity;
            let right = -Infinity;
            for (const part of row.querySelectorAll("*")) {
              if (part.firstElementChild) continue;
              const box = part.getBoundingClientRect();
              if (box.width < 4 || box.height < 4) continue;
              left = Math.min(left, box.left);
              right = Math.max(right, box.right);
            }
            return left < right ? [Math.round(left), Math.round(right)] : null;
          };
          const sendFrame = () => {
            queued = false;
            const screen = document.querySelector('[data-app-frame="screen"]');
            const column = screen && screen.querySelector(".sidebar-motion");
            if (column !== watched) {
              if (watched) sizes.unobserve(watched);
              if (column) sizes.observe(column);
              watched = column;
            }
            const main = screen && screen.querySelector("[data-sidebar-follows]");
            const present = !!screen;
            const collapsed = !!column && column.hasAttribute("data-collapsed");
            const width = column && wide() ? Math.round(column.getBoundingClientRect().width) : 0;
            const panel = main ? getComputedStyle(main).backgroundColor : "";
            const content = width && !collapsed ? edges(column.querySelector("[data-sidebar-root] > :first-child")) : null;
            const next = [present, collapsed, width, panel, content].join("|");
            if (next === frame) return;
            frame = next;
            post({ type: "frame", present, collapsed, width, panel, content });
          };
          // WebKit holds animation frames back while the window moves between spaces; the timer reports the frame anyway, so
          // a change then isn't lost and the queue never stays shut.
          const queueFrame = () => {
            if (queued) return;
            queued = true;
            requestAnimationFrame(() => queued && sendFrame());
            setTimeout(() => queued && sendFrame(), 200);
          };
          new MutationObserver(queueFrame).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ["data-collapsed", "data-theme", "data-shell-sidebar"] });
          window.addEventListener("resize", queueFrame);
          window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", queueFrame);
          window.matchMedia("(min-width: 1024px)").addEventListener("change", queueFrame);
          document.addEventListener("DOMContentLoaded", queueFrame);
        })();
        """
    }

    static func literal(_ text: String) -> String {
        let data = (try? JSONEncoder().encode(text)) ?? Data("\"\"".utf8)
        return String(decoding: data, as: UTF8.self)
    }

    // The browser serializes both origins, so case, default ports, IPv6 brackets and international names compare as WebKit sees them.
    static func isOrigin(_ instance: URL?) -> String {
        "(() => { try { return window.location.origin === new URL(\(literal(instance?.absoluteString ?? ""))).origin; } catch (_) { return false; } })()"
    }

    // The app checks the page's address before it sends, but a navigation can commit before the script runs, so the page checks
    // again. This runs after the page's own code, which may have replaced URL, so the origin is written here, as a page reads it.
    static func atInstance(_ instance: URL, _ script: String) -> String {
        "if (window.location.origin === \(literal(origin(of: instance)))) { \(script) }"
    }

    static func origin(of url: URL) -> String {
        let scheme = url.scheme?.lowercased() ?? ""
        let host = (url.host(percentEncoded: true) ?? "").lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "[]"))
        let port = url.port.flatMap { $0 == (scheme == "https" ? 443 : scheme == "http" ? 80 : nil) ? nil : $0 }
        return "\(scheme)://\(host.contains(":") ? "[\(host)]" : host)\(port.map { ":\($0)" } ?? "")"
    }

    static func dispatch(_ detail: String) -> String {
        "window.dispatchEvent(new CustomEvent(\"\(event)\", { detail: \(detail) }));"
    }

    static func geometryEvent(_ geometry: ShellGeometry) -> String {
        dispatch(geometry.json.replacingOccurrences(of: "{", with: "{\"type\":\"geometry\",", options: [], range: geometry.json.range(of: "{")))
    }

    static let toggleSidebarEvent = dispatch("{\"type\":\"toggle-sidebar\"}")

    // The window's menus and buttons steer the console's tabs and each tab's own history.
    static func tabEvent(_ action: String, _ fields: [String: any Sendable] = [:]) -> String {
        command(fields.merging(["type": "tab", "action": action]) { $1 })
    }

    static func historyEvent(_ action: String, _ fields: [String: any Sendable] = [:]) -> String {
        command(fields.merging(["type": "history", "action": action]) { $1 })
    }

    private static func command(_ detail: [String: any Sendable]) -> String {
        let data = (try? JSONSerialization.data(withJSONObject: detail, options: [.sortedKeys, .withoutEscapingSlashes])) ?? Data("{}".utf8)
        return dispatch(String(decoding: data, as: UTF8.self))
    }

    // Measured at once, without waiting for the page's next frame, which WebKit holds back while the window moves between spaces.
    static let measureEvent = dispatch("{\"type\":\"measure\"}")

    static let busyCheck = """
    (() => {
      if (document.querySelector('[role="dialog"], [role="alertdialog"]')) return true;
      const field = document.activeElement;
      if (!field) return false;
      if (field.isContentEditable) return (field.textContent || "").trim() !== "";
      if (field instanceof HTMLTextAreaElement) return field.value !== "";
      const notText = ["button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit"];
      return field instanceof HTMLInputElement && !notText.includes(field.type) && field.value !== "";
    })()
    """

    static func signInCodeEvent(_ handoff: BrowserSignInHandoff, at instance: URL) -> String {
        atInstance(instance, dispatch("{\"type\":\"sign-in-code\",\"code\":\(literal(handoff.code)),\"verifier\":\(literal(handoff.verifier))}"))
    }

    static func updatesEvent(_ updates: ShellUpdates, at instance: URL) -> String {
        atInstance(instance, dispatch("{\"type\":\"updates\",\"automatic\":\(updates.automatic),\"version\":\(literal(updates.version))}"))
    }

    static func appearanceEvent(_ appearance: ShellAppearance) -> String {
        dispatch(appearance.json.replacingOccurrences(of: "{", with: "{\"type\":\"appearance\",", options: [], range: appearance.json.range(of: "{")))
    }
}
