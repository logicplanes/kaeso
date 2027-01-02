import Foundation

struct ShellGeometry: Equatable, Sendable {
    var titlebar: CGFloat
    var leading: CGFloat
    var rail: CGFloat = 0
    var inset: CGFloat = 0
    var corner: CGFloat = 0
    // In which windows the instance's pages without a sidebar are a card beside the rail's room, as its console is.
    var card = ShowsCard.never
    // The card is there at once, as with Reduce Motion. The app alone decides, so that its part and the page's never part ways.
    var still = false

    enum ShowsCard: String { case never, wide, always }

    var json: String {
        let values = [("titlebar", titlebar), ("leading", leading), ("rail", rail), ("inset", inset), ("corner", corner)]
        return "{" + values.map { "\"\($0)\":\(Self.number($1))" }.joined(separator: ",") + ",\"card\":\"\(card.rawValue)\",\"still\":\(still)}"
    }

    // Whole as whole, and the parts a page zoom leaves with a point whatever the Mac's language writes.
    static func number(_ value: CGFloat) -> String {
        value == value.rounded() ? "\(Int(value))" : String(format: "%.2f", locale: Locale(identifier: "en_US_POSIX"), value)
    }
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

// An install the app runs on this Mac and updates itself, as it has no updater of its own.
struct ShellInstall: Equatable, Sendable {
    var automatic: Bool

    var json: String { "{\"automatic\":\(automatic)}" }
}

struct ShellFrame: Equatable, Sendable {
    var present = false
    var collapsed = false
    // The panel lies over the page, which has no room for it beside.
    var over = false
    var rail = false
    // A dialog or the command palette dims the page, and with it what stands on its line.
    var covered = false
    var sidebarWidth: Double = 0
    var panel: String?
    // A page without the console's sidebar, such as the sign-in, and not one that is still on its way.
    var bare = false
}

enum ShellMessage: Equatable, Sendable {
    case drag
    case theme(String?)
    case frame(ShellFrame)
    case switchInstance
    case appearance(sidebar: String?, transparency: Double?)
    case updates(automatic: Bool)
    case checkForUpdates
    case install(automatic: Bool)
    case updateInstall
    case browserSignIn(recent: Bool)
    case openLink(URL)

    init?(_ body: Any) {
        guard let body = body as? [String: Any], let type = body["type"] as? String else { return nil }
        switch type {
        case "drag": self = .drag
        case "theme":
            let value = body["value"] as? String
            self = .theme(value == "light" || value == "dark" ? value : nil)
        case "frame":
            let width = (body["width"] as? NSNumber)?.doubleValue ?? 0
            self = .frame(ShellFrame(
                present: body["present"] as? Bool ?? false,
                collapsed: body["collapsed"] as? Bool ?? false,
                over: body["over"] as? Bool ?? false,
                rail: body["rail"] as? Bool ?? false,
                covered: body["covered"] as? Bool ?? false,
                sidebarWidth: width.isFinite ? max(0, width) : 0,
                panel: body["panel"] as? String,
                bare: body["bare"] as? Bool ?? false
            ))
        case "switch-instance": self = .switchInstance
        case "appearance":
            let sidebar = body["sidebar"] as? String
            let amount = (body["transparency"] as? NSNumber).map(\.doubleValue).flatMap { $0.isFinite ? min(1, max(0, $0)) : nil }
            guard sidebar != nil || amount != nil else { return nil }
            self = .appearance(sidebar: sidebar, transparency: amount)
        case "updates":
            guard let automatic = Self.choice(body["automatic"]) else { return nil }
            self = .updates(automatic: automatic)
        case "check-for-updates": self = .checkForUpdates
        case "install":
            guard let automatic = Self.choice(body["automatic"]) else { return nil }
            self = .install(automatic: automatic)
        case "update-install": self = .updateInstall
        case "browser-sign-in": self = .browserSignIn(recent: body["recent"] as? Bool ?? false)
        case "open-link":
            guard let url = (body["url"] as? String).flatMap(URL.init(string:)) else { return nil }
            self = .openLink(url)
        default: return nil
        }
    }

    // A JavaScript boolean arrives as a CFBoolean; a number or a string isn't a choice.
    private static func choice(_ value: Any?) -> Bool? {
        guard let value = value as? NSNumber, CFGetTypeID(value) == CFBooleanGetTypeID() else { return nil }
        return value.boolValue
    }

    // Only the instance's own pages may steer the app or move its window; any page, a sign-in included, may set its colors.
    var needsInstanceOrigin: Bool {
        switch self {
        case .theme: false
        case .drag, .frame, .switchInstance, .appearance, .updates, .checkForUpdates, .install, .updateInstall, .browserSignIn, .openLink: true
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
    static func source(geometry: ShellGeometry, appearance: ShellAppearance, updates: ShellUpdates? = nil, install: ShellInstall? = nil, instance: URL? = nil, active: Bool = true, bare: Bool = false, stylesheet: String = stylesheet) -> String {
        """
        (() => {
          if (window.kaesoShell) return;
          const own = \(isOrigin(instance));
          const root = document.documentElement;
          const handler = window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.\(handlerName);
          const post = (message) => { try { handler && handler.postMessage(message); } catch (_) {} };
          const lg = window.matchMedia("(min-width: 1024px)");
          const clock = Date.now;
          let placed = null;
          let appearance = \(appearance.json);
          const style = (a) => {
            appearance = Object.freeze({ sidebar: a.sidebar, transparency: a.transparency, styles: Object.freeze([...a.styles]) });
            root.setAttribute("data-shell-sidebar", a.sidebar);
            root.style.setProperty("--k-shell-through", Math.round(Math.max(0, a.transparency * 2 - 1) * 100) + "%");
          };
          style(appearance);
          let updates;
          const choose = (u) => { updates = Object.freeze({ automatic: u.automatic === true, version: String(u.version) }); };
          \(updates.map { "if (own) choose(\($0.json));" } ?? "")
          let install;
          const keep = (i) => { install = typeof i.automatic === "boolean" ? Object.freeze({ automatic: i.automatic }) : undefined; };
          \(install.map { "if (own) keep(\($0.json));" } ?? "")
          const place = (g) => {
            // A movement has one measure: with another one, as of a new zoom, the card is there at once.
            if (placed && (placed.rail !== g.rail || placed.inset !== g.inset)) settle();
            placed = g;
            for (const name of ["titlebar", "leading", "rail", "inset", "corner"]) root.style.setProperty("--k-shell-" + name, g[name] + "px");
            if (own && !popup && g.card !== "never") root.setAttribute("data-shell-card", g.card);
            else root.removeAttribute("data-shell-card");
            lay();
          };
          // A window a page opened has a title bar of its own, and none of the app's buttons stand on its page, which fills it.
          let popup = false;
          // Where nothing stands in the rail's place, the page's card has its room too. A page on its way doesn't say yet which it will
          // be, and keeps the place the app last saw: the console's own addresses show a spinner under a name until the session is known.
          let bare = own && \(bare);
          const isBare = () => {
            if (document.querySelector('[data-app-frame="screen"]')) return false;
            const page = document.body;
            if (!page || root.hasAttribute("data-boot")) return bare;
            if (!page.querySelector("#root")) return document.readyState !== "loading" || !!page.querySelector("h1") || bare;
            if (!page.querySelector("h1") || (/^[/](?:$|(?:orgs|settings)(?:[/]|$))/.test(window.location.pathname) && page.querySelector('main [role="status"]'))) return bare;
            return true;
          };
          // The card's left edge glides to its next place while everything is laid out for it already. Meanwhile the card is drawn here, in two
          // parts: one that stands still, and one with the left corners, which a transform moves; what stands beside it and in it goes along.
          let way = null, rail = null, words = null;
          const room = () => (bare ? placed.inset : placed.rail);
          const edge = () => way ? placed.rail + new DOMMatrixReadOnly(getComputedStyle(way.corners).transform).m41 : room();
          const settle = () => {
            if (!way) return;
            const { moves, card, waits } = way;
            way = null;
            for (const move of moves) move.cancel();
            card.remove();
            root.removeAttribute("data-shell-moving");
            if (waits) queueFrame();
          };
          const glide = (from, to, { at = 0, stays = false, arrives = false, gone = null } = {}) => {
            settle();
            if (from === to || placed.still || document.hidden || !root.hasAttribute("data-shell-card") || !root.hasAttribute("data-shell-beside") || !beside()) return;
            // What a page starts takes a few frames to the screen, so the first part of every movement stands still, and none of the way is lost.
            const lead = \(Int(CardGlide.lead * 1000)), duration = lead + \(Int(CardGlide.duration * 1000));
            if (at >= duration && !stays) return;
            const leaves = { offset: lead / duration, easing: getComputedStyle(root).getPropertyValue("--k-ease-drawer").trim() || "cubic-bezier(0.32, 0.72, 0, 1)" };
            const { rail: far, inset: near } = placed, share = (x) => (x - near) / (far - near);
            const card = document.createElement("div"), corners = document.createElement("div");
            card.setAttribute("data-shell-way", "");
            card.setAttribute("aria-hidden", "true");
            card.inert = true;
            card.append(document.createElement("i"), corners);
            corners.append(document.createElement("i"));
            const moves = [];
            // How much of a part shows is told for the start, the moment the card leaves, and the end.
            const move = (part, x, rest, shown) => {
              if (!part) return;
              const step = (at, n) => ({ ...(x && { transform: `translateX(${x(at) - rest}px)` }), ...(shown && { opacity: shown[n] }) });
              moves.push(part.animate([step(from, 0), { ...step(from, 1), ...leaves }, step(to, 2)], { duration, fill: "both" }));
            };
            const column = document.querySelector(".sidebar-motion"), icons = column && column.querySelector("[data-sidebar-rail]");
            const whole = (x) => x, half = (x) => x / 2, comes = arrives && [0, gone && icons ? 0 : 0.4, 1], shows = [share(from), share(from), share(to)];
            move(corners.firstChild, whole, far);
            if (icons) {
              move(icons, whole, far, shows);
              move(column.querySelector("[data-sidebar-panel]:not([data-panel-hidden])"), whole, far, comes);
              if (arrives) {
                const [margin, width] = settingsColumn(), farther = far - near;
                const along = 1 - (margin(width + farther) - margin(width)) / farther;
                // Not a transform, which would take the page's name out of the window's line.
                move(document.querySelector("[data-sidebar-follows]"), null, 0, comes);
                for (const part of document.querySelectorAll(FOLLOWS)) move(part, (x) => x * along, far * along);
              }
            } else {
              move(document.querySelector("main"), half, near / 2, comes);
            }
            // What was there before leaves with the edge too. The page has let go of it, so it is shown once more here.
            if (gone) {
              const last = gone.isConnected ? gone.cloneNode(true) : gone, left = document.createElement("div");
              left.setAttribute("data-shell-gone", icons ? "words" : "rail");
              left.append(last);
              card.append(left);
              if (icons) move(last, half, near / 2, [1, 0, 0]);
              else move(last, whole, far, shows);
            }
            root.append(card);
            root.setAttribute("data-shell-moving", "");
            const mine = (way = { moves, card, corners: corners.firstChild, waits: arrives });
            const arrive = () => way === mine && settle();
            const start = () => {
              if (way !== mine) return;
              for (const one of moves) arrives ? one.play() : (one.currentTime = at);
              if (!stays) moves[0].finished.then(arrive, () => {});
              // WebKit stops a page's clock while nobody sees its window; the card arrives anyway. One that leaves with its page waits for that.
              setTimeout(arrive, duration - at + (stays ? 1000 : 200));
              if (!mine.waits) return;
              mine.waits = false;
              sendFrame();
            };
            if (!arrives) return start();
            // A page that has only just come takes long to lay out and paint, and would eat most of the way. The card waits where it was
            // until frames come as usual, and the app hears of the page then, so that both start together.
            for (const one of moves) one.pause();
            let last = 0;
            const ready = (now) => {
              if (way !== mine || !mine.waits) return;
              if (last && now - last < 34) return start();
              last = now;
              requestAnimationFrame(ready);
            };
            requestAnimationFrame(ready);
            setTimeout(() => mine.waits && start(), 300);
          };
          // The page tells the app which it is, and moves its card by itself when it becomes the other while someone looks at it.
          const turn = () => {
            const next = isBare(), icons = document.querySelector(".sidebar-motion [data-sidebar-rail]"), page = next && document.querySelector("main");
            if (own && next !== bare) {
              const from = edge(), gone = next ? rail : words;
              bare = next;
              root.toggleAttribute("data-shell-bare", bare);
              if (next || icons) glide(from, room(), { arrives: true, gone });
              else settle();
              sendFrame();
            }
            rail = icons;
            words = page;
          };
          // The console's sidebar stands beside its page, and the page's line is the title bar's: at every width where the console says
          // so, or has said so on a page without a sidebar, and from 64rem in an older one, whose narrow window has the phone bar.
          const beside = () => {
            const screen = document.querySelector('[data-app-frame="screen"]');
            const told = screen ? screen.getAttribute("data-frame-nav") === "sidebar" : root.getAttribute("data-shell-card") === "always";
            return lg.matches || (told && !popup);
          };
          const lay = () => root.toggleAttribute("data-shell-beside", beside());
          const front = (active) => root.toggleAttribute("data-shell-inactive", !active);
          root.setAttribute("data-shell", "macos");
          // The console's corrections for older versions of this app leave one alone that lays the rail out itself.
          root.setAttribute("data-shell-rail", "");
          root.toggleAttribute("data-shell-bare", bare);
          if (own) {
            // The library's own mark for a pointer's press: what a page focuses by itself draws no keyboard ring before a key is used.
            root.setAttribute("data-k-pointer", "");
            // The library takes a Tab with a modifier for a shortcut, but ⌥Tab moves the focus from link to link.
            window.addEventListener("keydown", (e) => e.key === "Tab" && root.removeAttribute("data-k-pointer"), true);
          }
          place(\(geometry.json));
          // A popup runs its opener's script and hears that it is in front only once it has loaded.
          front(\(active) || !!window.opener);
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
              get install() { return install; },
              opensLinks: true,
            }),
            enumerable: false,
            configurable: false,
            writable: false,
          });
          const toggleSidebar = (pointer) => {
            const panels = document.querySelector("[data-sidebar-root] [data-sidebar-collapse]");
            const pages = document.querySelector("[data-sidebar-expand]");
            // Without room beside the page, only the page's button opens a hidden panel, and only the panel's own closes it.
            const hidden = document.querySelector("[data-panel-hidden]:not([data-panel-over])");
            const button = beside() ? (hidden ? pages || panels : panels || pages) : document.querySelector('[data-phone-bar] button[aria-haspopup="dialog"]');
            if (!button) return;
            // The library slides the panel beside a rail for a pointer alone, which it knows by the click's count.
            if (pointer && railed()) button.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail: 1 }));
            else button.click();
          };
          window.addEventListener("\(event)", (e) => {
            if (!e.detail) return;
            if (e.detail.type === "geometry") place(e.detail);
            if (e.detail.type === "appearance") style(e.detail);
            if (e.detail.type === "card") e.detail.from === null ? settle() : glide(e.detail.from, e.detail.leaves ? e.detail.to : room(), { at: Math.max(0, clock() - e.detail.since), stays: e.detail.leaves });
            if (e.detail.type === "active") front(e.detail.active === true);
            if (e.detail.type === "popup") {
              popup = true;
              root.setAttribute("data-shell-popup", "");
              root.removeAttribute("data-shell-card");
              lay();
            }
            if (e.detail.type === "updates" && updates) choose(e.detail);
            if (e.detail.type === "install" && own) keep(e.detail);
            if (e.detail.type === "toggle-sidebar") {
              if (e.detail.pointer) root.setAttribute("data-k-pointer", "");
              toggleSidebar(e.detail.pointer);
            }
            if (e.detail.type === "measure") sendFrame();
          });
          const INTERACTIVE = 'a[href],button,input,textarea,select,label,summary,video,audio,[contenteditable]:not([contenteditable="false"]),[role="button"],[role="link"],[role="tab"],[role="switch"],[role="checkbox"],[role="radio"],[role="slider"],[role="separator"],[role="combobox"],[role="textbox"],[role="option"],[role^="menuitem"],[tabindex]:not([tabindex="-1"]),[draggable="true"],[data-no-window-drag]';
          const LAYER = '[role="dialog"],[role="alertdialog"],[role="menu"],[role="listbox"],[role="tooltip"],[aria-modal="true"]';
          // The title bar's line, and the window's ground wherever it shows: around the card and in the rail.
          const GROUND = 'html[data-shell-card],[data-app-frame="screen"]:has(.sidebar-motion [data-sidebar-rail]),.sidebar-motion [data-sidebar-rail],.sidebar-motion [data-sidebar-rail] *';
          // A press on a scroll bar goes to what it scrolls, beyond that element's own width or height.
          const onScrollBar = (e, target) => {
            const edge = target === root ? { left: 0, top: 0 } : target.getBoundingClientRect();
            const beyond = (at, start, border, size) => size > 0 && at >= start + border + size;
            return beyond(e.clientX, edge.left, target.clientLeft, target.clientWidth) || beyond(e.clientY, edge.top, target.clientTop, target.clientHeight);
          };
          // Another site's page has the window's own band above it.
          if (own) document.addEventListener("mousedown", (e) => {
            if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
            const target = e.target instanceof Element ? e.target : e.target && e.target.parentElement;
            if (!target || (e.clientY >= placed.titlebar && !(beside() && target.matches(GROUND))) || onScrollBar(e, target) || target.closest(INTERACTIVE) || target.closest(LAYER) || document.querySelector('[aria-modal="true"]')) return;
            post({ type: "drag" });
          }, true);
          const railed = () => !!document.querySelector(".sidebar-motion [data-sidebar-rail]");
          // A page without a header of its own has its name on the title bar's line: beside a rail always, where a settings page's own
          // title already stands (shell.css), and without one once its title has scrolled away, with a hairline under it. The name
          // stays while it fades out.
          const nameLine = (main) => {
            const body = main.querySelector(":scope > header") ? null : main.querySelector(":scope > [data-frame-body]");
            const title = body && body.querySelector("h1");
            const away = !!title && (railed() ? !title.matches(".settings-column > header > h1") : title.getBoundingClientRect().bottom <= body.getBoundingClientRect().top);
            if (body && !railed()) body.toggleAttribute("data-shell-scrolled", body.scrollTop > 0);
            if (away) main.setAttribute("data-shell-title", title.textContent.trim());
            main.toggleAttribute("data-shell-titled", away);
          };
          document.addEventListener("scroll", (e) => {
            if (e.target instanceof Element && e.target.matches('[data-app-frame="screen"] > [data-sidebar-follows] > [data-frame-body]')) nameLine(e.target.parentElement);
          }, { capture: true, passive: true });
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
          const sendFrame = () => {
            queued = false;
            if (way && way.waits) return;
            const screen = document.querySelector('[data-app-frame="screen"]');
            const column = screen && screen.querySelector(".sidebar-motion");
            if (column !== watched) {
              if (watched) sizes.unobserve(watched);
              if (column) sizes.observe(column);
              watched = column;
            }
            const main = screen && screen.querySelector("[data-sidebar-follows]");
            if (main) nameLine(main);
            const present = !!screen;
            const collapsed = !!column && column.hasAttribute("data-collapsed");
            const rail = !!column && !!column.querySelector("[data-sidebar-rail]");
            // Without room beside the page the panel stays hidden and comes over it, where the window's button puts it away.
            const over = collapsed && !!column.querySelector('[data-sidebar-collapse][aria-expanded="true"]');
            // Older consoles have the backdrop without its mark.
            const covered = beside() && !!document.querySelector("[data-backdrop], .fixed.bg-overlay");
            const width = column && beside() ? Math.round(column.getBoundingClientRect().width) : 0;
            const panel = main ? getComputedStyle(main).getPropertyValue("--shell-page") || getComputedStyle(main).backgroundColor : "";
            const next = [present, collapsed, over, rail, covered, width, panel, bare].join("|");
            if (next === frame) return;
            frame = next;
            post({ type: "frame", present, collapsed, over, rail, covered, width, panel, bare });
          };
          // WebKit holds animation frames back while the window moves between spaces; the timer reports the frame anyway, so
          // a change then isn't lost and the queue never stays shut.
          const queueFrame = () => {
            if (queued) return;
            queued = true;
            requestAnimationFrame(() => queued && sendFrame());
            setTimeout(() => queued && sendFrame(), 200);
          };
          // What goes along with the card or the panel: all the page says, but not what stands on the window's line. As in shell.css.
          const FOLLOWS = [":not(header, :has(> .settings-column))", ":has(> .settings-column) > .settings-column > header > :not(h1)", ":has(> .settings-column) > .settings-column > :not(header)"].map((part) => "[data-sidebar-follows] > " + part).join();
          // A settings page's column has a new middle, so it goes a shorter way than the panel.
          const settingsColumn = () => {
            const column = document.querySelector("[data-sidebar-follows] > [data-frame-body] > .settings-column");
            const most = (column && parseFloat(getComputedStyle(column).maxWidth)) || Infinity;
            return [(width) => Math.max(0, (width - most) / 2), column ? column.parentElement.clientWidth : 0];
          };
          // The page's content goes along with a panel on its way: from where it starts, which is where it was when pressed again
          // before it arrived, to where it ends. Without the mark while it is measured, the page is at rest, and turning back is
          // a motion of its own.
          const slide = () => {
            root.removeAttribute("data-shell-sliding");
            const panel = document.querySelector(".sidebar-motion[data-sliding] [data-sidebar-panel] > div");
            const way = panel && panel.getAnimations().at(-1);
            if (!way) return;
            const [from, to] = way.effect.getKeyframes().map((k) => new DOMMatrixReadOnly(k.transform).m41);
            const [start, room] = settingsColumn(), width = panel.offsetWidth;
            const [beside, alone] = to < 0 ? [room - width, room] : [room, room + width];
            root.style.setProperty("--k-shell-slide", ((from - to) / width) * (width + start(beside) - start(alone)) + "px");
            root.setAttribute("data-shell-sliding", to < 0 ? "close" : "open");
            // Asking for them creates the content's animations now, so they start in the panel's frame and not one later.
            document.getAnimations();
          };
          new MutationObserver((changes) => {
            turn();
            lay();
            // Beside a rail the page's name is on the line from its first frame on.
            const main = document.querySelector('[data-app-frame="screen"] > [data-sidebar-follows]');
            if (main && railed()) nameLine(main);
            if (changes && changes.some((c) => c.attributeName === "data-sliding")) slide();
            queueFrame();
          }).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ["data-boot", "data-collapsed", "data-sliding", "data-panel-over", "data-frame-nav", "data-theme", "data-shell-sidebar", "lang"] });
          document.addEventListener("visibilitychange", () => document.hidden && settle());
          window.addEventListener("resize", queueFrame);
          window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", queueFrame);
          lg.addEventListener("change", () => {
            lay();
            queueFrame();
          });
          document.addEventListener("DOMContentLoaded", () => {
            turn();
            queueFrame();
          });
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
        dispatch(geometry.json.replacingOccurrences(of: "{", with: "{\"type\":\"geometry\",", range: geometry.json.range(of: "{")))
    }

    // Where the card was when its movement began, in the page's own pixels, and when that was: a page hears of it some time later.
    static func cardEvent(_ glide: CardGlide?, leaves: Bool, zoom: CGFloat, at now: CFTimeInterval) -> String {
        guard let glide else { return dispatch("{\"type\":\"card\",\"from\":null}") }
        let since = Date.now.timeIntervalSince1970 - (now - glide.announced)
        let places = "\"from\":\(ShellGeometry.number(glide.from / zoom)),\"to\":\(ShellGeometry.number(glide.to / zoom)),\"since\":\(Int(since * 1000))"
        return dispatch("{\"type\":\"card\",\(places),\"leaves\":\(leaves)}")
    }

    static func activeEvent(_ active: Bool) -> String {
        dispatch("{\"type\":\"active\",\"active\":\(active)}")
    }

    static let popupEvent = dispatch("{\"type\":\"popup\"}")

    static func toggleSidebarEvent(byPointer pointer: Bool) -> String {
        dispatch("{\"type\":\"toggle-sidebar\",\"pointer\":\(pointer)}")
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

    // Nil once the app no longer updates it, such as after an updater of its own was turned on.
    static func installEvent(_ install: ShellInstall?, at instance: URL) -> String {
        atInstance(instance, dispatch("{\"type\":\"install\",\"automatic\":\(install.map { "\($0.automatic)" } ?? "null")}"))
    }

    static func openedEvent(at instance: URL) -> String {
        atInstance(instance, dispatch("{\"type\":\"opened\"}"))
    }

    static func appearanceEvent(_ appearance: ShellAppearance) -> String {
        dispatch(appearance.json.replacingOccurrences(of: "{", with: "{\"type\":\"appearance\",", options: [], range: appearance.json.range(of: "{")))
    }
}
