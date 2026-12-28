import { describe, expect, it } from "vitest";
import { lightToo } from "./light-too.js";

function pair(loaded: boolean) {
  const box = document.createElement("span");
  const [light, dark] = [document.createElement("img"), document.createElement("img")];
  light.loading = "lazy";
  Object.defineProperties(dark, { complete: { value: loaded }, naturalWidth: { value: loaded ? 24 : 0 } });
  box.append(light, dark);
  return { light, dark };
}

describe("lightToo", () => {
  it("loads the light picture once the dark one shows, for paper", () => {
    const { light, dark } = pair(true);
    lightToo(dark);
    expect(light.loading).toBe("eager");
  });

  it("leaves it alone while the dark one hasn't loaded, as in the light theme", () => {
    const { light, dark } = pair(false);
    lightToo(dark);
    lightToo(null);
    expect(light.loading).toBe("lazy");
  });
});
