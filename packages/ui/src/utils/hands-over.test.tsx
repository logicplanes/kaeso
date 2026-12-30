import { describe, expect, it } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import { Button } from "../components/button/button.js";
import { handsOver } from "./hands-over.js";

function Page({ some, line = "Add webhook" }: { some: boolean; line?: string }) {
  return (
    <>
      {some && <Button aria-label={line}>Add</Button>}
      {!some && (
        <div ref={handsOver}>
          <Button>Add webhook</Button>
        </div>
      )}
      <Button>Elsewhere</Button>
    </>
  );
}
const nextFrame = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));

describe("an action that moves", () => {
  it("takes the focus along to the button of its name", async () => {
    const { rerender } = render(<Page some={false} />);
    screen.getByRole("button", { name: "Add webhook" }).focus();
    rerender(<Page some />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Add webhook" })).toHaveFocus());
  });

  it("leaves the focus where it is when that was elsewhere", async () => {
    const { rerender } = render(<Page some={false} />);
    screen.getByRole("button", { name: "Elsewhere" }).focus();
    rerender(<Page some />);
    await nextFrame();
    expect(screen.getByRole("button", { name: "Elsewhere" })).toHaveFocus();
  });

  it("gives the focus to no other button when nothing stands in for it", async () => {
    const { rerender } = render(<Page some={false} />);
    screen.getByRole("button", { name: "Add webhook" }).focus();
    rerender(<Page some line="Export" />);
    await nextFrame();
    expect(document.body).toHaveFocus();
  });
});
