/** The icons as the page shows them, the names nobody has explained, and the file the meanings were read from. */
export function readIcons(showcase: string): {
  icons: { group: string; name: string; says: string; where: string; also: string[] }[];
  missing: string[];
  from: string;
};
