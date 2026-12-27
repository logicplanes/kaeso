import { useSyncExternalStore, type ReactNode } from "react";
import { navigate } from "astro:transitions/client";
import { Button, Menu, icons } from "@logicplanes/kaeso-ui";
import { LocaleProvider, loadUiMessages, type UiMessages } from "@logicplanes/kaeso-ui/i18n";
import { DOCS_LANGUAGES, DOCS_LANG_STORAGE_KEY, docsLangOf, localizedPath, pageOfPath, parseDocsLang, type DocsLang } from "./languages";

export type { DocsLang } from "./languages";

function remember(lang: DocsLang) {
  try {
    localStorage.setItem(DOCS_LANG_STORAGE_KEY, lang);
  } catch {}
}

const DOCS_TEXT: Record<Exclude<DocsLang, "en">, Record<string, string>> = {
  de: {
    Fields: "Felder",
    "Buttons and links": "Buttons und Links",
    "Rows and tables": "Zeilen und Tabellen",
    "Bars over a list": "Leisten über einer Liste",
    "Choosing one or some": "Auswählen",
    Layers: "Ebenen",
    "Small marks": "Kleine Zeichen",
    Messages: "Meldungen",
    "Charts and numbers": "Diagramme und Zahlen",
    "Text and code": "Text und Code",
    Frame: "Rahmen",
    "Requests and routes": "Anfragen und Routen",
    Structure: "Gliederung",
    Kinds: "Arten",
    "When to use another": "Wann etwas anderes besser passt",
    Import: "Import",
    Overview: "Übersicht",
    Installation: "Installation",
    Theming: "Theming",
    "Moving up": "Umstieg",
    "For agents": "Für Agents",
    Changelog: "Änderungen",
    Components: "Komponenten",
    "Get started": "Loslegen",
    Search: "Suchen",
    Language: "Sprache",
    Theme: "Design",
    System: "System",
    Examples: "Beispiele",
    Props: "Props",
    "Not found": "Nicht gefunden",
    "This page doesn't exist.": "Diese Seite gibt es nicht.",
    "The link may be old, or the page moved.": "Der Link ist vielleicht veraltet, oder die Seite wurde verschoben.",
    "Go to the overview": "Zur Übersicht",
    "Copy page": "Seite kopieren",
    Copied: "Kopiert",
    "View source": "Quelltext ansehen",
    "Show code": "Code anzeigen",
    "Hide code": "Code ausblenden",
    "On this page": "Auf dieser Seite",
    "Open navigation": "Navigation öffnen",
    "Find a component": "Komponente finden",
    "Expand sidebar": "Seitenleiste ausklappen",
    "Kaeso UI home": "Startseite von Kaeso UI",
    "Copy code": "Code kopieren",
    Guides: "Anleitungen",
    Documentation: "Dokumentation",
    States: "Zustände",
    Light: "Hell",
    Dark: "Dunkel",
    "All examples": "Alle Beispiele",
    "All states · light and dark": "Alle Zustände · hell und dunkel",
    "Search pages, components, props and examples": "Seiten, Komponenten, Props und Beispiele suchen",
    Part: "Teil",
    Prop: "Prop",
    Description: "Beschreibung",
    Example: "Beispiel",
    "{label}: {name}": "{label}: {name}",
    "Nothing matches. Try a component or a prop name.": "Keine Treffer. Suchen Sie nach einer Komponente oder einem Prop.",
    Legal: "Rechtliches",
    Privacy: "Datenschutz",
    "Legal notice": "Impressum",
  },
  "zh-CN": {
    Fields: "输入控件",
    "Buttons and links": "按钮与链接",
    "Rows and tables": "行与表格",
    "Bars over a list": "列表上方的栏",
    "Choosing one or some": "选择",
    Layers: "浮层",
    "Small marks": "小标记",
    Messages: "消息",
    "Charts and numbers": "图表与数字",
    "Text and code": "文本与代码",
    Frame: "框架",
    "Requests and routes": "请求与路由",
    Structure: "结构",
    Kinds: "种类",
    "When to use another": "何时改用其他组件",
    Import: "导入",
    Overview: "概览",
    Installation: "安装",
    Theming: "主题",
    "Moving up": "升级",
    "For agents": "面向智能体",
    Changelog: "更新日志",
    Components: "组件",
    "Get started": "开始使用",
    Search: "搜索",
    Language: "语言",
    Theme: "主题",
    System: "跟随系统",
    Examples: "示例",
    Props: "属性",
    "Not found": "未找到",
    "This page doesn't exist.": "此页面不存在。",
    "The link may be old, or the page moved.": "链接可能已过期，或页面已移动。",
    "Go to the overview": "前往概览",
    "Copy page": "复制页面",
    Copied: "已复制",
    "View source": "查看源码",
    "Show code": "显示代码",
    "Hide code": "隐藏代码",
    "On this page": "本页内容",
    "Open navigation": "打开导航",
    "Find a component": "查找组件",
    "Expand sidebar": "展开侧边栏",
    "Kaeso UI home": "Kaeso UI 首页",
    "Copy code": "复制代码",
    Guides: "指南",
    Documentation: "文档",
    States: "状态",
    Light: "浅色",
    Dark: "深色",
    "All examples": "全部示例",
    "All states · light and dark": "全部状态 · 浅色和深色",
    "Search pages, components, props and examples": "搜索页面、组件、属性和示例",
    Part: "子组件",
    Prop: "属性",
    Description: "描述",
    Example: "示例",
    "{label}: {name}": "{label}：{name}",
    "Nothing matches. Try a component or a prop name.": "没有匹配项，请尝试组件名或属性名。",
    Legal: "法律信息",
    Privacy: "隐私政策",
    "Legal notice": "法律声明",
  },
};

export function docsText(lang: DocsLang, english: string): string {
  if (lang === "en") return english;
  const key = english.replace(/\s+/g, " ").trim();
  return DOCS_TEXT[lang][key] ?? loaded.get(lang)?.text[key] ?? english;
}

export function inlineCode(text: string): string {
  const escaped = text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  return escaped.replace(/`([^`]+)`/g, '<code class="code-mark mono rounded-code text-fg">$1</code>');
}

interface Snapshot {
  lang: DocsLang;
  locale: string;
  messages: UiMessages;
}

type Catalog = { messages: UiMessages; text: Record<string, string> };
const ENGLISH: Snapshot = { lang: "en", locale: "en", messages: {} };
const loaded = new Map<DocsLang, Catalog>([["en", { messages: {}, text: {} }]]);
const loading = new Map<DocsLang, Promise<void>>();
const listeners = new Set<() => void>();
let current: Snapshot = ENGLISH;

type Texts = { default: Record<string, string> };

// The server writes whole pages. The browser only needs what the interactive parts show, and waits for it before they work.
const pageTexts = (lang: Exclude<DocsLang, "en">): Promise<Texts> =>
  import.meta.env.SSR ? import(`../i18n/${lang}.json`) : import(`../generated/interface/${lang}.json`);

/** Every text of a language, for the search. */
export async function loadDocsTexts(lang: DocsLang): Promise<void> {
  if (lang === "en") return;
  const [all] = await Promise.all([import(`../i18n/${lang}.json`) as Promise<Texts>, loadDocsLang(lang)]);
  const catalog = loaded.get(lang);
  if (catalog) catalog.text = all.default;
}

export function loadDocsLang(lang: DocsLang): Promise<void> {
  if (lang === "en" || loaded.has(lang)) return Promise.resolve();
  let p = loading.get(lang);
  if (!p) {
    p = Promise.all([loadUiMessages(lang), pageTexts(lang)]).then(
      ([messages, text]) => void loaded.set(lang, { messages, text: text.default }),
      (error: unknown) => {
        loading.delete(lang);
        throw error;
      },
    );
    loading.set(lang, p);
  }
  return p;
}

function show(lang: DocsLang) {
  if (current.lang === lang) return;
  current = { lang, locale: lang, messages: loaded.get(lang)?.messages ?? {} };
  for (const l of listeners) l();
}

export async function renderDocsLang(lang: DocsLang): Promise<void> {
  await loadDocsLang(lang);
  show(lang);
}

export async function prepareDocsPage(param: string | undefined): Promise<DocsLang> {
  const lang = docsLangOf(param);
  await renderDocsLang(lang);
  return lang;
}

const documentLang = () => parseDocsLang(document.documentElement.lang) ?? "en";

if (typeof document !== "undefined") {
  await renderDocsLang(documentLang());
  document.addEventListener("astro:before-preparation", (event) => {
    const load = event.loader;
    event.loader = async () => {
      await Promise.all([load(), loadDocsLang(pageOfPath(event.to.pathname).lang).catch(() => undefined)]);
    };
  });
  document.addEventListener("astro:after-swap", () => show(documentLang()));
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
const getSnapshot = () => current;

export function setDocsLang(lang: DocsLang) {
  remember(lang);
  void navigate(`${localizedPath(lang, pageOfPath(location.pathname).path)}${location.hash}`);
}

export function useDocsLang(): Snapshot {
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

export function DocsLocale({ children }: { children: ReactNode }) {
  const { locale, messages } = useDocsLang();
  return (
    <LocaleProvider locale={locale} messages={messages}>
      {children}
    </LocaleProvider>
  );
}

export function DocsLanguageMenu() {
  const { lang } = useDocsLang();
  const name = DOCS_LANGUAGES.find((l) => l.value === lang)?.label ?? lang;
  return (
    <Menu>
      <Menu.Trigger>
        <Button variant="ghost" size="sm" leadingIcon={icons.language} aria-label={`${docsText(lang, "Language")}${lang === "zh-CN" ? "：" : ": "}${name}`}>
          <span lang={lang}>{name}</span>
        </Button>
      </Menu.Trigger>
      <Menu.Content side="top" align="end" className="min-w-180">
        <Menu.RadioGroup value={lang} onValueChange={(v) => setDocsLang(parseDocsLang(String(v)) ?? "en")}>
          {DOCS_LANGUAGES.map((l) => (
            <Menu.RadioItem key={l.value} value={l.value}>
              <span lang={l.value}>{l.label}</span>
            </Menu.RadioItem>
          ))}
        </Menu.RadioGroup>
      </Menu.Content>
    </Menu>
  );
}
