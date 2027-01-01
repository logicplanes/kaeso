import { expect, test, type Locator } from "@playwright/test";
import { open } from "./support";

/** What a colour variable is where the element stands, as the browser writes it. */
const colour = (el: Locator, name: string) =>
  el.evaluate((node, variable) => {
    const probe = document.createElement("i");
    probe.style.color = `var(${variable})`;
    node.append(probe);
    const value = getComputedStyle(probe).color;
    probe.remove();
    return value;
  }, name);
const fill = (el: Locator) => el.evaluate((node) => getComputedStyle(node).backgroundColor);
const right = async (el: Locator) => {
  const box = await el.boundingBox();
  if (!box) throw new Error("not on screen");
  return box.x + box.width;
};

test("in dark a disabled control on a card stands out from it as on the page", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await open(page, "/components/settings-group/states");
  const off = page.locator(`[data-states-theme="dark"]`).getByRole("combobox", { name: "Sent when" }).first();
  expect(await fill(off)).toBe(await colour(off, "--k-fill-2"));
  expect(await fill(off)).not.toBe(await colour(off, "--k-bg-raised"));
});

test("a quiet button at the end of a heading's line ends on the content's edge with its word", async ({ page }) => {
  await open(page, "/components/section/states");
  const edit = page.getByRole("button", { name: "Edit", exact: true }).first();
  const header = page.locator("header").filter({ has: edit }).first();
  const padding = await edit.evaluate((node) => parseFloat(getComputedStyle(node).paddingRight));
  expect((await right(edit)) - padding).toBeCloseTo(await right(header), 0);
  const invite = page.getByRole("button", { name: "Invite member" }).first();
  expect(await right(invite), "a button with an edge of its own stays inside").toBeCloseTo(
    await right(page.locator("header").filter({ has: invite }).first()),
    0,
  );
});

test("a section's heading stands as far from its content beside a button as without one", async ({ page }) => {
  await open(page, "/components/section/states");
  const room = (name: string) =>
    page
      .getByRole("heading", { name, exact: true })
      .first()
      .evaluate((title) => {
        const header = title.closest("header")!;
        const top = title.getBoundingClientRect();
        return [top.top - header.getBoundingClientRect().top, header.nextElementSibling!.getBoundingClientRect().top - top.bottom];
      });
  const alone = await room("No outer spacing");
  expect(await room("Allowed networks")).toEqual(alone);
  expect(await room("Models")).toEqual(alone);
});

for (const [where, width] of [
  ["a computer", 1440],
  ["a phone", 390],
] as const)
  test(`on ${where} a section's action stands in the middle of the title and its description`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await open(page, "/components/section/examples");
    const action = page.getByRole("button", { name: "Invite", exact: true }).first();
    const off = await action.evaluate((button) => {
      const middle = (box: DOMRect) => (box.top + box.bottom) / 2;
      const text = button.closest("header")!.firstElementChild!;
      return { lines: text.children.length, by: middle(button.getBoundingClientRect()) - middle(text.getBoundingClientRect()) };
    });
    expect(off.lines, "a title and its description").toBe(2);
    expect(Math.abs(off.by)).toBeLessThanOrEqual(1);
  });

test("on a phone a short action stays beside a long heading", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, "/components/section/examples");
  const action = page.getByRole("button", { name: "Invite", exact: true }).first();
  const [button, text] = await action.evaluate((node) =>
    [node, node.closest("header")!.firstElementChild!].map((each) => each.getBoundingClientRect().toJSON() as DOMRect),
  );
  expect(button!.left, "beside the words").toBeGreaterThanOrEqual(text!.right);
  expect(button!.top, "within their height, not under them").toBeGreaterThanOrEqual(text!.top);
  expect(button!.bottom).toBeLessThanOrEqual(text!.bottom);
});

test("a list in a card says in one row that there is nothing yet", async ({ page }) => {
  await open(page, "/components/list/states");
  const card = page.getByRole("region", { name: "Light" }).getByRole("grid", { name: "Webhooks" });
  expect((await card.boundingBox())!.height).toBeLessThan(72);
  await expect(card).toContainText("No webhooks yet");
});
