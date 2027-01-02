import { tasoShikiTheme } from "@logicplanes/taso/code-block";

/** An app that loads it into its own Shiki asks for it by this name. */
export const kaesoShikiTheme: typeof tasoShikiTheme = /* @__PURE__ */ Object.assign({}, tasoShikiTheme, { name: "kaeso" });
