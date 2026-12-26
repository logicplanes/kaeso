import { useEffect, useState } from "react";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { Text } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { LimitCreate, LimitPreview, OrgLimitCreate } from "~/api/generated/types";
import { limitAmount } from "~/format/limit-use";
import { t } from "~/i18n";
import { countText, type LimitKind, type Measure } from "./limit-editor";

const WAIT_MS = 250;

export function useLimitPreview(org: string, project: string | null, body: LimitCreate | OrgLimitCreate | null) {
  const key = body === null ? null : JSON.stringify(body);
  const [settled, setSettled] = useState(key);
  useEffect(() => {
    const wait = setTimeout(() => setSettled(key), WAIT_MS);
    return () => clearTimeout(wait);
  }, [key]);
  return useQuery({
    queryKey: ["limit-preview", org, project, settled],
    enabled: settled !== null && settled === key,
    queryFn: async (): Promise<LimitPreview> =>
      project
        ? data(
            await api.POST("/platform/v1/orgs/{org}/projects/{project}/limits/preview", {
              params: { path: { org, project } },
              body: body as LimitCreate,
            }),
          )
        : data(await api.POST("/platform/v1/orgs/{org}/limits/preview", { params: { path: { org } }, body: body as OrgLimitCreate })),
    placeholderData: keepPreviousData,
    retry: false,
    // A hint: without an answer its line stays away, and no notice covers the form.
    meta: { quiet: true },
  });
}

export function LimitPreviewLine({ preview, kind, measure }: { preview: LimitPreview | undefined; kind: LimitKind; measure: Measure }) {
  if (!preview?.used) return null;
  const used = Number(preview.used);
  const amount = Number(preview.amount);
  const said = kind === "spend_budget" ? limitAmount(kind, preview.used, { currency: preview.currency }).exact : countText(kind, used, measure);
  const share = amount > 0 ? used / amount : 0;
  return (
    <Text variant="small" tone="secondary" aria-live="polite">
      {used === 0
        ? t("kaeso.limitPreview.none", "Nothing used so far in this window.")
        : share < 0.01
          ? t("kaeso.limitPreview.usedLittle", "Used so far in this window: {used}, under 1% of this amount.", { used: said })
          : t("kaeso.limitPreview.used", "Used so far in this window: {used}, {share} of this amount.", {
              used: said,
              share: formatNumber(share, { style: "percent", maximumFractionDigits: 0 }),
            })}
    </Text>
  );
}
