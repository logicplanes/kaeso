import assert from "node:assert/strict";
import { test } from "node:test";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { guideSections, sectionsOf } from "./guide-sections.mjs";

const guide = `---
title: A guide
---

import links from "~/guides/code/links.tsx?raw";

Before every heading.

## Größe & **Form**

Pass a [\`Link\`](https://example.com) once.

<CodeView code={links} />

## Größe & Form

\`\`\`css
## no heading
@import "a.css";
\`\`\`
`;

test("a heading holds the text and the code under it, and is addressed as the page addresses it", () => {
  const read = (path) => `<LinkProvider from="${path}">`;
  assert.deepEqual(sectionsOf(guide, "de", read), [
    { id: "de-größe-form", title: "Größe & Form", text: 'Pass a Link once. <LinkProvider from="guides/code/links.tsx">' },
    { id: "de-größe-form-1", title: "Größe & Form", text: '## no heading @import "a.css";' },
  ]);
  assert.equal(sectionsOf(guide, "en", read)[0].id, "größe-form");
});

test("the guides are found by what stands in their code", () => {
  const sections = guideSections(join(dirname(fileURLToPath(import.meta.url)), ".."), "en");
  const holding = (words) => sections.filter((s) => s.text.includes(words)).map((s) => `${s.path}#${s.id}`);
  assert.ok(holding("LinkProvider").includes("/installation#links"));
  assert.ok(holding("@logicplanes/kaeso-ui/tailwind.css").includes("/installation#styles"));
});
