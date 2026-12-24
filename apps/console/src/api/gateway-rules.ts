import { locale, type Locale } from "~/i18n";

export type GatewayErrors = typeof import("./gateway-errors");

/**
 * The rules that translate the gateway's messages, with the texts they write; neither loads before something needs them.
 * `language` is the one whose texts are in, `undefined` when they couldn't be fetched.
 */
export async function loadGatewayErrors(): Promise<{ rules: GatewayErrors; language: Locale | undefined }> {
  const language = locale();
  const texts = language === "en" || import("~/i18n/translated").then((m) => m.errorTexts());
  const [rules, loaded] = await Promise.all([import("./gateway-errors"), texts]);
  return { rules, language: loaded ? language : undefined };
}
