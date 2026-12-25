import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createRef, useState } from "react";
import { Sheet } from "./sheet.js";
import { AlertDialog, Dialog } from "../dialog/dialog.js";
import { AppSidebar } from "../app-sidebar/app-sidebar.js";
import { Button } from "../button/button.js";
import { phone, screenOf } from "../../../test/phone.js";

function MembersPage() {
  const [member, setMember] = useState<string | null>(null);
  return (
    <>
      <Button onClick={() => setMember("Lin Park")}>Open Lin Park</Button>
      <Sheet open={!!member} onOpenChange={(o) => !o && setMember(null)} title={member ?? "Member"}>
        {member && <p>{member} joined on 3 March</p>}
      </Sheet>
    </>
  );
}

describe("Sheet", () => {
  it("keeps showing the row it was opened for while it slides out, after the page has let go of the row", async () => {
    let finish = () => undefined as void;
    const finished = new Promise<void>((resolve) => {
      finish = resolve;
    });
    const spy = vi.spyOn(Element.prototype, "getAnimations").mockImplementation(function (this: Element) {
      return this.closest("[data-ending-style]") ? [{ finished } as unknown as Animation] : [];
    });
    try {
      render(<MembersPage />);
      await userEvent.click(screen.getByRole("button", { name: "Open Lin Park" }));
      await screen.findByRole("dialog", { name: "Lin Park" });
      await userEvent.click(screen.getByRole("button", { name: "Close" }));
      await waitFor(() => expect(document.querySelector("[data-ending-style]")).not.toBeNull());
      const closing = screen.getByRole("dialog", { hidden: true });
      expect(closing).toHaveTextContent("Lin Park");
      expect(closing).toHaveTextContent("Lin Park joined on 3 March");
      expect(closing).not.toHaveTextContent("Member");
      finish();
      await waitFor(() => expect(screen.queryByRole("dialog", { hidden: true })).toBeNull());
    } finally {
      spy.mockRestore();
    }
  });

  it("updates its trigger and close handler while it is closed", async () => {
    function Export({ exporting, onOpenChange }: { exporting: boolean; onOpenChange: (open: boolean) => void }) {
      return (
        <Sheet
          open={false}
          onOpenChange={onOpenChange}
          trigger={<Button disabled={exporting}>{exporting ? "Exporting…" : "Export logs"}</Button>}
          title="Export logs"
        >
          <p>Last 7 days</p>
        </Sheet>
      );
    }
    const first = vi.fn();
    const second = vi.fn();
    const { rerender } = render(<Export exporting={false} onOpenChange={first} />);
    expect(screen.getByRole("button", { name: "Export logs" })).toBeEnabled();
    rerender(<Export exporting onOpenChange={first} />);
    expect(screen.getByRole("button", { name: "Exporting…" })).toBeDisabled();
    rerender(<Export exporting={false} onOpenChange={second} />);
    await userEvent.click(screen.getByRole("button", { name: "Export logs" }));
    expect(second).toHaveBeenCalledWith(true);
    expect(first).not.toHaveBeenCalled();
  });

  it("opens from its trigger with a title, subtitle, actions and footer, and closes", async () => {
    const onOpenChange = vi.fn();
    render(
      <Sheet
        trigger={<Button>Inspect</Button>}
        title="Request"
        subtitle="req_8f2a"
        actions={<Button>Replay</Button>}
        footer={<Button>Done</Button>}
        onOpenChange={onOpenChange}
        size="md"
      >
        <p>Body</p>
      </Sheet>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Inspect" }));
    const sheet = await screen.findByRole("dialog", { name: "Request" });
    expect(sheet).toHaveTextContent("req_8f2a");
    expect(sheet).toHaveAttribute("data-side", "right");
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onOpenChange).toHaveBeenLastCalledWith(false);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("opens from the bottom without a backdrop when it is not modal", async () => {
    render(
      <Sheet defaultOpen modal={false} side="bottom" title="Menu">
        <p>Items</p>
      </Sheet>,
    );
    expect(await screen.findByRole("dialog", { name: "Menu" })).toHaveAttribute("data-side", "bottom");
  });

  it("dims the page behind a confirmation opened from a sheet that isn't modal, and only once over a modal one", async () => {
    const { rerender } = render(
      <Sheet open modal={false} title="checkout-web">
        <AlertDialog
          open
          title="Archive checkout-web?"
          description="Applications using it stop authenticating."
          confirmLabel="Archive key"
          onConfirm={() => undefined}
        />
      </Sheet>,
    );
    expect(await screen.findByRole("alertdialog", { name: "Archive checkout-web?" })).toBeInTheDocument();
    expect(document.querySelectorAll(".bg-overlay")).toHaveLength(1);
    rerender(
      <Sheet open title="checkout-web">
        <AlertDialog
          open
          title="Archive checkout-web?"
          description="Applications using it stop authenticating."
          confirmLabel="Archive key"
          onConfirm={() => undefined}
        />
      </Sheet>,
    );
    await waitFor(() => expect(document.querySelectorAll(".bg-overlay")).toHaveLength(1));
  });

  it("leaves the focus in another dialog when it closes after the row that opened it is gone", async () => {
    function RemoveThenAdd() {
      const [member, setMember] = useState<string | null>(null);
      const [removed, setRemoved] = useState(false);
      const [adding, setAdding] = useState(false);
      return (
        <>
          {!removed && <Button onClick={() => setMember("Lin Park")}>Open Lin Park</Button>}
          <Button onClick={() => setAdding(true)}>Add member</Button>
          <Sheet open={!!member} onOpenChange={(o) => !o && setMember(null)} modal={false} title={member ?? "Member"}>
            <Button
              onClick={() => {
                setRemoved(true);
                setMember(null);
                setAdding(true);
              }}
            >
              Remove from project
            </Button>
          </Sheet>
          <Dialog open={adding} onOpenChange={setAdding} title="Add member">
            <input aria-label="Member" />
          </Dialog>
        </>
      );
    }
    const user = userEvent.setup();
    render(<RemoveThenAdd />);
    await user.click(screen.getByRole("button", { name: "Open Lin Park" }));
    await user.click(await screen.findByRole("button", { name: "Remove from project" }));
    const field = await screen.findByRole("textbox", { name: "Member" });
    field.focus();
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Lin Park" })).not.toBeInTheDocument());
    expect(field).toHaveFocus();
  });

  it("renders inline with a heading, its ref and a close circle that asks to close", async () => {
    const onOpenChange = vi.fn();
    const ref = createRef<HTMLDivElement>();
    render(
      <Sheet ref={ref} inline open onOpenChange={onOpenChange} title="Key" size="lg" side="left">
        <p>Details</p>
      </Sheet>,
    );
    expect(screen.getByRole("heading", { name: "Key" })).toBeInTheDocument();
    expect(ref.current).toContainElement(screen.getByText("Details"));
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it("from the bottom, watches its header, rows and footer so a change of height grows it upwards smoothly; from the side, watches nothing", async () => {
    const watched: Element[] = [];
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe(el: Element) {
          watched.push(el);
        }
        unobserve() {}
        disconnect() {}
      },
    );
    const { unmount } = render(
      <Sheet inline side="bottom" title="Menu" footer={<Button>Done</Button>}>
        <p>Theme</p>
        <p>Language</p>
      </Sheet>,
    );
    expect(watched.filter((el) => !el.closest("button")).map((el) => el.textContent)).toEqual(["Menu", "Theme", "Language", "Done"]);
    unmount();
    watched.length = 0;
    render(
      <Sheet inline side="right" title="Key">
        <p>Details</p>
      </Sheet>,
    );
    expect(watched).toEqual([]);
    vi.unstubAllGlobals();
  });

  it("fills a phone's screen from edge to edge, so no page shows around it", async () => {
    render(
      <Sheet open modal={false} title="Request" onOpenChange={() => {}}>
        <p>Overview</p>
      </Sheet>,
    );
    const sheet = await screen.findByRole("dialog", { name: "Request" });
    expect(sheet).toHaveClass("top-8", "right-8", "bottom-8", "foot:phone-whole");
  });
});

describe("Sheet beside an app's rail", () => {
  const open = () =>
    render(
      <AppSidebar.Provider>
        <Sheet open modal={false} title="Request" onOpenChange={() => {}}>
          <p>Overview</p>
        </Sheet>
      </AppSidebar.Provider>,
    );
  afterEach(() => vi.restoreAllMocks());

  it.each([1440, 700, 480])("leaves the rail free in a window of %dpx", async (width) => {
    screenOf({ width });
    open();
    expect(await screen.findByRole("dialog", { name: "Request" })).toHaveClass("sheet-beside-rail", "sheet-limits-x");
    const css = readFileSync(join(process.cwd(), "src/styles/kaeso.css"), "utf8");
    expect(css).toMatch(/@utility sheet-beside-rail \{\s+--k-sheet-start: var\(--k-rail-width\);/);
    expect(css).toMatch(/@utility sheet-limits-x \{\s+max-width: calc\(100vw - var\(--k-sheet-start, 8px\) - 8px\);/);
  });

  it("has a phone's screen to itself, which has no rail", async () => {
    phone();
    open();
    expect(await screen.findByRole("dialog", { name: "Request" })).not.toHaveClass("sheet-beside-rail");
  });
});

describe("Sheet's hairlines", () => {
  it("draws a hairline under the header once the body scrolls, and over the footer while content is below", () => {
    const { container } = render(
      <Sheet inline title="Request" footer={<Button variant="primary">Save</Button>}>
        <p>Overview</p>
      </Sheet>,
    );
    const header = container.querySelector<HTMLElement>("[data-sheet-header]")!;
    const body = container.querySelector<HTMLElement>("[data-dialog-body]")!;
    const footer = container.querySelector<HTMLElement>("[data-sheet-footer]")!;
    expect(header).not.toHaveClass("hairline-b-strong");
    expect(footer).not.toHaveClass("hairline-t-strong");
    Object.defineProperty(body, "scrollHeight", { configurable: true, value: 900 });
    Object.defineProperty(body, "clientHeight", { configurable: true, value: 400 });
    body.scrollTop = 80;
    fireEvent.scroll(body);
    expect(header).toHaveClass("hairline-b-strong");
    expect(footer).toHaveClass("hairline-t-strong");
  });
});

describe("Sheet as an inspector", () => {
  it("stays open when a row behind it is pressed, so the row can fill it; the close circle still closes it", async () => {
    const closed = vi.fn();
    function Inspector() {
      const [request, setRequest] = useState<string | null>("req_01JAR4X2KQ");
      return (
        <>
          <Button onClick={() => setRequest("req_01JAR4X2KR")}>POST /v1/chat/completions</Button>
          <Sheet
            open={!!request}
            onOpenChange={(o) => {
              if (o) return;
              closed();
              setRequest(null);
            }}
            modal={false}
            title="Request"
            subtitle={request}
          >
            <p>{request}</p>
          </Sheet>
        </>
      );
    }
    render(<Inspector />);
    expect(await screen.findByRole("dialog", { name: "Request" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "POST /v1/chat/completions" }));
    expect(screen.getByRole("dialog", { name: "Request" })).toHaveTextContent("req_01JAR4X2KR");
    expect(closed).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("shows a long title and the id under it whole, wrapping instead of cutting them off", () => {
    render(
      <Sheet inline title="POST /v1/organizations/org_01J9Z5A/projects/proj_01J9Z5A/keys" subtitle="req_01JAR4X2KQZ8M3N7P5V6W9Y2T4">
        <p>Body</p>
      </Sheet>,
    );
    const title = screen.getByRole("heading", { name: /org_01J9Z5A/ });
    expect(title).not.toHaveClass("truncate");
    expect(screen.getByText("req_01JAR4X2KQZ8M3N7P5V6W9Y2T4")).not.toHaveClass("truncate");
  });

  it("puts the subtitle under the title and its actions, wrapping between words, so an id keeps the header's width", () => {
    render(
      <Sheet inline title="Claude Haiku 5.5" subtitle="messages · req_01m8zra5n6fhgsmrpqbmp6npnj">
        <p>Body</p>
      </Sheet>,
    );
    const subtitle = screen.getByText("messages · req_01m8zra5n6fhgsmrpqbmp6npnj");
    expect(subtitle).toHaveClass("wrap-break-word", "basis-full");
    expect(subtitle).not.toHaveClass("wrap-anywhere");
    expect(screen.getByRole("heading", { name: "Claude Haiku 5.5" }).parentElement, "under the actions too, not beside them").not.toContainElement(subtitle);
  });
});
