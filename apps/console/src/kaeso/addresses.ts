/** How much of a text is searched; whoever shows what was found says so where a text is longer. */
export const SEARCHED = 1_000_000;

// Endings that names of files have, too. Such a name is an address only with something a file doesn't have: a port, a path or an @.
const FILES = new Set(
  "md txt json yaml yml toml csv xml html htm css js mjs ts tsx jsx py rb go rs java sh sql log pdf png jpg jpeg gif svg zip exe lock env".split(" "),
);
const LINK = /(?<![a-z0-9+.-])[a-z][a-z0-9+.-]{0,30}:\/\/[^\s"'`<>\\]+/gi;
const IN_BRACKETS = /\[[0-9a-f:.]{2,45}(?:%[\w.]{1,20})?\](?::\d{1,5})?(?:\/[^\s"'`<>\\]*)?/gi;
const BETWEEN = /[\s"'`<>(){}[\]|\\,;*=&?#]+/;
const EDGES = /^[^\p{L}\p{N}:]+|[^\p{L}\p{N}/]+$/gu;
const LABEL = "[\\p{L}\\p{N}_](?:[\\p{L}\\p{N}_-]{0,61}[\\p{L}\\p{N}_])?";
const HOST = new RegExp(`^(?:${LABEL}\\.){1,126}(\\p{L}{2,63}|xn--[a-z\\d-]{1,59})$`, "iu");
const ONE_LABEL = new RegExp(`^${LABEL}$`, "u");

const isPort = (port: string) => Number(port) > 0 && Number(port) <= 65_535;
const isIpv4 = (host: string) => /^\d{1,3}(?:\.\d{1,3}){3}$/.test(host) && host.split(".").every((n) => Number(n) <= 255);
const isIpv6 = (host: string) => /^[\da-f:.]{3,45}$/i.test(host) && /\d/.test(host) && host.split(":").length > 2 && URL.canParse(`http://[${host}]/`);

function isHost(host: string, plain: boolean): boolean {
  if (isIpv4(host) || host.toLowerCase() === "localhost") return true;
  const end = HOST.exec(host)?.[1];
  if (!end) return false;
  // `get_user.name` is how programs name things; a host with an underscore has more to it.
  return !plain || (!FILES.has(end.toLowerCase()) && (!host.includes("_") || host.split(".").length > 2));
}

function addressIn(word: string): string | undefined {
  // `https:example.com` and `mailto:ada@example.com` lead somewhere without the two slashes.
  const said = word.replace(/^[a-z][a-z0-9+.-]{0,30}:(?!\d)(?=[^:]*$)/i, "").replace(/^\/+/, "");
  if (isIpv6(said.replace(/\/.*/s, ""))) return said;
  const [start = "", ...path] = said.split("/");
  const mail = start.split("@");
  const [host = "", port, ...more] = start.slice(start.lastIndexOf("@") + 1).split(":");
  if (more.length === 0 && (port === undefined || (/^\d{1,5}$/.test(port) && isPort(port)))) {
    if (isHost(host, port === undefined && path.length === 0 && mail.length === 1)) return said;
    // One word with a number after it is as often `limit:100`: it takes a port of four digits or a path to be an address.
    if (port !== undefined && ONE_LABEL.test(host) && !/^\d+$/.test(host) && (port.length > 3 || path.length > 0)) return said;
  }
  return path.find((part) => isHost(part, true));
}

/** The addresses a text names: links, mail addresses, names of hosts and IP addresses, each once as it first stands there. */
export function addressesIn(text: string): Map<string, string> {
  const found = new Map<string, string>();
  const add = (address: string) => {
    const key = address.toLowerCase();
    if (!found.has(key)) found.set(key, address);
  };
  const take = (address: string) => {
    add(address.replace(/[.,;:!?)\]}*_]+$/, ""));
    return " ";
  };
  // The full stops of other scripts lead to the same host.
  const rest = text
    .slice(0, SEARCHED)
    .replace(/(?<=[a-z\d-])[。．｡](?=[a-z\d-])/gi, ".")
    .replace(LINK, take)
    .replace(IN_BRACKETS, (all) => {
      const inside = all.slice(1, all.indexOf("]")).replace(/%.*/s, "");
      if (!isIpv6(inside)) return all;
      add(all.replace(/[.,;:!?]+$/, ""));
      return " ";
    });
  for (const piece of rest.split(BETWEEN)) {
    const address = addressIn(piece.replace(EDGES, ""));
    if (address) add(address);
  }
  return found;
}

/** The addresses `after` names and `before` didn't. */
export function newAddresses(before: string, after: string): string[] {
  const known = addressesIn(before);
  return [...addressesIn(after)].filter(([key]) => !known.has(key)).map(([, address]) => address);
}

/** Every text a value holds, its names too, one to a line. */
export function textsOf(value: unknown): string {
  const texts: string[] = [];
  const read = (v: unknown) => {
    if (typeof v === "string") texts.push(v);
    else if (Array.isArray(v)) v.forEach(read);
    else if (typeof v === "object" && v !== null)
      for (const [name, inside] of Object.entries(v)) {
        texts.push(name);
        read(inside);
      }
  };
  read(value);
  return texts.join("\n");
}
