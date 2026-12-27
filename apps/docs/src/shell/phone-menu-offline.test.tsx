import { expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppFrame, Sidebar, ThemeProvider, TooltipProvider } from "@logicplanes/kaeso-ui";
import { DocsSidebar } from "./docs-sidebar";

vi.mock("./menus", () => ({ default: () => null }));
vi.mock("./phone-menu", () => {
  throw new Error("offline");
});

it("shows the list of pages where the phone's menu can't be loaded", async () => {
  vi.stubGlobal("matchMedia", (media: string) => ({ matches: false, media, addEventListener: () => undefined, removeEventListener: () => undefined }));
  const place = { page: "/", arrivals: 0, held: ["/"], turns: {}, resumed: false, press: () => undefined, toggle: () => undefined };
  render(
    <ThemeProvider>
      <TooltipProvider>
        <Sidebar.Provider>
          <AppFrame
            phoneScreen
            sidebar={<DocsSidebar nav={[{ id: "start", items: [{ path: "/", label: "Introduction", depth: 0 }] }]} stars={null} place={place} phone />}
          >
            <h1>Introduction</h1>
          </AppFrame>
        </Sidebar.Provider>
      </TooltipProvider>
    </ThemeProvider>,
  );
  await userEvent.click(screen.getByRole("button", { name: "Open navigation" }));
  expect(await screen.findByRole("link", { name: "Introduction", current: "page" })).toBeInTheDocument();
  expect(screen.queryByRole("searchbox")).toBeNull();
});
