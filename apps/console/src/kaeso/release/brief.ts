/** What a release brings, in its notes' own words: their first paragraph and what they put first. */
export interface Brief {
  lead: string;
  points: { title: string; text: string }[];
}

const plain = (markdown: string) =>
  markdown
    .replace(/\s*\(?\[#\d+\]\([^)]*\)\)?/g, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\*\*|__|`/g, "")
    .replace(/\s+/g, " ")
    .trim();

// A sentence ends before a space and a capital, so neither "3.1.0" nor "e.g. this" ends one; Chinese puts no space there.
export const firstSentence = (text: string) => /^.*?(?:[.!?](?=\s+[\p{Lu}"“])|[。！？]|$)/u.exec(text)?.[0] ?? text;

const HEADING = /^#{1,6}\s/;
const BULLET = /^[*-]\s+/;
const TITLED = /^\*\*(.+?)[.:]?\*\*\s*(.*)$/s;

export function brief(notes: string, most = 3): Brief {
  const lines = notes.split(/\r?\n/);
  const first = lines.findIndex((l) => HEADING.test(l) || BULLET.test(l));
  const before = (first < 0 ? lines : lines.slice(0, first)).join("\n").trim();
  const lead = plain(before.replace(/\n\s*\n[\s\S]*$/, ""));
  const bullets: string[] = [];
  for (const line of first < 0 ? [] : lines.slice(first)) {
    if (BULLET.test(line)) bullets.push(line.replace(BULLET, ""));
    else if (/^\s+\S/.test(line) && !/^\s+[*-]\s/.test(line) && bullets.length) bullets[bullets.length - 1] += ` ${line.trim()}`;
  }
  const titled = bullets.filter((b) => TITLED.test(b));
  const points = (titled.length ? titled : bullets).slice(0, most).map((b) => {
    const [, title = "", rest = b] = TITLED.exec(b) ?? [];
    return { title: plain(title), text: firstSentence(plain(rest)) };
  });
  return { lead, points: points.filter((p) => p.title || p.text) };
}
