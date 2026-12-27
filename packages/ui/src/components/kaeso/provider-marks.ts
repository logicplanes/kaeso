import { BEDROCK_ICON, FAL_ICON, QIANFAN_ICON } from "./own-drawings.js";

export interface ProviderMarkStop {
  offset: number;
  color: string;
}

// x1…y2 are fractions of the part's bounding box (SVG's objectBoundingBox units), or units of the mark's canvas with `canvas`,
// copied from the owner's SVG.
export interface ProviderMarkGradient {
  canvas?: true | undefined;
  transform?: string | undefined;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  stops: readonly ProviderMarkStop[];
}

export type ProviderMarkPart = { d: string; color: string; gradient?: undefined } | { d: string; gradient: ProviderMarkGradient; color?: undefined };

/** What an owner asks for around its mark, drawn 24px tall: the tile that keeps its clear space, in pixels. */
export interface ProviderMarkRoom {
  tile: { width: number; height: number };
  /** The background the owner approves for the mark, as a class. */
  ground: string;
}

interface ProviderMarkFrame {
  /** The owner's canvas; Kaeso's 24px grid by default. */
  viewBox?: string | undefined;
  /** At least twice as wide as tall, so it is drawn a step larger to look the size of the others. */
  wide?: true | undefined;
  /** Set where the owner's rules need more room than a square tile has; smaller tiles show the provider icon. */
  room?: ProviderMarkRoom | undefined;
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
  d?: undefined;
  color?: undefined;
  parts?: undefined;
}

export type ProviderMark = ProviderMarkFrame &
  (
    | { d: string; color: string; parts?: undefined; image?: undefined }
    | { parts: readonly ProviderMarkPart[]; d?: undefined; color?: undefined; image?: undefined }
    | ProviderPicture
  );

/**
 * Kaeso's own icons for three providers, and drawings of six owners' marks. The library shows the owners' own files now, which
 * load by need: use `ProviderBadge` or `useProviderTile`.
 * @deprecated The owners' drawings go with the next minor release.
 */
export const PROVIDER_MARKS: Record<string, ProviderMark> = {
  "amazon-bedrock": BEDROCK_ICON,
  cartesia: {
    viewBox: "-6.6 -10.1 102.3 102.3",
    d: "M89.1256 28.6346V51.252H77.9183L76.4474 49.2161L72.9215 44.3358L70.5208 41.0131L66.4165 35.3331L67.6578 41.0131L69.4514 49.2161L69.8956 51.252L71.245 57.4192L72.9215 65.092L73.0376 65.6225L74.8301 73.8241L76.6237 82.0274H51.3153L49.5216 73.8241L48.6137 69.6692L47.7291 65.6225L45.9355 57.4192L44.5874 51.252L43.2394 57.4192L41.4457 65.6225L40.5122 69.8934L39.6532 73.8241L37.8595 82.0274H12.5021L14.2958 73.8241L16.0393 65.8445V65.8435L16.2042 65.7215L16.339 65.6225L24.3069 59.7214L27.4162 57.4192L32.4095 53.7207L35.7439 51.252H0V28.6346H24.1731L24.3069 28.0255L25.0544 24.6081L26.8469 16.405L28.6406 8.2019L30.4331 0H58.6925L60.485 8.2019L60.8605 9.9186L56.7162 12.9875L52.1007 16.405L48.6137 18.9878L41.0246 24.6081L40.5122 24.987L35.5868 28.6346H89.1256Z",
    color: "text-mark-cartesia",
  },
  "docker-model-runner": {
    viewBox: "0 0 1251.74 754.66",
    room: { tile: { width: 82, height: 66 }, ground: "bg-mark-docker-model-runner-ground" },
    d: "M1077.76,0c-75.81,0-137.27,61.46-137.27,137.27-.01-75.81-61.47-137.27-137.28-137.27h-173.98v110.51c0,84.77,68.72,153.49,153.49,153.49h86.97v82.26h-84.37c-131.59,0-238.28-106.66-238.28-238.25V0H223.46C100.04,0,0,100.03,0,223.43v307.8c0,123.4,100.04,223.43,223.46,223.43h561.87c123.42,0,223.46-100.03,223.46-223.43v-267.23h89.46c84.77,0,153.49-68.72,153.49-153.49V0h-173.98Z",
    color: "text-mark-docker-model-runner",
  },
  fal: FAL_ICON,
  qianfan: QIANFAN_ICON,
  siliconflow: {
    viewBox: "25 22 142.22 68.01",
    wide: true,
    d: "M161.05,22L99.21,22C95.79,22,93.03,24.77,93.03,28.18L93.03,46.730000000000004C93.03,50.15,90.26,52.91,86.85,52.91L31.18,52.91C27.759999999999998,52.91,25,55.68,25,59.09L25,83.83C25,87.25,27.77,90.01,31.18,90.01L93.02,90.01C96.44,90.01,99.2,87.24,99.2,83.83L99.2,65.28C99.2,61.86,101.97,59.1,105.38,59.1L161.04,59.1C164.46,59.1,167.22,56.33,167.22,52.92L167.22,28.18C167.22,24.759999999999998,164.45,22,161.04,22L161.05,22Z",
    color: "text-mark-siliconflow",
  },
  standardcompute: {
    viewBox: "0 0 512 512",
    d: "M136 46h240v420H136z",
    color: "text-mark-standardcompute",
  },
  xinference: {
    viewBox: "0 0 283.46 283.46",
    parts: [
      {
        d: "M96.16,145.42c7.71,8.57,16.96,16.66,27.5,23.7,8.96,5.99,18.29,10.89,27.66,14.64,17.56-16.62,32.16-36.17,43.09-57.84L257.92,0l-110.84,87.19c-20.47,16.1-37.72,35.87-50.92,58.23Z",
        gradient: {
          canvas: true,
          x1: 27.03,
          y1: 287.05,
          x2: 253.15,
          y2: 1.14,
          stops: [
            { offset: 0, color: "text-mark-xinference-orange" },
            { offset: 1, color: "text-mark-xinference-pink" },
          ],
        },
      },
      {
        d: "M87.08,223.86c-7.97-5.33-15.5-10.92-22.59-16.7l-38.49,76.31,69.17-54.4c-2.71-1.69-5.41-3.41-8.09-5.2Z",
        gradient: {
          canvas: true,
          x1: 25.96,
          y1: 286.21,
          x2: 252.09,
          y2: 0.3,
          stops: [
            { offset: 0, color: "text-mark-xinference-orange" },
            { offset: 1, color: "text-mark-xinference-pink" },
          ],
        },
      },
      {
        d: "M229.81,101.27c20.81,27.65,26.93,58.36,12.79,79.51-20.63,30.88-76.59,29.69-124.98-2.64-48.39-32.34-70.89-83.58-50.25-114.46,14.14-21.15,44.86-27.25,78.36-18.6C87.76,20.46,32.59,22.86,11.22,54.85c-26.86,40.19,9.8,111.82,81.88,159.99,72.08,48.17,152.29,54.64,179.15,14.45,21.38-31.99,2.49-83.88-42.44-128.02Z",
        gradient: {
          canvas: true,
          transform: "translate(669.07 -75.9) rotate(33.75)",
          x1: -474.33,
          y1: 476.58,
          x2: -160.37,
          y2: 476.58,
          stops: [
            { offset: 0, color: "text-mark-xinference-violet" },
            { offset: 1, color: "text-mark-xinference-lilac" },
          ],
        },
      },
    ],
  },
};
