import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";
import { appNotices, crateNotices, isLicenceFile, packagesOf, render } from "./notices.mjs";

const listed = {
  MIT: [
    {
      name: "zeta",
      versions: ["1.0.0", "2.0.0"],
      paths: ["/m/zeta1", "/m/zeta2"],
      license: "MIT",
      author: { name: "Zeta Author" },
      homepage: "https://example.com/zeta",
    },
    { name: "alpha", versions: ["3.1.0"], paths: ["/m/alpha"], license: "MIT", author: "Alpha Author" },
  ],
  ISC: [{ name: "bare", versions: ["0.1.0"], paths: ["/m/bare"], license: "ISC", author: "Bare Author" }],
};

const versions = { "/m/zeta1": "1.0.0", "/m/zeta2": "2.0.0", "/m/alpha": "3.1.0", "/m/bare": "0.1.0" };
const versionAt = (path) => versions[path];

const files = {
  "/m/zeta1": [["LICENSE", "Copyright (c) Zeta\n\nPermission is hereby granted.\n"]],
  "/m/zeta2": [["LICENSE.md", "Copyright (c) Zeta\r\n\r\nPermission  is hereby granted.\r\n"]],
  "/m/alpha": [
    ["NOTICE", "Alpha notice\n"],
    ["LICENSE", "Copyright (c) Alpha\n"],
  ],
  "/m/bare": [],
};

test("licence files are found by name in any case, and code files are not", () => {
  for (const name of ["LICENSE", "license.md", "LICENCE-MIT", "COPYING", "NOTICE.txt", "UNLICENSE"]) assert.ok(isLicenceFile(name), name);
  for (const name of ["license.js", "README.md", "package.json", "licenses.html"]) assert.ok(!isLicenceFile(name), name);
});

test("every version of a package is listed once, sorted by name", () => {
  assert.deepEqual(
    packagesOf(listed, versionAt).map((p) => `${p.name} ${p.version} ${p.author}`),
    ["alpha 3.1.0 Alpha Author", "bare 0.1.0 Bare Author", "zeta 1.0.0 Zeta Author", "zeta 2.0.0 Zeta Author"],
  );
});

test("each version keeps its own folder when pnpm lists one version's folder more than once", () => {
  const at = { "/m/a+x": "1.0.0", "/m/a+y": "1.0.0", "/m/a2": "2.0.0" };
  const twice = { MIT: [{ name: "a", versions: ["1.0.0", "2.0.0"], paths: Object.keys(at), license: "MIT" }] };
  const found = packagesOf(twice, (path) => at[path]).map((p) => `${p.version} ${p.path}`);
  assert.deepEqual(found, ["1.0.0 /m/a+x", "2.0.0 /m/a2"]);
  assert.throws(() => packagesOf({ MIT: [{ ...twice.MIT[0], paths: ["/m/a2"] }] }, (path) => at[path]), /no folder of a 1\.0\.0/);
});

test("each package names its texts, every distinct text appears once, and a bare package gets its licence's standard text", () => {
  const text = render(
    "Example: npm notices",
    packagesOf(listed, versionAt),
    (dir) => files[dir],
    (id) => `${id} standard wording\n`,
  );
  assert.ok(text.startsWith("Example: npm notices\n\nThis program is built with the 4 third-party npm packages below"));
  assert.ok(text.includes("alpha 3.1.0: MIT; [1] [2]\n"));
  assert.ok(text.includes("bare 0.1.0: ISC; [3]\n"));
  assert.ok(text.includes("zeta 1.0.0: MIT, https://example.com/zeta; [4]\n"));
  assert.ok(text.includes("zeta 2.0.0: MIT, https://example.com/zeta; [4]\n"));
  assert.equal(text.match(/Permission/g).length, 1);
  assert.ok(text.includes("[3] bare 0.1.0, ISC, standard text\n"));
  assert.ok(text.includes("Copyright (c) Bare Author\n\nISC standard wording"));
});

test("the standard texts are the ones kaeso-notices uses, BSL-1.0 among them", () => {
  for (const id of ["MIT", "Apache-2.0", "BSD-3-Clause", "ISC", "MPL-2.0", "BSL-1.0"]) {
    const bare = [{ name: "bare", version: "1.0.0", license: id, author: "Bare Author", path: "/m/bare" }];
    assert.ok(render("t", bare, (dir) => files[dir]).includes(`[1] bare 1.0.0, ${id}, standard text\n`), id);
  }
  assert.ok(
    render("t", [{ name: "b", version: "1.0.0", license: "BSL-1.0", path: "/m/bare" }], (dir) => files[dir]).includes("Boost Software License - Version 1.0"),
  );
});

test("a package with neither a licence file nor a known licence is refused", () => {
  const odd = [{ name: "odd", version: "1.0.0", license: "SEE LICENSE IN terms.txt", path: "/m/bare" }];
  assert.throws(
    () => render("t", odd, (dir) => files[dir]),
    /odd 1\.0\.0 publishes no licence file, and there is no standard text for SEE LICENSE IN terms\.txt/,
  );
});

// A `cargo` that answers `metadata` with several megabytes and, as `kaeso-notices`, gives back what it reads from a file.
const CARGO = `#!${process.execPath}
const { fstatSync, readFileSync, writeSync } = require("node:fs");
const [command, ...rest] = process.argv.slice(2);
if (process.env.CARGO_FAILS === command) process.exit(7);
const write = (text) => { for (let left = Buffer.from(text); left.length; ) left = left.subarray(writeSync(1, left)); };
if (command === "metadata") write(JSON.stringify({ target: rest.at(-1), licences: "Lizenz für ©".repeat(300_000) }));
else if (!fstatSync(0).isFile()) process.exit(8);
else write(JSON.stringify({ asked: rest.slice(rest.indexOf("--") + 1), metadata: JSON.parse(readFileSync(0, "utf8")) }));
`;

function withCargo(fails, use) {
  const folder = mkdtempSync(join(tmpdir(), "cargo-"));
  const temporary = join(folder, "tmp");
  const before = { PATH: process.env.PATH, TMPDIR: process.env.TMPDIR };
  try {
    mkdirSync(temporary);
    writeFileSync(join(folder, "cargo"), CARGO, { mode: 0o755 });
    Object.assign(process.env, { PATH: `${folder}${delimiter}${before.PATH}`, TMPDIR: temporary, CARGO_FAILS: fails });
    use();
    assert.deepEqual(readdirSync(temporary), [], "nothing is left behind");
  } finally {
    delete process.env.CARGO_FAILS;
    for (const [name, value] of Object.entries(before)) {
      if (value === undefined) delete process.env[name];
      else process.env[name] = value;
    }
    rmSync(folder, { recursive: true, force: true });
  }
}

const crates = () => crateNotices({ title: "Example: notices", root: "example", target: "aarch64-apple-darwin", manifestPath: "Cargo.toml" });

test("kaeso-notices gets all of cargo's metadata, and its text comes back whole", { skip: process.platform === "win32" }, () => {
  withCargo("", () => {
    const { asked, metadata } = JSON.parse(crates());
    assert.deepEqual(asked, ["Example: notices", "example"]);
    assert.equal(metadata.target, "aarch64-apple-darwin");
    assert.equal(metadata.licences, "Lizenz für ©".repeat(300_000));
  });
});

test("a cargo that fails is an error, and leaves nothing behind either", { skip: process.platform === "win32" }, () => {
  for (const fails of ["metadata", "run"]) withCargo(fails, () => assert.throws(crates, (error) => error.status === 7, fails));
});

test("the app for Windows and Linux gets both notices in its licenses folder", () => {
  const folder = mkdtempSync(join(tmpdir(), "notices-"));
  try {
    const asked = [];
    const crates = (options) => (asked.push(options), "crate notices\n");
    const npm = (title, name) => (asked.push({ title, name }), "npm notices\n");
    const config = appNotices(folder, { crates, npm, target: () => "x86_64-pc-windows-msvc" });
    assert.deepEqual(config, {
      bundle: {
        resources: {
          [join(folder, "THIRD-PARTY-NOTICES.txt")]: "licenses/THIRD-PARTY-NOTICES.txt",
          [join(folder, "THIRD-PARTY-NOTICES-npm.txt")]: "licenses/THIRD-PARTY-NOTICES-npm.txt",
        },
      },
    });
    assert.equal(readFileSync(join(folder, "THIRD-PARTY-NOTICES.txt"), "utf8"), "crate notices\n");
    assert.equal(readFileSync(join(folder, "THIRD-PARTY-NOTICES-npm.txt"), "utf8"), "npm notices\n");
    assert.equal(asked[0].root, "kaeso-desktop");
    assert.equal(asked[0].target, "x86_64-pc-windows-msvc");
    assert.match(asked[0].manifestPath, /apps[\\/]desktop-windows-linux[\\/]src-tauri[\\/]Cargo\.toml$/);
    assert.equal(asked[1].name, "kaeso-desktop");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("pull requests build the app's packages with both notices, as the release does, and check them", () => {
  const ci = readFileSync(new URL("../.github/workflows/ci.yml", import.meta.url), "utf8");
  assert.equal(ci.match(/NOTICES="\$\(node scripts\/notices\.mjs app "\$RUNNER_TEMP\/notices"\)"/g)?.length, 2);
  assert.match(ci, /app build --ci --bundles deb,rpm,appimage --config "\$NOTICES" /);
  assert.match(ci, /app build --ci --bundles nsis --config "\$NOTICES" /);
  assert.match(ci, /dpkg-deb -c/);
  assert.match(ci, /target\/release\/licenses\/\$name/);
});

test("the release builds the app with both notices", () => {
  const release = readFileSync(new URL("../.github/workflows/release.yml", import.meta.url), "utf8");
  assert.match(release, /NOTICES="\$\(node scripts\/notices\.mjs app "\$RUNNER_TEMP\/notices"\)"/);
  assert.match(release, /bundle: \{ createUpdaterArtifacts: true, \.\.\.JSON\.parse\(process\.env\.NOTICES\)\.bundle \}/);
});
