import { describe, expect, it, vi } from "vitest";
import { recall, remember } from "~/shell/session-memory";
import { PLAYGROUND_CONVERSATION, forgetUserData, ownNotes, playgroundDraftKey } from "./user-data";

describe("forgetting a person's data", () => {
  it("removes what they did in this browser and keeps the device's settings", () => {
    const local = {
      "kaeso:recent": "[]",
      "kaeso:sidebar-projects": "6",
      "kaeso:recent-projects": '["proj_checkout"]',
      "kaeso:last": JSON.stringify({ org: "org_northwind" }),
      "kaeso:areas": JSON.stringify({ org_northwind: { home: "analytics", projects: ["proj_checkout"] } }),
      [playgroundDraftKey("proj_checkout")]: "Summarise order 4471",
      [playgroundDraftKey("proj_search")]: "Rank these results",
      "kaeso:theme": "dark",
      "kaeso:locale": "de",
      "kaeso:sidebar:width": "264",
      "kaeso:logs-columns": "[]",
      "kaeso:logs-density": "compact",
    };
    for (const [key, value] of Object.entries(local)) window.localStorage.setItem(key, value);
    window.sessionStorage.setItem("kaeso:invite", "inv_token");
    window.sessionStorage.setItem("kaeso:agent-request", "request_token");
    window.sessionStorage.setItem("kaeso:app-sign-in", JSON.stringify({ challenge: "c", state: "s" }));
    window.sessionStorage.setItem("kaeso:app-return", "/orgs/org_northwind");
    remember([...PLAYGROUND_CONVERSATION, "proj_checkout"], { refs: ["openai/gpt-5-mini"], threads: [] });
    remember(["playground", "recent", "proj_checkout"], ["openai/gpt-5-mini"]);

    forgetUserData();

    expect(recall([...PLAYGROUND_CONVERSATION, "proj_checkout"])).toBeUndefined();
    expect(Object.keys(window.localStorage).sort()).toEqual([
      "kaeso:kaeso:sidebar:collapsed",
      "kaeso:locale",
      "kaeso:logs-columns",
      "kaeso:logs-density",
      "kaeso:owner",
      "kaeso:sidebar:width",
      "kaeso:theme",
    ]);
    expect(window.localStorage.getItem("kaeso:owner")).toBe("");
    expect(window.sessionStorage.length).toBe(0);
  });

  it("forgets the rest in a browser that keeps no storage for the console", () => {
    remember([...PLAYGROUND_CONVERSATION, "proj_checkout"], { refs: [], threads: [] });
    vi.spyOn(window, "localStorage", "get").mockImplementation(() => {
      throw new DOMException("The operation is insecure.", "SecurityError");
    });
    forgetUserData();
    vi.restoreAllMocks();
    expect(recall([...PLAYGROUND_CONVERSATION, "proj_checkout"])).toBeUndefined();
  });

  it("removes what it isn't told about, too, and leaves what isn't the console's", () => {
    window.localStorage.setItem("kaeso:added-later", "1");
    window.localStorage.setItem("another-app", "1");
    forgetUserData();
    expect(window.localStorage.getItem("kaeso:added-later")).toBeNull();
    expect(window.localStorage.getItem("another-app")).toBe("1");
  });
});

describe("the notes of whoever is signed in", () => {
  const draft = playgroundDraftKey("proj_checkout");
  const conversation = [...PLAYGROUND_CONVERSATION, "proj_checkout"];

  it("stay for the same person, and go before somebody else sees them", () => {
    ownNotes("usr_ada");
    window.localStorage.setItem(draft, "Summarise order 4471");
    remember(conversation, { refs: [], threads: [] });
    ownNotes("usr_ada");
    expect(window.localStorage.getItem(draft)).toBe("Summarise order 4471");
    expect(recall(conversation)).toBeDefined();

    window.sessionStorage.setItem("kaeso:invite", "inv_token");
    ownNotes("usr_grace");
    expect(window.localStorage.getItem(draft)).toBeNull();
    expect(recall(conversation)).toBeUndefined();
    // Whoever has just signed in may still be on the way to it.
    expect(window.sessionStorage.getItem("kaeso:invite")).toBe("inv_token");
  });

  it("stay where another tab has put them for the new person already, and this tab forgets the one before", () => {
    ownNotes("usr_ada");
    remember(conversation, { refs: [], threads: [] });
    window.localStorage.setItem("kaeso:owner", "usr_grace");
    window.localStorage.setItem(draft, "Grace's own");
    ownNotes("usr_grace");
    expect(window.localStorage.getItem(draft)).toBe("Grace's own");
    expect(recall(conversation)).toBeUndefined();
  });

  it("go when another tab has added some after the person signed out", () => {
    ownNotes("usr_ada");
    forgetUserData();
    window.localStorage.setItem(draft, "Typed in Ada's other tab");
    ownNotes("usr_grace");
    expect(window.localStorage.getItem(draft)).toBeNull();
  });

  it("stay once after an update from a version that didn't say whose they are", () => {
    window.localStorage.setItem(draft, "Summarise order 4471");
    ownNotes("usr_ada");
    expect(window.localStorage.getItem(draft)).toBe("Summarise order 4471");
  });

  it("go from memory in a browser that keeps no storage for the console", () => {
    ownNotes("usr_ada");
    remember(conversation, { refs: [], threads: [] });
    for (const area of ["localStorage", "sessionStorage"] as const)
      vi.spyOn(window, area, "get").mockImplementation(() => {
        throw new DOMException("The operation is insecure.", "SecurityError");
      });
    ownNotes("usr_grace");
    vi.restoreAllMocks();
    expect(recall(conversation)).toBeUndefined();
  });
});
