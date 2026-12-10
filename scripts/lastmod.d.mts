export interface LastmodEntry {
  hash: string;
  date: string;
  since: string;
}

export type Lastmod = Record<string, LastmodEntry>;

export interface LastmodRead {
  manifest: Lastmod;
  conflicted: boolean;
}

export interface Release {
  version: string;
  date: string;
}

export function contentHash(text: string | Uint8Array): string;
export function today(now?: Date): string;
export function readLastmod(file: string, command: string): LastmodRead | null;
export function lastmodJson(manifest: Lastmod): string;
export function writeLastmod(file: string, manifest: Lastmod): void;
export function updateLastmod(
  manifest: Lastmod | null,
  hashes: ReadonlyMap<string, string>,
  dated: (page: string) => { date: string; since: string },
): { manifest: Lastmod; changed: string[]; removed: string[] };
export function lastmodProblems(read: LastmodRead, hashes: ReadonlyMap<string, string>, file: string, command: string): string[];
export function releasesOf(changelog: string): Release[];
export function readReleases(file: string): Release[];
export function liveDate(entry: LastmodEntry, releases: readonly Release[]): string;
export function gitSeed(files: string[], cwd: string): { date: string; since: string } | null;
