// `node .github/scripts/stack-ports.mjs` prints the ports deploy/compose.dev.yaml publishes on this machine, as the kernel
// takes them for net.ipv4.ip_local_reserved_ports. It needs no installed package, so a job can run it before anything else.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export function publishedPorts(compose, env = {}) {
  const published = [...compose.matchAll(/^ +- "?127\.0\.0\.1:(?:\$\{(\w+):-(\d+)\}|(\d+)):/gm)];
  return [...new Set(published.map(([, name, usual, fixed]) => Number(fixed ?? (env[name] || usual))))].sort((a, b) => a - b);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const ports = publishedPorts(readFileSync(new URL("../../deploy/compose.dev.yaml", import.meta.url), "utf8"), process.env);
  if (!ports.length) throw new Error("deploy/compose.dev.yaml publishes no port this script can read");
  console.log(ports.join(","));
}
