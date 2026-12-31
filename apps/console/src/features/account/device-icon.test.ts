import { describe, expect, it } from "vitest";
import { icons } from "@logicplanes/kaeso-ui";
import { deviceIcon } from "./device-icon";

describe("deviceIcon", () => {
  it.each([
    ["Kaeso/1.0 (iPhone; iOS 27.0; iPhone 18 Pro)", icons.phone],
    ["Kaeso/1.0 (iPad; iPadOS 27.0; iPad Air)", icons.tablet],
    ["Mozilla/5.0 (Linux; Android 16; Pixel 10) Chrome/141.0.0.0 Mobile Safari/537.36", icons.phone],
    ["Mozilla/5.0 (Linux; Android 16; SM-X910) Chrome/141.0.0.0 Safari/537.36", icons.tablet],
    ["Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:131.0) Gecko/20100101 Firefox/131.0", icons.computer],
    ["curl/8.7.1", icons.session],
    [null, icons.session],
  ])("draws %s as what it is", (ua, icon) => {
    expect(deviceIcon(ua)).toBe(icon);
  });
});
