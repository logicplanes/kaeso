import { useEffect, useMemo } from "react";
import { AppFrame, Link, Separator, TableOfContents, Text } from "@logicplanes/kaeso-ui";
import { useText } from "~/i18n/text";
import type { PageLink, PageMeta } from "~/markdown/ast";
import { Markdown } from "~/markdown/render";
import { LegalLinks } from "~/shell/legal-links";
import { usePageTitle } from "~/shell/title";
import { useInstallAddress, usesAddress, withAddress } from "./install-address";
import type { LoadedPage } from "./load";
import { PageActions } from "./page-actions";

// Below 1280px, where the list beside the text doesn't fit, a page of three headings or more folds it under its title.
const FOLDED_CONTENTS = 2;

export function DocPage({ meta, content, toc, editBase, prev, next }: LoadedPage) {
  usePageTitle(meta.title);
  useEffect(() => {
    const id = decodeURIComponent(location.hash.slice(1));
    if (id) document.getElementById(id)?.scrollIntoView();
  }, [meta.path]);
  const address = useInstallAddress();
  const examples = useMemo(() => usesAddress(content.blocks), [content.blocks]);
  const blocks = useMemo(() => (address && examples ? withAddress(content.blocks, address) : content.blocks), [content.blocks, address, examples]);
  return (
    <AppFrame.Body className="relative">
      <AppFrame.MenuButton className="absolute top-10 left-12 z-10" />
      <div className="mx-24 mt-24 mb-96 flex justify-center gap-64 md:mx-40 lg:mt-64">
        <article className="max-w-640 min-w-0 flex-1">
          <header className="flex flex-col gap-12">
            <Text as="h1" variant="display" weight="semibold" className="text-balance wrap-break-word">
              {meta.title}
            </Text>
            <Text as="p" variant="body-lg" weight="regular" tone="secondary" className="max-w-560 text-pretty">
              {meta.description}
            </Text>
            <PageActions path={meta.path} examples={examples} />
          </header>
          {toc.length > FOLDED_CONTENTS && <TableOfContents collapsible items={toc} className="mt-24 xl:hidden" />}
          <Separator className={toc.length > FOLDED_CONTENTS ? "mt-12 xl:mt-32" : "mt-32"} />
          {blocks.length > 0 && <Markdown blocks={blocks} className="mt-32" />}
          <PageFooter meta={meta} editBase={editBase} prev={prev} next={next} />
        </article>
        <div className="hidden w-200 shrink-0 xl:block">{toc.length > 1 && <TableOfContents items={toc} className="sticky top-64" />}</div>
      </div>
    </AppFrame.Body>
  );
}

function PageFooter({
  meta,
  editBase,
  prev,
  next,
}: {
  meta: Omit<PageMeta, "label">;
  editBase: string;
  prev?: PageLink | undefined;
  next?: PageLink | undefined;
}) {
  const t = useText();
  return (
    <footer className="mt-80 flex flex-col gap-40">
      {(prev || next) && (
        <nav aria-label={t("page.steps")} className="grid grid-cols-2 gap-12">
          <div className="flex min-w-0">
            {prev && <Step to={prev} label={t("page.previous")} name={t("page.previousStep").replace("{title}", prev.title)} />}
          </div>
          <div className="flex min-w-0 justify-end">
            {next && <Step to={next} label={t("page.next")} name={t("page.nextStep").replace("{title}", next.title)} end />}
          </div>
        </nav>
      )}
      <div className="flex flex-col gap-20">
        <Separator />
        <div className="flex flex-wrap items-center justify-between gap-x-24 gap-y-12">
          <Link href={`${editBase}${meta.file}`} variant="quiet" external>
            {t("page.edit")}
          </Link>
          <LegalLinks />
        </div>
      </div>
    </footer>
  );
}

function Step({ to, label, name, end = false }: { to: PageLink; label: string; name: string; end?: boolean }) {
  return (
    <Link href={to.path} variant="card" aria-label={name} className={`w-full min-w-0 ${end ? "items-end text-right" : "items-start"}`}>
      <Text variant="small" tone="tertiary">
        {label}
      </Text>
      {/* The flex gap is no space in the link's text, which label-in-name (WCAG 2.5.3) would read as "NextGet started". */}{" "}
      <span className="max-w-full wrap-break-word">{to.title}</span>
    </Link>
  );
}
