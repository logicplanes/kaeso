import { Button, Empty } from "@logicplanes/kaeso-ui";
import { DocsLocale, docsText, useDocsLang } from "~/lib/locale";
import { localizedPath } from "~/lib/languages";

export default function NotFound() {
  return (
    <DocsLocale>
      <Message />
    </DocsLocale>
  );
}

function Message() {
  const { lang } = useDocsLang();
  const t = (s: string) => docsText(lang, s);
  return (
    <Empty
      size="lg"
      title={t("This page doesn't exist.")}
      description={t("The link may be old, or the page moved.")}
      actions={
        <Button size="sm" variant="primary" href={localizedPath(lang, "/")}>
          {t("Go to the overview")}
        </Button>
      }
    />
  );
}
