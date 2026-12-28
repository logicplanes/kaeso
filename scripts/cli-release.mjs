import { execFile, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { gzipSync } from "node:zlib";
import { crateNotices } from "./notices.mjs";
import { isVersion } from "./semver.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
export const PACKAGING = join(ROOT, "crates/kaeso-cli/packaging");
export const CHECKSUMS = "kaeso-checksums.txt";
export const NOTICES = "THIRD-PARTY-NOTICES.txt";
export const RELEASES = "https://github.com/logicplanes/kaeso/releases";
// The names the installers are published under; install.sh is the installer of an instance.
export const INSTALLERS = { "install.sh": "install-cli.sh", "install.ps1": "install-cli.ps1" };
export const TARGETS = [
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
  "x86_64-unknown-linux-gnu",
  "aarch64-unknown-linux-gnu",
  "x86_64-unknown-linux-musl",
  "aarch64-unknown-linux-musl",
  "x86_64-pc-windows-msvc",
  "aarch64-pc-windows-msvc",
];
// What `kaeso completions <shell>` is asked for and the file name each shell looks for.
const COMPLETIONS = { bash: "kaeso.bash", zsh: "_kaeso", fish: "kaeso.fish", powershell: "kaeso.ps1", elvish: "kaeso.elv" };
const SUMMARY = "One command for every Kaeso instance you use";
const DESCRIPTION =
  "kaeso manages every Kaeso instance you use from one command, as a person or an agent:\n it keeps a list of instances, signs in to each through the browser or a device code,\n and works with their organizations and projects.";

const windows = (target) => target.includes("windows");

function known(version, target) {
  if (!isVersion(version)) throw new Error(`${version} is not a version`);
  if (!TARGETS.includes(target)) throw new Error(`${target} is not a target kaeso is released for: expected one of ${TARGETS.join(", ")}`);
}

export function folderName(version, target) {
  known(version, target);
  return `kaeso-${version}-${target}`;
}

export function archiveName(version, target) {
  return `${folderName(version, target)}.${windows(target) ? "zip" : "tar.gz"}`;
}

// dpkg and rpm sort a pre-release before its release only when a tilde starts it.
const packageVersion = (version) => version.replace("-", "~");

export function packageNames(version, target) {
  known(version, target);
  const arch = target.split("-")[0];
  if (!target.endsWith("-linux-musl")) throw new Error(`${target} is not a static Linux build, which the packages hold`);
  return { deb: `kaeso-cli-${version}-linux-${arch}.deb`, rpm: `kaeso-cli-${version}-linux-${arch}.rpm` };
}

const sha256 = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");

function run(command, args, options = {}) {
  return execFileSync(command, args, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], ...options });
}

// The licences of the crates the command is built from for this target, which its MIT, BSD, ISC and Apache-2.0
// licences ask every copy to carry.
const crateNoticesOf = (target) => crateNotices({ title: "The kaeso command: third-party notices", root: "kaeso-cli", target });

// The folder every archive unpacks to: the binary, the licence and third-party notices, the completion scripts and
// the manual pages.
export function stage({ binary, version, target, out, notices = crateNoticesOf }) {
  const folder = join(out, folderName(version, target));
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(join(folder, "completions"), { recursive: true });
  const installed = join(folder, windows(target) ? "kaeso.exe" : "kaeso");
  copyFileSync(binary, installed);
  chmodSync(installed, 0o755);
  copyFileSync(join(ROOT, "LICENSE"), join(folder, "LICENSE"));
  writeFileSync(join(folder, NOTICES), notices(target));
  const env = { ...process.env, KAESO_LANG: "en", KAESO_CONFIG_DIR: join(out, ".config"), KAESO_CREDENTIAL_STORE: "file" };
  const said = run(installed, ["--version"], { env }).trim();
  if (said !== `kaeso ${version}`) throw new Error(`${binary} is "${said}", not kaeso ${version}`);
  for (const [shell, name] of Object.entries(COMPLETIONS)) writeFileSync(join(folder, "completions", name), run(installed, ["completions", shell], { env }));
  run(installed, ["man", "--dir", join(folder, "man")], { env });
  rmSync(join(out, ".config"), { recursive: true, force: true });
  return folder;
}

// Windows' own tar writes zip; the one Git for Windows puts first on the PATH does not.
export function tar() {
  const own = join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe");
  return process.platform === "win32" && existsSync(own) ? own : "tar";
}

export function pack({ binary, version, target, out, notices }) {
  mkdirSync(out, { recursive: true });
  const folder = stage({ binary, version, target, out, notices });
  const name = archiveName(version, target);
  rmSync(join(out, name), { force: true });
  const format = windows(target) ? ["-a", "-c", "-f", name] : ["-c", "-z", "-f", name];
  run(tar(), [...format, basename(folder)], { cwd: out });
  return { name, folder };
}

function tree(root, files) {
  for (const [path, from] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    if (path.endsWith(".gz")) writeFileSync(join(root, path), gzipSync(readFileSync(from), { level: 9 }));
    else copyFileSync(from, join(root, path));
  }
}

function systemFiles(folder, zsh) {
  const files = {
    "usr/bin/kaeso": join(folder, "kaeso"),
    "usr/share/doc/kaeso-cli/copyright": join(folder, "LICENSE"),
    [`usr/share/doc/kaeso-cli/${NOTICES}`]: join(folder, NOTICES),
    "usr/share/bash-completion/completions/kaeso": join(folder, "completions/kaeso.bash"),
    "usr/share/fish/vendor_completions.d/kaeso.fish": join(folder, "completions/kaeso.fish"),
    [`${zsh}/_kaeso`]: join(folder, "completions/_kaeso"),
  };
  for (const page of readdirSync(join(folder, "man"))) files[`usr/share/man/man1/${page}.gz`] = join(folder, "man", page);
  return files;
}

// A .deb and an .rpm of the static build, which runs on every distribution; both install /usr/bin/kaeso.
export function linuxPackages({ folder, version, target, out }) {
  const names = packageNames(version, target);
  const arch = target.split("-")[0];
  const work = mkdtempSync(join(tmpdir(), "kaeso-cli-packages-"));
  try {
    const deb = join(work, "deb");
    tree(deb, systemFiles(folder, "usr/share/zsh/vendor-completions"));
    mkdirSync(join(deb, "DEBIAN"));
    const control = [
      "Package: kaeso-cli",
      `Version: ${packageVersion(version)}`,
      `Architecture: ${arch === "x86_64" ? "amd64" : "arm64"}`,
      "Maintainer: Logicplanes",
      "Section: utils",
      "Priority: optional",
      "Homepage: https://kaeso.app",
      `Description: ${SUMMARY}`,
      ` ${DESCRIPTION}`,
    ];
    writeFileSync(join(deb, "DEBIAN/control"), `${control.join("\n")}\n`);
    run("dpkg-deb", ["--root-owner-group", "--build", deb, join(out, names.deb)]);

    const rpm = join(work, "rpm");
    const files = systemFiles(folder, "usr/share/zsh/site-functions");
    tree(join(rpm, "root"), files);
    const spec = [
      "Name: kaeso-cli",
      `Version: ${packageVersion(version)}`,
      "Release: 1",
      `Summary: ${SUMMARY}`,
      "License: MIT",
      "URL: https://kaeso.app",
      "AutoReqProv: no",
      "%description",
      DESCRIPTION.replaceAll("\n ", "\n"),
      "%install",
      `cp -a ${join(rpm, "root")}/. %{buildroot}/`,
      "%files",
      ...Object.keys(files).map((path) => (path === "usr/bin/kaeso" ? "%attr(0755, root, root) " : "%attr(0644, root, root) ") + `/${path}`),
    ];
    writeFileSync(join(rpm, "kaeso-cli.spec"), `${spec.join("\n")}\n`);
    const defines = [`_topdir ${rpm}`, "_build_id_links none", "_binary_payload w9.gzdio", "__strip /bin/true", "debug_package %{nil}"];
    run("rpmbuild", ["-bb", "--quiet", "--target", arch, ...defines.flatMap((d) => ["--define", d]), join(rpm, "kaeso-cli.spec")]);
    const built = readdirSync(join(rpm, "RPMS", arch)).find((name) => name.endsWith(".rpm"));
    copyFileSync(join(rpm, "RPMS", arch, built), join(out, names.rpm));
    return [names.deb, names.rpm];
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

const published = (name) => /^kaeso-(?!cli-).+\.(tar\.gz|zip)$/.test(name) || /^kaeso-cli-.+\.(deb|rpm)$/.test(name);

// The list `sha256sum --check` reads, and the one the installers and `kaeso upgrade` trust a download by.
export function checksums(folder) {
  const names = readdirSync(folder).filter(published).sort();
  if (!names.length) throw new Error(`${folder} holds no kaeso archive`);
  return names.map((name) => `${sha256(join(folder, name))}  ${name}\n`).join("");
}

export function parseChecksums(text) {
  return Object.fromEntries(
    text
      .split("\n")
      .map((line) => /^([0-9a-f]{64}) [ *](\S+)$/.exec(line))
      .filter(Boolean)
      .map(([, sum, name]) => [name, sum]),
  );
}

export function render(template, { version, date, sums }) {
  const sum = (target) => {
    const found = sums[archiveName(version, target)];
    if (!found) throw new Error(`${CHECKSUMS} lacks ${archiveName(version, target)}, which a manifest names`);
    return found;
  };
  return template
    .replaceAll("{{version}}", version)
    .replaceAll("{{date}}", date)
    .replace(/\{\{url (\S+)\}\}/g, (_, target) => `${RELEASES}/download/v${version}/${archiveName(version, target)}`)
    .replace(/\{\{sha256 (\S+)\}\}/g, (_, target) => sum(target))
    .replace(/\{\{SHA256 (\S+)\}\}/g, (_, target) => sum(target).toUpperCase());
}

function templates(folder = PACKAGING, prefix = "") {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? templates(join(folder, entry.name), `${prefix}${entry.name}/`) : prefix ? [`${prefix}${entry.name}`] : [],
  );
}

// What the maintainer publishes to Homebrew, Scoop and winget: every template under packaging/, filled in for one release.
export function manifests({ version, date, assets, out }) {
  if (!isVersion(version)) throw new Error(`${version} is not a version`);
  const sums = parseChecksums(readFileSync(join(assets, CHECKSUMS), "utf8"));
  return templates().map((path) => {
    const text = render(readFileSync(join(PACKAGING, path), "utf8"), { version, date, sums });
    const left = /\{\{[^}]*\}\}/.exec(text);
    if (left) throw new Error(`${path} still holds ${left[0]}`);
    mkdirSync(dirname(join(out, path)), { recursive: true });
    writeFileSync(join(out, path), text);
    return path;
  });
}

export function manifestsName(version) {
  if (!isVersion(version)) throw new Error(`${version} is not a version`);
  return `kaeso-cli-${version}-package-manifests.tar.gz`;
}

// A copy of the releases page for one release: latest/download/<file> redirects to its folder, as GitHub does.
export function serve(folder, version) {
  const server = createServer((request, response) => {
    const path = decodeURIComponent(new URL(request.url, "http://localhost").pathname);
    const latest = /^\/latest\/download\/([^/]+)$/.exec(path);
    if (latest) return response.writeHead(302, { location: `/download/v${version}/${latest[1]}` }).end();
    const prefix = `/download/v${version}/`;
    const file = path.startsWith(prefix) && !path.slice(prefix.length).includes("/") ? path.slice(prefix.length) : "";
    const name = file && (Object.keys(INSTALLERS).find((own) => INSTALLERS[own] === file) ?? file);
    const from = name && [join(folder, name), join(PACKAGING, name)].find((candidate) => existsSync(candidate) && statSync(candidate).isFile());
    if (!from) return response.writeHead(404).end();
    response.writeHead(200).end(readFileSync(from));
  });
  return new Promise((done) => server.listen(0, "127.0.0.1", () => done({ url: `http://127.0.0.1:${server.address().port}`, close: () => server.close() })));
}

function launch(command, args, env) {
  return new Promise((done) =>
    execFile(command, args, { env, encoding: "utf8" }, (error, stdout, stderr) => done({ code: error ? (error.code ?? 1) : 0, stdout, stderr })),
  );
}

export function install({ url, dir, version, home, path = process.env.PATH, target = "" }) {
  const env = {
    ...process.env,
    PATH: path,
    HOME: home,
    KAESO_DOWNLOAD_URL: url,
    KAESO_CLI_DIR: dir,
    KAESO_CLI_VERSION: version ?? "",
    KAESO_CLI_STATIC: target.endsWith("-linux-musl") ? "1" : "",
  };
  if (process.platform === "win32") {
    return launch("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(PACKAGING, "install.ps1")], env);
  }
  return launch("sh", [join(PACKAGING, "install.sh")], env);
}

// What a person does, against the archives just built: the installer, then `kaeso upgrade` over the installed binary.
export async function smoke({ assets, version, target }) {
  const home = mkdtempSync(join(tmpdir(), "kaeso-cli-smoke-"));
  const server = await serve(assets, version);
  try {
    const dir = join(home, "bin");
    const installed = await install({ url: server.url, dir, home, target });
    if (installed.code !== 0) throw new Error(`the installer failed:\n${installed.stdout}${installed.stderr}`);
    const kaeso = join(dir, windows(target) ? "kaeso.exe" : "kaeso");
    const env = { ...process.env, HOME: home, KAESO_CONFIG_DIR: join(home, "config"), KAESO_CREDENTIAL_STORE: "file", KAESO_DOWNLOAD_URL: server.url };
    const ask = async (...args) => {
      const said = await launch(kaeso, [...args, "--json"], env);
      if (said.code !== 0) throw new Error(`kaeso ${args.join(" ")} failed:\n${said.stdout}${said.stderr}`);
      return JSON.parse(said.stdout);
    };
    const built = await ask("version");
    if (built.version !== version || built.target !== target)
      throw new Error(`the installed kaeso is ${built.version} for ${built.target}, not ${version} for ${target}`);
    const check = await ask("upgrade", "--check");
    if (check.latest !== version || check.newer) throw new Error(`kaeso upgrade --check found ${JSON.stringify(check)}`);
    const upgraded = await ask("upgrade", "--force");
    if (!upgraded.changed || upgraded.to !== version) throw new Error(`kaeso upgrade --force answered ${JSON.stringify(upgraded)}`);
    const after = await ask("version");
    if (after.version !== version) throw new Error(`after the upgrade kaeso is ${after.version}`);
    return `${installed.stdout.trim()}\n\nkaeso ${version} for ${target} installs with ${process.platform === "win32" ? "install.ps1" : "install.sh"} and upgrades itself.`;
  } finally {
    server.close();
    rmSync(home, { recursive: true, force: true });
  }
}

// A run can hold the archives of more than one build, such as a Release run's Checks and its own
// build; each takes its own prefix, and a name found twice is never guessed between. Only a re-run
// attempt, which uploads a name again beside the earlier attempt's, takes the newest.
export function archiveArtifacts(artifacts, prefix, { rerun = false } = {}) {
  const live = artifacts.filter((a) => !a.expired);
  const ids = TARGETS.map((target) => {
    const name = `${prefix}cli-${target}`;
    const found = live.filter((a) => a.name === name);
    if (found.length === 0) throw new Error(`this run has no artifact ${name}`);
    if (found.length > 1 && !rerun) {
      throw new Error(`${name} names ${found.length} artifacts of this run (${found.map((a) => a.id).join(", ")})`);
    }
    return Math.max(...found.map((a) => a.id));
  });
  return ids.join(",");
}

const USAGE = `Usage: cli-release.mjs package <binary> <version> <target> <out>
       cli-release.mjs checksums <folder>
       cli-release.mjs manifests <version> <assets> <out>
       cli-release.mjs smoke <assets> <version> <target>
       cli-release.mjs artifacts <prefix> [--rerun] < artifacts.json`;

async function main([command, ...rest]) {
  if (command === "package" && rest.length === 4) {
    const [binary, version, target, out] = rest;
    const { name, folder } = pack({ binary: resolve(binary), version, target, out: resolve(out) });
    console.log(name);
    if (target.endsWith("-linux-musl")) for (const made of linuxPackages({ folder, version, target, out: resolve(out) })) console.log(made);
    rmSync(folder, { recursive: true, force: true });
  } else if (command === "checksums" && rest.length === 1) {
    const text = checksums(rest[0]);
    writeFileSync(join(rest[0], CHECKSUMS), text);
    process.stdout.write(text);
  } else if (command === "manifests" && rest.length === 3) {
    const [version, assets, out] = rest;
    const work = mkdtempSync(join(tmpdir(), "kaeso-cli-manifests-"));
    try {
      const folder = manifestsName(version).replace(".tar.gz", "");
      const made = manifests({ version, date: new Date().toISOString().slice(0, 10), assets, out: join(work, folder) });
      mkdirSync(out, { recursive: true });
      run("tar", ["-c", "-z", "-f", join(resolve(out), manifestsName(version)), folder], { cwd: work });
      for (const path of made) console.log(path);
    } finally {
      rmSync(work, { recursive: true, force: true });
    }
  } else if (command === "artifacts" && rest.length >= 1 && rest.length <= 2 && (rest.length === 1 || rest[1] === "--rerun")) {
    const input = readFileSync(0, "utf8");
    console.log(archiveArtifacts(JSON.parse(input).artifacts, rest[0], { rerun: rest[1] === "--rerun" }));
  } else if (command === "smoke" && rest.length === 3) {
    const [assets, version, target] = rest;
    console.log(await smoke({ assets: resolve(assets), version, target }));
  } else {
    console.error(USAGE);
    process.exit(2);
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  main(process.argv.slice(2)).catch((error) => {
    console.error(`cli-release: ${error.message}`);
    process.exit(1);
  });
}
