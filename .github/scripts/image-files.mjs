// `node .github/scripts/image-files.mjs <gateway|updater>` prints a hash of every tracked file deploy/<name>.Dockerfile can
// read (itself, its .dockerignore and what that lets in) and of the workflow that builds it. The base images are pinned by
// digest and cargo installs by version, so the same hash is the same image, whatever else a pull request changes.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export function dockerfileInputs(name, ignore) {
  const lines = ignore.split("\n").filter((line) => line && !line.startsWith("#"));
  if (lines[0] !== "*") throw new Error(`deploy/${name}.Dockerfile.dockerignore has to leave everything out first`);
  const files = lines.filter((line) => line.startsWith("!")).map((line) => line.slice(1));
  if (!files.length || files.some((file) => /[*?[\]\\]/.test(file)))
    throw new Error(`deploy/${name}.Dockerfile.dockerignore has to let in files and folders by name`);
  return [...files, `deploy/${name}.Dockerfile`, `deploy/${name}.Dockerfile.dockerignore`, ".github/workflows/ci.yml"];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [name] = process.argv.slice(2);
  const inputs = dockerfileInputs(name, readFileSync(`deploy/${name}.Dockerfile.dockerignore`, "utf8"));
  const listed = execFileSync("git", ["ls-files", "-s", "--error-unmatch", "--", ...inputs], { maxBuffer: 1 << 28 });
  console.log(createHash("sha256").update(listed).digest("hex"));
}
