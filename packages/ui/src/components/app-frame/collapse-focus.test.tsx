import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { AppSidebar } from "../app-sidebar/app-sidebar.js";
import { PageHeader } from "../page-header/page-header.js";
import { TooltipProvider } from "../tooltip/tooltip-provider.js";
import { AppFrame } from "./app-frame.js";

const later = () => act(() => new Promise((r) => setTimeout(r, 700)));

it("opens no tooltip for a focus that moved by itself as the sidebar hides and shows, and one for a person who goes there", async () => {
  render(
    <TooltipProvider>
      <AppSidebar.Provider>
        <AppFrame
          sidebar={
            <AppSidebar
              area="home"
              rail={<AppSidebar.Rail />}
              panel={() => <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>Northwind Labs</AppSidebar.Title>}
            />
          }
        >
          <PageHeader start={<AppFrame.MenuButton />} title="Security" />
          <button type="button">Next</button>
        </AppFrame>
      </AppSidebar.Provider>
    </TooltipProvider>,
  );
  await act(() => lazyModulesSettled());
  const expand = within(document.querySelector<HTMLElement>("[data-page-bar]")!).getByRole("button");
  act(() => screen.getByRole("button", { name: "Collapse sidebar" }).focus());
  fireEvent.keyDown(document.activeElement!, { key: "[" });
  await waitFor(() => expect(expand).toHaveFocus());
  expect(expand).toHaveAccessibleName("Expand sidebar");
  await later();
  expect(screen.queryByRole("tooltip")).toBeNull();
  await userEvent.tab();
  await userEvent.tab({ shift: true });
  expect(expand).toHaveFocus();
  expect(await screen.findByRole("tooltip")).toHaveTextContent("Expand sidebar");
  fireEvent.keyDown(expand, { key: "[" });
  await waitFor(() => expect(screen.getByRole("button", { name: "Collapse sidebar" })).toHaveFocus());
  await later();
  expect(screen.queryByRole("tooltip")).toBeNull();
});
