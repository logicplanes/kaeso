/** Where a use stands, whatever its alerts: they say when someone is told, not when it runs out. */
export function meterState(value: number): "reached" | "near" | "under" {
  return value >= 1 ? "reached" : value >= 0.8 ? "near" : "under";
}

export function meterColor(value: number, hard = true): string {
  const state = meterState(value);
  return state === "under" ? "bg-viz-1" : state === "reached" && hard ? "bg-danger" : "bg-viz-2";
}
