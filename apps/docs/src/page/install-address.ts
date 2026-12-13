import { useSyncExternalStore } from "react";
import type { Block, Inline } from "~/markdown/ast";

export const ADDRESS_STORAGE_KEY = "kaeso-docs:address";
export const EXAMPLE_HOST = "kaeso.example.com";

export interface InstallAddress {
  origin: string;
  host: string;
  hostname: string;
}

// What a reader types: a host (`ai.example.org`), which is served over HTTPS, or an origin (`http://localhost:8080`).
export function parseAddress(input: string): InstallAddress | null {
  const text = input.trim();
  if (!text || /\s/.test(text)) return null;
  let url: URL;
  try {
    url = new URL(/^[a-z][a-z\d+.-]*:\/\//i.test(text) ? text : `https://${text}`);
  } catch {
    return null;
  }
  if ((url.protocol !== "https:" && url.protocol !== "http:") || url.username || url.password || !url.hostname) return null;
  if (url.host === EXAMPLE_HOST) return null;
  return { origin: url.origin, host: url.host, hostname: url.hostname };
}

const EXAMPLE = /(?<![\w.-])(https:\/\/|wss:\/\/)?kaeso\.example\.com(?![\w-]|\.\w)(:\d)?/g;

// The reader's port belongs to a URL and to a host a command connects to. An example that names a port keeps its own,
// and a domain setting (`--domain`, `KAESO_DOMAIN=`, `domain=`) is a name alone: the proxy listens on the port it's given.
const DOMAIN_SETTING = /domain[=\s]$/i;

export function withAddressIn(text: string, address: InstallAddress): string {
  return text.replace(EXAMPLE, (_, scheme: string | undefined, port: string | undefined, at: number) => {
    if (!scheme) {
      if (port) return address.hostname + port;
      return DOMAIN_SETTING.test(text.slice(0, at)) ? address.hostname : address.host;
    }
    const origin = port ? `${new URL(address.origin).protocol}//${address.hostname}${port}` : address.origin;
    return scheme === "wss://" ? origin.replace(/^http/, "ws") : origin;
  });
}

function inlines(xs: Inline[], change: (text: string) => string): Inline[] {
  return xs.map((x) => (x.t === "code" ? { ...x, v: change(x.v) } : "c" in x ? { ...x, c: inlines(x.c, change) } : x));
}

// Code is what a reader copies: blocks, code groups and code in running text. Headings keep their words, which are their anchors.
function changeCode(bs: Block[], change: (text: string) => string): Block[] {
  return bs.map((b): Block => {
    switch (b.t) {
      case "code":
        return { ...b, code: change(b.code) };
      case "codegroup":
        return { ...b, tabs: b.tabs.map((tab) => ({ ...tab, code: change(tab.code) })) };
      case "paragraph":
        return { ...b, c: inlines(b.c, change) };
      case "list":
        return { ...b, items: b.items.map((item) => ({ ...item, c: changeCode(item.c, change) })) };
      case "quote":
      case "callout":
        return { ...b, c: changeCode(b.c, change) };
      case "table":
        return { ...b, head: b.head.map((c) => inlines(c, change)), rows: b.rows.map((row) => row.map((c) => inlines(c, change))) };
      default:
        return b;
    }
  });
}

export function withAddress(blocks: Block[], address: InstallAddress): Block[] {
  return changeCode(blocks, (text) => withAddressIn(text, address));
}

export function usesAddress(blocks: Block[]): boolean {
  let found = false;
  changeCode(blocks, (text) => {
    found ||= withAddressIn(text, { origin: "", host: "", hostname: "" }) !== text;
    return text;
  });
  return found;
}

const listeners = new Set<() => void>();
let current: InstallAddress | null | undefined;

function read(): InstallAddress | null {
  try {
    return parseAddress(localStorage.getItem(ADDRESS_STORAGE_KEY) ?? "");
  } catch {
    return null;
  }
}

function snapshot(): InstallAddress | null {
  if (current === undefined) current = read();
  return current;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function setInstallAddress(address: InstallAddress | null): void {
  current = address;
  try {
    if (address) localStorage.setItem(ADDRESS_STORAGE_KEY, address.origin);
    else localStorage.removeItem(ADDRESS_STORAGE_KEY);
  } catch {
    // Without storage the address lasts until the page is left.
  }
  for (const listener of listeners) listener();
}

export function forgetInstallAddress(): void {
  current = undefined;
}

// The build writes every example with the placeholder; a reader's address applies once the page runs.
const placeholder = () => null;

export function useInstallAddress(): InstallAddress | null {
  return useSyncExternalStore(subscribe, snapshot, placeholder);
}
