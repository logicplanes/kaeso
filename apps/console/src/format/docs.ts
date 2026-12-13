import { locale } from "~/i18n";

export function docsPage(path: string): string {
  const current = locale();
  return `https://docs.kaeso.app${current === "en" ? "" : `/${current}`}${path}`;
}

// A link, not window.open: the Kaeso apps send a link a person follows to their browser and keep a page a script opens.
export function openDocs(path: string): void {
  const link = document.createElement("a");
  link.href = docsPage(path);
  link.target = "_blank";
  link.rel = "noopener noreferrer";
  link.click();
}
