import { useState } from "react";
import {
  Avatar,
  Button,
  Dialog,
  Empty,
  Input,
  KeyValue,
  List,
  Meter,
  PortalContainer,
  Sparkline,
  Status,
  Tabs,
  Text,
  ThemeProvider,
  TooltipProvider,
  icons,
  toast,
} from "@logicplanes/kaeso-ui";
import { useFormatters } from "@logicplanes/kaeso-ui/i18n";
import { NOW, keys, usageSeries, type KeyRow } from "~/fixtures/kaeso";
import { DocsLocale, docsText, useDocsLang } from "~/lib/locale";

type State = "active" | "disabled" | "expired";
type Row = Pick<KeyRow, "id" | "name" | "redacted" | "owner" | "lastUsed"> & { state: State };

const KEYS = keys.filter((k): k is KeyRow & { state: State } => k.state !== "archived");
const SPEND = (usageSeries(14)[0]?.points ?? []).map(({ t: day, v: usd }) => ({ day, usd }));
const BUDGET = { spent: 128.4, whole: 200 };

/** A place of Kaeso, built from the library as an app builds it: one can filter, search and create a key in it. */
export default function HomeScene() {
  return (
    <DocsLocale>
      <ThemeProvider>
        <TooltipProvider>
          <PortalContainer>
            <Scene />
          </PortalContainer>
        </TooltipProvider>
      </ThemeProvider>
    </DocsLocale>
  );
}

function Scene() {
  const { lang } = useDocsLang();
  const t = (english: string) => docsText(lang, english);
  const { formatDate, formatRelative, formatUSD } = useFormatters();
  const money = (usd: number) => formatUSD(usd.toFixed(2));
  const whole = (usd: number) => formatUSD(usd.toFixed(2), { decimals: 0 });
  const [rows, setRows] = useState<Row[]>(KEYS);
  const [view, setView] = useState<State | "all">("all");
  const [query, setQuery] = useState("");
  const [opened, setOpened] = useState<string>();
  const words: Record<State, string> = { active: t("Active"), disabled: t("Disabled"), expired: t("Expired") };
  const shown = rows.filter((k) => (view === "all" || k.state === view) && k.name.includes(query.trim().toLowerCase()));
  const used = (k: Row) => (k.lastUsed ? formatRelative(k.lastUsed, NOW, { utc: true }) : t("Never used"));
  const create = (name: string) => {
    setRows([{ id: `key_${rows.length}`, name, redacted: "sk-kso-Nw7Qe1…8c2d", owner: "Ada Okafor", lastUsed: "", state: "active" }, ...rows]);
    setView("all");
    setQuery("");
    toast.success(t("Key created"));
  };
  return (
    <div className="grid overflow-hidden rounded-dialog bg-panel shadow-frame xl:grid-cols-3">
      <div className="min-w-0 pt-16 pb-8 md:pt-24 xl:col-span-2 xl:pb-12">
        <div className="flex items-center gap-4 px-gutter sm:gap-8">
          <Tabs variant="pill" value={view} onValueChange={(next) => setView(next as State | "all")}>
            <Tabs.List aria-label={t("Keys")}>
              <Tabs.Tab value="all">{t("All")}</Tabs.Tab>
              <Tabs.Tab value="active">{words.active}</Tabs.Tab>
              <Tabs.Tab value="expired">{words.expired}</Tabs.Tab>
            </Tabs.List>
          </Tabs>
          <div className="ms-auto hidden w-160 sm:block md:hidden xl:block">
            <Input
              type="search"
              size="sm"
              aria-label={t("Search keys")}
              placeholder={t("Search keys")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onClear={() => setQuery("")}
            />
          </div>
          <div className="ms-auto sm:ms-0 md:ms-auto xl:ms-0">
            <CreateKey t={t} onCreate={create} />
          </div>
        </div>
        <div className="mt-8">
          <List
            density="comfortable"
            onOpen={(item) => setOpened(item.id)}
            aria-label={t("Keys")}
            items={shown.map((k) => ({
              id: k.id,
              title: k.name,
              subtitle: <span className="text-small mono">{k.redacted}</span>,
              leading: <Avatar name={k.owner} size={20} decorative />,
              meta: <Status tone={k.state === "active" ? "success" : "neutral"}>{words[k.state]}</Status>,
              date: used(k),
            }))}
            empty={<Empty size="sm" title={t("No keys match")} />}
          />
        </div>
      </div>
      <KeyDetails
        row={rows.find((k) => k.id === opened)}
        t={t}
        used={used}
        words={words}
        onClose={() => setOpened(undefined)}
        onSwitch={(id, state) => {
          setRows(rows.map((k) => (k.id === id ? { ...k, state } : k)));
          setOpened(undefined);
        }}
      />
      <div className="flex min-w-0 flex-col gap-32 px-gutter pt-16 pb-24 xl:pt-24 xl:hairline-l">
        <Meter
          label={t("Budget")}
          value={BUDGET.spent / BUDGET.whole}
          valueLabel={t("{spent} of {budget}")
            .replace("{spent}", () => whole(BUDGET.spent))
            .replace("{budget}", () => whole(BUDGET.whole))}
          thresholds={[0.8]}
          caption={t("Resets in 12 days")}
        />
        <div className="flex flex-1 flex-col">
          <Text weight="medium">{t("Spend")}</Text>
          <p className="mt-4 flex items-baseline gap-8">
            <span className="text-title-lg font-semibold tabular">{money(SPEND.reduce((sum, { usd }) => sum + usd, 0))}</span>
            <Text variant="small" tone="secondary">
              {t("Last 14 days")}
            </Text>
          </p>
          <div className="mt-auto pt-16">
            <Sparkline
              fluid
              fromZero
              height={148}
              aria-label={t("Spend, last 14 days")}
              values={SPEND.map(({ usd }) => usd)}
              labels={SPEND.map(({ day }) => formatDate(day, { utc: true }))}
              formatValue={money}
            />
          </div>
        </div>
      </div>
    </div>
  );
}

interface KeyDetailsProps {
  row: Row | undefined;
  t: (english: string) => string;
  used: (row: Row) => string;
  words: Record<State, string>;
  onClose: () => void;
  onSwitch: (id: string, state: State) => void;
}

function KeyDetails({ row, t, used, words, onClose, onSwitch }: KeyDetailsProps) {
  // The dialog keeps its key while it leaves.
  const [shown, setShown] = useState(row);
  if (row && row !== shown) setShown(row);
  if (!shown) return null;
  const next = shown.state === "active" ? "disabled" : "active";
  return (
    <Dialog
      open={!!row}
      onOpenChange={(open) => !open && onClose()}
      size="sm"
      title={shown.name}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("Close")}</Button>
          </Dialog.Close>
          {shown.state !== "expired" && (
            <Button variant={next === "disabled" ? "danger-secondary" : "primary"} onClick={() => onSwitch(shown.id, next)}>
              {next === "disabled" ? t("Disable") : t("Enable")}
            </Button>
          )}
        </>
      }
    >
      <KeyValue
        items={[
          { label: t("Key"), value: shown.redacted, mono: true },
          { label: t("Status"), value: <Status tone={shown.state === "active" ? "success" : "neutral"}>{words[shown.state]}</Status> },
          { label: t("Last used"), value: used(shown) },
        ]}
      />
    </Dialog>
  );
}

function CreateKey({ t, onCreate }: { t: (english: string) => string; onCreate: (name: string) => void }) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [asked, setAsked] = useState(false);
  const wanted = name.trim().toLowerCase();
  const submit = () => {
    setAsked(true);
    if (!wanted) return;
    setOpen(false);
    onCreate(wanted);
  };
  const show = () => {
    setName("");
    setAsked(false);
    setOpen(true);
  };
  // On a phone and on a tablet beside the sidebar there is room for the plus alone.
  return (
    <>
      <Button
        className="lg:hidden"
        size="sm"
        variant="primary"
        icon={icons.add}
        aria-label={t("Create key")}
        aria-haspopup="dialog"
        tooltip={false}
        onClick={show}
      />
      <Button className="max-lg:hidden" size="sm" variant="primary" leadingIcon={icons.add} aria-haspopup="dialog" onClick={show}>
        {t("Create key")}
      </Button>
      <Dialog
        open={open}
        onOpenChange={setOpen}
        title={t("Create key")}
        description={t("Applications use this key to call the gateway.")}
        onSubmit={submit}
        footer={
          <>
            <Dialog.Close>
              <Button>{t("Cancel")}</Button>
            </Dialog.Close>
            <Button variant="primary" onClick={submit}>
              {t("Create key")}
            </Button>
          </>
        }
      >
        <Input
          label={t("Name")}
          placeholder="storefront"
          autoFocus
          value={name}
          onChange={(e) => setName(e.target.value)}
          error={asked && !wanted ? t("Give the key a name.") : undefined}
        />
      </Dialog>
    </>
  );
}
