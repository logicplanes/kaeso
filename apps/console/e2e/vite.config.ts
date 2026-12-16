import { readFileSync } from "node:fs";
import { mergeConfig } from "vite";
import base from "../vite.config";

// The dev server injects inline styles that the image's policy refuses, so the suites take only its Trusted Types rules.
const served = /Content-Security-Policy "([^"]+)"/.exec(readFileSync(new URL("../../../deploy/console/Caddyfile", import.meta.url), "utf8"))?.[1] ?? "";
const trustedTypes = served
  .split(";")
  .map((directive) => directive.trim())
  .filter((directive) => /^(require-trusted-types-for|trusted-types)\b/.test(directive));
if (trustedTypes.length !== 2) throw new Error("deploy/console/Caddyfile: the console's policy names no Trusted Types rules");

export default mergeConfig(base, {
  server: {
    forwardConsole: { unhandledErrors: true, logLevels: ["error"] },
    headers: { "Content-Security-Policy": trustedTypes.join("; ") },
  },
});
