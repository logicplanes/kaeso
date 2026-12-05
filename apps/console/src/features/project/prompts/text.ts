import { t } from "~/i18n";

export const versionName = (version: number): string => t("project.prompts.versionShort", "v{version}", { version });

export const labelText = (l: { label: string; version: number }): string =>
  t("project.prompts.labelAt", "{label} · v{version}", { label: l.label, version: l.version });

/** The variables a text uses, as the gateway reads `{{name}}`: each once, in the order they first appear. */
export function placeholders(text: string): string[] {
  const found: string[] = [];
  text.replace(/\{\{([A-Za-z_][A-Za-z0-9_]{0,63})\}\}/g, (whole, name: string) => {
    if (!found.includes(name)) found.push(name);
    return whole;
  });
  return found;
}
