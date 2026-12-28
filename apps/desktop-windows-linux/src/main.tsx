import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { ThemeProvider, Toaster, TooltipProvider } from "@logicplanes/kaeso-ui";
import { LocaleProvider, loadUiMessages, type UiMessages } from "@logicplanes/kaeso-ui/i18n";
import { App } from "./app";
import { Logs } from "./logs";
import { logShell, shell } from "./shell";
import { localeOf, translator } from "./text";
import type { Snapshot } from "./types";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");

const asksForLog = new URLSearchParams(window.location.search).has("log");

async function page(first: Snapshot, messages: UiMessages | undefined): Promise<ReactNode> {
  if (!asksForLog) return <App shell={shell} first={first} local={await shell.localState()} messages={messages} />;
  const locale = localeOf(first.locale);
  return (
    <LocaleProvider locale={locale} messages={messages}>
      <ThemeProvider>
        <TooltipProvider>
          <Logs t={translator(locale, first.platform)} locale={locale} shell={logShell} />
          <Toaster />
        </TooltipProvider>
      </ThemeProvider>
    </LocaleProvider>
  );
}

void shell.snapshot().then(async (first) => {
  const locale = localeOf(first.locale);
  document.documentElement.lang = locale;
  const messages = await loadUiMessages(locale);
  createRoot(root).render(<StrictMode>{await page(first, messages)}</StrictMode>);
});
