import { defineConfig } from "astro/config";
import react from "@astrojs/react";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath } from "node:url";
import { contentSecurityPolicy } from "./scripts/content-security-policy.mjs";

// Demos format dates in the build's own zone; in one zone everywhere, a page reads the same on every machine.
process.env.TZ = "UTC";

const ui = fileURLToPath(new URL("../../packages/ui/src", import.meta.url));

export default defineConfig({
  output: "static",
  trailingSlash: "never",
  build: { format: "file" },
  integrations: [react(), contentSecurityPolicy()],
  devToolbar: { enabled: false },
  vite: {
    plugins: [tailwindcss()],
    build: { assetsInlineLimit: (file) => (/[\\/]brands[\\/]/.test(file) ? false : undefined) },
    resolve: {
      alias: [
        { find: /^@logicplanes\/kaeso-ui$/, replacement: `${ui}/index.ts` },
        { find: /^@logicplanes\/kaeso-ui\/format$/, replacement: `${ui}/format/index.ts` },
        { find: /^@logicplanes\/kaeso-ui\/i18n$/, replacement: `${ui}/i18n/index.tsx` },
        { find: /^@logicplanes\/kaeso-ui\/(flow-canvas|markdown|playground)$/, replacement: `${ui}/components/$1/index.ts` },
        { find: /^@logicplanes\/kaeso-ui\/styles\/(.*)$/, replacement: `${ui}/styles/$1` },
        { find: /^~\/(.*)$/, replacement: fileURLToPath(new URL("./src/$1", import.meta.url)) },
      ],
    },
  },
});
