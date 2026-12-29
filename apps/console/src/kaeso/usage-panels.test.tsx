import { describe, expect, it } from "vitest";
import { setFormatLocale } from "@logicplanes/kaeso-ui/format";
import { applyLanguage } from "~/test/language";
import { moneyIn } from "~/format/currency";

const periodUSD = (amount: string | null) => moneyIn("USD").period(amount);

describe("a period's cost", () => {
  it("shows in cents, and tiny ones as under a cent", () => {
    expect(periodUSD(null)).toBe("$0.00");
    expect(periodUSD("0.000")).toBe("$0.00");
    expect(periodUSD("0.001")).toBe("<$0.01");
    expect(periodUSD("12.345")).toBe("$12.35");
  });

  it("says under a cent in a whole phrase in German and Chinese", async () => {
    await applyLanguage("de");
    setFormatLocale("de");
    expect(periodUSD("0.001")).toBe("unter 0,01\u00a0$");
    await applyLanguage("zh-CN");
    setFormatLocale("zh-CN");
    expect(periodUSD("0.001")).toBe("低于 $0.01");
    setFormatLocale("en");
  });
});
