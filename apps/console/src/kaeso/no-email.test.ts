import { describe, expect, it } from "vitest";
import { inviteLinkCommand } from "./no-email";

describe("the command for an invitation's link", () => {
  it.each(["grace@example.com", "Grace.Hopper+kaeso@example.com", "g_hopper-1@mail.example.com"])("names %s", (email) => {
    expect(inviteLinkCommand(email)).toBe(`kaeso-instance user invite-link ${email}`);
  });

  it.each([
    "o'brien@example.com",
    'a"b@example.com',
    "a&calc@example.com",
    "$(run)@example.com",
    "`run`@example.com",
    "a;run@example.com",
    "a|run@example.com",
    "a>b@example.com",
    "%PATH%@example.com",
    "a^b@example.com",
    "a!b@example.com",
    "*@example.com",
    "~root@example.com",
    "#a@example.com",
    "a\\b@example.com",
    "a b@example.com",
    "a\nrun@example.com",
    "grace@example.com\n",
    "jörg@example.com",
    "--org=x@example.com",
    "",
  ])("leaves %j to be typed by hand", (email) => {
    expect(inviteLinkCommand(email)).toBe("kaeso-instance user invite-link <email>");
  });
});
