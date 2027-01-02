import { describe, expect, it } from "vitest";
import { partyText, sharedNames, userLabel } from "./party";

const person = (id: string, name: string) => ({ id, name, email: `${id}@example.com` });

/** What a list of these people says for each, the first being the reader. */
const said = (...people: ReturnType<typeof person>[]) => {
  const shared = sharedNames(people);
  return people.map((p, i) => partyText(userLabel(p, i === 0, shared)));
};

describe("people in a list", () => {
  it("have their address beside a name that another one has, and only then", () => {
    expect(said(person("me", "Ada Okafor"), person("grace", "Grace Hopper"), person("grace2", "Grace Hopper"), person("alan", "Alan Turing"))).toEqual([
      "Ada Okafor (you)",
      "Grace Hopper (grace@example.com)",
      "Grace Hopper (grace2@example.com)",
      "Alan Turing",
    ]);
  });

  it("are told from the reader, whom the list already marks", () => {
    expect(said(person("me", "Ada Okafor"), person("ada", "Ada Okafor"))).toEqual(["Ada Okafor (you)", "Ada Okafor (ada@example.com)"]);
  });

  it.each([
    ["case", "GRACE hopper"],
    ["spaces", " Grace\u00a0 Hopper "],
    ["full-width letters", "Ｇｒａｃｅ Hopper"],
  ])("share a name that differs only in %s", (_, name) => {
    expect(said(person("me", "Ada Okafor"), person("grace", "Grace Hopper"), person("other", name))[1]).toBe("Grace Hopper (grace@example.com)");
  });

  it("share a name whose accents or sharp s are written another way", () => {
    expect(said(person("me", "Ada"), person("a", "Jose\u0301 Weiß"), person("b", "José WEISS"))).toEqual([
      "Ada (you)",
      "Jose\u0301 Weiß (a@example.com)",
      "José WEISS (b@example.com)",
    ]);
  });

  it("don't share a name with themselves, however often they are given", () => {
    const grace = person("grace", "Grace Hopper");
    expect(said(person("me", "Ada"), grace, grace)[1]).toBe("Grace Hopper");
  });
});
