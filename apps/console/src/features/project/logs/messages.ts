import { useEffect, useState } from "react";
import { loadGatewayErrors, type GatewayErrors } from "~/api/gateway-rules";

let gatewayErrors: GatewayErrors | undefined;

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
  const known = errors.knownMessage(message);
  if (known !== undefined) return { text: known };
  return provider ? { text: message, provider: providerName(provider) } : { text: message };
}

/** The gateway's messages in the console's language, once they are `wanted`; `undefined` while they load. */
export function useGatewayErrors(wanted = true): GatewayErrors | undefined {
  const [errors, setErrors] = useState(gatewayErrors);
  useEffect(() => {
    if (errors || !wanted) return;
    let live = true;
    void loadGatewayErrors().then((m) => {
      gatewayErrors = m;
      if (live) setErrors(m);
    });
    return () => {
      live = false;
    };
  }, [errors, wanted]);
  return errors;
}
