import { useUiText } from "../i18n/context.js";

// One note for Link and Button, so the text and its fallback ship once wherever both load. Whoever copies the link's
// text doesn't get it with them.
export function NewTabNote() {
  const t = useUiText();
  return <span className="sr-only select-none">{t("link.opensInNewTab", " (opens in a new tab)")}</span>;
}
