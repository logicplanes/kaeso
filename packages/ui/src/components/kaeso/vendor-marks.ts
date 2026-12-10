import type { ProviderMark } from "./provider-marks.js";

// The marks of model makers that aren't built-in providers. Only rows about a model show them, so they load apart from the
// provider marks. Every maker's mark is held back until its owner allows it; brand-assets.json says where each comes back from.
export const VENDOR_MARKS: Record<string, ProviderMark> = {};
