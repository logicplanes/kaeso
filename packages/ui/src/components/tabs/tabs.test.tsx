import { useState } from "react";
import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Tabs } from "@logicplanes/taso/tabs";
import { PageHeader } from "../page-header/page-header.js";

const pills = (
  <Tabs variant="pill" defaultValue="all">
    <Tabs.List aria-label="Keys">
      <Tabs.Tab value="all">All</Tabs.Tab>
      <Tabs.Tab value="active">Active</Tabs.Tab>
    </Tabs.List>
  </Tabs>
);

describe("Tabs", () => {
  it("can be reached and moved through by keyboard in a page's header", async () => {
    render(<PageHeader title="Keys" tabs={pills} />);
    await userEvent.tab();
    expect(screen.getByRole("tab", { name: "All" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("tab", { name: "Active" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("tab", { name: "Active" })).toHaveAttribute("aria-selected", "true");
  });
  it("keeps the focus and the row's place on a page that is drawn anew with every tab", async () => {
    function Page({ view, go }: { view: string; go: (view: string) => void }) {
      return (
        <PageHeader
          title="Analytics"
          tabs={
            <Tabs variant="pill" value={view} onValueChange={go}>
              <Tabs.List aria-label="Views drawn anew">
                <Tabs.Tab value="overview">Overview</Tabs.Tab>
                <Tabs.Tab value="models">Models</Tabs.Tab>
              </Tabs.List>
            </Tabs>
          }
        />
      );
    }
    function App() {
      const [view, setView] = useState("overview");
      return <Page key={view} view={view} go={setView} />;
    }
    render(<App />);
    await userEvent.tab();
    screen.getByRole("tablist").scrollLeft = 90;
    await userEvent.keyboard("{ArrowRight}");
    await userEvent.keyboard("{Enter}");
    const models = screen.getByRole("tab", { name: "Models" });
    expect(models).toHaveAttribute("aria-selected", "true");
    expect(models).toHaveFocus();
    expect(screen.getByRole("tablist").scrollLeft).toBe(90);
    await userEvent.keyboard("{ArrowLeft}");
    expect(screen.getByRole("tab", { name: "Overview" })).toHaveFocus();
  });
});
