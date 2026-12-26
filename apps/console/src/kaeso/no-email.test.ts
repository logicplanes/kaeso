import { execFileSync } from "node:child_process";
import { describe, expect, it } from "vitest";
import { inviteLinkCommand } from "./no-email";

/** What a shell hands to kaeso-instance when someone pastes the command, one argument a line. */
const args = (command: string) =>
  execFileSync("sh", ["-c", `kaeso_instance() { printf '%s\\n' "$@"; }\n${command.replace("kaeso-instance", "kaeso_instance")}`], { encoding: "utf8" })
    .trimEnd()
    .split("\n");

describe("the command for an invitation's link", () => {
  it("leaves a plain address as it is", () => {
    expect(inviteLinkCommand("grace.hopper+kaeso@example.com")).toBe("kaeso-instance user invite-link grace.hopper+kaeso@example.com");
  });

  it.each([
    "$(echo${IFS}run)@example.com",
    "`echo${IFS}run`@example.com",
    "a;echo${IFS}run;@example.com",
    "a|cat&@example.com",
    "o'brien@example.com",
    "a'$(echo${IFS}run)'@example.com",
    'a>b\\"c@example.com',
    "*@example.com",
    "~root@example.com",
    "#a@example.com",
    "jörg@example.com",
  ])("hands %s to the command as one word, and runs nothing of it", (email) => {
    expect(args(inviteLinkCommand(email))).toEqual(["user", "invite-link", email]);
  });
});
