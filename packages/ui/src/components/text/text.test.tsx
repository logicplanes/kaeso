import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Text } from "./text.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { TooltipProvider } from "../tooltip/tooltip-provider.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { SwapText } from "../swap-text/swap-text.js";

// Without an observer, cut-off text measures itself once as it mounts; truncated.test.tsx covers the observer.
function overflowing() {
  vi.stubGlobal("ResizeObserver", undefined);
  vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(400);
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(120);
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("Text truncate", () => {
  it("becomes a focus stop with the house focus ring only when its full text has a tooltip", () => {
    overflowing();
    render(<Text truncate>Northwind Labs Research and Development</Text>);
    const text = screen.getByText("Northwind Labs Research and Development");
    expect(text).toHaveAttribute("tabindex", "0");
    expect(text).toHaveClass("focus-ring", "rounded-code");
  });
  it("shows all of a line made of several parts, by keyboard too", async () => {
    overflowing();
    const user = userEvent.setup();
    render(
      <TooltipProvider>
        <Text truncate>
          <b>Northwind</b> Labs, {2} projects
        </Text>
      </TooltipProvider>,
    );
    await act(() => lazyModulesSettled());
    await user.tab();
    expect(screen.getByText("Northwind").parentElement).toHaveFocus();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Northwind Labs, 2 projects");
  });
  it("adds no stop of its own inside a button or a link, nor around one", () => {
    overflowing();
    render(
      <>
        <button type="button">
          <Text truncate>Checkout assistant, production</Text>
        </button>
        <Text truncate data-testid="around">
          Set by <a href="#ada">Ada Okafor</a>
        </Text>
      </>,
    );
    expect(screen.getByText("Checkout assistant, production")).not.toHaveAttribute("tabindex");
    expect(screen.getByTestId("around")).not.toHaveAttribute("tabindex");
  });
  it("leaves the explaining to a tooltip that already stands around it", async () => {
    overflowing();
    const user = userEvent.setup();
    render(
      <TooltipProvider>
        <Tooltip content="Alpha, Beta and Gamma">
          <Text truncate>Alpha and 2 more</Text>
        </Tooltip>
      </TooltipProvider>,
    );
    await act(() => lazyModulesSettled());
    await user.hover(screen.getByText("Alpha and 2 more"));
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Alpha, Beta and Gamma");
    expect(screen.getByText("Alpha and 2 more")).not.toHaveAttribute("tabindex");
  });
  it("stays out of the tab order when it fits", () => {
    render(<Text truncate>Keys</Text>);
    expect(screen.getByText("Keys")).not.toHaveAttribute("tabindex");
  });
});

describe("SwapText", () => {
  it("keeps every reserved label on one line, so a longer translation never doubles the row's height", () => {
    render(<SwapText reserve={["Wird gestreamt", "Fertig"]}>Fertig</SwapText>);
    expect(screen.getAllByText("Fertig")[0]!.parentElement).toHaveClass("inline-grid", "whitespace-nowrap");
  });
});

describe("Text as a title", () => {
  it("balances its lines, but never where it is kept to one", () => {
    render(
      <>
        <Text as="h2" variant="title-sm">
          Send the first request
        </Text>
        <Text as="h2" variant="title-sm" truncate>
          Request logs
        </Text>
        <Text>Provider key saved</Text>
      </>,
    );
    expect(screen.getByRole("heading", { name: "Send the first request" })).toHaveClass("text-balance");
    expect(screen.getByRole("heading", { name: "Request logs" })).toHaveClass("truncate");
    expect(screen.getByRole("heading", { name: "Request logs" })).not.toHaveClass("text-balance");
    expect(screen.getByText("Provider key saved")).not.toHaveClass("text-balance");
  });
});

describe("Text lines", () => {
  it("shows in a tooltip what its two lines cut off", () => {
    overflowing();
    render(<Text lines={2}>2,060 per day on average</Text>);
    expect(screen.getByText("2,060 per day on average")).toHaveAttribute("tabindex", "0");
  });

  it("keeps two lines' room for a small note below 1024px and one line from there, so a late note moves nothing", () => {
    render(
      <Text variant="small" lines={2}>
        2,060 per day on average; highest 4,223, 12 Nov
      </Text>,
    );
    const note = screen.getByText(/highest 4,223/);
    expect(note).toHaveClass("line-clamp-2", "min-h-36", "lg:line-clamp-1", "lg:min-h-0");
    expect(note).not.toHaveClass("truncate");
  });
});
