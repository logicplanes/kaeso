import { useState, type ReactNode } from "react";
import {
  Badge,
  Banner,
  Button,
  Checkbox,
  CheckboxGroup,
  Combobox,
  DatePicker,
  Autocomplete,
  Dialog,
  Status,
  Input,
  KeyDisplay,
  Menu,
  Meter,
  StatGroup,
  Tabs,
  PortalContainer,
  Radio,
  RadioGroup,
  Segmented,
  Select,
  Slider,
  Sparkline,
  Stat,
  Switch,
  TagInput,
  Tooltip,
  TooltipProvider,
  Icon,
  icons,
  toast,
  NumberInput,
} from "@logicplanes/kaeso-ui";
import { ToastCapsule } from "@kaeso-ui-src/components/toast/toast";

import { keys } from "~/fixtures/kaeso";
import { DocsLocale, docsText, useDocsLang } from "~/lib/locale";
import { localizedPath } from "~/lib/languages";
import titles from "~/generated/titles.json";

function Cell({ slug, children }: { slug: keyof typeof titles; children: ReactNode }) {
  const title = titles[slug];
  const { lang } = useDocsLang();
  return (
    <section aria-label={title} className="group/cell flex min-h-240 min-w-0 flex-col bg-panel px-gutter py-24 md:min-h-320">
      <a
        href={localizedPath(lang, `/components/${slug}`)}
        className="-mx-6 inline-flex h-24 items-center gap-6 self-start rounded-pill px-6 text-body font-regular text-fg-secondary transition-control hover:text-fg focus-ring"
      >
        {title}
        <Icon icon={icons.arrowRight} size="xs" className="text-fg-tertiary opacity-0 transition-control group-hover/cell:opacity-100" />
      </a>
      <div className="flex min-w-0 flex-1 items-center justify-center py-24">
        <div className="flex w-full max-w-280 flex-col items-center gap-12">{children}</div>
      </div>
    </section>
  );
}

const modelOptions = [
  { value: "gpt-6.2-sol", label: "GPT-6.2 Sol", description: "OpenAI" },
  { value: "gpt-6-luna", label: "GPT-6 Luna", description: "OpenAI" },
  { value: "claude-sonnet-5-6", label: "Claude Sonnet 5.6", description: "Anthropic" },
  { value: "claude-haiku-5-5", label: "Claude Haiku 5.5", description: "Anthropic" },
];

function CreateKey({ t }: { t: (s: string) => string }) {
  const [open, setOpen] = useState(false);
  const create = () => {
    setOpen(false);
    toast.success(t("Key created"));
  };
  return (
    <Dialog
      open={open}
      onOpenChange={setOpen}
      trigger={<Button variant="primary">{t("Create key")}</Button>}
      title={t("Create key")}
      description={t("Applications use this key to call the gateway.")}
      onSubmit={create}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("Cancel")}</Button>
          </Dialog.Close>
          <Button variant="primary" onClick={create} shortcut={["mod", "enter"]}>
            {t("Create key")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-20">
        <Input label={t("Name")} placeholder="checkout-web" autoFocus />
        <Select
          label={t("Expires")}
          options={[
            { value: "never", label: t("Never") },
            { value: "90", label: t("In 90 days") },
          ]}
          defaultValue="90"
          fullWidth
        />
      </div>
    </Dialog>
  );
}

export default function ComponentGrid() {
  return (
    <DocsLocale>
      <PortalContainer>
        <TooltipProvider>
          <Cells />
        </TooltipProvider>
      </PortalContainer>
    </DocsLocale>
  );
}

function Cells() {
  const { lang } = useDocsLang();
  const t = (s: string) => docsText(lang, s);
  const email = (v: string) => (/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(v) ? true : t("“{value}” is not an email address.").replace("{value}", v));
  const retention = [
    { value: "7", label: t("7 days") },
    { value: "30", label: t("30 days") },
    { value: "90", label: t("90 days") },
  ];
  return (
    <>
      <div className="grid grid-cols-1 gap-1 bg-line lg:grid-cols-2 xl:grid-cols-3">
        <Cell slug="button">
          <Button leadingIcon={icons.add}>{t("Create key")}</Button>
          <Button variant="primary" leadingIcon={icons.add}>
            {t("Create key")}
          </Button>
          <Button variant="ghost">{t("Cancel")}</Button>
        </Cell>
        <Cell slug="date-picker">
          <DatePicker aria-label={t("Expires")} defaultValue={new Date(2027, 0, 1)} />
        </Cell>
        <Cell slug="input">
          <Input aria-label={t("Key name")} placeholder="checkout-web" />
          <Input aria-label={t("Monthly budget")} defaultValue="500.00" suffix="USD" />
        </Cell>
        <Cell slug="tag-input">
          <div className="w-full">
            <TagInput
              className="w-full"
              aria-label={t("Invite members")}
              placeholder="name@example.com"
              defaultValue={["lin@northwind.example", "ada@northwind.example"]}
              validate={email}
            />
          </div>
        </Cell>

        <Cell slug="select">
          <div className="w-full">
            <Select aria-label={t("Log retention")} options={retention} defaultValue="30" fullWidth />
          </div>
        </Cell>
        <Cell slug="number-input">
          <div className="w-full">
            <NumberInput aria-label={t("Monthly budget")} defaultValue="1200" unit="USD" step="50" min="0" />
          </div>
        </Cell>
        <Cell slug="autocomplete">
          <div className="w-full">
            <Autocomplete
              className="w-full"
              aria-label={t("Endpoint")}
              leadingIcon={icons.route}
              suggestions={["/v1/responses", "/v1/chat/completions", "/v1/messages", "/v1/embeddings"]}
              placeholder="/v1/…"
            />
          </div>
        </Cell>
        <Cell slug="combobox">
          <div className="w-full">
            <Combobox aria-label={t("Model")} options={modelOptions} placeholder={t("Search models")} emptyText={t("No models match")} />
          </div>
        </Cell>

        <Cell slug="switch">
          <div className="flex flex-col gap-16">
            <Switch label={t("Send budget alerts")} defaultChecked />
            <Switch label={t("Log request content")} />
          </div>
        </Cell>
        <Cell slug="dialog">
          <CreateKey t={t} />
        </Cell>
        <Cell slug="tooltip">
          <div className="flex items-center gap-8">
            <Tooltip content={t("Go to request logs")} shortcut={[["g"], ["l"]]}>
              <Button>{t("Request logs")}</Button>
            </Tooltip>
            <Button size="sm" icon={icons.filter} aria-label={t("Filter")} variant="secondary" />
          </div>
        </Cell>
        <Cell slug="menu">
          <Menu>
            <Menu.Trigger>
              <Button trailingIcon={icons.chevronDown}>{t("Key actions")}</Button>
            </Menu.Trigger>
            <Menu.Content>
              <Menu.Item icon={icons.edit}>{t("Rename")}</Menu.Item>
              <Menu.Item icon={icons.copy}>{t("Copy key id")}</Menu.Item>
              <Menu.Item icon={icons.limit}>{t("Edit limits")}</Menu.Item>
              <Menu.Separator />
              <Menu.Item icon={icons.delete} variant="danger">
                {t("Archive key")}
              </Menu.Item>
            </Menu.Content>
          </Menu>
        </Cell>

        <Cell slug="segmented">
          <Segmented
            aria-label={t("Period")}
            defaultValue="7d"
            options={[
              { value: "24h", label: "24h" },
              { value: "7d", label: "7d" },
              { value: "30d", label: "30d" },
              { value: "90d", label: "90d" },
            ]}
          />
        </Cell>
        <Cell slug="tabs">
          <Tabs variant="pill" defaultValue="all">
            <Tabs.List aria-label={t("Keys")}>
              <Tabs.Tab value="all" count={6}>
                {t("All")}
              </Tabs.Tab>
              <Tabs.Tab value="active" count={3}>
                {t("Active")}
              </Tabs.Tab>
              <Tabs.Tab value="disabled">{t("Disabled")}</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        </Cell>
        <Cell slug="checkbox">
          <CheckboxGroup defaultValue={["text", "image"]} aria-label={t("Input types")}>
            <Checkbox value="text" label={t("Text")} />
            <Checkbox value="image" label={t("Images")} />
            <Checkbox value="pdf" label="PDF" />
          </CheckboxGroup>
        </Cell>
        <Cell slug="radio">
          <RadioGroup defaultValue="30" aria-label={t("Retention")}>
            <Radio value="7" label={t("7 days")} />
            <Radio value="30" label={t("30 days")} />
            <Radio value="90" label={t("90 days")} />
          </RadioGroup>
        </Cell>

        <Cell slug="slider">
          <div className="w-full">
            <Slider aria-label={t("Alert threshold")} defaultValue={80} formatValue={(v) => `${v}%`} />
          </div>
        </Cell>
        <Cell slug="meter">
          <div className="w-full">
            <Meter label={t("Monthly budget")} value={0.642} valueLabel={t("$32.10 of $50.00")} thresholds={[0.8]} caption={t("Resets in 12 days")} />
          </div>
        </Cell>
        <Cell slug="status">
          <div className="flex flex-col items-start gap-8">
            <Status tone="success">{t("Active")}</Status>
            <Status tone="warning">{t("Expiring")}</Status>
            <Status tone="danger">{t("Disabled")}</Status>
          </div>
        </Cell>
        <Cell slug="stat">
          <div className="flex w-full flex-col gap-16">
            <StatGroup variant="row">
              <Stat value={t("12,480")} unit={t("requests")} />
              <Stat value={t("$184.20")} unit={t("spend")} />
            </StatGroup>
            <Sparkline fluid aria-label={t("Requests over 14 days, rising")} values={[12, 18, 15, 22, 28, 26, 34, 31, 36, 40, 38, 44, 47, 52]} />
          </div>
        </Cell>

        <Cell slug="badge">
          <div className="flex flex-wrap items-center justify-center gap-8">
            <Badge>Inference</Badge>
            <Badge tone="success">{t("Active")}</Badge>
            <Badge tone="warning">{t("Expiring")}</Badge>
            <Badge tone="danger">{t("Failed")}</Badge>
          </div>
        </Cell>
        <Cell slug="banner">
          <div className="w-full">
            <Banner tone="warning">{t("This key expires in 5 days.")}</Banner>
          </div>
        </Cell>
        <Cell slug="toast">
          <ToastCapsule title={t("Key disabled")} action={t("Undo")} />
          <ToastCapsule tone="success" title={t("Provider saved")} />
        </Cell>
        <Cell slug="key-display">
          <div className="flex flex-col gap-12">
            {keys.slice(0, 2).map((k) => (
              <KeyDisplay key={k.id} redacted={k.redacted} state={k.state} access={k.access} />
            ))}
          </div>
        </Cell>
      </div>
    </>
  );
}
