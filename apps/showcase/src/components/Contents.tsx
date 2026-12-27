import { TableOfContents, type TocItem } from "@logicplanes/kaeso-ui";
import { DocsLocale, docsText, useDocsLang } from "~/lib/locale";

interface Props {
  items: TocItem[];
  /** Folded under the page's title, where no room is beside the text. */
  folded?: boolean;
}

export default function Contents(props: Props) {
  return (
    <DocsLocale>
      <List {...props} />
    </DocsLocale>
  );
}

function List({ items, folded = false }: Props) {
  const { lang } = useDocsLang();
  return <TableOfContents title={docsText(lang, "On this page")} collapsible={folded} items={items} />;
}
