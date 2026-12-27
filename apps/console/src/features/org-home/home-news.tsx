import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, DashboardCell, Dialog, ModelLabel, RankList, type RankItem } from "@logicplanes/kaeso-ui";
import { formatPrice } from "@logicplanes/kaeso-ui/format";
import type { SearchHit } from "~/api/generated/types";
import { newestModelsQuery } from "~/api/queries/models";
import { fullDayLabel, monthLabel } from "~/format/period";
import { t } from "~/i18n";
import { CellEmpty } from "~/kaeso/overview/cell-empty";
import { useProviders } from "~/kaeso/providers";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";

// The catalogue gives `YYYY-MM` where only the month of a release is known.
const releaseLabel = (date: string) => (date.length === 7 ? monthLabel(date) : fullDayLabel(date));
const ROWS = 4;
const LIST_DAYS = 90;

/** The newest models of the catalogue, with what they cost, and every one of the last months in a dialog. */
export function NewModels({ org, project, className }: { org: string; project: string; className: string }) {
  const [open, setOpen] = useState(false);
  const [since] = useState(() => Date.now() - LIST_DAYS * 86_400_000);
  const phone = usePhone();
  const providers = useProviders(org);
  const navigate = useNavigate();
  const newest = useQuery({ ...newestModelsQuery(org, project), retry: false });
  const models = newest.data ?? [];
  const recent = models.filter((m) => m.release_date && Date.parse(m.release_date) >= since);
  const list = recent.length > ROWS ? recent : models.slice(0, 30);
  const row = (m: SearchHit, price: boolean): RankItem => ({
    id: `${m.provider}/${m.model_id}`,
    label: (
      <ModelLabel
        className="min-w-0"
        provider={m.provider}
        providerName={providers.name(m.provider)}
        model={m.model_id}
        {...(m.name && m.name !== m.model_id ? { name: m.name } : {})}
      />
    ),
    secondary: (
      <span className="flex justify-end gap-16">
        {price && m.input_price && m.output_price && (
          <span>{t("kaeso.home.inOutPrice", "{input} in, {output} out", { input: formatPrice(m.input_price), output: formatPrice(m.output_price) })}</span>
        )}
        {m.release_date && <span className="min-w-80">{releaseLabel(m.release_date)}</span>}
      </span>
    ),
  });
  const show = (id: string) => {
    setOpen(false);
    void navigate({ href: `${projectPath(org, project)}/models?provider=${encodeURIComponent(id.slice(0, id.indexOf("/")))}` });
  };
  return (
    <DashboardCell
      className={className}
      title={t("kaeso.home.newModels", "New models")}
      actions={
        list.length > ROWS && (
          <Button size="sm" variant="quiet" onClick={() => setOpen(true)}>
            {t("kaeso.home.seeAll", "See all {count}", { count: list.length })}
          </Button>
        )
      }
    >
      {newest.data && models.length === 0 ? (
        <CellEmpty>{t("kaeso.home.noNewModels", "The model catalogue is empty")}</CellEmpty>
      ) : (
        <RankList
          aria-label={t("kaeso.home.newModels", "New models")}
          items={list.slice(0, ROWS).map((m) => row(m, !phone))}
          loading={newest.isPending}
          rows={ROWS}
          onOpen={show}
        />
      )}
      <Dialog
        open={open}
        onOpenChange={setOpen}
        size="lg"
        title={t("kaeso.home.newModels", "New models")}
        description={t("kaeso.home.newModelsHint", "Newest first, from the model catalogue Kaeso keeps up to date.")}
      >
        <RankList aria-label={t("kaeso.home.newModels", "New models")} items={list.map((m) => row(m, false))} onOpen={show} />
      </Dialog>
    </DashboardCell>
  );
}
