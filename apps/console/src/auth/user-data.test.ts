import { describe, expect, it, vi } from "vitest";
import { recall, remember } from "~/shell/session-memory";
import { PLAYGROUND_CONVERSATION, forgetUserData, playgroundDraftKey } from "./user-data";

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
      "kaeso:sidebar:width",
      "kaeso:theme",
    ]);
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
});
