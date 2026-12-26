import type { ReactNode } from "react";
import { Banner, CodeBlock, Link } from "@logicplanes/kaeso-ui";
import { copyText } from "@logicplanes/kaeso-ui/utils";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";

// Whoever invites chooses the address, so the command names it only when every shell reads it as plain text.
const PLAIN_ADDRESS = /^[a-z0-9._+@][a-z0-9._+@-]*$/i;

/** Prints a new link to someone's invitation, on the server; `<email>` stands for an address to type by hand. */
export const inviteLinkCommand = (email: string): string => `kaeso-instance user invite-link ${PLAIN_ADDRESS.test(email) ? email : "<email>"}`;

export function copyInviteLinkCommand(email: string): void {
  const done = PLAIN_ADDRESS.test(email)
    ? t("kaeso.noEmail.commandCopied", "Command copied; run it where the gateway runs")
    : t("kaeso.noEmail.commandCopiedNoAddress", "Command copied; type the address into it and run it where the gateway runs");
  void copyText(inviteLinkCommand(email)).then((copied) => copied && toast(done));
}

/** Says that this install sends no email, what works instead, and where to change it. */
export function NoEmail({ children, commands }: { children: ReactNode; commands?: string[] | undefined }) {
  return (
    <div className="flex flex-col gap-8">
      <Banner tone="neutral" title={t("account.noEmailTitle", "This install doesn't send email")}>
        {children}{" "}
        <Link href={docsPage("/self-hosting/email")} external>
          {t("kaeso.noEmail.setUp", "Set up SMTP")}
        </Link>
      </Banner>
      {commands && <CodeBlock lang="bash" code={[...new Set(commands)].join("\n")} wrap />}
    </div>
  );
}
