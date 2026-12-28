import { formatDate } from "@logicplanes/kaeso-ui/format";
import { afterEach, describe, expect, it } from "vitest";
import { applyLanguage } from "~/test/language";
import { updateJob } from "~/test/fixtures/instance-account";
import { checkErrorText, jobResult, reasonText, starsText } from "./update-words";

afterEach(async () => await applyLanguage("en"));

const REASONS = [
  "manifest_unavailable",
  "manifest_invalid",
  "manual_steps",
  "major",
  "not_newer",
  "updater_outdated",
  "compose_changed",
  "compose_unwritable",
  "services_not_found",
  "pull_failed",
  "unverified",
  "rate_limited",
  "docker_unavailable",
  "unhealthy",
  "interrupted",
  "updater_unreachable",
  "updater_refused",
  "state_unwritable",
  "migrated",
  "install_unknown",
];

describe("update words", () => {
  it("says every reason the gateway can send in a sentence of its own", () => {
    const texts = REASONS.map((reason) => reasonText(reason));
    expect(new Set(texts).size).toBe(REASONS.length);
    for (const text of texts) expect(text).toMatch(/^[A-Z].*\.$/);
    expect(reasonText(null)).toBeNull();
    expect(reasonText(undefined)).toBeNull();
    expect(reasonText("cosmic_rays")).toBe("cosmic_rays");
    expect(reasonText("install_unknown")).toBe("The updater doesn't know the install's folder; set KAESO_DIR in .env.");
  });

  it("says when GitHub answers again, in the reader's language", async () => {
    const detail = "GitHub answers no more requests from this address for now; it answers again at 2026-12-23T16:25:00Z";
    const time = () => formatDate("2026-12-23T16:25:00Z", { time: true });
    expect(reasonText("rate_limited", detail)).toBe(`GitHub takes no more requests from this server until ${time()}, so the release couldn't be checked.`);
    expect(jobResult(updateJob({ state: "failed", reason: "rate_limited", detail })).detail).toContain(time());
    await applyLanguage("de");
    expect(reasonText("rate_limited", detail)).toBe(
      `GitHub nimmt bis ${time()} keine weiteren Anfragen von diesem Server an, daher konnte das Release nicht geprüft werden.`,
    );
    await applyLanguage("zh-CN");
    expect(reasonText("rate_limited", detail)).toBe(`GitHub 在 ${time()} 之前不再接受来自此服务器的请求，因此无法检查该版本。`);
  });

  it("says that Docker's disk is full when that ended the update", async () => {
    const detail = "Docker refused to pull ghcr.io/logicplanes/kaeso-gateway: write /var/lib/docker/tmp/GetImageBlob1: no space left on device";
    const unsaved = "cannot save the update's progress: No space left on device (os error 28)";
    const full = " Docker's disk is full. Free some space there: this command deletes the images no container uses, also those of other programs.";
    expect(reasonText("pull_failed", detail)).toBe(`The new images couldn't be downloaded.${full}`);
    expect(reasonText("state_unwritable", unsaved)).toBe(`The updater couldn't save its progress, so it didn't start.${full}`);
    expect(reasonText("state_unwritable", "Read-only file system (os error 30)")).toBe("The updater couldn't save its progress, so it didn't start.");
    expect(reasonText("pull_failed", "ghcr.io timed out")).toBe("The new images couldn't be downloaded.");
    await applyLanguage("de");
    expect(reasonText("pull_failed", detail)).toMatch(/heruntergeladen werden\. Dockers Datenträger ist voll\./);
    await applyLanguage("zh-CN");
    expect(reasonText("pull_failed", detail)).toMatch(/^无法下载新镜像。 ?Docker 的磁盘已满。/);
  });

  it("names every result", () => {
    expect(jobResult(updateJob()).label).toBe("Installing");
    expect(jobResult(updateJob({ state: "succeeded" }))).toEqual({ tone: "neutral", label: "Updated", detail: null });
    expect(jobResult(updateJob({ state: "succeeded", reason: "compose_unwritable" }))).toEqual({
      tone: "warning",
      label: "Updated",
      detail: "The updater couldn't write compose.yaml.",
    });
    expect(jobResult(updateJob({ state: "needs_attention", reason: "unhealthy" }))).toEqual({
      tone: "danger",
      label: "Needs attention",
      detail: "The new version didn't start.",
    });
    expect(jobResult(updateJob({ state: "rolled_back", reason: "unhealthy" }))).toEqual({
      tone: "warning",
      label: "Rolled back",
      detail: "The new version didn't start.",
    });
    expect(jobResult(updateJob({ state: "failed" }))).toMatchObject({ tone: "warning", label: "Not installed" });
    expect(jobResult(updateJob({ state: "rollback_failed" })).tone).toBe("danger");
  });

  it("says why the last look for releases failed in the person's language", async () => {
    expect(checkErrorText("api.github.com cannot be reached (timed out)")).toBe("api.github.com can't be reached: it took too long to answer");
    await applyLanguage("de");
    expect(checkErrorText("api.github.com cannot be reached (no connection)")).toBe("api.github.com ist nicht erreichbar: keine Verbindung");
    expect(checkErrorText("api.github.com cannot be reached (request failed)")).toBe("api.github.com ist nicht erreichbar: die Anfrage ist fehlgeschlagen");
    expect(checkErrorText("GitHub refused more requests for now")).toBe("GitHub nimmt vorerst keine weiteren Anfragen an");
    expect(checkErrorText("api.github.com answered 502")).toBe("api.github.com hat mit 502 geantwortet");
    await applyLanguage("zh-CN");
    expect(checkErrorText("the release list from api.github.com does not parse: expected value at line 1")).toBe("无法读取来自 api.github.com 的版本列表");
    expect(checkErrorText("the release list from api.github.com is larger than 4 MiB")).toBe("来自 api.github.com 的版本列表超过 4 MiB");
    expect(checkErrorText("no HTTP client")).toBe("网关无法创建 HTTP 客户端");
    expect(checkErrorText("something new")).toBe("something new");
  });

  it("writes the star count short from 100 on, and nothing below", () => {
    for (const stars of [null, undefined, 0, 4, 99]) expect(starsText(stars)).toBeNull();
    expect(starsText(100)).toBe("100");
    expect(starsText(1234)).toBe("1.2K");
    expect(starsText(15_300)).toBe("15.3K");
    expect(starsText(2_450_000)).toBe("2.5M");
  });
});
