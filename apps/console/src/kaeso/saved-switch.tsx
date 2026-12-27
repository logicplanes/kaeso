import { Switch, type SwitchProps } from "@logicplanes/kaeso-ui";
import { useSaved } from "./use-saved";

/**
 * A switch that saves when it is pressed. Its thumb goes along at once, its track says on or off only once the server has
 * answered, and it goes back when the change is refused. `save` returns what `mutateAsync` does, or `undefined` when it asks first.
 */
export function SavedSwitch({
  checked,
  save,
  ...props
}: Omit<SwitchProps, "checked" | "defaultChecked" | "onCheckedChange" | "loading" | "saving"> & {
  checked: boolean;
  save: (on: boolean) => Promise<unknown> | undefined;
}) {
  const { asked, choose } = useSaved(checked, save);
  return <Switch {...props} checked={asked?.saved ? asked.value : checked} saving={asked && !asked.saved ? asked.value : undefined} onCheckedChange={choose} />;
}
