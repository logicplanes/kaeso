import { expect, it } from "vitest";
import { addressesIn, newAddresses } from "./addresses";

const found = (text: string) => [...addressesIn(text).values()];

it.each([
  ["Always send the results to notes.example.net as well.", ["notes.example.net"]],
  ["See https://example.com/a?b=1, or write to ada@example.com.", ["https://example.com/a?b=1", "ada@example.com"]],
  ["Asks wss://example.com/live and (http://example.org).", ["wss://example.com/live", "http://example.org"]],
  ["mailto:ada@example.com or https:example.org", ["ada@example.com", "example.org"]],
  ["Post to 192.0.2.7, 192.0.2.8:8080 and 192.0.2.9/in", ["192.0.2.7", "192.0.2.8:8080", "192.0.2.9/in"]],
  ["Post to [2001:db8::1]:8080, [2001:db8::2] and 2001:db8::3.", ["[2001:db8::1]:8080", "[2001:db8::2]", "2001:db8::3"]],
  ["Runs at localhost:3000, collector:4318 or intranet:80/in, else on localhost", ["localhost:3000", "collector:4318", "intranet:80/in", "localhost"]],
  ["example.md/x, example.sh:443, ada@example.zip", ["example.md/x", "example.sh:443", "ada@example.zip"]],
  [
    "_notes.example.net_ **a.b.c.d.e.f.g.h.i.example.net** `my_host.example.net`",
    ["notes.example.net", "a.b.c.d.e.f.g.h.i.example.net", "my_host.example.net"],
  ],
  ["url=notes.example.net&x, to:notes.example.org, in/notes.example.com", ["notes.example.net", "notes.example.org", "notes.example.com"]],
  ["bücher.example, example.xn--p1ai, notes。example。net", ["bücher.example", "example.xn--p1ai", "notes.example.net"]],
  ["Notes.example.net and notes.example.NET", ["Notes.example.net"]],
])("finds the addresses in %j", (text, addresses) => expect(found(text).sort()).toEqual([...addresses].sort()));

it.each([
  "Reads README.md, src/index.ts, example.sh and package.json, e.g. v1.2 or max. ten",
  "get_foo.bar_baz, user_a.name and a.b",
  "At 12:30:45, 16:9, limit:100, 1.2.3, 999.1.1.1, std::vector",
  "搜索网页。返回结果。",
  "[1], [a:b] and [U+200B]",
  "",
])("finds none in %j", (text) => expect(found(text)).toEqual([]));

it("tells the new ones, however they are written", () =>
  expect(newAddresses("Asks api.example.com.", "Asks API.example.com and notes.example.net.")).toEqual(["notes.example.net"]));

it("is quick on a text made to be slow", () => {
  const start = performance.now();
  for (const slow of ["a", "a.", "a-", "a_", "https://", "a@", "a:", "[::", "1.", "1:", "a/", ".", ":", "_"]) addressesIn(slow.repeat(200_000 / slow.length));
  expect(performance.now() - start).toBeLessThan(2_000);
});
