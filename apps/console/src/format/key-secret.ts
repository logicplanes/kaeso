/** Typed text on its way into an address, where it ends in logs: of a whole Kaeso key in it, only the start that a key shows. */
export function withoutKey(text: string): string {
  const start = /sk-kso-(?:org-)?[A-Za-z0-9]{6}(?=[A-Za-z0-9])/i.exec(text);
  return start ? start[0] : text;
}
