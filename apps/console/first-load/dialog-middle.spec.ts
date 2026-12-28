import { expect, type Browser, type Locator, type Page } from "@playwright/test";
import { atRest, stands } from "../../../packages/ui/test/stands";
import { OFF_PLACE, WATCH_WINDOWS } from "../../../packages/ui/test/windows";
import { ORIGIN, served, test, type Answers } from "./answers";

const org = "/orgs/org_northwind";

interface Frame {
  /** How far the window's middle is from the middle of the page, and how high it is. */
  off: number;
  height: number;
}

// After each frame is painted: before it, what has just come in isn't measured yet.
const START = `(() => {
  window.seen = [];
  const painted = new MessageChannel();
  painted.port1.onmessage = () => {
    const box = document.querySelector("[role=dialog][data-open]")?.getBoundingClientRect();
    if (box) window.seen.push({ off: Math.abs(box.top + box.height / 2 - innerHeight / 2), height: box.height });
    requestAnimationFrame(() => painted.port2.postMessage(null));
  };
  painted.port2.postMessage(null);
})()`;

const FORWARD = `(() => {
  const runs = [...document.querySelectorAll("[role=dialog] .collapse-motion")].flatMap((part) => part.getAnimations());
  for (const run of runs) run.currentTime = 20000;
  return runs.length;
})()`;

interface Opened {
  tab: Page;
  dialog: Locator;
  /** Its frames so far, once nothing moves any more. */
  seen: () => Promise<Frame[]>;
}

async function openWindow(browser: Browser, answers: Answers, path: string, button: string, name: string): Promise<Opened> {
  const context = await browser.newContext({ reducedMotion: "no-preference", viewport: { width: 1268, height: 728 } });
  const tab = await context.newPage();
  const told: string[] = [];
  await tab.exposeFunction(OFF_PLACE, (message: string) => told.push(message));
  await tab.addInitScript({ content: WATCH_WINDOWS });
  await served(tab, answers);
  await tab.goto(ORIGIN + path);
  // The line of the window's buttons in the app for Mac.
  await tab.evaluate(`document.documentElement.style.setProperty("--k-shell-titlebar", "52px")`);
  await tab.getByRole("main").getByRole("button", { name: button, exact: true }).first().click();
  const dialog = tab.getByRole("dialog", { name });
  await stands(dialog);
  await tab.evaluate(START);
  const seen = async () => {
    await atRest(tab);
    // Long enough for the watch to look twice.
    await tab.waitForTimeout(300);
    expect(told).toEqual([]);
    return await tab.evaluate<Frame[]>("window.seen");
  };
  return { tab, dialog, seen };
}

function expectGrownInTheMiddle(frames: Frame[], by: number) {
  expect((frames.at(-1)?.height ?? 0) - (frames[0]?.height ?? 0), "it has grown").toBeGreaterThan(by);
  expect(Math.max(...frames.map((f) => f.off))).toBeLessThanOrEqual(1);
}

test("adding an MCP server: its window opens with one field and is in the middle in every frame while the server's answer comes in", async ({
  browser,
  answers,
}) => {
  const { tab, dialog, seen } = await openWindow(browser, answers, `${org}/mcp-servers`, "Add a server", "Add MCP server");
  let answer = () => {};
  const answered = new Promise<void>((resolve) => (answer = resolve));
  await tab.route("**/mcp-servers/probe", async (route) => {
    await answered;
    await route.fallback();
  });
  await dialog.getByRole("textbox", { name: "Address" }).pressSequentially("https://mcp.x.example/mcp");
  await tab.keyboard.press("Enter");
  await expect(dialog.getByText("Checking the address…").first()).toBeVisible();
  answer();
  await expect(dialog.getByRole("textbox", { name: "Handle" })).toBeVisible();
  expectGrownInTheMiddle(await seen(), 150);
  await tab.context().close();
});

test("creating a key: its window is in the middle in every frame while a part in it opens, and stands still while it is pressed on the way", async ({
  browser,
  answers,
}) => {
  const { tab, dialog, seen } = await openWindow(browser, answers, `${org}/projects/proj_checkout/keys`, "Create key", "Create key");
  await dialog.getByRole("textbox", { name: "Name" }).pressSequentially("nightly-export");
  const part = dialog.getByRole("button", { name: "Models and limits" });
  await part.click();
  expectGrownInTheMiddle(await seen(), 40);

  // Put forward to a third of a very slow way, so that its head is still under the pointer however late a busy machine presses.
  await tab.evaluate(`document.documentElement.style.setProperty("--k-duration-disclosure", "60s")`);
  const height = async () => (await dialog.boundingBox())?.height ?? 0;
  const open = await height();
  await part.click();
  await expect.poll(() => tab.evaluate(FORWARD)).toBeGreaterThan(0);
  await expect.poll(height).toBeLessThan(open - 8);
  const head = await part.boundingBox();
  await tab.mouse.move((head?.x ?? 0) + 40, (head?.y ?? 0) + (head?.height ?? 0) / 2);
  await tab.mouse.down();
  const pressed = await height();
  await tab.waitForTimeout(300);
  expect(await height()).toBe(pressed);
  await tab.evaluate(`document.documentElement.style.removeProperty("--k-duration-disclosure")`);
  await tab.mouse.up();
  await expect(part, "pressed again on its way, it opens again").toHaveAttribute("aria-expanded", "true");
  await expect.poll(height).toBe(open);
  await tab.context().close();
});
