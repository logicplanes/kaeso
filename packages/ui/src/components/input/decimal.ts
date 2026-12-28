function split(v: string): { neg: boolean; int: string; frac: string } {
  const m = /^(-)?(\d*)(?:\.(\d*))?$/.exec(v.trim());
  if (!m) return { neg: false, int: "0", frac: "" };
  return { neg: m[1] === "-", int: (m[2] || "0").replace(/^0+(?=\d)/, ""), frac: m[3] ?? "" };
}

export function isDecimal(v: string): boolean {
  return /^-?\d*(?:\.\d*)?$/.test(v.trim());
}

export function addDecimal(a: string, b: string): string {
  const x = split(a || "0");
  const y = split(b || "0");
  const scale = Math.max(x.frac.length, y.frac.length);
  const toBig = (p: { neg: boolean; int: string; frac: string }) => BigInt((p.neg ? "-" : "") + p.int + p.frac.padEnd(scale, "0"));
  const sum = toBig(x) + toBig(y);
  const neg = sum < 0n;
  const digits = (neg ? -sum : sum).toString().padStart(scale + 1, "0");
  const int = digits.slice(0, digits.length - scale) || "0";
  const frac = scale ? digits.slice(-scale) : "";
  return `${neg ? "-" : ""}${int}${frac ? `.${frac}` : ""}`;
}

export function compareDecimal(a: string, b: string): number {
  const d = addDecimal(a, b.startsWith("-") ? b.slice(1) : `-${b}`);
  if (d.startsWith("-") && /[1-9]/.test(d)) return -1;
  return /[1-9]/.test(d) ? 1 : 0;
}

export interface DecimalSeparators {
  group: string;
  decimal: string;
}

const ENGLISH: DecimalSeparators = { group: ",", decimal: "." };

export function decimalSeparators(locale: string): DecimalSeparators {
  if (locale === "en") return ENGLISH;
  const parts = new Intl.NumberFormat(locale).formatToParts(1234.5);
  return { group: parts.find((p) => p.type === "group")?.value ?? ",", decimal: parts.find((p) => p.type === "decimal")?.value ?? "." };
}

export function groupDecimal(v: string, seps: DecimalSeparators = ENGLISH): string {
  const p = split(v);
  if (!isDecimal(v) || v.trim() === "") return v;
  return `${p.neg ? "-" : ""}${p.int.replace(/\B(?=(\d{3})+(?!\d))/g, seps.group)}${v.includes(".") ? `${seps.decimal}${p.frac}` : ""}`;
}

export function localizeDecimal(v: string, seps: DecimalSeparators = ENGLISH): string {
  return seps.decimal === "." ? v : v.replace(".", seps.decimal);
}

/**
 * What someone typed or pasted, as a decimal string, or null when it is no number. A phone's keypad offers the decimal sign
 * of its own region, whatever language the page is in, so both signs count as one wherever they can't part thousands. A mark
 * that stands alone before three digits can be either: `alone` says what it is where the field knows, else the language does.
 */
export function readDecimal(text: string, seps: DecimalSeparators = ENGLISH, alone?: "decimal" | "group" | undefined): string | null {
  const v = text
    .normalize("NFKC")
    .replace(/[\s'’\p{Sc}]/gu, "")
    .replace("。", ".")
    .replace("−", "-");
  const marks: string[] = v.match(/[.,]/g) ?? [];
  const last = marks.at(-1);
  if (!last) return isDecimal(v) ? v : null;
  const other = last === "." ? "," : ".";
  const cut = v.lastIndexOf(last);
  if (marks.includes(other)) {
    const whole = v.slice(0, cut);
    return marks.indexOf(last) === marks.length - 1 && inThousands(whole, other) ? plain(whole, v.slice(cut + 1)) : null;
  }
  if (marks.length > 1) return inThousands(v, last) || (last === seps.group && THOUSANDS_SO_FAR.test(v)) ? plain(v) : null;
  const parts = alone ? alone === "group" : last === seps.group;
  return parts && /^-?[1-9]\d{0,2}.\d{3}$/.test(v) ? plain(v) : plain(v.slice(0, cut), v.slice(cut + 1));
}

const THOUSANDS_SO_FAR = /^-?\d{1,3}(?:[.,]\d{3})+[.,]?\d*$/;
const inThousands = (v: string, mark: string) => (mark === "." ? /^-?\d{1,3}(?:\.\d{3})+$/ : /^-?\d{1,3}(?:,\d{3})+$/).test(v);

function plain(whole: string, frac?: string): string | null {
  const v = whole.replace(/[.,]/g, "") + (frac === undefined ? "" : `.${frac}`);
  return isDecimal(v) ? v : null;
}

/** What is left when someone goes: "1." is 1, ".5" is 0.5, and a sign alone is nothing. */
export function tidyDecimal(v: string): string {
  if (!/\d/.test(v)) return "";
  const p = split(v);
  return `${p.neg ? "-" : ""}${p.int}${p.frac ? `.${p.frac}` : ""}`;
}
