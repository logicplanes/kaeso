import { render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { ThemeProvider, TooltipProvider } from "@logicplanes/kaeso-ui";
import { toast } from "./toast";
import { AppToaster } from "./toaster";

const server = vi.hoisted(() => ({ gone: true }));
vi.mock("@logicplanes/kaeso-ui/toast", async (original) => {
  if (server.gone) throw new TypeError("Failed to fetch dynamically imported module");
  return original();
});

it("shows the next notice, though the code of the notices was lost when the page came", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  render(
    <ThemeProvider>
      <TooltipProvider>
        <p>The page</p>
        <AppToaster />
      </TooltipProvider>
    </ThemeProvider>,
  );
  window.dispatchEvent(new Event("pointermove"));
  await waitFor(() => expect(console.error).toHaveBeenCalled());
  expect(screen.getByText("The page")).toBeInTheDocument();
  server.gone = false;
  toast.success("Key created");
  expect(await screen.findByText("Key created")).toBeInTheDocument();
});

it("doesn't keep a notice waiting for the page to be still", async () => {
  server.gone = false;
  render(
    <ThemeProvider>
      <TooltipProvider>
        <AppToaster />
      </TooltipProvider>
    </ThemeProvider>,
  );
  toast.success("Saved while the page still loads");
  expect(await screen.findByText("Saved while the page still loads")).toBeInTheDocument();
});
