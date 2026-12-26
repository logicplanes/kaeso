import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { Button } from "../button/button.js";
import { TooltipProvider } from "./tooltip-provider.js";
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

const tooltip = (text: string) => screen.queryByRole("tooltip", { name: text }) ?? screen.queryAllByRole("tooltip").find((el) => el.textContent === text);

it("opens once its code is there for whoever is still on the trigger, and closes when they leave", async () => {
  const user = userEvent.setup();
  const heard = vi.fn();
  render(
    // A provider shows one tooltip at a time, so what is focused has its own.
    <>
      <TooltipProvider>
        <Tooltip content="About Focused">
          <button type="button">Focused</button>
        </Tooltip>
      </TooltipProvider>
      <TooltipProvider>
        {["Rested on", "Left", "Pressed", "Touched"].map((name) => (
          <Tooltip key={name} content={`About ${name}`}>
            <button type="button" onPointerEnter={() => heard(`${name} enter`)} onPointerLeave={() => heard(`${name} leave`)}>
              {name}
            </button>
          </Tooltip>
        ))}
        <Button disabled disabledReason="Links are off">
          Off
        </Button>
      </TooltipProvider>
    </>,
  );
  const at = (name: string) => screen.getByRole("button", { name });
  fireEvent.pointerEnter(at("Left"), { pointerType: "mouse" });
  fireEvent.pointerLeave(at("Left"), { pointerType: "mouse" });
  fireEvent.pointerEnter(at("Pressed"), { pointerType: "mouse" });
  fireEvent.pointerDown(at("Pressed"), { pointerType: "mouse" });
  fireEvent.pointerEnter(at("Touched"), { pointerType: "touch" });
  await user.tab();
  expect(at("Focused")).toHaveFocus();
  await user.hover(at("Rested on"));
  expect(heard).toHaveBeenCalledWith("Left leave");
  expect(screen.queryAllByRole("tooltip")).toHaveLength(0);

  gate.open();
  await act(() => lazyModulesSettled());
  await waitFor(() => expect(tooltip("About Rested on")).toBeInTheDocument());
  expect(tooltip("About Focused")).toBeInTheDocument();
  expect(screen.getAllByRole("tooltip")).toHaveLength(2);

  await user.unhover(at("Rested on"));
  await waitFor(() => expect(tooltip("About Rested on")).toBeUndefined());
  act(() => at("Focused").blur());
  await waitFor(() => expect(screen.queryAllByRole("tooltip")).toHaveLength(0));

  await user.hover(at("Off"));
  await waitFor(() => expect(tooltip("Links are off")).toBeInTheDocument());
});
