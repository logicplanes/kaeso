import { useState, type ReactNode } from "react";
import { Checkbox, CheckboxGroup, Collapsible, Field, Input, Select, Switch } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { SharedLinkView, SharedView } from "~/api/generated/types";
import { asShown, breakdownTitle, type Hidden } from "~/features/share/shared-view";
import { t } from "~/i18n";
import { EXPIRIES, NEVER, type ShareKind } from "./share-button";
import { partsOf } from "./share-parts";

export type Expiry = number | typeof NEVER | "kept";
export const HIDEABLE = ["organization", "projects", "members", "keys"] as const;
export type Hideable = (typeof HIDEABLE)[number];

export interface Choices {
  /** What somebody typed; the title follows the names until then. */
  title: string | null;
  live: boolean;
  costs: boolean;
  hidden: readonly Hideable[];
  /** The parts of the page it leaves out. */
  left: readonly string[];
  audience: string;
  /** Days from now; `kept` leaves a link that is made as long as it has. */
  expires: Expiry;
}

export function defaultTitle(kind: ShareKind, scope: string, hidden: boolean): string {
  if (kind === "member") return hidden ? t("kaeso.share.titleMemberHidden", "A member's usage") : t("kaeso.share.titleMember", "{scope}'s usage", { scope });
  if (kind === "budget") return hidden ? t("kaeso.share.titleBudgetHidden", "Budgets") : t("kaeso.share.titleBudget", "{scope} budgets", { scope });
  if (kind === "project_card") return hidden ? t("kaeso.share.titleCardHidden", "Project summary") : t("kaeso.share.titleCard", "{scope} summary", { scope });
  return hidden ? t("kaeso.share.titleUsageHidden", "Usage") : t("kaeso.share.titleUsage", "{scope} usage", { scope });
}

/** Whether the name the default title has is one the link hides. */
const hidesScope = (kind: ShareKind, project: boolean, hidden: readonly Hideable[]) =>
  kind === "member" ? hidden.includes("members") : project ? hidden.includes("projects") : hidden.includes("organization");

export const titleOf = (c: Choices, kind: ShareKind, project: boolean, scope: string) =>
  c.title ?? defaultTitle(kind, scope, !scope || hidesScope(kind, project, c.hidden));

export const flags = (c: Choices) => ({
  show_costs: c.costs,
  hide_members: c.hidden.includes("members"),
  hide_keys: c.hidden.includes("keys"),
  hide_projects: c.hidden.includes("projects"),
  hide_organization: c.hidden.includes("organization"),
  leave_out: [...c.left],
  audience: c.audience,
  // A link that says what something cost leads with it.
  metric: c.costs ? "cost" : "requests",
});

const inDays = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();
// When the link ends by what is chosen: the page says it to whoever opens it, so the small one does too.
const endOf = (c: Choices, v: SharedView) => (c.expires === "kept" ? (v.expires_at ?? null) : c.expires === NEVER ? null : inDays(c.expires));

export const shownBy = (v: SharedView, c: Choices, title: string, metric = flags(c).metric): SharedView => {
  const hidden: Hidden = {
    costs: !c.costs,
    members: c.hidden.includes("members"),
    keys: c.hidden.includes("keys"),
    projects: c.hidden.includes("projects"),
    organization: c.hidden.includes("organization"),
    parts: c.left,
  };
  return { ...asShown(v, hidden, { title, live: c.live, metric }), expires_at: endOf(c, v) };
};

export const choicesOf = (l: SharedLinkView): Choices => ({
  title: l.title,
  live: l.live,
  costs: l.show_costs,
  hidden: HIDEABLE.filter((h) => l[`hide_${h}`]),
  left: l.leave_out,
  audience: l.audience,
  expires: "kept",
});

export function untilLabel(expiry: Expiry, kept: string | null | undefined): string {
  if (expiry === "kept") return kept ? t("kaeso.share.until", "Until {date}", { date: formatDate(kept) }) : t("kaeso.share.noEnd", "No end date");
  if (expiry === NEVER) return t("kaeso.share.noEnd", "No end date");
  return t("kaeso.share.untilIn", "{count, plural, one {For a day} other {For # days}}, until {date}", { count: expiry, date: formatDate(inDays(expiry)) });
}

export function ShareChoices({
  kind,
  project,
  choices,
  onChange,
  title,
  days,
  costs,
  anyone,
  maxDays,
  kept,
  children,
}: {
  kind: ShareKind;
  project: boolean;
  choices: Choices;
  onChange: (next: Choices) => void;
  title: string;
  /** The days a live link shows. */
  days: number;
  /** Whether the link may show costs. */
  costs: boolean;
  anyone: boolean;
  maxDays: number | null;
  /** When the link that is changed ends. */
  kept?: string | null | undefined;
  children?: ReactNode;
}) {
  // Whoever lets anyone in sees which names the page gives away without looking for it, until they close the part themselves.
  const [open, setOpen] = useState(choices.audience === "anyone");
  const set = (part: Partial<Choices>) => onChange({ ...choices, ...part });
  const expiries: Expiry[] = [
    ...(kept !== undefined ? ["kept" as const] : []),
    ...EXPIRIES.filter((d) => maxDays === null || d <= maxDays),
    ...(maxDays === null && kept !== null ? [NEVER as typeof NEVER] : []),
  ];
  const names: { value: Hideable; label: string }[] = [
    { value: "organization", label: t("kaeso.share.hideOrganization", "The organization's name") },
    ...(project
      ? [{ value: "projects" as const, label: t("kaeso.share.hideProject", "The project's name") }]
      : [{ value: "projects" as const, label: t("kaeso.share.hideProjects", "Project names") }]),
    ...(kind === "project_card" ? [] : [{ value: "members" as const, label: t("kaeso.share.hideMembers", "Member names") }]),
    ...(project && kind !== "project_card" ? [{ value: "keys" as const, label: t("kaeso.share.hideKeys", "Key names") }] : []),
  ];
  const parts = partsOf(kind, project);
  return (
    <div className="flex min-w-0 flex-col gap-16">
      <Select
        label={t("kaeso.share.who", "Who can open it")}
        fullWidth
        value={choices.audience}
        onValueChange={(audience) => {
          if (audience === "anyone" && choices.audience !== "anyone") setOpen(true);
          set({ audience });
        }}
        options={[
          { value: "members", label: t("kaeso.share.members", "Members of this organization") },
          {
            value: "anyone",
            label: t("kaeso.share.anyone", "Anyone with the link"),
            disabled: !anyone,
            ...(anyone ? {} : { description: t("kaeso.share.anyoneOff", "This organization allows links only for its members") }),
          },
        ]}
      />
      <Select
        label={t("kaeso.share.howLong", "How long it works")}
        fullWidth
        value={String(choices.expires)}
        onValueChange={(v) => set({ expires: v === NEVER || v === "kept" ? v : Number(v) })}
        options={expiries.map((d) => ({ value: String(d), label: untilLabel(d, kept) }))}
      />
      {costs && <Switch label={t("kaeso.share.costs", "Show what it cost")} checked={choices.costs} onCheckedChange={(on) => set({ costs: on })} />}
      <Collapsible flush title={t("kaeso.share.more", "Title, names and more")} open={open} onOpenChange={setOpen}>
        <div className="flex flex-col gap-16">
          {parts.length > 0 && (
            <Field label={t("kaeso.share.parts", "What it shows")}>
              <CheckboxGroup
                value={parts.filter((p) => !choices.left.includes(p))}
                onValueChange={(shown) => set({ left: parts.filter((p) => !shown.includes(p)) })}
              >
                {parts.map((p) => (
                  <Checkbox key={p} value={p} label={breakdownTitle(p)} />
                ))}
              </CheckboxGroup>
            </Field>
          )}
          <Field label={t("kaeso.share.names", "Names it shows")}>
            <CheckboxGroup
              value={names.map((n) => n.value).filter((v) => !choices.hidden.includes(v))}
              onValueChange={(shown) => set({ hidden: names.map((n) => n.value).filter((v) => !shown.includes(v)) })}
            >
              {names.map((n) => (
                <Checkbox key={n.value} value={n.value} label={n.label} />
              ))}
            </CheckboxGroup>
          </Field>
          <Input label={t("kaeso.share.linkTitle", "Title")} value={title} onChange={(e) => set({ title: e.target.value })} maxLength={100} />
          {kind !== "budget" && (
            <Select
              label={t("kaeso.share.numbers", "Numbers")}
              fullWidth
              value={choices.live ? "live" : "fixed"}
              onValueChange={(v) => set({ live: v === "live" })}
              options={[
                { value: "live", label: t("kaeso.share.live", "{count, plural, one {Always the last day} other {Always the last # days}}", { count: days }) },
                { value: "fixed", label: t("kaeso.share.fixed", "This period, as it is now") },
              ]}
            />
          )}
        </div>
      </Collapsible>
      {children}
    </div>
  );
}
