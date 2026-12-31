import { expect, it, vi } from "vitest";
import { onShellMessage } from "./desktop";

const say = (event: Event) => void window.dispatchEvent(event);
const message = (detail: unknown) => say(new CustomEvent("kaeso:shell", { detail }));

it("hears an app say that its window is opened again, and nothing else for that", () => {
  const opened = vi.fn();
  const off = onShellMessage("opened", opened);
  for (const other of [undefined, null, "opened", 1, {}, { type: "updates", automatic: true }]) message(other);
  say(new Event("kaeso:shell"));
  expect(opened).not.toHaveBeenCalled();
  message({ type: "opened" });
  expect(opened).toHaveBeenCalledTimes(1);
  off();
  message({ type: "opened" });
  expect(opened).toHaveBeenCalledTimes(1);
});
