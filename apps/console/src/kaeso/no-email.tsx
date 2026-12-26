import type { ReactNode } from "react";
import { Banner, Link } from "@logicplanes/kaeso-ui";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";

/** Says that this install sends no email, what that means where it stands, and where to change it. */
export function NoEmail({ children }: { children: ReactNode }) {
  return (
    <Banner tone="neutral" title={t("account.noEmailTitle", "This install doesn't send email")}>
      {children}{" "}
      <Link href={docsPage("/self-hosting/email")} external>
        {t("kaeso.noEmail.setUp", "Set up SMTP")}
      </Link>
    </Banner>
  );
}
