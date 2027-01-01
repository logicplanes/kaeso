import { expect, it } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SettingsGroup, SettingsRow } from "../settings/settings.js";
import { Select } from "@logicplanes/taso/select";

const options = [
  { value: "now", label: "Now" },
  { value: "daily", label: "Daily" },
  { value: "off", label: "Off" },
];
const list = () => screen.queryByRole("listbox");

it("opens towards the page's middle at the end of a row, and under its start elsewhere", async () => {
  const side = async (name: string) => {
    await userEvent.click(screen.getByRole("combobox", { name }));
    const align = (await screen.findByRole("listbox")).closest("[data-align]")?.getAttribute("data-align");
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(list()).toBeNull());
    return align;
  };
  render(
    <>
      <SettingsGroup>
        <SettingsRow title="Currency" control={<Select size="sm" aria-label="In a row" options={options} />} />
      </SettingsGroup>
      <Select aria-label="Elsewhere" options={options} />
    </>,
  );
  expect(await side("In a row")).toBe("end");
  expect(await side("Elsewhere")).toBe("start");
});
