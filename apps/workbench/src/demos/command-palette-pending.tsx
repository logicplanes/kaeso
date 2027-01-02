import { CommandPalettePending } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "CommandPalettePending",
  description: "Holds the place of the command palette while its code loads, and shows what is typed meanwhile.",
  group: "Layers",
  entry: "command-palette-pending",
  import: "CommandPalettePending",
  a11y: ["Nobody can reach it with the keyboard: what is typed goes to the palette once it is there."],
  instead: [{ when: "The palette itself", use: "command-palette" }],
};
export const examples = [];
export function States() {
  return (
    <StateSection title="Nothing typed yet, and something typed">
      <div className="flex flex-col gap-24">
        {["", "log"].map((query) => (
          <div key={query} className="relative h-560 overflow-hidden contain-layout">
            <CommandPalettePending query={query} />
          </div>
        ))}
      </div>
    </StateSection>
  );
}
