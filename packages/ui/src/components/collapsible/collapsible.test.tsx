import { useState } from "react";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CodeBlock } from "../code-block/code-block.js";
import { DiffView } from "../code-block/diff-view.js";
import { JsonView } from "../code-block/json-view.js";
import { Input } from "../input/input.js";
import { RankList } from "../dashboard/rank-list.js";
import { Popover } from "../popover/popover.js";
import { TooltipProvider } from "../tooltip/tooltip-provider.js";
import { Collapsible } from "./collapsible.js";

const head = (name: RegExp | string) => screen.getByRole("button", { name });
const panel = (text: string) => screen.getByText(text).closest(".collapse-motion");

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("Collapsible", () => {
  it("is one quiet line, the arrow before the title, and one surface under title and content once it is open", async () => {
    const { container } = render(
      <Collapsible title="Every right" hint="With where each comes from">
        <p>View organization</p>
      </Collapsible>,
    );
    const trigger = head(/Every right/);
    expect(trigger).toHaveClass("rounded-group", "px-12", "hover:bg-fill-1", "focus-ring-inset", "coarse:min-h-44");
    expect(trigger.firstElementChild?.querySelector("svg")).toHaveClass("collapse-turn");
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    expect(container.firstElementChild).not.toHaveClass("bg-fill-1");
    await userEvent.click(trigger);
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    expect(container.firstElementChild).toHaveClass("bg-fill-1");
    expect(trigger, "it still answers the pointer on its own surface").toHaveClass("hover:bg-fill-2", "active:bg-fill-3");
    expect(container.firstElementChild).toContainElement(screen.getByText("View organization"));
  });

  it("draws no second surface within an open part, and answers the pointer there as a closed line does", () => {
    render(
      <Collapsible title="Models and limits" defaultOpen>
        <Collapsible title="More options" defaultOpen>
          Alerts
        </Collapsible>
      </Collapsible>,
    );
    const outer = head("Models and limits").parentElement!;
    const inner = head("More options").parentElement!;
    expect(outer).toHaveClass("bg-fill-1", "soft-plate", "forced-colors:outline");
    expect(panel("Alerts")?.firstElementChild).not.toHaveClass("on-soft-plate");
    expect(inner).not.toHaveClass("bg-fill-1");
    expect(inner).not.toHaveClass("soft-plate");
    expect(head("More options")).toHaveClass("hover:bg-fill-1");
  });

  it("says all of a hint that is cut off when one points at it, without a second stop for the keyboard", async () => {
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(400);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(120);
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(readonly report: ResizeObserverCallback) {}
        observe(target: Element) {
          this.report([{ target, contentRect: target.getBoundingClientRect() } as ResizeObserverEntry], this as unknown as ResizeObserver);
        }
        unobserve() {}
        disconnect() {}
      },
    );
    render(
      <TooltipProvider>
        <Collapsible title="Alerts" hint="At 50%, 80% and 95% of the budget">
          Body
        </Collapsible>
      </TooltipProvider>,
    );
    const hint = screen.getByText("At 50%, 80% and 95% of the budget");
    await waitFor(() => expect(hint).toHaveAttribute("data-base-ui-tooltip-trigger"));
    expect(hint).not.toHaveAttribute("tabindex");
    await userEvent.hover(hint);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("At 50%, 80% and 95% of the budget");
  });

  it("lets a list's rows reach out, so that their words stand under the title", () => {
    render(
      <Collapsible title="Most common errors" defaultOpen>
        <RankList aria-label="Errors" items={[{ id: "a", label: "Overloaded", value: "108" }]} />
        <RankList aria-label="None" items={[]} empty="No failures to group." />
      </Collapsible>,
    );
    expect(screen.getByRole("list", { name: "Errors" })).toHaveClass("-mx-12");
    expect(screen.getByText("No failures to group.")).not.toHaveClass("px-12");
  });

  it("reaches past the edges of a form only when it stands in one", () => {
    render(
      <>
        <Collapsible title="Retries">Three tries</Collapsible>
        <Collapsible title="Limits" flush>
          Budget
        </Collapsible>
      </>,
    );
    expect(panel("Budget")?.parentElement).toHaveClass("-mx-12");
    expect(panel("Three tries")?.parentElement).not.toHaveClass("-mx-12");
  });

  it("sets a hint naming a version as written", () => {
    render(
      <>
        <Collapsible title="Changes" hint="Since 40.4.3-rc.1">
          Body
        </Collapsible>
        <Collapsible title="Limits" hint="2 settings">
          Fields
        </Collapsible>
      </>,
    );
    expect(screen.getByText("Since 40.4.3-rc.1")).not.toHaveClass("tabular");
    expect(screen.getByText("2 settings")).toHaveClass("tabular");
  });

  it("keeps closed content for the browser's search, which opens it, and leaves it out when told to", async () => {
    const onOpenChange = vi.fn();
    render(
      <>
        <Collapsible title="Retries" onOpenChange={onOpenChange}>
          Three tries
        </Collapsible>
        <Collapsible title="Rights" keepMounted={false}>
          A long table
        </Collapsible>
      </>,
    );
    expect(panel("Three tries")).toHaveAttribute("hidden", "until-found");
    expect(screen.queryByText("A long table")).not.toBeInTheDocument();
    act(() => void panel("Three tries")?.dispatchEvent(new Event("beforematch", { bubbles: true })));
    await waitFor(() => expect(head("Retries")).toHaveAttribute("aria-expanded", "true"));
    expect(onOpenChange).toHaveBeenCalledExactlyOnceWith(true);
    await userEvent.click(head("Rights"));
    expect(screen.getByText("A long table")).toBeInTheDocument();
  });

  it("opens for a field the browser refuses to send", () => {
    render(
      <Collapsible title="More options" flush>
        <Input label="Budget" required />
      </Collapsible>,
    );
    fireEvent.invalid(screen.getByLabelText(/Budget/));
    expect(head("More options")).toHaveAttribute("aria-expanded", "true");
  });

  it("opens for a field that turns wrong, and says so at its head once it is closed again", async () => {
    function Form() {
      const [error, setError] = useState<string>();
      return (
        <>
          <button type="button" onClick={() => setError("Write an amount")}>
            Send
          </button>
          <button type="button" onClick={() => setError(undefined)}>
            Correct
          </button>
          <Collapsible title="More options" hint="1 setting" flush>
            <Input label="Budget" error={error} />
          </Collapsible>
        </>
      );
    }
    render(<Form />);
    await userEvent.click(head("Send"));
    await waitFor(() => expect(head("More options 1 setting")).toHaveAttribute("aria-expanded", "true"));
    await userEvent.click(head("More options 1 setting"));
    expect(head("More options Check the fields inside")).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByText("Check the fields inside")).toHaveClass("text-danger-text");
    expect(screen.getByText("Check the fields inside"), "never cut off").not.toHaveClass("truncate");
    await userEvent.click(head("Correct"));
    await waitFor(() => expect(head("More options 1 setting")).toHaveAttribute("aria-expanded", "false"));
  });

  it("tells its owner only of a change: a fault in an open part is none", async () => {
    const onOpenChange = vi.fn();
    render(
      <Collapsible title="More options" defaultOpen onOpenChange={onOpenChange}>
        <Input label="Budget" error="Write an amount" required />
      </Collapsible>,
    );
    fireEvent.invalid(screen.getByLabelText(/Budget/));
    await act(async () => undefined);
    expect(onOpenChange).not.toHaveBeenCalled();
    expect(head("More options")).toHaveAttribute("aria-expanded", "true");
  });

  it("gives code in a layer opened from it its own surface again", async () => {
    render(
      <Collapsible title="More options" defaultOpen>
        <Popover defaultOpen>
          <Popover.Trigger>
            <button type="button">Example</button>
          </Popover.Trigger>
          <Popover.Content title="Example">
            <CodeBlock code="a" lang="text" />
          </Popover.Content>
        </Popover>
      </Collapsible>,
    );
    expect((await screen.findByRole("dialog")).querySelectorAll(".rounded-group")).toHaveLength(1);
  });

  it("takes the focus to its head when it closes around it", async () => {
    const part = (open: boolean) => (
      <Collapsible title="More options" open={open}>
        <Input label="Budget" />
      </Collapsible>
    );
    const { rerender } = render(part(true));
    await userEvent.click(screen.getByLabelText("Budget"));
    rerender(part(false));
    expect(head("More options")).toHaveFocus();
  });

  it("stays as its owner says when it is controlled", async () => {
    const onOpenChange = vi.fn();
    render(
      <Collapsible title="More options" open={false} onOpenChange={onOpenChange}>
        Fields
      </Collapsible>,
    );
    await userEvent.click(head("More options"));
    expect(onOpenChange).toHaveBeenCalledExactlyOnceWith(true);
    expect(head("More options")).toHaveAttribute("aria-expanded", "false");
  });

  it("holds code without a second surface, unless one is asked for", () => {
    const { container } = render(
      <Collapsible title="What's sent" defaultOpen>
        <CodeBlock code="a" lang="text" />
        <JsonView value={{ a: 1 }} />
        <DiffView before="a" after="b" />
      </Collapsible>,
    );
    expect(container.querySelectorAll(".collapse-body .rounded-group")).toHaveLength(0);
    const { container: asked } = render(
      <Collapsible title="Asked for" defaultOpen>
        <CodeBlock code="a" lang="text" surface="well" />
      </Collapsible>,
    );
    expect(asked.querySelectorAll(".collapse-body .rounded-group")).toHaveLength(1);
  });
});
