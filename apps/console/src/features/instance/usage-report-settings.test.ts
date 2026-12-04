import { describe, expect, it } from "vitest";
import { reportHost, reportJson } from "./usage-report-settings";

describe("the usage report's words", () => {
  it("names the server the report goes to, and update.kaeso.app when it can't", () => {
    expect(reportHost({ destination: "https://mirror.example.com/v1/reports" })).toBe("mirror.example.com");
    expect(reportHost({ destination: null })).toBe("update.kaeso.app");
    expect(reportHost({ destination: "not a url" })).toBe("update.kaeso.app");
  });

  it("shows the report as indented JSON in the order it is sent", () => {
    const next = {
      schema: 1,
      install_id: "5f0c9a1e5b7d4c2a8e6f1b0d9c7a5e3f",
      version: "40.4.2",
      channel: "stable",
      deploy: "compose",
      arch: "x86_64",
      replicas: "1",
      requests: "0",
    };
    expect(
      reportJson({ next })
        .split("\n")
        .map((l) => l.trim().split(":")[0]),
    ).toEqual(["{", '"schema"', '"install_id"', '"version"', '"channel"', '"deploy"', '"arch"', '"replicas"', '"requests"', "}"]);
  });
});
