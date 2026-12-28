/** What an owner asks for around its mark, drawn 24px tall: the tile that keeps its clear space, in pixels. */
export interface ProviderMarkRoom {
  tile: { width: number; height: number };
  /** The background the owner approves for the mark, as a class. */
  ground: string;
}

type ProviderPictureSize = readonly [width: number, height: number, right?: number, down?: number];

/** An owner's mark: its own file, unchanged, and how it stands on a tile. */
interface ProviderPicture {
  /** The picture's address, for light backgrounds where the owner has two versions. */
  image: string;
  /** The owner's version for dark backgrounds. */
  dark?: string | undefined;
  /** In percent of the tile, so every mark weighs the same to the eye: width, height, and how far it moves to stand in the middle. */
  size?: ProviderPictureSize | undefined;
  /** The same for the dark version, where its canvas differs. */
  darkSize?: ProviderPictureSize | undefined;
  /** An app icon with its own background: it fills the tile. */
  fill?: true | undefined;
  /** Its owner's rules want nothing around it: no tile of Kaeso's, no line over it, no corner cut. */
  alone?: true | undefined;
  /** The app icon's own background color, which carries on to the tile's edge where the icon has corners or room of its own. */
  behind?: string | undefined;
  /** The same for the dark version. */
  darkBehind?: string | undefined;
  /** The owner's only version needs this theme's background, so the tile keeps it in both. */
  on?: "light" | "dark" | undefined;
  /** The smallest tile that keeps the owner's minimum size, 0 for none; smaller ones show Kaeso's icon. */
  from?: number | undefined;
  /** The owner's own site icon, which smaller tiles show where the owner has one. */
  small?: { image: string; size?: ProviderPictureSize | undefined; fill?: true | undefined } | undefined;
  /** Set where the owner's rules need more room than a square tile has; smaller tiles show the provider icon. */
  room?: ProviderMarkRoom | undefined;
  d?: undefined;
  color?: undefined;
}

/** What stands on a provider's tile: its owner's file, or the icon Kaeso drew where it doesn't show the owner's mark. */
export type ProviderMark = { d: string; color: string; image?: undefined } | ProviderPicture;
