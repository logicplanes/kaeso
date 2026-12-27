import { Button, Skeleton } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { t } from "~/i18n";

/** The one way from a card to everything it shows a part of, at the end of its heading's line. How many there are stands here, so the heading stays still while they load. */
export function ToAll({
  count = 0,
  loading,
  ...to
}: { count?: number | undefined; loading?: boolean | undefined } & ({ href: string } | { onClick: () => void })) {
  const words = count > 1 ? t("kaeso.overview.allCount", "All {count}", { count: formatNumber(count) }) : t("kaeso.overview.seeAll", "See all");
  return (
    <Button size="sm" variant="quiet" {...to} {...(loading ? { "aria-label": words } : {})}>
      {loading ? <Skeleton shape="word" className="w-32" /> : words}
    </Button>
  );
}
