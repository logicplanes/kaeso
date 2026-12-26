import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { moveFocus } from "../../utils/move-focus.js";
import { Tooltip } from "./tooltip.js";

const gate = vi.hoisted(() => {
  let open!: () => void;
  const promise = new Promise<void>((resolve) => (open = resolve));
  return { promise, open };
});
vi.mock("./tooltip-root.js", async (importOriginal) => {
  await gate.promise;
  return importOriginal();
});
await vi.importActual("./tooltip-root.js");

it("stays closed when its code comes after the focus was put on the trigger for a person, or while it was off", async () => {
  const both = (off: boolean) => (
    <>
      <Tooltip content="Copy the key">
        <button type="button">Copy</button>
      </Tooltip>
      <Tooltip content="Cut off" disabled={off}>
        <button type="button">Name</button>
      </Tooltip>
    </>
  );
  const { rerender } = render(both(true));
  const trigger = screen.getByRole("button", { name: "Copy" });
  act(() => moveFocus(trigger));
  fireEvent.pointerEnter(screen.getByRole("button", { name: "Name" }), { pointerType: "mouse" });
  gate.open();
  await act(() => lazyModulesSettled());
  expect(trigger).toHaveFocus();
  rerender(both(false));
  await act(() => new Promise<void>((resolve) => void setTimeout(resolve, 50)));
  expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
});
