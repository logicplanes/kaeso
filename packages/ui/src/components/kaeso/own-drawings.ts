// The icons Kaeso drew itself for providers whose own mark it doesn't show; each is on record in brand-assets.json.
export const BEDROCK_ICON = {
  d: "M2 7.5 12 3l10 4.5L12 12 2 7.5ZM2 11l10 4.5L22 11v2.5L12 18 2 13.5V11Zm0 5.5L12 21l10-4.5V19l-10 4-10-4v-2.5Z",
  color: "text-mark-amazon-bedrock-layers",
};
export const FAL_ICON = {
  d: "M2 9V2h7v2.5H4.5V9H2Zm13-7h7v7h-2.5V4.5H15V2Zm7 13v7h-7v-2.5h4.5V15H22ZM9 22H2v-7h2.5v4.5H9V22Zm3-15a5 5 0 1 1 0 10 5 5 0 0 1 0-10Zm0 2.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5Z",
  color: "text-mark-fal-lens",
};
export const QIANFAN_ICON = {
  d: "M11 2v13H3L11 2Zm2 3 6 10h-6V5ZM2 17h20l-3.5 4h-13L2 17Z",
  color: "text-mark-qianfan-sails",
};

export interface OwnIcon {
  d: string;
  color: string;
}

export const OWN_ICONS: Readonly<Record<string, OwnIcon>> = { "amazon-bedrock": BEDROCK_ICON, fal: FAL_ICON, qianfan: QIANFAN_ICON };
