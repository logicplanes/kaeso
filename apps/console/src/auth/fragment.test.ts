import { describe, expect, it } from "vitest";
import { forgetFragment, takeFragment, takeFragments } from "./fragment";

describe("a token in the address fragment", () => {
  it("is taken out of the address and kept for the page", () => {
    window.history.replaceState(null, "", "/auth/magic-link?next=%2Fkeys#token=mgl_1");
    expect(takeFragment("token")).toBe("mgl_1");
    expect(window.location.hash).toBe("");
    expect(window.location.search).toBe("?next=%2Fkeys");
    expect(takeFragment("token")).toBe("mgl_1");
  });

  it("is forgotten once it was used, even on the page it came with", () => {
    window.history.replaceState(null, "", "/auth/password-reset#token=pwr_1");
    expect(takeFragment("token")).toBe("pwr_1");
    forgetFragment("pwr_1");
    expect(takeFragment("token")).toBeNull();
    forgetFragment(null);
  });

  it("comes out with the values beside it in one read", () => {
    window.history.replaceState(null, "", "/sign-in/app-callback#code=hnd_1&verifier=v_1");
    expect(takeFragments("code", "verifier")).toEqual({ code: "hnd_1", verifier: "v_1" });
    expect(window.location.hash).toBe("");
    expect(takeFragments("code", "verifier", "state")).toEqual({ code: "hnd_1", verifier: "v_1", state: null });
    forgetFragment("hnd_1");
    forgetFragment("v_1");
  });

  it("is missing on a page opened without one", () => {
    window.history.replaceState(null, "", "/auth/email-confirm");
    expect(takeFragment("token")).toBeNull();
  });
});
