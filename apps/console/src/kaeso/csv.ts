// A spreadsheet runs a cell that starts like a formula, so a name such as `=SUM(…)` is kept as text.
const cell = (v: string | number | null | undefined): string => {
  if (v === null || v === undefined) return "";
  if (typeof v === "number") return String(v);
  const text = /^[=+\-@\t\r]/.test(v) ? `'${v}` : v;
  return /[",\n\r]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
};

export const csvText = (rows: readonly (readonly (string | number | null | undefined)[])[]): string =>
  `${rows.map((r) => r.map(cell).join(",")).join("\r\n")}\r\n`;

/** Saves the CSV through the browser; nothing is sent anywhere. */
export function saveCsv(name: string, text: string): void {
  const href = URL.createObjectURL(new Blob([text], { type: "text/csv;charset=utf-8" }));
  const a = document.createElement("a");
  a.href = href;
  a.download = name;
  a.click();
  URL.revokeObjectURL(href);
}
