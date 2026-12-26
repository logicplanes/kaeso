import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

// The file `brew install logicplanes/tap/kaeso` loads from logicplanes/homebrew-tap.
export const FORMULA_PATH = "Formula/kaeso.rb";

/**
 * What the tap's formula should become. No git and no HTTP: the workflow downloads the built
 * formula and writes what this returns. A pre-release never replaces the stable formula, the
 * same bytes are a no-op, and a formula that still holds `{{` was not filled in.
 *
 * @param {{ formula: string, prerelease: boolean, current?: string | null }} input
 * @returns {{ action: "publish", path: string, formula: string } | { action: "skip", path: string, reason: string }}
 */
export function publishFormula({ formula, prerelease, current = null }) {
  if (typeof formula !== "string" || formula === "") throw new Error("the built formula is empty");
  if (formula.includes("{{")) throw new Error("the built formula still holds {{, so it was not filled in");
  if (typeof prerelease !== "boolean") throw new Error("prerelease must be true or false");
  if (prerelease) return { action: "skip", path: FORMULA_PATH, reason: "a prerelease does not replace the stable formula" };
  if (current === formula) return { action: "skip", path: FORMULA_PATH, reason: "the tap already has this formula" };
  return { action: "publish", path: FORMULA_PATH, formula };
}

function readCurrent(tap) {
  const path = join(tap, FORMULA_PATH);
  return existsSync(path) ? readFileSync(path, "utf8") : null;
}

// Writes Formula/kaeso.rb when the formula should change, and leaves it when the decision is a skip.
export function publishToTap(tap, { formula, prerelease }) {
  const decision = publishFormula({ formula, prerelease, current: readCurrent(tap) });
  if (decision.action === "publish") {
    const dest = join(tap, decision.path);
    mkdirSync(dirname(dest), { recursive: true });
    writeFileSync(dest, decision.formula);
  }
  return decision;
}

const USAGE = "Usage: homebrew-tap.mjs publish <formula> <tap> <true|false>";

function main(argv) {
  if (argv[0] !== "publish" || argv.length !== 4) {
    console.error(USAGE);
    process.exit(2);
  }
  const [, formulaPath, tap, flag] = argv;
  if (flag !== "true" && flag !== "false") {
    console.error("prerelease must be true or false");
    process.exit(2);
  }
  const decision = publishToTap(tap, { formula: readFileSync(formulaPath, "utf8"), prerelease: flag === "true" });
  console.log(decision.action === "publish" ? `publish ${decision.path}` : `skip: ${decision.reason}`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(`homebrew-tap: ${error.message}`);
    process.exit(1);
  }
}
