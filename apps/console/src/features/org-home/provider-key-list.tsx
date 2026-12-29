import type { ReactNode } from "react";
import { Badge, Button, List, Meter, ProviderBadge, Skeleton, Status, Text, VisuallyHidden, icons, type ListItemData } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { useMediaQuery } from "@logicplanes/kaeso-ui/utils";
import type { CredentialView } from "~/api/generated/types";
import type { Money } from "~/format/currency";
import { textWidth } from "~/format/text-width";
import { t } from "~/i18n";
import { UsageCost } from "~/kaeso/media-usage";
import { keyTitle, type Providers } from "~/kaeso/providers";
import { usePhone } from "~/shell/use-phone";
import { stopped } from "./key-state";
import { ending, idle, needs, serves, signsIn, together, whenAlone, type KeyGroup, type Usage } from "./provider-key-facts";

const KEY = { min: 136, max: 296 };
// In a wide window the key would stand too far from its provider to be read as one line.
const WIDE_ROOM = 320;
// One width for the heading and the values, or the longest of them would move the columns before it.
const LAST_USED = "w-112 text-right";
const AMOUNT = "min-w-96 text-right whitespace-nowrap";

/** What a key cost in the period: quiet where it was used and cost nothing, a dash where it wasn't used at all. */
export function KeyCost({ keys, usage, money, quiet }: { keys: readonly CredentialView[]; usage: Usage; money: Money; quiet?: boolean }) {
  const row = together(keys, usage);
  if (!row)
    return (
      <Text tone="tertiary">
        <span aria-hidden>–</span>
        <VisuallyHidden>{t("orgHome.noRequestsIn30Days", "No requests in 30 days")}</VisuallyHidden>
      </Text>
    );
  const free = Number(row.converted_cost) === 0;
  return row.unpriced === 0 && (free || quiet) ? (
    <Text tone={free ? "tertiary" : "secondary"} tabular>
      {money.period(free ? "0" : row.converted_cost)}
    </Text>
  ) : (
    <UsageCost row={row} money={money} />
  );
}

/** A provider's part of the money, against the one that costs most: seen before any figure is read, which says it for a screen reader. */
const Part = ({ of }: { of: number }) => (
  // Its room stays also without it, so no column moves as a search leaves other rows.
  <span aria-hidden className="hidden w-96 shrink-0 xl:block">
    {of > 0 && <Meter tone="neutral" value={of} />}
  </span>
);

export interface ProviderKeyListProps {
  /** Every key, also those a search leaves out: the columns are as wide as all of them need. */
  all: readonly KeyGroup[];
  groups: readonly KeyGroup[];
  providers: Providers;
  orgName: string | undefined;
  /** Without costs, for who may not see them or when they couldn't load, their column isn't there; `null` while they are on their way. */
  usage: Usage | null | undefined;
  money: Money;
  /** The start of the period the costs are of. */
  from: string;
  loading: boolean;
  activeId: string | undefined;
  onOpen: (key: string) => void;
  /** Replaces the key or signs in again, for who may. */
  onRepair: ((key: CredentialView) => void) | undefined;
  /** Who can do it instead. */
  whoRepairs: string;
  menu: (key: CredentialView) => ReactNode;
  empty: ReactNode;
}

export function ProviderKeyList({
  all,
  groups,
  providers,
  orgName,
  usage,
  money,
  from,
  loading,
  activeId,
  onOpen,
  onRepair,
  whoRepairs,
  menu,
  empty,
}: ProviderKeyListProps) {
  const phone = usePhone();
  const wide = useMediaQuery("(min-width: 1680px)");
  // From here on a key has a column of its own. Before that it shares a line with the row's badges, which would push its name out.
  const columned = useMediaQuery("(min-width: 1440px)");
  const cost = (g: KeyGroup) => (usage ? Number(together(g.every, usage)?.converted_cost ?? 0) : 0);
  const costs = all.map(cost);
  const most = Math.max(0, ...costs);
  const compares = costs.filter((c) => c > 0).length > 1;
  // A name says nothing where the provider's only key has the organization's own.
  const named = (k: CredentialView, of: number) => of > 1 || k.name.trim() !== orgName?.trim();
  const words = all.flatMap((g) =>
    g.keys.map((k) => (g.every.length > 1 || !named(k, g.every.length) ? ending(k, providers) : `${k.name}  ${ending(k, providers)}`)),
  );
  const keyWidth = Math.min(KEY.max, Math.max(KEY.min, ...words.map((w) => Math.ceil(textWidth(w))))) + (wide ? WIDE_ROOM : 0);

  const end = (k: CredentialView) => (
    <Text variant="small" tone={k.last_used_at ? "secondary" : "tertiary"} tabular className={phone ? undefined : LAST_USED}>
      {phone ? used(k) : k.last_used_at ? whenAlone(k.last_used_at) : t("common.never", "Never")}
    </Text>
  );
  // Under their provider's sum the keys' own amounts step back.
  const amount = (keys: readonly CredentialView[], quiet = false) =>
    usage === undefined ? undefined : usage === null ? (
      // In a line of text, so what stands under it doesn't move as the figure comes.
      <Text>
        <Skeleton shape="word" className="w-48" />
      </Text>
    ) : (
      <KeyCost keys={keys} usage={usage} money={money} quiet={quiet} />
    );
  const repair = (k: CredentialView) =>
    onRepair &&
    !!stopped(k) && (
      <Button
        size={phone ? "md" : "xs"}
        aria-label={t("orgHome.repairNamed", "{action}: {title}", { action: repairWord(k), title: keyTitle(k, providers) })}
        onClick={() => onRepair(k)}
      >
        {repairWord(k)}
      </Button>
    );
  const state = (k: CredentialView) => {
    const why = needs(k);
    return (
      why && (
        <Status tone="warning" size="sm" {...(onRepair ? {} : { hint: whoRepairs })}>
          {why}
        </Status>
      )
    );
  };
  const ends = (k: CredentialView) => (
    // Its other typeface would make the line a pixel higher than its neighbours'.
    <Text mono={!signsIn(k)} variant="small" tone="tertiary" className="-my-1 inline-block">
      {ending(k, providers)}
    </Text>
  );
  const hiddenName = (k: CredentialView, of: number) => !named(k, of) && <VisuallyHidden>{k.name} </VisuallyHidden>;

  const row = (k: CredentialView, g: KeyGroup): ListItemData => {
    const under = g.every.length > 1;
    const only = serves(k);
    const mark = under ? <span className="w-28" /> : <ProviderBadge provider={g.provider} size="lg" decorative />;
    const title = under ? k.name : providers.name(g.provider);
    const tone = idle(k, from) && !stopped(k) ? "secondary" : "default";
    const base = { id: k.id, textValue: keyTitle(k, providers), leading: mark };
    const provider = under && <VisuallyHidden>{providers.name(g.provider)} </VisuallyHidden>;
    if (phone)
      return {
        ...base,
        title: (
          <Text variant="touch" weight={under ? "regular" : "medium"} tone={tone} className="block wrap-anywhere whitespace-normal">
            {provider}
            <span>{title}</span>
          </Text>
        ),
        // One thing, the one that matters most; the sheet has the others.
        subtitle: (
          <span className="block wrap-anywhere whitespace-normal">
            {hiddenName(k, g.every.length)}
            {state(k) || only || (under && k.is_default ? t("orgHome.default", "Default") : !under && named(k, g.every.length) ? k.name : ends(k))}
          </span>
        ),
        // The button takes the place of the figures, or this row's alone would stand out of their line; the sheet has them.
        ...(onRepair && stopped(k) ? { actions: repair(k) } : { meta: amount([k], under), date: end(k) }),
      };
    return {
      ...base,
      title: (
        <Text weight={under ? "regular" : "medium"} truncate tone={tone}>
          {provider}
          <span>{title}</span>
        </Text>
      ),
      ...(stopped(k) || only || (under && k.is_default)
        ? {
            badges: (
              <>
                {state(k)}
                {repair(k)}
                {/* What a refused key needs comes first, and its name stays: whom it serves is in its sheet too. */}
                {only && (stopped(k) && !columned ? <VisuallyHidden>{only}</VisuallyHidden> : <Badge className="max-w-200">{only}</Badge>)}
                {under && k.is_default && (
                  <Text variant="small" tone="tertiary">
                    {t("orgHome.default", "Default")}
                  </Text>
                )}
              </>
            ),
          }
        : {}),
      column: (
        <span className="flex min-w-0 items-baseline gap-8">
          {!under && named(k, g.every.length) && (
            <Text variant="small" tone="inherit" truncate>
              {k.name}
            </Text>
          )}
          {hiddenName(k, g.every.length)}
          <span className="shrink-0">{ends(k)}</span>
        </span>
      ),
      date: under ? amount([k], true) : figure(g),
      end: (
        <span className="flex items-center gap-12">
          {end(k)}
          <span className="flex w-28 justify-end">{menu(k)}</span>
        </span>
      ),
    };
  };
  const figure = (g: KeyGroup) =>
    usage === undefined ? undefined : (
      <span className="flex items-center justify-end gap-16">
        <Part of={compares ? cost(g) / most : 0} />
        <span className={AMOUNT}>{amount(g.every)}</span>
      </span>
    );
  const items = groups.flatMap((g): ListItemData[] =>
    g.every.length < 2
      ? g.keys.map((k) => row(k, g))
      : [
          {
            id: `provider:${g.provider}`,
            opens: false,
            textValue: providers.name(g.provider),
            leading: <ProviderBadge provider={g.provider} size="lg" decorative />,
            title: phone ? (
              <Text variant="touch" weight="medium">
                {providers.name(g.provider)}
              </Text>
            ) : (
              <Text weight="medium">{providers.name(g.provider)}</Text>
            ),
            ...(phone
              ? { subtitle: count(g), meta: amount(g.every) }
              : {
                  badges: (
                    <Text variant="small" tone="tertiary">
                      {count(g)}
                    </Text>
                  ),
                  date: figure(g),
                }),
          },
          ...g.keys.map((k) => row(k, g)),
        ],
  );
  const costHead = usage === undefined ? undefined : t("orgHome.cost30Days", "Cost, 30 days");
  return (
    <List
      aria-label={t("orgHome.providerKeys", "Provider keys")}
      // A list that stands by name and then turns by cost would move a key from under the pointer.
      items={loading ? [] : items}
      columnWidth={keyWidth}
      loading={loading}
      ghost={{ leading: true, subtitle: phone, date: usage !== undefined, end: !phone }}
      headings={{
        title: t("common.provider", "Provider"),
        column: t("orgHome.key", "Key"),
        date: costHead && (
          <span className="flex justify-end gap-16">
            <span aria-hidden className="hidden w-96 xl:block" />
            <span className={AMOUNT}>{costHead}</span>
          </span>
        ),
        // The rows' menus stand after it.
        end: (
          <span className="flex gap-12">
            <span className={LAST_USED}>{t("common.lastUsed", "Last used")}</span>
            <span aria-hidden className="w-28" />
          </span>
        ),
        phone: costHead,
      }}
      activeRowId={activeId}
      onOpen={(item) => onOpen(item.id)}
      empty={empty}
    />
  );
}

const count = ({ keys, every }: KeyGroup) =>
  keys.length < every.length
    ? t("orgHome.keyCountOf", "{shown} of {count, plural, one {# key} other {# keys}}", { shown: keys.length, count: every.length })
    : t("orgHome.keyCount", "{count, plural, one {# key} other {# keys}}", { count: every.length });

const used = (k: CredentialView) =>
  k.last_used_at ? t("keys.used", "Used {when}", { when: formatRelative(k.last_used_at) }) : t("keys.neverUsed", "Never used");

export const repairWord = (k: CredentialView) => (signsIn(k) ? t("orgHome.signInAgain", "Sign in again") : t("orgHome.replace", "Replace"));

export const repairIcon = (k: CredentialView) => (signsIn(k) ? icons.session : icons.providerKey);
