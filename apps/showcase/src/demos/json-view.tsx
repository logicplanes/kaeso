import { useState } from "react";
import { Collapsible, JsonView, Input, Text } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

const schema = {
  type: "object",
  properties: { order_id: { type: "string", description: "The number on the receipt" }, include: { type: "array", items: { enum: ["address", "items"] } } },
  required: ["order_id"],
};
const body = {
  model: "claude-sonnet-5-5",
  max_tokens: 1024,
  stream: true,
  temperature: null,
  metadata: { user_id: "usr_ada", team: "checkout" },
  messages: [
    { role: "system", content: "You help people with their orders.\nLook an order up before you answer." },
    { role: "user", content: "Can I still change the delivery address on order 4471?" },
    { role: "assistant", tool_calls: [{ id: "call_8Kd2", type: "function", function: { name: "get_order", arguments: '{"order_id":"4471"}' } }] },
    { role: "tool", tool_call_id: "call_8Kd2", content: "Packed, not yet picked up" },
  ],
  tools: [{ name: "get_order", input_schema: schema }],
};
const prompt = [
  "You answer for Northwind's checkout. Be brief, and say what happens next.",
  ...Array.from({ length: 30 }, (_, i) => `${i + 1}. When a parcel is late, look it up first and name the day it arrives.`),
].join("\n");

export const meta = {
  title: "JsonView",
  description: "JSON one can fold, search and copy from: what an app sent, what a tool answered, the input a tool takes.",
  group: "Text and code",
  entry: "code-block",
  import: "JsonView",
  keyboard: [
    ["Tab", "Moves into the tree, then out of it: the tree is one tab stop"],
    ["↑ ↓", "Moves between rows"],
    ["Home End", "Moves to the first or the last row"],
    ["→ ←", "Opens and closes an object or array, or moves into it and back to its parent"],
    ["Enter Space", "Opens or closes an object, an array or a long text"],
    ["⌘C Ctrl C", "Copies the row's value, or the text you marked"],
    ["⌥⌘C Ctrl Alt C", "Copies the row's path"],
  ],
  a11y: ["The tree is a tree of rows with their level and open state; what was copied is announced."],
  instead: [
    { when: "JSON to copy whole and paste, or a file with its name", use: "code-block" },
    { when: "What changed between two versions", use: "diff-view" },
    { when: "A few facts with names people know", use: "key-value" },
  ],
};
export const examples = [
  { id: "basic", title: "Request body", fn: "Basic" },
  { id: "search", title: "With a search", fn: "Search" },
];
export function Basic() {
  return (
    <div className="w-full">
      <JsonView value={body} />
    </div>
  );
}
export function Search() {
  const [query, setQuery] = useState("4471");
  return (
    <div className="flex w-full flex-col gap-12">
      <Input
        type="search"
        size="sm"
        aria-label="Search keys and values"
        placeholder="Search keys and values"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onClear={() => setQuery("")}
      />
      <JsonView value={body} defaultDepth={1} query={query} />
    </div>
  );
}
export const kinds = [
  { name: "On a plate of its own", says: "on a page or in a sheet", fn: "OnAPlate" },
  { name: "Without a plate", says: "inside something that has one already", fn: "Plain" },
];
export function OnAPlate() {
  return (
    <div className="w-full">
      <JsonView value={{ order_id: "4471", include: ["address", "items"] }} />
    </div>
  );
}
export function Plain() {
  return (
    <div className="w-full">
      <Collapsible title="Tools" hint="1 tool" defaultOpen>
        <div className="flex flex-col gap-8">
          <Text mono weight="medium">
            get_order
          </Text>
          <JsonView value={schema} defaultDepth={1} />
        </div>
      </Collapsible>
    </div>
  );
}
export const conditions = [
  { name: "A very long text", fn: "LongText" },
  { name: "Nothing in it", fn: "Nothing" },
];
export function LongText() {
  return (
    <div className="w-full">
      <JsonView value={{ role: "system", content: prompt }} />
    </div>
  );
}
export function Nothing() {
  return (
    <div className="w-full">
      <JsonView value={{ metadata: {}, tools: [], stop: null }} />
    </div>
  );
}
const deep = {
  request: {
    id: "req_01JAR2N7Q8",
    metadata: { team: "checkout", region: "eu-west-1", tags: { priority: "high", retries: { max: 3, backoff: "exponential" } } },
    prompt_cache_key: "checkout-assistant-system-prompt-version-2026-10-12-production",
    "x-forwarded for": 'She said "no"\tand left: C:\\orders',
  },
  empty: {},
};

export function States() {
  return (
    <>
      <StateSection title="Depths and search">
        <div className="flex w-full max-w-560 flex-col gap-16">
          <JsonView value={body} defaultDepth={0} />
          <JsonView value={body} defaultDepth={1} />
          <JsonView value={body} defaultDepth={3} query="order" />
        </div>
      </StateSection>
      <StateSection title="Deep nesting, long strings and an empty object at 320px">
        <div className="w-320 max-w-full">
          <JsonView value={deep} defaultDepth={5} />
        </div>
      </StateSection>
    </>
  );
}
