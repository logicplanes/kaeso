/** Writes a moment as the clocks of a zone show it, such as 14:20. */
export function timeIn(zone: string): (at: number) => string {
  const format = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", hourCycle: "h23", timeZone: zone });
  return (at) => format.format(at);
}

/** The day a moment is in a zone, such as 2026-12-30. */
export function dayIn(zone: string): (at: number) => string {
  const format = new Intl.DateTimeFormat("en-CA", { year: "numeric", month: "2-digit", day: "2-digit", timeZone: zone });
  return (at) => format.format(at);
}
