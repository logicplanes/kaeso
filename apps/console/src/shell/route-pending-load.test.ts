import { beforeEach, expect, it, vi } from "vitest";

beforeEach(() => {
  vi.resetModules();
  vi.doMock("./route-pending", () => ({ RoutePending: () => null }));
});

it("holds the router back until every part of a page's shape can be drawn", async () => {
  let arrive = () => {};
  const arrived = new Promise<void>((resolve) => (arrive = resolve));
  vi.doMock("./page-pending", async () => {
    await arrived;
    return { ready: () => Promise.resolve(() => null) };
  });
  const { RoutePending } = await import("./route-pending-load");
  await RoutePending.preload();
  const drawable = vi.fn();
  const until = RoutePending.until()?.then(drawable);
  await new Promise((done) => setTimeout(done, 20));
  expect(drawable, "the shape inside the console has a file of its own").not.toHaveBeenCalled();
  arrive();
  await until;
  expect(drawable).toHaveBeenCalledTimes(1);
  expect(RoutePending.until(), "and then it holds nothing back").toBeUndefined();
});

it("says so when the shape's code can't be fetched, and asks for it anew the next time", async () => {
  vi.doMock("./page-pending", () => {
    throw new Error("offline");
  });
  const { RoutePending } = await import("./route-pending-load");
  await expect(RoutePending.until()).rejects.toThrow();
  vi.doMock("./page-pending", () => ({ ready: () => Promise.resolve(() => null) }));
  await expect(RoutePending.until()).resolves.toBeUndefined();
});
