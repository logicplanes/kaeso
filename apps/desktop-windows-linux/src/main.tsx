import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { loadUiMessages } from "@logicplanes/kaeso-ui/i18n";
import { App } from "./app";
import { shell } from "./shell";
import { localeOf } from "./text";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");

void shell.snapshot().then(async (first) => {
  const locale = localeOf(first.locale);
  document.documentElement.lang = locale;
  const messages = await loadUiMessages(locale);
  createRoot(root).render(
    <StrictMode>
      <App shell={shell} first={first} messages={messages} />
    </StrictMode>,
  );
});
