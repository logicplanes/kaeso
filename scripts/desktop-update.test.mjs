import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { collect, feed, feedOf, parsePublished, publishedName } from "./desktop-update.mjs";

const script = join(dirname(fileURLToPath(import.meta.url)), "desktop-update.mjs");
const repository = "logicplanes/kaeso";
const date = "2026-03-04T05:06:07.000Z";

function folder(run) {
  const root = mkdtempSync(join(tmpdir(), "kaeso-desktop-update-"));
  try {
    return run(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

function bundles(root) {
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  put("appimage/Kaeso_3.4.6_amd64.AppImage", "appimage");
  put("appimage/Kaeso_3.4.6_amd64.AppImage.sig", "signed appimage\n");
  put("deb/Kaeso_3.4.6_amd64.deb", "deb");
  put("deb/Kaeso_3.4.6_amd64.deb.sig", "signed deb\n");
  put("rpm/Kaeso-3.4.6-1.x86_64.rpm", "rpm");
  put("rpm/Kaeso-3.4.6-1.x86_64.rpm.sig", "signed rpm\n");
  put("appimage/Kaeso.AppDir/usr/bin/kaeso-desktop", "binary");
  put("appimage/tools/linuxdeploy-x86_64.AppImage", "tool");
}

test("every package is published under a name with its version, system and architecture", () => {
  assert.equal(publishedName("bundle/appimage/Kaeso_3.4.6_amd64.AppImage", "3.4.6", "x86_64"), "Kaeso-3.4.6-linux-x86_64.AppImage");
  assert.equal(publishedName("Kaeso_3.4.6_arm64.deb", "3.4.6", "aarch64"), "Kaeso-3.4.6-linux-aarch64.deb");
  assert.equal(publishedName("Kaeso-3.4.6-1.x86_64.rpm", "3.4.6", "x86_64"), "Kaeso-3.4.6-linux-x86_64.rpm");
  assert.equal(publishedName("Kaeso_3.4.6_x64-setup.exe", "3.4.6", "x86_64"), "Kaeso-3.4.6-windows-x86_64-setup.exe");
  assert.throws(() => publishedName("Kaeso_3.4.6_x64_en-US.msi", "3.4.6", "x86_64"), /not a package of the app/);
  assert.throws(() => publishedName("Kaeso_3.4.6_amd64.deb", "3.4.6", "riscv64"), /riscv64 is not an architecture/);
});

test("a published name reads back as its version, system, architecture and installer", () => {
  assert.deepEqual(parsePublished("Kaeso-3.4.6-linux-aarch64.AppImage"), { version: "3.4.6", os: "linux", arch: "aarch64", installer: "appimage" });
  assert.deepEqual(parsePublished("Kaeso-3.4.6-rc.2-windows-x86_64-setup.exe"), { version: "3.4.6-rc.2", os: "windows", arch: "x86_64", installer: "nsis" });
  assert.equal(parsePublished("Kaeso-3.4.6-windows-x86_64.deb"), null);
  assert.equal(parsePublished("Kaeso-3.4.6.dmg"), null);
  assert.equal(parsePublished("Kaeso-3.4.6-linux-x86_64.deb.sig"), null);
});

test("the feed carries the release's notes for the app's update dialog, or a link to the release without them", () => {
  const packages = [{ name: "Kaeso-3.4.6-linux-x86_64.AppImage", signature: "appimage" }];
  const notes = "Kaeso 3.4.6 fixes a crash.\n\n### Fixed\n\n- The app opens again.\n";
  assert.equal(feed({ version: "3.4.6", date, repository, packages, notes }).notes, notes.trim());
  for (const none of [undefined, "", " \n"]) {
    assert.equal(feed({ version: "3.4.6", date, repository, packages, notes: none }).notes, "https://github.com/logicplanes/kaeso/releases/tag/v3.4.6");
  }
});

test("the feed offers each installer its own package and falls back to the AppImage and the Windows installer", () => {
  const offered = feed({
    version: "3.4.6",
    date,
    repository,
    packages: [
      { name: "Kaeso-3.4.6-windows-x86_64-setup.exe", signature: "windows\n" },
      { name: "Kaeso-3.4.6-linux-x86_64.deb", signature: "deb" },
      { name: "Kaeso-3.4.6-linux-x86_64.AppImage", signature: "appimage" },
    ],
  });
  const url = (name) => `https://github.com/logicplanes/kaeso/releases/download/v3.4.6/${name}`;
  assert.deepEqual(offered, {
    version: "3.4.6",
    notes: "https://github.com/logicplanes/kaeso/releases/tag/v3.4.6",
    pub_date: date,
    platforms: {
      "linux-x86_64": { signature: "appimage", url: url("Kaeso-3.4.6-linux-x86_64.AppImage") },
      "linux-x86_64-appimage": { signature: "appimage", url: url("Kaeso-3.4.6-linux-x86_64.AppImage") },
      "linux-x86_64-deb": { signature: "deb", url: url("Kaeso-3.4.6-linux-x86_64.deb") },
      "windows-x86_64": { signature: "windows", url: url("Kaeso-3.4.6-windows-x86_64-setup.exe") },
      "windows-x86_64-nsis": { signature: "windows", url: url("Kaeso-3.4.6-windows-x86_64-setup.exe") },
    },
  });
});

test("the feed refuses what an installed app could not trust", () => {
  const one = { name: "Kaeso-3.4.6-linux-x86_64.deb", signature: "deb" };
  assert.throws(() => feed({ version: "3.4", date, repository, packages: [one] }), /3\.4 is not a version/);
  assert.throws(() => feed({ version: "3.4.7", date, repository, packages: [one] }), /is not a package of 3\.4\.7/);
  assert.throws(() => feed({ version: "3.4.6", date, repository, packages: [{ ...one, signature: " \n" }] }), /has no signature/);
  assert.throws(() => feed({ version: "3.4.6", date, repository, packages: [{ name: "Kaeso-3.4.6.dmg", signature: "x" }] }), /not a package of the app/);
  assert.throws(() => feed({ version: "3.4.6", date, repository, packages: [] }), /the feed would be empty/);
});

test("collect copies the packages and their signatures out of Tauri's bundle folder, and feed writes the file", () =>
  folder((root) => {
    bundles(join(root, "bundle"));
    const names = collect({ bundles: join(root, "bundle"), out: join(root, "out"), version: "3.4.6", arch: "x86_64" });
    assert.deepEqual(names, ["Kaeso-3.4.6-linux-x86_64.AppImage", "Kaeso-3.4.6-linux-x86_64.deb", "Kaeso-3.4.6-linux-x86_64.rpm"]);
    assert.deepEqual(readdirSync(join(root, "out")).sort(), [
      "Kaeso-3.4.6-linux-x86_64.AppImage",
      "Kaeso-3.4.6-linux-x86_64.AppImage.sig",
      "Kaeso-3.4.6-linux-x86_64.deb",
      "Kaeso-3.4.6-linux-x86_64.deb.sig",
      "Kaeso-3.4.6-linux-x86_64.rpm",
      "Kaeso-3.4.6-linux-x86_64.rpm.sig",
    ]);
    const offered = feedOf({ folder: join(root, "out"), version: "3.4.6", date, repository });
    assert.equal(offered.platforms["linux-x86_64-rpm"].signature, "signed rpm");
    assert.equal(
      execFileSync("node", [script, "feed", join(root, "out"), "3.4.6", repository], { encoding: "utf8" }).trim(),
      join(root, "out", "desktop-update.json"),
    );
    const written = JSON.parse(readFileSync(join(root, "out", "desktop-update.json"), "utf8"));
    assert.deepEqual(Object.keys(written.platforms), ["linux-x86_64", "linux-x86_64-appimage", "linux-x86_64-deb", "linux-x86_64-rpm"]);
    assert.match(written.pub_date, /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$/);
    writeFileSync(join(root, "notes.md"), "Kaeso 3.4.6 fixes a crash.\n");
    execFileSync("node", [script, "feed", join(root, "out"), "3.4.6", repository, join(root, "notes.md")], { encoding: "utf8" });
    assert.equal(JSON.parse(readFileSync(join(root, "out", "desktop-update.json"), "utf8")).notes, "Kaeso 3.4.6 fixes a crash.");
  }));

test("a package without its signature stops the feed, and an empty folder stops collect", () =>
  folder((root) => {
    mkdirSync(join(root, "out"));
    writeFileSync(join(root, "out", "Kaeso-3.4.6-linux-x86_64.deb"), "deb");
    assert.throws(() => feedOf({ folder: join(root, "out"), version: "3.4.6", date, repository }), /Kaeso-3\.4\.6-linux-x86_64\.deb\.sig is missing/);
    mkdirSync(join(root, "empty"));
    assert.throws(() => collect({ bundles: join(root, "empty"), out: join(root, "none"), version: "3.4.6", arch: "x86_64" }), /holds no package of the app/);
    bundles(join(root, "twice"));
    writeFileSync(join(root, "twice", "deb", "Kaeso_3.4.5_amd64.deb"), "older deb");
    assert.throws(
      () => collect({ bundles: join(root, "twice"), out: join(root, "none"), version: "3.4.6", arch: "x86_64" }),
      /Kaeso_3\.4\.5_amd64\.deb and .*Kaeso_3\.4\.6_amd64\.deb would both be published as Kaeso-3\.4\.6-linux-x86_64\.deb/,
    );
    const failed = spawnSync("node", [script, "feed", join(root, "out"), "3.4.6", repository], { encoding: "utf8" });
    assert.equal(failed.status, 1);
    assert.match(failed.stderr, /^error: Kaeso-3\.4\.6-linux-x86_64\.deb\.sig is missing/);
    const usage = spawnSync("node", [script, "publish"], { encoding: "utf8" });
    assert.equal(usage.status, 2);
    assert.match(usage.stderr, /^Usage: desktop-update\.mjs collect <bundles> <out> <version> <x86_64\|aarch64>/);
  }));
