import { useQuery } from "@tanstack/react-query";
import { Section, Select, SettingsGroup, SettingsRow } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { projectSearchCapQuery } from "~/api/queries/project-settings";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";

const CHOICES = [0, 1, 2, 3, 5, 10, 20, 50];

/** The searches a web search may run, as people read them: none refuses it. */
export const searchCapLabel = (searches: number): string =>
  searches === 0
    ? t("project.searchCap.refuse", "Refuse the request")
    : t("project.searchCap.count", "{count, plural, one {# search} other {# searches}}", { count: searches });

export function SearchCapSection({ org, project, canChange, archived }: { org: string; project: string; canChange: boolean; archived: boolean }) {
  const needs = useNeedsRight(org, project);
  const query = projectSearchCapQuery(org, project);
  const settings = useQuery(query);
  const save = useApiMutation({
    mutationFn: async (searches: number) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/search-cap", { params: { path: { org, project } }, body: { searches } })),
    invalidates: [query.queryKey],
    onSuccess: (s) =>
      toast.success(
        s.searches === 0
          ? t("project.searchCap.savedRefuse", "Web searches without a cap are refused")
          : t("project.searchCap.savedCount", "Web searches without a cap run up to {count, plural, one {# search} other {# searches}}", {
              count: s.searches,
            }),
      ),
  });
  const current = settings.data?.searches;
  const choices = current === undefined || CHOICES.includes(current) ? CHOICES : [...CHOICES, current].sort((a, b) => a - b);
  const locked = !canChange ? needs("limits.manage") : archived ? t("project.settings.archivedReadOnly", "An archived project can't change") : undefined;
  return (
    <Section
      spacing="settings"
      title={t("project.searchCap.title", "Web searches under a spend budget")}
      description={t(
        "project.searchCap.hint",
        "A spend budget holds what a request can cost. Apps such as Codex send web searches without a cap, so Kaeso caps them.",
      )}
    >
      <SettingsGroup>
        <SettingsRow
          title={t("project.searchCap.cap", "Searches per request")}
          description={locked ?? t("project.searchCap.capHint", "Set as max_uses or max_tool_calls when the app sends none; the budget holds that many.")}
          control={
            <div className="w-160">
              <Select
                aria-label={t("project.searchCap.cap", "Searches per request")}
                size="sm"
                fullWidth
                value={current === undefined ? "" : String(current)}
                disabled={current === undefined || !!locked || save.isPending}
                onValueChange={(v) => save.mutate(Number(v))}
                options={choices.map((n) => ({ value: String(n), label: searchCapLabel(n) }))}
              />
            </div>
          }
        />
      </SettingsGroup>
    </Section>
  );
}
