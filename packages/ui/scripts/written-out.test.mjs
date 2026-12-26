import { expect, test } from "vitest";
import { withoutUnread, writtenOut } from "./written-out.mjs";

const LAYER = "@layer properties{@supports (x:y){*,:before{--tw-shadow:0 0 #0000;--tw-ring-shadow:0 0 #0000;--tw-ordinal:initial;--tw-leading:initial}}}";
const PROPERTY = '@property --tw-content{syntax:"*";inherits:false;initial-value:""}';

test("a measure is its number, also when it is taken away, and its declaration stays for whoever reads it", () => {
  const sheet =
    ":root{--spacing-0:0px;--spacing-12:12px}.a{padding:var(--spacing-12)}.b{margin:calc(var(--spacing-12) * -1)}.c{margin:calc(-1 * var(--spacing-0))}";
  expect(writtenOut(sheet)).toBe(":root{--spacing-0:0px;--spacing-12:12px}.a{padding:12px}.b{margin:-12px}.c{margin:0px}");
});

test("a shadow is written alone where no utility sets a ring", () => {
  const rule = (shadow) => `.s{--tw-shadow:${shadow};box-shadow:var(--tw-ring-shadow), var(--tw-shadow)}`;
  expect(writtenOut(LAYER + rule("var(--k-shadow-xs)"))).toContain(".s{box-shadow:var(--k-shadow-xs)}");
  const ringed = `${LAYER}${rule("var(--k-shadow-xs)")}.r{--tw-ring-shadow:0 0 0 1px red}`;
  expect(writtenOut(ringed)).toContain("box-shadow:var(--tw-ring-shadow), var(--tw-shadow)");
});

test("a part that starts as nothing is left out, and one that a utility sets is still read", () => {
  const sheet = `${LAYER}.n{font-variant-numeric:var(--tw-ordinal, ) tabular-nums}.l{--tw-leading:20px}.t{line-height:var(--tw-leading,16px)}`;
  const out = writtenOut(sheet);
  expect(out).toMatch(/\.n\{font-variant-numeric: ?tabular-nums\}/);
  expect(out).toContain("line-height:var(--tw-leading,16px)");
});

test("what nothing reads any more isn't registered either", () => {
  const out = withoutUnread(`${LAYER}${PROPERTY}.l{--tw-leading:20px;line-height:var(--tw-leading,16px)}`);
  expect(out).not.toContain("--tw-content");
  expect(out).not.toContain("--tw-shadow");
  expect(out).toContain("--tw-leading:initial");
});
