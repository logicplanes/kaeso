import { useQuery } from "@tanstack/react-query";
import { Text } from "@logicplanes/kaeso-ui";
import { overviewQuery } from "~/api/queries/overview";
import { dayFormat } from "~/format/period";
import { t } from "~/i18n";
import { useBar, usePhone } from "~/shell/use-phone";

const longDay = dayFormat({ weekday: "long", day: "numeric", month: "long" });

/** The moment an overview speaks of, in the page's bar; a phone's has no room for it, nor has a small window's beside the title. */
export function TodayNow({ org, project }: { org: string; project?: string }) {
  const at = useQuery(overviewQuery(org, project)).data?.at;
  const [bar, small] = [useBar(), usePhone()];
  if (bar || small || !at) return null;
  return (
    <Text tone="secondary" tabular>
      {t("kaeso.today.now", "{day}, {time} UTC", { day: longDay(at.slice(0, 10)), time: at.slice(11, 16) })}
    </Text>
  );
}
