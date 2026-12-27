import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppFrame, Sidebar, ThemeProvider, TooltipProvider } from "@logicplanes/kaeso-ui";
import { TextProvider } from "~/i18n/text";
import type { NavGroup } from "~/markdown/ast";
import { DocsSidebar } from "./docs-sidebar";
import type { ListPlace, useListPlace } from "./list-place";
import PhoneMenu from "./phone-menu";

// The languages lead to the same page in another one, which takes the router.
vi.mock("./menus", () => ({ default: ({ opening }: { opening: boolean }) => <p>{opening ? "open at once" : "closed"}</p> }));

afterEach(() => {
  sessionStorage.clear();
  vi.unstubAllGlobals();
});

const nav: NavGroup[] = [
  { id: "start", items: [{ path: "/de", label: "Einführung", depth: 0 }] },
  {
    id: "reference",
    label: "Referenz",
    items: [
      { path: "/de/reference/platform", label: "Plattform-API", depth: 0 },
      { path: "/de/reference/platform/keys", label: "Schlüssel", depth: 1 },
      { path: "/de/reference/models", label: "Modelle", depth: 0 },
    ],
  },
];
const at = (page: string) => ({ page, arrivals: 0, held: [page], turns: {}, resumed: false }) satisfies ListPlace as ReturnType<typeof useListPlace>;
const menu = (page: string) =>
  render(
    <TextProvider locale="de">
      <ThemeProvider>
        <PhoneMenu nav={nav} stars={107} place={at(page)} />
      </ThemeProvider>
    </TextProvider>,
  );
const links = () => screen.getAllByRole("link").map((a) => a.getAttribute("href"));

describe("the phone's menu", () => {
  // First of all: from then on the languages are there.
  it("opens the languages once they are there when they were asked for before", async () => {
    menu("/reference/models");
    fireEvent.click(screen.getByRole("button", { name: "Sprache: Deutsch" }));
    expect(await screen.findByText("open at once")).toBeInTheDocument();
  });

  it("shows the group of the current page and the pages under it, and leads out of the site in the page's language", () => {
    menu("/reference/platform/keys");
    expect(screen.getByRole("link", { name: "Schlüssel" })).toHaveAttribute("aria-current", "page");
    expect(links()).toContain("https://kaeso.app/de/changelog");
    expect(screen.getByRole("link", { name: /Stern auf GitHub/ })).toHaveTextContent("107");
  });

  it("leaves sub-pages under their page until it is opened, but finds them", async () => {
    menu("/reference/models");
    expect(links()).not.toContain("/de/reference/platform/keys");
    await userEvent.type(screen.getByRole("searchbox", { name: "Seite finden" }), "schlussel");
    expect(links()).toContain("/de/reference/platform/keys");
  });

  it.each([
    ["the menu on a phone", true],
    ["the list in a small window", false],
  ])("is what the page's button opens: %s", async (_what, phone) => {
    vi.stubGlobal("matchMedia", (media: string) => ({ matches: false, media, addEventListener: () => undefined, removeEventListener: () => undefined }));
    render(
      <TextProvider locale="de">
        <ThemeProvider>
          <TooltipProvider>
            <Sidebar.Provider>
              <AppFrame phoneScreen={phone} sidebar={<DocsSidebar nav={nav} stars={null} place={at("/reference/models")} phone={phone} />}>
                <h1>Modelle</h1>
              </AppFrame>
            </Sidebar.Provider>
          </TooltipProvider>
        </ThemeProvider>
      </TextProvider>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Open navigation" }));
    expect(await screen.findByRole("link", { name: "Modelle" })).toHaveAttribute("aria-current", "page");
    expect(screen.queryAllByRole("searchbox")).toHaveLength(phone ? 1 : 0);
  });
});
