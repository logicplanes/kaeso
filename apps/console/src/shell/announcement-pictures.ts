import type { AnnouncementView } from "~/api/generated/types";

// Those that are there. Any other isn't shown: its room would stay empty, and the text jump when it came. Held, so that the
// browser draws them at once.
const loaded = new Map<string, HTMLImageElement>();
const address = (hash: string) => `/platform/v1/me/announcements/pictures/${hash}`;

async function load(hash: string): Promise<void> {
  const image = new Image();
  image.src = address(hash);
  await image.decode();
  loaded.set(hash, image);
}

/** Loads what one announcement shows. Settles once every picture can be drawn, or didn't come. */
export async function loadPictures({ picture, text }: AnnouncementView): Promise<void> {
  const inText = text.match(/(?<=\]\(picture:)[0-9a-f]{64}(?=\))/g) ?? [];
  await Promise.allSettled([...new Set(picture ? [picture, ...inText] : inText)].map(load));
}

/** Where this install serves each picture that is there now, by its hash: one that comes later moves nothing any more. */
export function picturesNow(): (hash: string) => string | undefined {
  const now = new Set(loaded.keys());
  return (hash) => (now.has(hash) ? address(hash) : undefined);
}
