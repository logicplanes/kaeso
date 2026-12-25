export interface LastmodEntry {
  hash: string;
  date: string;
}

export type Lastmod = Record<string, LastmodEntry>;

export function contentHash(text: string | Uint8Array): string;
export function today(now?: Date): string;
export function readLastmod(file: string): Lastmod | null;
export function lastmodJson(manifest: Lastmod): string;
export function writeLastmod(file: string, manifest: Lastmod): void;
export function dateLastmod(
  manifest: Lastmod | null,
  hashes: ReadonlyMap<string, string>,
  day: string,
): { manifest: Lastmod; changed: string[]; removed: string[] };
export function datesOf(manifest: Lastmod): Record<string, string>;
export function releaseDay(args: readonly string[], command: string): string;
