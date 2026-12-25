/*
 * What the gateway takes for a secret in an error message before it stores it: `redact_tokens` in crates/kaeso-core/src/secret.rs.
 * Both follow crates/kaeso-core/tests/redaction.json, so typed text finds a stored message that had a key in it.
 */
const ACCOUNTS = ["org-", "proj_", "proj-"];
const KEYS = [
  ...["sk-", "sk_", "kso_", "key-", "xai-", "gsk_", "nvapi-", "AIza", "tgp_v1_", "vck_", "cohere_", "ak-", "csk-", "AQ.", "ya29.", "fw_", "hf_"],
  ...["jina_", "r8_", "doo_v1_", "dop_v1_"],
];
const PERPLEXITY_KEY = /^pplx-[A-Za-z0-9]{4,}$/;
const HETZNER_TOKEN = /^hit_(?=[A-Za-z]*[0-9]|[A-Za-z]{20})[A-Za-z0-9]{4,}$/;
const JWT = /^eyJ[\w-]*\.[\w-]{4,}\.[\w-]*$/;
const ACCOUNT_LABEL = /^(?:org|organization|account|user|project|workspace)$/i;
const REDACTED = "[redacted]";

const startOf = (token: string, starts: string[]) => starts.find((s) => token.length >= s.length + 4 && token.startsWith(s));

const keyStart = (token: string): string | undefined =>
  startOf(token, KEYS) ?? (PERPLEXITY_KEY.test(token) ? "pplx-" : HETZNER_TOKEN.test(token) ? "hit_" : JWT.test(token) ? "eyJ" : undefined);

export function redactTokens(text: string): string {
  let previous = "";
  let end = 0;
  return text.replace(/[\w*.-]+/g, (word, at: number) => {
    const token = word.replace(/\.+$/, "");
    const gap = text.slice(end, at);
    const labelled = ACCOUNT_LABEL.test(previous) && /^[\s:=("']+$/.test(gap) && token.length >= 8 && /\d/.test(token);
    previous = token;
    end = at + word.length;
    const shown = keyStart(token) ?? startOf(token, ACCOUNTS) ?? (labelled ? "" : undefined);
    return shown === undefined ? word : shown + REDACTED + word.slice(token.length);
  });
}

/** Whether a key or token stands in the text, where only an id belongs. Ids, also other services', aren't one. */
export const holdsKey = (text: string): boolean => (text.match(/[\w*.-]+/g) ?? []).some((word) => keyStart(word.replace(/\.+$/, "")) !== undefined);

const KAESO_KEY = /sk-kso-(?:(?:org|src|scim)-)?[A-Za-z0-9]{6}(?=[A-Za-z0-9])/i;
const SECRET = /(?:sk-|kso_)[\w-]{16,}/i;
const BEARER = /\bBearer\s+(\S{16,})/i;
// Long runs nobody types: of letters and digits alone, or with `_` where capitals and digits mix, unlike in a name.
const LONG_RUN = /[A-Za-z0-9+]{32,}|(?=[\w+]*[A-Z])(?=[\w+]*[0-9])[\w+]{32,}/;
const ID = /(?<![\w+])(?:[a-z]+_[0-9a-z]+|(?:srvtoolu|toolu|msg|req|resp|call)_[A-Za-z0-9]+)(?![\w+])/g;
const TOLD = 8;

/**
 * A word to search for, on its way into an address, where it ends in logs: of a secret in it, only the start. Of a Kaeso key that is
 * what the key shows of itself, which finds it. Stricter than `redactTokens`, as names and ids are short.
 */
export function withoutSecret(word: string): string {
  const key = KAESO_KEY.exec(word);
  if (key) return key[0];
  const secret = SECRET.exec(word)?.[0] ?? BEARER.exec(word)?.[1] ?? LONG_RUN.exec(word.replace(ID, " "))?.[0];
  return secret ? secret.slice(0, TOLD) : word;
}
