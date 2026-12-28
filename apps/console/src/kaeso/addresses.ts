// Long enough for any definition people review; what comes after it is there to read all the same.
const READ = 200_000;
// Names of files look like names of hosts.
const FILES = new Set(
  "md txt json yaml yml toml csv xml html htm css js mjs ts tsx jsx py rb go rs java sh sql log pdf png jpg jpeg gif svg zip exe lock env".split(" "),
);
const ADDRESS =
  /(?<![\p{L}\p{N}.@_-])(?:https?:\/\/[^\s"'<>\\)\]]{1,300}|(?:[\w.+-]{1,64}@)?(?:[\p{L}\p{N}][\p{L}\p{N}-]{0,62}\.){1,8}(\p{L}{2,24})(?![\p{L}\p{N}_-]|\.\p{L}))/gu;

/** The addresses a text names: links, mail addresses and names of hosts. */
export function addressesIn(text: string): Set<string> {
  const found = new Set<string>();
  for (const [all, end] of text.slice(0, READ).matchAll(ADDRESS)) if (!end || !FILES.has(end.toLowerCase())) found.add(all.replace(/[.,;:!?]+$/, ""));
  return found;
}

/** The addresses `after` names and `before` didn't. */
export function newAddresses(before: string, after: string): string[] {
  const known = addressesIn(before);
  return [...addressesIn(after)].filter((a) => !known.has(a));
}
