import type { ReactNode } from "react";
import { SiteNav } from "@logicplanes/kaeso-ui";
import { docsText, useDocsLang } from "~/lib/locale";
import { localizedPath, pageOfPath } from "~/lib/languages";
import { groupId, SIDEBAR_STORAGE_KEY } from "~/lib/places";
import { ALSO } from "~/lib/search-words";
import type { DocsNavProps } from "./DocsSidebar";

/** The menu that fills a phone's screen: every page, in its family. */
export default function PhoneMenu({ sections, here, foot }: Omit<DocsNavProps, "kind"> & { foot: ReactNode }) {
  const { lang } = useDocsLang();
  const families = sections.map((s, i) => ({
    id: groupId(s.title),
    ...(i ? { title: docsText(lang, s.title) } : {}),
    pages: s.items.map((it) => ({
      id: pageOfPath(it.href).path,
      title: i ? it.title : docsText(lang, it.title),
      href: it.href,
      external: it.external,
      words: ALSO[it.href.split("/").at(-1) ?? ""],
    })),
  }));
  return (
    <SiteNav
      aria-label={docsText(lang, "Documentation")}
      brandHref={localizedPath(lang, "/")}
      brandLabel={docsText(lang, "Kaeso UI home")}
      search={docsText(lang, "Find a component")}
      families={families}
      current={here.page}
      storageKey={SIDEBAR_STORAGE_KEY}
      foot={foot}
    />
  );
}
