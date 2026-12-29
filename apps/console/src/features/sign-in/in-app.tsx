import { Button, Text } from "@logicplanes/kaeso-ui";
import { PublicPage } from "~/shell/public-page";
import { t } from "~/i18n";
export { continueInBrowser, signsInThroughBrowser } from "~/auth/app-sign-in";
export { PasswordKey } from "~/auth/password-key";
export { savedPasswords } from "~/shell/desktop";

export function BrowserStep({ onBrowser, onPassword }: { onBrowser: () => void; onPassword: (() => void) | undefined }) {
  return (
    <PublicPage
      title={t("signIn.title", "Sign in")}
      description={t("signIn.inBrowserLead", "Sign in with your browser, where your passkeys, saved passwords and single sign-on work.")}
    >
      <Button variant="primary" size="xl" fullWidth autoFocus onClick={onBrowser}>
        {t("signIn.continueInBrowser", "Continue in browser")}
      </Button>
      {onPassword && (
        <Text variant="small" tone="secondary" className="text-center">
          <Button variant="link" onClick={onPassword}>
            {t("signIn.passwordInstead", "Sign in with a password instead")}
          </Button>
        </Text>
      )}
    </PublicPage>
  );
}

export function BrowserInstead({ onBrowser }: { onBrowser: () => void }) {
  return (
    <Text variant="small" tone="secondary" className="text-center">
      <Button variant="link" onClick={onBrowser}>
        {t("signIn.browserInstead", "Continue in browser instead")}
      </Button>
    </Text>
  );
}
