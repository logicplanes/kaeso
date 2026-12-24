import { locale } from "~/i18n";

export type GatewayErrors = typeof import("./gateway-errors");

/** The rules that translate the gateway's messages, with the texts they write; neither loads before something needs them. */
export async function loadGatewayErrors(): Promise<GatewayErrors> {
  const texts = locale() === "en" ? undefined : import("~/i18n/translated").then((m) => m.errorTexts());
  const [rules] = await Promise.all([import("./gateway-errors"), texts]);
  return rules;
}
