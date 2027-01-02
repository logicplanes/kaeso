import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SettingsGroup, SettingsRow } from "../settings/settings.js";
import { Combobox, type ComboboxOption } from "@logicplanes/taso/combobox";

const face = (name: string) => <img alt="" data-testid={`face of ${name}`} />;
const PEOPLE: ComboboxOption[] = [
  { value: "u1", label: "Ada Okafor", description: "ada@example.com", leading: face("Ada") },
  { value: "u2", label: "Lin Park", description: "lin@example.com", leading: face("Lin") },
  { value: "u3", label: "Tomás Ruiz", description: "tomas@example.com", leading: face("Tomás") },
];
const input = () => screen.getByRole<HTMLInputElement>("combobox", { name: "Member" });
describe("where its list lies", () => {
  it("ends on the row's edge at the end of a settings row, and starts under the field elsewhere", async () => {
    const field = <Combobox aria-label="Member" options={PEOPLE} />;
    const side = async () => {
      await userEvent.click(input());
      return (await screen.findByRole("listbox")).closest("[data-align]")!.getAttribute("data-align");
    };
    const { unmount } = render(
      <SettingsGroup>
        <SettingsRow title="Owner" control={field} />
      </SettingsGroup>,
    );
    expect(await side()).toBe("end");
    unmount();
    render(field);
    expect(await side()).toBe("start");
  });
});
