import type { ReactNode } from "react";
import { Banner, CodeBlock, Link } from "@logicplanes/kaeso-ui";
import { copyText } from "@logicplanes/kaeso-ui/utils";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";

// An address may hold `$(…)`, backticks or `;` before its @, and whoever invites chooses it: unquoted, an operator
// who pastes the command would run them.
const shellWord = (text: string): string => (/^[\w.+@%][\w.+@%-]*$/.test(text) ? text : `'${text.replaceAll("'", "'\\''")}'`);

/** Prints a new link to someone's invitation, on the server. */
export const inviteLinkCommand = (email: string): string => `kaeso-instance user invite-link ${shellWord(email)}`;

export function copyInviteLinkCommand(email: string): void {
  void copyText(inviteLinkCommand(email)).then((copied) => copied && toast(t("kaeso.noEmail.commandCopied", "Command copied; run it where the gateway runs")));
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
      {commands && <CodeBlock lang="bash" code={commands.join("\n")} wrap />}
    </div>
  );
}
