export interface LastmodEntry {
  hash: string;
  date: string;
}

export type Lastmod = Record<string, LastmodEntry>;

export function contentHash(text: string | Uint8Array): string;
export function today(now?: Date): string;
export function readLastmod(file: string, command: string): Lastmod | null;
export function lastmodJson(manifest: Lastmod): string;
export function writeLastmod(file: string, manifest: Lastmod): void;
export function updateLastmod(
  manifest: Lastmod | null,
  hashes: ReadonlyMap<string, string>,
  dateOf: (page: string) => string,
): { manifest: Lastmod; changed: string[]; removed: string[] };
export function lastmodProblems(manifest: Lastmod, hashes: ReadonlyMap<string, string>, file: string, command: string): string[];
export function gitDate(files: string[], cwd: string): string | null;
