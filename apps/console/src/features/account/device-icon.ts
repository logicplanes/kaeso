import { icons, type IconData } from "@logicplanes/kaeso-ui";

/** The kind of device a user agent names; one it doesn't tell gets the icon of all of them. */
export function deviceIcon(ua: string | null | undefined): IconData {
  if (!ua) return icons.session;
  if (/iPad/.test(ua) || (/Android/.test(ua) && !/Mobile/.test(ua))) return icons.tablet;
  if (/iPhone|iPod|Android/.test(ua)) return icons.phone;
  return /Macintosh|Windows|CrOS|X11|Linux/.test(ua) ? icons.computer : icons.session;
}
