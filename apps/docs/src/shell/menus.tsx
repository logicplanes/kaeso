import { useEffect, useRef } from "react";
import { Menu } from "@logicplanes/kaeso-ui";
import { LANGUAGE_NAMES, LOCALES, isLocale, type Locale } from "~/i18n/locales";
import { useSiteLocale } from "~/i18n/text";
import { MoreButton, markdownPath } from "~/page/page-actions";
import { LanguageButton } from "./language-button";
import { useSwitchLocale } from "./use-switch-locale";

export default function LanguageMenu({ opening }: { opening: boolean }) {
  const trigger = useRef<HTMLButtonElement>(null);
  const clickedWhileLoading = useRef(opening);
  const locale = useSiteLocale();
  const switchTo = useSwitchLocale();
  useEffect(() => {
    if (!clickedWhileLoading.current) return;
    trigger.current?.focus();
    trigger.current?.click();
  }, []);
  return (
    <Menu>
      <Menu.Trigger>
        <LanguageButton ref={trigger} />
      </Menu.Trigger>
      <Menu.Content side="top" align="end" className="min-w-180">
        <Menu.RadioGroup
          value={locale}
          onValueChange={(value) => {
            if (isLocale(value) && value !== locale) switchTo(value);
          }}
        >
          {LOCALES.map((l) => (
            <Menu.RadioItem key={l} value={l}>
              <span lang={l}>{LANGUAGE_NAMES[l]}</span>
            </Menu.RadioItem>
          ))}
        </Menu.RadioGroup>
      </Menu.Content>
    </Menu>
  );
}

// The menus load together, after the first paint: the language menu at the sidebar's foot and a page's menu beside Copy page.
// The page menu's words load with it, not with every page.
const PAGE_MENU: Record<Locale, { markdown: string; chatgpt: string; claude: string; ask: string }> = {
  en: { markdown: "View as Markdown", chatgpt: "Open in ChatGPT", claude: "Open in Claude", ask: "Read {url} and answer my questions about it." },
  de: {
    markdown: "Als Markdown ansehen",
    chatgpt: "In ChatGPT öffnen",
    claude: "In Claude öffnen",
    ask: "Lesen Sie {url} und beantworten Sie meine Fragen dazu.",
  },
  "zh-CN": { markdown: "以 Markdown 查看", chatgpt: "在 ChatGPT 中打开", claude: "在 Claude 中打开", ask: "请阅读 {url}，然后回答我关于它的问题。" },
};

export function PageMenu({ path, opening }: { path: string; opening: boolean }) {
  const trigger = useRef<HTMLButtonElement>(null);
  const clickedWhileLoading = useRef(opening);
  useEffect(() => {
    if (!clickedWhileLoading.current) return;
    trigger.current?.focus();
    trigger.current?.click();
  }, []);
  return (
    <Menu>
      <Menu.Trigger>
        <MoreButton ref={trigger} />
      </Menu.Trigger>
      <Menu.Content align="start" className="min-w-200">
        <PageMenuItems path={path} />
      </Menu.Content>
    </Menu>
  );
}

// Only an open menu draws its items, so the address they ask about is read in the browser, never while the build renders the page.
function PageMenuItems({ path }: { path: string }) {
  const t = PAGE_MENU[useSiteLocale()];
  const markdown = markdownPath(path);
  const ask = encodeURIComponent(t.ask.replace("{url}", new URL(markdown, location.origin).href));
  return (
    <>
      <Menu.LinkItem href={markdown} external>
        {t.markdown}
      </Menu.LinkItem>
      <Menu.LinkItem href={`https://chatgpt.com/?q=${ask}`} external>
        {t.chatgpt}
      </Menu.LinkItem>
      <Menu.LinkItem href={`https://claude.ai/new?q=${ask}`} external>
        {t.claude}
      </Menu.LinkItem>
    </>
  );
}
