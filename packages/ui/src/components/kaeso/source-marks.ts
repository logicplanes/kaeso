// The marks in this file are other owners' trademarks and artwork, which Kaeso's MIT License doesn't cover; see NOTICE.md and
// brand-assets.json.
import type { ProviderMark } from "./provider-marks.js";

/**
 * The marks of the clients and gateways that report to Kaeso as sources, on a 24px grid; OpenRouter's is its provider mark.
 * A kind without a mark here shows the source icon: LiteLLM publishes no vector mark, HTTP is no product, and Claude Code,
 * Codex and the Grok Build TUI show theirs only once their owners' rights are cleared (`brand-assets.json`).
 */
export const SOURCE_MARKS: Readonly<Record<string, string>> = {
  gemini_cli:
    "M16.793 10.358v3.867L7.236 18.82v-2.8l7.751-3.728-7.75-3.728V5.763l9.556 4.595z M19.608 0A4.392 4.392 0 0124 4.392v15.216A4.392 4.392 0 0119.608 24H4.392A4.392 4.392 0 010 19.608V4.392A4.392 4.392 0 014.392 0h15.216zM4.26 1.444A2.816 2.816 0 001.444 4.26v15.48a2.816 2.816 0 002.816 2.816h15.48a2.816 2.816 0 002.816-2.816V4.26a2.816 2.816 0 00-2.816-2.816H4.26z",
  antigravity:
    "M21.751 22.607c1.34 1.005 3.35.335 1.508-1.508C17.73 15.74 18.904 1 12.037 1 5.17 1 6.342 15.74.815 21.1c-2.01 2.009.167 2.511 1.507 1.506 5.192-3.517 4.857-9.714 9.715-9.714 4.857 0 4.522 6.197 9.714 9.715z",
  opentelemetry:
    "M12.6974 13.1173c-1.0224 1.0224-1.0224 2.68 0 3.7024 1.0224 1.0224 2.68 1.0224 3.7024 0 1.0224-1.0223 1.0224-2.68 0-3.7024-1.0223-1.0223-2.68-1.0223-3.7024 0zm2.7677 2.7701c-.5063.5063-1.3267.5063-1.833 0s-.5063-1.3266 0-1.833c.5063-.5062 1.3267-.5062 1.833 0 .5063.504.5063 1.3267 0 1.833zM16.356.2355l-1.6041 1.6042c-.314.314-.314.83 0 1.144L21.015 9.247c.314.314.83.314 1.144 0l1.6042-1.6041c.314-.314.314-.83 0-1.144L17.4976.2354c-.314-.314-.8276-.314-1.1416 0zM5.1173 20.734c.2848-.2848.2848-.7497 0-1.0345l-.8155-.8155c-.2848-.2848-.7497-.2848-1.0345 0l-1.6845 1.6845-.0024.0024-.4625-.4625c-.2556-.2556-.6718-.2556-.925 0-.2556.2556-.2556.6718 0 .925l2.775 2.775c.2556.2556.6718.2556.925 0 .2532-.2556.2556-.6718 0-.925l-.4625-.4625.0024-.0024zm8.4856-15.893-3.5637 3.5637c-.3164.3164-.3164.8374 0 1.1538l2.2006 2.2005c1.5554-1.1197 3.7365-.981 5.1361.4187l1.7819-1.7818c.3164-.3165.3164-.8374 0-1.1538l-4.401-4.401c-.3165-.319-.8374-.319-1.1539 0zm-2.2881 7.8455-1.2999-1.2999c-.3043-.3043-.8033-.3043-1.1076 0l-4.5836 4.586c-.3042.3043-.3042.8033 0 1.1076l2.5973 2.5973c.3043.3043.8033.3043 1.1076 0l2.9478-2.9527c-.6231-1.2877-.5112-2.8431.3384-4.0383z",
  openrouter:
    "M18.376 3.806c2.693 0 4.876 2.201 4.876 4.917s-2.183 4.916-4.876 4.916l4.836 4.876c.615.62.18 1.679-.689 1.679H8.626C4.138 20.194.5 16.525.5 12s3.638-8.194 8.126-8.194zm-9.75 3.278c-2.693 0-4.876 2.2-4.876 4.916 0 2.715 2.183 4.916 4.876 4.916 2.692 0 4.875-2.2 4.875-4.916 0-2.715-2.183-4.916-4.875-4.916",
};

// OpenTelemetry's mark split by colour, as the CNCF's colour icon draws it: the ring, the eyepiece and the handle in orange, the two tubes in blue.
const OPENTELEMETRY_ORANGE =
  "M12.6974 13.1173c-1.0224 1.0224-1.0224 2.68 0 3.7024 1.0224 1.0224 2.68 1.0224 3.7024 0 1.0224-1.0223 1.0224-2.68 0-3.7024-1.0223-1.0223-2.68-1.0223-3.7024 0zm2.7677 2.7701c-.5063.5063-1.3267.5063-1.833 0s-.5063-1.3266 0-1.833c.5063-.5062 1.3267-.5062 1.833 0 .5063.504.5063 1.3267 0 1.833zM16.356.2355l-1.6041 1.6042c-.314.314-.314.83 0 1.144L21.015 9.247c.314.314.83.314 1.144 0l1.6042-1.6041c.314-.314.314-.83 0-1.144L17.4976.2354c-.314-.314-.8276-.314-1.1416 0zM5.1173 20.734c.2848-.2848.2848-.7497 0-1.0345l-.8155-.8155c-.2848-.2848-.7497-.2848-1.0345 0l-1.6845 1.6845-.0024.0024-.4625-.4625c-.2556-.2556-.6718-.2556-.925 0-.2556.2556-.2556.6718 0 .925l2.775 2.775c.2556.2556.6718.2556.925 0 .2532-.2556.2556-.6718 0-.925l-.4625-.4625.0024-.0024z";
const OPENTELEMETRY_BLUE =
  "M13.6029 4.841l-3.5637 3.5637c-.3164.3164-.3164.8374 0 1.1538l2.2006 2.2005c1.5554-1.1197 3.7365-.981 5.1361.4187l1.7819-1.7818c.3164-.3165.3164-.8374 0-1.1538l-4.401-4.401c-.3165-.319-.8374-.319-1.1539 0zM11.3148 12.6865l-1.2999-1.2999c-.3043-.3043-.8033-.3043-1.1076 0l-4.5836 4.586c-.3042.3043-.3042.8033 0 1.1076l2.5973 2.5973c.3043.3043.8033.3043 1.1076 0l2.9478-2.9527c-.6231-1.2877-.5112-2.8431.3384-4.0383z";

/**
 * Each mark in its maker's colours: Gemini CLI's red-to-blue gradient, in its icon's direction; Antigravity's Google colours
 * across the arch, blue at the feet; OpenTelemetry's official orange and blue. OpenRouter is black and white, as it draws its
 * mark.
 */
export const SOURCE_MARK_LOOKS: Readonly<Record<string, ProviderMark>> = {
  gemini_cli: {
    parts: [
      {
        d: SOURCE_MARKS.gemini_cli!,
        gradient: {
          x1: 1,
          y1: 0.274,
          x2: 0,
          y2: 0.687,
          stops: [
            { offset: 0, color: "text-mark-gemini-agent-platform-red" },
            { offset: 0.476, color: "text-mark-gemini-agent-platform-blue" },
          ],
        },
      },
    ],
  },
  antigravity: {
    parts: [
      {
        d: SOURCE_MARKS.antigravity!,
        gradient: {
          x1: 0,
          y1: 0.5,
          x2: 1,
          y2: 0.5,
          stops: [
            { offset: 0.08, color: "text-mark-google-blue" },
            { offset: 0.3, color: "text-mark-google-green" },
            { offset: 0.5, color: "text-mark-google-yellow" },
            { offset: 0.72, color: "text-mark-google-red" },
            { offset: 0.92, color: "text-mark-google-blue" },
          ],
        },
      },
    ],
  },
  opentelemetry: {
    parts: [
      { d: OPENTELEMETRY_ORANGE, color: "text-mark-opentelemetry-orange" },
      { d: OPENTELEMETRY_BLUE, color: "text-mark-opentelemetry-blue" },
    ],
  },
  openrouter: { d: SOURCE_MARKS.openrouter!, color: "text-mark-openrouter" },
};
