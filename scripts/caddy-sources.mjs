// Prints a checksum of what the Caddy in the console's image is built from. The image carries it as a label, and an
// update leaves an install's Caddy running when the release has the same one (crates/kaeso-updater/src/compose_cli.rs).
// The packages of the base image have no versions here, so a newer set of certificates alone changes nothing.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const DOCKERFILE = "deploy/console.Dockerfile";
// What the last stage adds for the console alone, or says about the image. Everything else in it counts.
const NOT_CADDY = /^(?:ARG|LABEL|COPY|EXPOSE|HEALTHCHECK|CMD) /;
// `kaeso-edge`, which an install may run as its Caddy instead of the Compose package's own configuration.
const EDGE = ["deploy/console/edge.Caddyfile", "deploy/console/edge.sh"];

function instructions(dockerfile) {
  const lines = dockerfile.split("\n").filter((line) => line.trim() && !line.trimStart().startsWith("#"));
  return lines
    .join("\n")
    .replaceAll(/\s*\\\n\s*/g, " ")
    .split("\n");
}

function stages(dockerfile) {
  const found = [];
  for (const line of instructions(dockerfile)) {
    if (line.startsWith("FROM ")) found.push([]);
    found.at(-1)?.push(line);
  }
  return found;
}

export function caddySources(read) {
  const all = stages(read(DOCKERFILE));
  const build = all.find(([from]) => / AS caddy$/.test(from));
  const image = all.at(-1);
  const binary = image?.filter((line) => line.startsWith("COPY --from=caddy ") && line.includes("/usr/bin/caddy")) ?? [];
  const system = image?.filter((line) => !NOT_CADDY.test(line)) ?? [];
  if (!build || build === image || binary.length !== 1) {
    throw new Error(`${DOCKERFILE} no longer builds Caddy the way scripts/caddy-sources.mjs reads it`);
  }
  const copied = build.filter((line) => line.startsWith("COPY ") && !line.includes(" --from="));
  const files = copied.flatMap((line) =>
    line
      .split(/\s+/)
      .slice(1, -1)
      .filter((word) => !word.startsWith("--")),
  );
  const hash = createHash("sha256");
  for (const part of [...build, ...system, ...binary, ...[...files, ...EDGE].flatMap((file) => [file, read(file)])]) {
    hash.update(`${Buffer.byteLength(part)}:${part}`);
  }
  return hash.digest("hex");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  console.log(caddySources((file) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8")));
}
