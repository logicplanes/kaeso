import { cn } from "@logicplanes/taso/utils";

// Every row answers the pointer, which keeps the eye on its line; only one that opens answers a press.
export function rowTone(raised: boolean, on: boolean, opens: boolean) {
  if (on)
    return cn(
      "controls-on-fill",
      raised ? "bg-raised-pressed hover:raised-selected-hover" : "bg-fill-2 hover:bg-fill-3",
      opens && (raised ? "active:raised-selected-hover" : "active:bg-fill-3"),
    );
  return cn(
    "hover:controls-on-fill",
    raised ? "hover:bg-raised-hover" : "hover:bg-fill-1",
    opens && (raised ? "active:bg-raised-pressed" : "active:bg-fill-2"),
  );
}
