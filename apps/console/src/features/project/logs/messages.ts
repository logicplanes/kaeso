import { useEffect, useState } from "react";
import { loadGatewayErrors, type GatewayErrors } from "~/api/gateway-rules";
import { locale, type Locale } from "~/i18n";

let known: { rules: GatewayErrors; language: Locale } | undefined;

export interface LogMessage {
  text: string;
  provider?: string | undefined;
}

const RESTATES_STATUS =
  /^(overloaded|internal server error|server error|not found|bad gateway|service unavailable|gateway timeout|timeout|too many requests|rate limit(ed| reached)?)\.?$/i;

export function logMessage(
  errors: GatewayErrors | undefined,
  message: string | null | undefined,
  provider: string | null | undefined,
  providerName: (id: string) => string,
): LogMessage | null {
  if (!message || RESTATES_STATUS.test(message.trim())) return null;
  if (!errors) return { text: message };
  const translated = errors.knownMessage(message);
  if (translated !== undefined) return { text: translated };
  return provider ? { text: message, provider: providerName(provider) } : { text: message };
}

/** The gateway's messages in the console's language, once they are `wanted`; `undefined` while they load. */
export function useGatewayErrors(wanted = true): GatewayErrors | undefined {
  const [errors, setErrors] = useState(known?.language === locale() ? known.rules : undefined);
  useEffect(() => {
    if (errors || !wanted) return;
    let live = true;
    // Kept for the next page only with their texts, so a page after a failed load asks again.
    loadGatewayErrors().then(
      ({ rules, language }) => {
        if (language) known = { rules, language };
        if (live) setErrors(rules);
      },
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [errors, wanted]);
  return errors;
}
