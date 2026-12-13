import { useEffect, useRef, useState, type FormEvent } from "react";
import { Button, Input, Menu, Popover } from "@logicplanes/kaeso-ui";
import { LANGUAGE_NAMES, LOCALES, isLocale, type Locale } from "~/i18n/locales";
import { useSiteLocale } from "~/i18n/text";
import { EXAMPLE_HOST, parseAddress, setInstallAddress, useInstallAddress } from "~/page/install-address";
import { AddressButton, MoreButton, markdownPath } from "~/page/page-actions";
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
  const t = PAGE_MENU[useSiteLocale()];
  const trigger = useRef<HTMLButtonElement>(null);
  const clickedWhileLoading = useRef(opening);
  useEffect(() => {
    if (!clickedWhileLoading.current) return;
    trigger.current?.focus();
    trigger.current?.click();
  }, []);
  const markdown = markdownPath(path);
  const ask = encodeURIComponent(t.ask.replace("{url}", new URL(markdown, location.origin).href));
  return (
    <Menu>
      <Menu.Trigger>
        <MoreButton ref={trigger} />
      </Menu.Trigger>
      <Menu.Content align="start" className="min-w-200">
        <Menu.LinkItem href={markdown} external>
          {t.markdown}
        </Menu.LinkItem>
        <Menu.LinkItem href={`https://chatgpt.com/?q=${ask}`} external>
          {t.chatgpt}
        </Menu.LinkItem>
        <Menu.LinkItem href={`https://claude.ai/new?q=${ask}`} external>
          {t.claude}
        </Menu.LinkItem>
      </Menu.Content>
    </Menu>
  );
}

const ADDRESS: Record<Locale, { title: string; label: string; help: string; use: string; reset: string }> = {
  en: {
    title: "Your Kaeso address",
    label: "Address",
    help: "Examples on every page use it in place of {example}. It stays in this browser.",
    use: "Use this address",
    reset: "Use the example",
  },
  de: {
    title: "Ihre Kaeso-Adresse",
    label: "Adresse",
    help: "Die Beispiele auf jeder Seite verwenden sie anstelle von {example}. Sie bleibt in diesem Browser.",
    use: "Diese Adresse verwenden",
    reset: "Beispiel verwenden",
  },
  "zh-CN": {
    title: "您的 Kaeso 地址",
    label: "地址",
    help: "每个页面的示例都会用它替换 {example}。它只保存在此浏览器中。",
    use: "使用此地址",
    reset: "使用示例地址",
  },
};

const shown = (address: { origin: string; host: string } | null) =>
  !address ? "" : address.origin === `https://${address.host}` ? address.host : address.origin;

export function AddressPopover({ opening }: { opening: boolean }) {
  const t = ADDRESS[useSiteLocale()];
  const address = useInstallAddress();
  const [open, setOpen] = useState(opening);
  const [text, setText] = useState(shown(address));
  const parsed = parseAddress(text);
  const change = (next: boolean) => {
    if (next) setText(shown(address));
    setOpen(next);
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!parsed) return;
    setInstallAddress(parsed);
    setOpen(false);
  };
  const reset = () => {
    setInstallAddress(null);
    setOpen(false);
  };
  return (
    <Popover open={open} onOpenChange={change} trapFocus>
      <Popover.Trigger>
        <AddressButton />
      </Popover.Trigger>
      <Popover.Content title={t.title} align="start">
        <form onSubmit={submit} className="flex w-320 max-w-full flex-col gap-12">
          <Input
            label={t.label}
            description={t.help.replace("{example}", EXAMPLE_HOST)}
            placeholder={EXAMPLE_HOST}
            value={text}
            onChange={(event) => setText(event.target.value)}
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            inputMode="url"
          />
          <div className="flex flex-wrap justify-end gap-8">
            <Button type="button" variant="ghost" size="sm" disabled={!address} onClick={reset}>
              {t.reset}
            </Button>
            <Button type="submit" variant="primary" size="sm" disabled={!parsed}>
              {t.use}
            </Button>
          </div>
        </form>
      </Popover.Content>
    </Popover>
  );
}
