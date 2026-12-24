const KAESO_KEY = /sk-kso-(?:(?:org|src|scim)-)?[A-Za-z0-9]{6}(?=[A-Za-z0-9])/i;
// A provider's key, a Kaeso token, or any run of characters nobody types; ids are shorter.
const OTHER_SECRET = /(?:sk-|kso_)[A-Za-z0-9_-]{16,}|[A-Za-z0-9+/_]{32,}/i;
const TOLD = 8;

/**
 * Typed text on its way into an address, where it ends in logs: of a secret in it, only the start. Of a Kaeso key that is what the
 * key shows of itself, which finds it.
 */
export function withoutSecret(text: string): string {
  const key = KAESO_KEY.exec(text);
  if (key) return key[0];
  const other = OTHER_SECRET.exec(text);
  return other ? other[0].slice(0, TOLD) : text;
}
