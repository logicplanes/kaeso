import { BRAND_KEYS } from "./brand-keys.js";

/** The keys whose mark is its owner's file and loads by need: providers and model makers. */
export const VENDOR_MARK_KEYS: ReadonlySet<string> = /* @__PURE__ */ new Set<string>(/* @__PURE__ */ `${BRAND_KEYS.provider}${BRAND_KEYS.maker}`.match(/\S+/g));
