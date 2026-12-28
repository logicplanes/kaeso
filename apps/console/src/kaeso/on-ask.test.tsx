import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { onPartMissing } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";
import { OnAsk } from "./on-ask";

afterEach(() => void vi.restoreAllMocks());

const Notes = ({ open }: { open: boolean }) => (open ? <p>What is new</p> : null);

function Page({ Part }: { Part: typeof Notes }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <h1>Updates</h1>
      <button type="button" onClick={() => setOpen(true)}>
        {open ? "Opening" : "Release notes"}
      </button>
      <OnAsk open={open} onFail={() => setOpen(false)}>
        <Part open={open} />
      </OnAsk>
    </>
  );
}

it("fetches a window's code only with the press that opens it", async () => {
  const load = vi.fn(() => Promise.resolve(Notes));
  render(<Page Part={lazyReady(load) as unknown as typeof Notes} />);
  expect(load).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("button", { name: "Release notes" }));
  expect(await screen.findByText("What is new")).toBeInTheDocument();
});

it("keeps the page when an update took the window's file away, says so, and tries again with the next press", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  vi.spyOn(console, "warn").mockImplementation(() => undefined);
  const said = vi.fn();
  onPartMissing(said, vi.fn());
  let there = false;
  render(
    <Page
      Part={
        lazyReady(() =>
          there ? Promise.resolve(Notes) : Promise.reject(new TypeError("Failed to fetch dynamically imported module")),
        ) as unknown as typeof Notes
      }
    />,
  );
  await userEvent.click(screen.getByRole("button", { name: "Release notes" }));
  await vi.waitFor(() => expect(said).toHaveBeenCalledOnce());
  expect(screen.getByRole("heading", { name: "Updates" })).toBeInTheDocument();
  there = true;
  await userEvent.click(await screen.findByRole("button", { name: "Release notes" }));
  expect(await screen.findByText("What is new")).toBeInTheDocument();
});
