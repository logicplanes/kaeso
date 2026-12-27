import { Combobox, type SingleComboboxProps } from "@logicplanes/kaeso-ui";
import { useSaved } from "./use-saved";

/** `SavedSelect` for a list one has to search. */
export function SavedCombobox({
  value,
  save,
  waits,
  ...props
}: Omit<SingleComboboxProps, "value" | "defaultValue" | "onValueChange" | "multiple" | "busy"> & {
  value: string;
  save: (value: string) => Promise<unknown> | undefined;
  waits?: boolean;
}) {
  const { asked, choose } = useSaved(value, save);
  return (
    <Combobox
      {...props}
      value={asked ? asked.value : value}
      busy={asked && !asked.saved ? true : waits ? "quiet" : false}
      onValueChange={(next: string | null) => next && next !== value && choose(next)}
    />
  );
}
