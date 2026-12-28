import { Select, type SingleSelectProps } from "@logicplanes/kaeso-ui";
import { useSaved } from "./use-saved";

/**
 * A select that saves what one chooses. It shows the choice at once and keeps the focus while it is saved, and goes back when the
 * change is refused. `save` returns what `mutateAsync` does, or `undefined` when it asks first. It `waits` while another change is
 * saved whose answer this one would cross.
 */
export function SavedSelect({
  value,
  save,
  waits,
  ...props
}: Omit<SingleSelectProps, "value" | "defaultValue" | "onValueChange" | "multiple" | "loading"> & {
  value: string;
  save: (value: string) => Promise<unknown> | undefined;
  waits?: boolean;
}) {
  const { asked, choose } = useSaved(value, save);
  return (
    <Select
      {...props}
      value={asked ? asked.value : value}
      loading={asked && !asked.saved ? true : waits ? "quiet" : false}
      onValueChange={(next) => next !== value && choose(next)}
    />
  );
}
