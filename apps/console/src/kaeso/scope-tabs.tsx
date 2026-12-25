import { Select, Tabs } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { usePhone } from "~/shell/use-phone";

export type Scope = "active" | "archived" | "all";

export function ScopeTabs({
  value,
  onChange,
  label,
  activeLabel = t("common.active", "Active"),
  archivedLabel = t("common.archived", "Archived"),
  nested = false,
}: {
  value: Scope;
  onChange: (scope: Scope) => void;
  label: string;
  activeLabel?: string;
  archivedLabel?: string | null;
  /** Under tabs of the page's own: on a phone a second row of pills would weigh as much as the first, so it becomes a menu. */
  nested?: boolean;
}) {
  const phone = usePhone();
  if (nested && phone)
    return (
      <Select
        aria-label={label}
        size="sm"
        appearance="header"
        className="-ml-12"
        value={value}
        onValueChange={(v) => onChange(v === "archived" || v === "all" ? v : "active")}
        options={[
          { value: "active", label: activeLabel },
          ...(archivedLabel ? [{ value: "archived", label: archivedLabel }] : []),
          { value: "all", label: t("common.all", "All") },
        ]}
      />
    );
  return (
    <Tabs variant="pill" value={value} onValueChange={(v) => onChange(v === "archived" || v === "all" ? v : "active")}>
      <Tabs.List aria-label={label}>
        <Tabs.Tab value="active">{activeLabel}</Tabs.Tab>
        {archivedLabel && <Tabs.Tab value="archived">{archivedLabel}</Tabs.Tab>}
        <Tabs.Tab value="all">{t("common.all", "All")}</Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );
}
