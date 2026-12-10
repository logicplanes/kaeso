// Only the icons Kaeso drew itself for Amazon Bedrock, fal and Baidu Qianfan are here. Another owner's mark comes back only
// once its owner allows it: brand-assets.json records the rights and the commit each held-back drawing is restored from.

export interface ProviderMarkStop {
  offset: number;
  color: string;
}

// x1…y2 are fractions of the part's bounding box (SVG's objectBoundingBox units), copied from the owner's SVG.
export interface ProviderMarkGradient {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  stops: readonly ProviderMarkStop[];
}

export type ProviderMarkPart = { d: string; color: string; gradient?: undefined } | { d: string; gradient: ProviderMarkGradient; color?: undefined };

export type ProviderMark = { d: string; color: string; parts?: undefined } | { parts: readonly ProviderMarkPart[]; d?: undefined; color?: undefined };

export const PROVIDER_MARKS: Record<string, ProviderMark> = {
  "amazon-bedrock": {
    d: "M2 7.5 12 3l10 4.5L12 12 2 7.5ZM2 11l10 4.5L22 11v2.5L12 18 2 13.5V11Zm0 5.5L12 21l10-4.5V19l-10 4-10-4v-2.5Z",
    color: "text-mark-amazon-bedrock-layers",
  },
  fal: {
    d: "M2 9V2h7v2.5H4.5V9H2Zm13-7h7v7h-2.5V4.5H15V2Zm7 13v7h-7v-2.5h4.5V15H22ZM9 22H2v-7h2.5v4.5H9V22Zm3-15a5 5 0 1 1 0 10 5 5 0 0 1 0-10Zm0 2.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5Z",
    color: "text-mark-fal-lens",
  },
  qianfan: {
    d: "M11 2v13H3L11 2Zm2 3 6 10h-6V5ZM2 17h20l-3.5 4h-13L2 17Z",
    color: "text-mark-qianfan-sails",
  },
};
