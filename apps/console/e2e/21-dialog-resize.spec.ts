import { createHmac } from "node:crypto";
import type { Locator, Page } from "@playwright/test";
import { atRest, stands } from "../../../packages/ui/test/stands";
import { expect, test, expectSignedIn, NEW_PASSWORD, OWNER, openFirstProject, signInAsOwner, signInWithPassword } from "./support";

test.describe.configure({ mode: "serial" });
test.use({ reducedMotion: "no-preference" });

interface Sample {
  t: number;
  w: number;
  h: number;
  cx: number;
  cy: number;
  top: number;
}

interface Motion {
  samples: Sample[];
  duration: number;
  easing: string;
}

function totp(secret: string, at = Date.now()): string {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let bits = "";
  for (const c of secret.replace(/=+$/, "").toUpperCase()) bits += alphabet.indexOf(c).toString(2).padStart(5, "0");
  const key = Buffer.from(bits.match(/.{8}/g)?.map((b) => parseInt(b, 2)) ?? []);
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(Math.floor(at / 30_000)));
  const hmac = createHmac("sha1", key).update(counter).digest();
  const offset = (hmac[hmac.length - 1] ?? 0) & 0xf;
  return ((hmac.readUInt32BE(offset) & 0x7fffffff) % 1_000_000).toString().padStart(6, "0");
}

interface Geometry {
  height: number;
  width: number;
  natural: number;
  cx: number;
  cy: number;
  top: number;
  bottom: number;
  fixed: string;
}

const IN_PAGE = `
window.kaesoResize = {
  start() {
    const box = [...document.querySelectorAll("[role=dialog]")].find((d) => d.querySelector("[data-dialog-frame]"));
    const samples = [];
    this.samples = samples;
    this.duration = box ? parseFloat(getComputedStyle(box).getPropertyValue("--k-duration-dialog")) : 0;
    this.easing = box ? getComputedStyle(box).getPropertyValue("--k-ease-drawer").trim() : "";
    this.recording = true;
    const painted = new MessageChannel();
    const sample = () => {
      if (!box?.isConnected || !this.recording) return;
      const r = box.getBoundingClientRect();
      samples.push({ t: Number(document.timeline.currentTime), w: r.width, h: r.height, cx: r.left + r.width / 2 - innerWidth / 2, cy: r.top + r.height / 2 - innerHeight / 2, top: r.top });
      requestAnimationFrame(() => painted.port2.postMessage(null));
    };
    painted.port1.onmessage = sample;
    sample();
  },
  stop() {
    this.recording = false;
    return { samples: this.samples, duration: this.duration, easing: this.easing };
  },
  geometry(box) {
    const frame = box.querySelector("[data-dialog-frame]");
    const body = frame?.querySelector(":scope > [data-dialog-body]");
    let content = 0;
    for (const part of frame?.children ?? []) content += part === body ? body.scrollHeight : part.getBoundingClientRect().height;
    const r = box.getBoundingClientRect();
    return {
      height: r.height,
      width: r.width,
      natural: Math.min(content, parseFloat(getComputedStyle(box).maxHeight)),
      cx: r.left + r.width / 2 - innerWidth / 2,
      cy: r.top + r.height / 2 - innerHeight / 2,
      top: r.top,
      bottom: innerHeight - r.bottom,
      fixed: box.style.height + box.style.width + box.style.minHeight + (frame?.style.height ?? "") + (frame?.style.minHeight ?? ""),
    };
  },
};
`;

test.beforeEach(async ({ page }) => {
  await page.addInitScript({ content: IN_PAGE });
});

async function record(page: Page, act: () => Promise<unknown>): Promise<Motion> {
  await atRest(page);
  await page.evaluate("window.kaesoResize.start()");
  await act();
  await atRest(page);
  return (await page.evaluate("window.kaesoResize.stop()")) as Motion;
}

// A phone's dialog floats a thumb's edge over the foot of the screen and grows upwards.
const FLOAT = 8;
const onPhone = (page: Page) => page.evaluate<boolean>(`matchMedia("(pointer: coarse) and (max-width: 639px)").matches`);

async function atTheFoot(dialog: Locator) {
  // It has come up from below only then.
  await atRest(dialog.page());
  await expect(dialog).not.toHaveAttribute("data-resizing");
  const g = await geometryOf(dialog);
  expect(Math.abs(g.bottom - FLOAT)).toBeLessThanOrEqual(1);
  expect(Math.abs(g.cx)).toBeLessThanOrEqual(1);
  expect(Math.abs(g.height - g.natural)).toBeLessThanOrEqual(1);
  expect(g.fixed).toBe("");
  return g;
}

const geometryOf = (dialog: Locator) =>
  dialog.evaluate((box) => (globalThis as unknown as { kaesoResize: { geometry(el: typeof box): Geometry } }).kaesoResize.geometry(box));
/** Where the open dialog's head stands, and stays while what it holds changes; null on a phone, where its foot does. */
const heldTop = async (page: Page, dialog: Locator) => ((await onPhone(page)) ? null : (await geometryOf(dialog)).top);

async function anchoredAtNaturalSize(page: Page, dialog: Locator) {
  if (await onPhone(page)) return atTheFoot(dialog);
  // A dialog just opened is still on its last pixels of the way, and says so by its motion, not by `data-resizing`.
  await atRest(page);
  await expect(dialog).not.toHaveAttribute("data-resizing");
  const g = await geometryOf(dialog);
  expect(g.top).toBeGreaterThanOrEqual(23);
  expect(Math.abs(g.cx)).toBeLessThanOrEqual(1);
  expect(g.bottom).toBeGreaterThanOrEqual(15);
  expect(Math.abs(g.height - g.natural)).toBeLessThanOrEqual(1);
  expect(g.fixed).toBe("");
  return g;
}

const traceOf = ({ samples }: Motion, key: "h" | "w") => samples.map((x) => `${Math.round(x.t)}:${Math.round(x[key])}`).join(" ");

function timeToReach(easing: string, progress: number) {
  const [x1 = 0, y1 = 0, x2 = 1, y2 = 1] = (easing.match(/-?[\d.]+/g) ?? []).map(Number);
  const bezier = (a: number, b: number, t: number) => 3 * (1 - t) ** 2 * t * a + 3 * (1 - t) * t ** 2 * b + t ** 3;
  for (let i = 0; i <= 1000; i++) if (bezier(y1, y2, i / 1000) >= progress) return bezier(x1, x2, i / 1000);
  return 1;
}

function travelTime({ samples }: Motion, key: "h" | "w") {
  const from = samples[0]?.[key] ?? 0;
  const to = samples.at(-1)?.[key] ?? 0;
  // From the last frame before the one that moved: a runner that stalls paints none for a while, and the motion runs on.
  const moving = samples.find((s) => Math.abs(s[key] - from) > 1)?.t ?? 0;
  const left = samples.findLast((s) => s.t < moving)?.t ?? 0;
  const arrived = samples.find((s) => Math.abs(s[key] - to) <= 1)?.t ?? 0;
  return arrived - left;
}

function inFlight({ samples }: Motion, key: "h" | "w") {
  const from = samples[0]?.[key] ?? 0;
  const to = samples.at(-1)?.[key] ?? 0;
  return samples.filter((s) => Math.abs(s[key] - from) > 1 && Math.abs(s[key] - to) > 1).length;
}

function animationTime({ samples, duration, easing }: Motion, key: "h" | "w") {
  const span = Math.abs((samples.at(-1)?.[key] ?? 0) - (samples[0]?.[key] ?? 0));
  return duration * timeToReach(easing, 1 - 1 / span);
}

function stepsBack({ samples }: Motion, key: "h" | "w") {
  const towards = Math.sign((samples.at(-1)?.[key] ?? 0) - (samples[0]?.[key] ?? 0));
  return samples.slice(1).filter((s, i) => (s[key] - (samples[i]?.[key] ?? 0)) * towards < -1).length;
}

const footHeld = ({ samples }: Motion) => {
  const foot = (samples[0]?.top ?? 0) + (samples[0]?.h ?? 0);
  return samples.every((s) => Math.abs(s.top + s.h - foot) <= 1);
};

const DESKTOP = { width: 1440, height: 900 };
/** How near a dialog comes to the window's foot: one that grows further moves its top edge up instead. */
const EDGE = 24;

/** `top` is where the dialog's top edge stays while there is room under it; null on a phone, where its foot does. */
function expectAnchoredAndSmooth(motion: Motion, top: number | null, key: "h" | "w" = "h") {
  if (top === null) expect(footHeld(motion)).toBe(true);
  else {
    const last = Math.min(top, DESKTOP.height - EDGE - (motion.samples.at(-1)?.h ?? 0));
    for (const s of motion.samples) {
      expect(s.top).toBeLessThanOrEqual(top + 1);
      expect(s.top).toBeGreaterThanOrEqual(last - 1);
    }
  }
  expectSmooth(motion, key);
}

/** Another step takes the dialog to the middle of the window, one way; on a phone its foot stands still. */
function expectTurned(motion: Motion, phone: boolean, height: number) {
  if (phone) return expect(footHeld(motion)).toBe(true);
  const tops = motion.samples.map((s) => s.top);
  const towards = Math.sign((tops.at(-1) ?? 0) - (tops[0] ?? 0));
  expect(tops.slice(1).filter((top, i) => (top - (tops[i] ?? 0)) * towards < -1)).toEqual([]);
  expect(Math.abs(motion.samples.at(-1)?.cy ?? Infinity)).toBeLessThanOrEqual(height / 20);
}

function expectSmooth(motion: Motion, key: "h" | "w") {
  const { samples, duration } = motion;
  expect(samples.length).toBeGreaterThan(3);
  for (const s of samples) expect(Math.abs(s.cx)).toBeLessThanOrEqual(1);
  const trace = traceOf(motion, key);
  expect(duration).toBeGreaterThan(0);
  expect(Math.abs((samples.at(-1)?.[key] ?? 0) - (samples[0]?.[key] ?? 0)), trace).toBeGreaterThan(8);
  expect(travelTime(motion, key), trace).toBeGreaterThanOrEqual(animationTime(motion, key) / 2);
  // A runner that stalls can paint no frame during a whole animation; only then does a jump look the same.
  if (inFlight(motion, key) === 0) expect(travelTime(motion, key), trace).toBeGreaterThanOrEqual(duration);
  expect(stepsBack(motion, key), trace).toBe(0);
}

const moved = ({ samples }: Motion) => Math.abs((samples.at(-1)?.h ?? 0) - (samples[0]?.h ?? 0)) > 8;
const footerButton = (dialog: Locator, name: string) => dialog.locator("[data-dialog-footer]").getByRole("button", { name, exact: true });

for (const viewport of [
  { name: "desktop", ...DESKTOP },
  { name: "phone", width: 375, height: 812 },
]) {
  for (const colorScheme of ["light", "dark"] as const) {
    test.describe(`${viewport.name}, ${colorScheme}`, () => {
      // A phone is a finger, too: a window this narrow with a mouse has its dialogs where every window has them.
      test.use({ colorScheme, hasTouch: viewport.name === "phone" });

      test("a window with a field starts in it; on a phone no field takes the focus by itself, which would bring the keyboard up", async ({ page }) => {
        await signInAsOwner(page);
        await page.setViewportSize({ width: viewport.width, height: viewport.height });
        await page.goto("/settings/account/profile");
        await page.evaluate(
          `document.addEventListener("focusin", (e) => { if (e.target.matches("input, textarea")) document.documentElement.setAttribute("data-e2e-typed", ""); })`,
        );
        await page.getByRole("button", { name: "Change email" }).click();
        const dialog = page.getByRole("dialog", { name: "Change email" });
        const phone = viewport.name === "phone";
        await stands(dialog);
        await expect(phone ? dialog : dialog.getByLabel("New email")).toBeFocused();
        await expect(page.locator("html[data-e2e-typed]")).toHaveCount(phone ? 0 : 1);
        await dialog.getByLabel("New email").fill("someone@example.com");
        await expect(dialog.getByLabel("New email")).toBeFocused();
        // The question over it stands in the middle too, and the form under it stays where it is.
        const under = await dialog.evaluate((el) => (el as unknown as { offsetTop: number }).offsetTop);
        await page.keyboard.press("Escape");
        const question = page.getByRole("alertdialog", { name: "Close without saving?" });
        await stands(question);
        if (!phone) expect(Math.abs((await geometryOf(question)).cy)).toBeLessThanOrEqual(1);
        expect(await page.getByRole("dialog", { includeHidden: true }).evaluate((el) => (el as unknown as { offsetTop: number }).offsetTop)).toBe(under);
        await question.getByRole("button", { name: "Close without saving" }).click();
        await expect(question).toBeHidden();
      });

      test("connecting an identity provider: each step at its own height, there and back, in the middle of the window (on a phone at its foot)", async ({
        page,
      }) => {
        await signInAsOwner(page);
        await page.setViewportSize({ width: viewport.width, height: viewport.height });
        const org = /\/orgs\/([^/]+)/.exec(new URL(page.url()).pathname)?.[1] ?? "";
        await page.goto(`/settings/orgs/${org}/security`);
        await page.getByRole("button", { name: "Connect an identity provider" }).click();
        const dialog = page.getByRole("dialog", { name: "Connect an identity provider" });
        await dialog.getByLabel("Issuer URL").fill("https://login.example.com");
        const heights = [(await anchoredAtNaturalSize(page, dialog)).height];
        for (const heading of ["Which app signs people in?", "Which email domains sign in with it?"]) {
          const motion = await record(page, () => footerButton(dialog, "Continue").click());
          await expect(dialog.getByRole("heading", { name: heading })).toBeVisible();
          expectTurned(motion, viewport.name === "phone", viewport.height);
          if (moved(motion)) expectSmooth(motion, "h");
          heights.push((await anchoredAtNaturalSize(page, dialog)).height);
          if (heights.length > 2) break;
          await dialog.getByLabel("Client id").fill("kaeso-console");
          await dialog.getByLabel("Client secret").fill("a-secret-of-the-app");
          await anchoredAtNaturalSize(page, dialog);
        }
        const back = await record(page, () => footerButton(dialog, "Back").click());
        expectTurned(back, viewport.name === "phone", viewport.height);
        expect(Math.abs((await anchoredAtNaturalSize(page, dialog)).height - (heights[1] ?? 0))).toBeLessThanOrEqual(1);
      });

      test("creating a key: its closed part opens smoothly, with its top edge (on a phone its foot) held, and the key is shown once in the same dialog", async ({
        page,
      }) => {
        await signInAsOwner(page);
        await openFirstProject(page);
        await page.setViewportSize({ width: viewport.width, height: viewport.height });
        await page.goto(`${new URL(page.url()).pathname}/keys`);
        await page
          .getByRole("main")
          .getByRole("button", { name: /^Create( key)?$/ })
          .first()
          .click();
        const dialog = page.getByRole("dialog", { name: "Create key" });
        await expect(dialog).toBeVisible();
        await dialog.getByLabel("Name").fill(`resize-${viewport.name}-${colorScheme}`);
        await anchoredAtNaturalSize(page, dialog);
        const top = await heldTop(page, dialog);
        const opened = await record(page, () => dialog.getByRole("button", { name: "Models and limits" }).click());
        await expect(dialog.getByRole("button", { name: "Add limit" })).toBeVisible();
        if (moved(opened)) expectAnchoredAndSmooth(opened, top);
        const before = await anchoredAtNaturalSize(page, dialog);
        const reveal = page.getByRole("dialog", { name: "Key created" });
        const morph = await record(page, async () => {
          await footerButton(dialog, "Create key").click();
          await expect(reveal).toBeVisible();
        });
        expectTurned(morph, viewport.name === "phone", viewport.height);
        expectSmooth(morph, "h");
        if (viewport.width > 760) expectSmooth(morph, "w");
        const after = await anchoredAtNaturalSize(page, reveal);
        expect(Math.abs(after.height - before.height)).toBeGreaterThan(8);
        if (viewport.width > 760) expect(after.width).toBe(720);
        await footerButton(reveal, "Done").click();
        await page.getByRole("alertdialog", { name: "Did you copy the key?" }).getByRole("button", { name: "Close without copying" }).click();
        await expect(reveal).toBeHidden();
      });
    });
  }
}

test("a search in a window's list moves nothing: the window keeps its height and stays in the middle", async ({ page }) => {
  await signInAsOwner(page);
  await page.setViewportSize({ width: 1440, height: 900 });
  const org = /\/orgs\/([^/]+)/.exec(new URL(page.url()).pathname)?.[1] ?? "";
  await page.goto(`/orgs/${org}/providers`);
  await page
    .getByRole("main")
    .getByRole("button", { name: /^Add (provider )?key$/ })
    .first()
    .click();
  const dialog = page.getByRole("dialog", { name: "Add provider key" });
  const before = await anchoredAtNaturalSize(page, dialog);
  for (const word of ["sil", "silicon", ""]) {
    await dialog.getByRole("searchbox").fill(word);
    await atRest(page);
    const now = await geometryOf(dialog);
    expect([now.top, now.height], `after “${word}”`).toEqual([before.top, before.height]);
  }
});

test("a dialog that jumps to its new size in one frame fails the smoothness check", async ({ page }) => {
  await signInAsOwner(page);
  await openFirstProject(page);
  await page.goto(`${new URL(page.url()).pathname}/keys`);
  await page
    .getByRole("main")
    .getByRole("button", { name: /^Create( key)?$/ })
    .first()
    .click();
  const dialog = page.getByRole("dialog", { name: "Create key" });
  await dialog.getByLabel("Name").fill("resize-without-motion");
  await page.emulateMedia({ reducedMotion: "reduce" });
  const reveal = page.getByRole("dialog", { name: "Key created" });
  const jump = await record(page, async () => {
    await footerButton(dialog, "Create key").click();
    await expect(reveal).toBeVisible();
  });
  expect(moved(jump)).toBe(true);
  expect(inFlight(jump, "h"), traceOf(jump, "h")).toBe(0);
  expect(() => expectSmooth(jump, "h")).toThrow();
  await anchoredAtNaturalSize(page, reveal);
  await footerButton(reveal, "Done").click();
  await page.getByRole("alertdialog", { name: "Did you copy the key?" }).getByRole("button", { name: "Close without copying" }).click();
  await expect(reveal).toBeHidden();
});

for (const [viewport, colorScheme] of [
  [{ width: 1440, height: 900 }, "light"],
  [{ width: 375, height: 812 }, "dark"],
] as const) {
  test.describe(() => {
    test.use({ hasTouch: viewport.width < 640 });
    test(`two-factor setup turns into the recovery codes in the same dialog, in the middle of the window or on a phone at its foot (${viewport.width}px, ${colorScheme})`, async ({
      page,
    }) => {
      await page.emulateMedia({ colorScheme });
      await signInWithPassword(page, OWNER.email, NEW_PASSWORD);
      await expectSignedIn(page);
      await page.setViewportSize(viewport);
      await page.goto("/settings/account/security");
      await page.getByRole("button", { name: "Set up" }).click();
      const dialog = page.getByRole("dialog", { name: "Set up two-factor authentication" });
      await expect(dialog.getByRole("img", { name: "QR code to add Kaeso to an authenticator app" })).toBeVisible();
      await anchoredAtNaturalSize(page, dialog);
      const secret = ((await dialog.getByText(/^[A-Z2-7]{4}( [A-Z2-7=]{1,4})+$/).textContent()) ?? "").replace(/ /g, "");
      const motion = await record(page, async () => {
        await dialog.getByRole("textbox", { name: "Code from the app" }).fill(totp(secret));
        await expect(page.getByRole("dialog", { name: "Store your recovery codes" })).toBeVisible();
      });
      const codes = page.getByRole("dialog", { name: "Store your recovery codes" });
      expectTurned(motion, viewport.width < 640, viewport.height);
      if (moved(motion)) expectSmooth(motion, "h");
      await anchoredAtNaturalSize(page, codes);
      await expect(codes.getByRole("checkbox", { name: "I stored these codes" })).toBeFocused();
      const recovery = (await codes.locator("pre").first().innerText()).trim().split(/\s+/)[0] ?? "";
      await codes.getByRole("checkbox", { name: "I stored these codes" }).click();
      await codes.getByRole("button", { name: "Done" }).click();
      await expect(codes).toBeHidden();
      await page.getByRole("button", { name: "Turn off" }).click();
      const off = page.getByRole("dialog", { name: "Turn off two-factor authentication?" });
      await off.getByRole("link", { name: "Use a recovery code" }).click();
      await off.getByLabel("Recovery code").fill(recovery);
      await off.getByRole("button", { name: "Turn off" }).click();
      await expect(page.getByRole("button", { name: "Set up" })).toBeVisible();
    });
  });
}
