import { Fragment, useMemo, useRef, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  AlertDialog,
  Badge,
  Banner,
  Button,
  Checkbox,
  CheckboxGroup,
  Dialog,
  DialogScope,
  Empty,
  Field,
  Input,
  KeyValue,
  Link,
  List,
  MODEL_SERVER_SITES,
  Menu,
  ProviderBadge,
  ProviderPicker,
  Section,
  Select,
  Sheet,
  Skeleton,
  StepDialog,
  Switch,
  Text,
  icons,
  useStepDialog,
  type ListItemData,
} from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import type { ApiError } from "~/api/errors";
import type {
  AnotherFormat,
  CustomAuthView,
  CustomProviderDetect,
  CustomProviderDetection,
  CustomProviderView,
  DecisionsApiSettings,
  DecisionsFormat,
  EmbeddingsDialect,
  GenerationDialect,
  ImagePlacement,
  MediaApi,
  ServerKind,
  ServerView,
} from "~/api/generated/types";
import { customProviderServersQuery, customProvidersQuery } from "~/api/queries/custom-providers";
import { modelCatalogues } from "~/api/queries/invalidation";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights } from "~/auth/session";
import { docsPage } from "~/format/docs";
import { dialectLabel } from "~/format/labels";
import { CodeText } from "~/kaeso/code-text";
import { serverMark } from "~/kaeso/providers";
import { LoadFailed } from "~/features/org/load-failed";
import { toast } from "~/shell/toast";
import { usePhone } from "~/shell/use-phone";
import { locale, t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

const GENERATIONS: GenerationDialect[] = ["openai_chat", "openai_responses", "anthropic_messages"];
const COUNTING = new Set<GenerationDialect>(["openai_responses", "anthropic_messages"]);
const AUTHS: CustomAuthView[] = ["bearer", "x_api_key", "none"];
const MEDIA: MediaApi[] = ["images", "speech", "transcriptions", "videos"];
const MEDIA_ORDER: MediaApi[] = [...MEDIA, "decisions"];
const DECISION_FORMATS: DecisionsFormat[] = ["system_one", "openai_decisions"];
const PLACEMENTS: ImagePlacement[] = ["assets", "state", "root", "none"];
const DEFAULT_PATHS: Record<DecisionsFormat, string> = { system_one: "/v1/systemone", openai_decisions: "/v1/decisions" };

function placementLabel(p: ImagePlacement): string {
  switch (p) {
    case "assets":
      return t("orgHome.custom.decisions.assets", "In an assets map");
    case "state":
      return t("orgHome.custom.decisions.state", "In the state");
    case "root":
      return t("orgHome.custom.decisions.root", "In an images list");
    case "none":
      return t("orgHome.custom.decisions.none", "No images");
  }
}

function placementHint(p: ImagePlacement): string {
  switch (p) {
    case "assets":
      return t("orgHome.custom.decisions.assetsHint", "As TypeSafe takes them, each image named where it is used.");
    case "state":
      return t("orgHome.custom.decisions.stateHint", "As OpenRouter and Perplexity take them, as image parts in the state.");
    case "root":
      return t("orgHome.custom.decisions.rootHint", "As Cloudflare, vLLM and llama.cpp take them, in a top-level images list.");
    case "none":
      return t("orgHome.custom.decisions.noneHint", "The server takes text only; Kaeso refuses requests with images.");
  }
}

function mediaLabel(m: MediaApi): string {
  switch (m) {
    case "images":
      return t("orgHome.custom.media.images", "Serves images");
    case "speech":
      return t("orgHome.custom.media.speech", "Serves speech");
    case "transcriptions":
      return t("orgHome.custom.media.transcriptions", "Serves transcriptions");
    case "videos":
      return t("orgHome.custom.media.videos", "Serves videos");
    case "decisions":
      return t("orgHome.custom.media.decisions", "Serves decisions");
  }
}

function mediaHint(m: MediaApi): string {
  switch (m) {
    case "images":
      return t("orgHome.custom.media.imagesHint", "In OpenAI's Images API format, at /v1/images/generations and /v1/images/edits.");
    case "speech":
      return t("orgHome.custom.media.speechHint", "In OpenAI's speech format, at /v1/audio/speech.");
    case "transcriptions":
      return t("orgHome.custom.media.transcriptionsHint", "In OpenAI's format, at /v1/audio/transcriptions and /v1/audio/translations.");
    case "videos":
      return t("orgHome.custom.media.videosHint", "In OpenAI's Videos API format, at /v1/videos.");
    case "decisions":
      return t("orgHome.custom.media.decisionsHint", "In System One's or OpenAI's Decisions format, at the path you set.");
  }
}
const OTHER = "other";

function useServers(org: string): ServerView[] {
  return useQuery(customProviderServersQuery(org)).data ?? [];
}

const serverName = (servers: readonly ServerView[], server: string | null | undefined) => servers.find((x) => x.server === server)?.name;

/** The software a custom provider runs, with its mark, its name and its own site. */
function ServerSoftware({ servers, server }: { servers: readonly ServerView[]; server: string | null | undefined }) {
  const known = servers.find((s) => s.server === server);
  const mark = serverMark(known?.server);
  const site = mark && MODEL_SERVER_SITES[mark];
  if (!known || !site) return null;
  return (
    <div className="flex min-w-0 items-center gap-12">
      <ProviderBadge provider={`custom:${known.server}`} mark={mark} size="page" decorative />
      <span className="flex min-w-0 flex-col">
        <Link href={site} variant="standalone" external className="max-w-full">
          {known.name}
        </Link>
        <Text variant="small" tone="secondary" truncate>
          {new URL(site).host.replace(/^www\./, "")}
        </Text>
      </span>
    </div>
  );
}

function serverOptions(servers: readonly ServerView[]) {
  return [
    ...servers.map((s) => ({
      value: s.server as string,
      textValue: s.name,
      label: <ProviderBadge provider={`custom:${s.server}`} mark={serverMark(s.server)} name={s.name} size="sm" withName />,
    })),
    { value: OTHER, textValue: t("orgHome.custom.otherServer", "Other server or proxy"), label: t("orgHome.custom.otherServer", "Other server or proxy") },
  ];
}

function authLabel(auth: CustomAuthView): string {
  switch (auth) {
    case "bearer":
      return t("orgHome.custom.auth.bearer", "Bearer token");
    case "x_api_key":
      return t("orgHome.custom.auth.xApiKey", "x-api-key header");
    case "none":
      return t("orgHome.custom.auth.none", "No key");
  }
}

function authHint(auth: CustomAuthView): string {
  switch (auth) {
    case "bearer":
      return t("orgHome.custom.auth.bearerHint", "Sent as Authorization: Bearer, as OpenAI-compatible servers expect.");
    case "x_api_key":
      return t("orgHome.custom.auth.xApiKeyHint", "Sent as x-api-key, as Anthropic-compatible servers expect.");
    case "none":
      return t("orgHome.custom.auth.noneHint", "Requests go out without a key, for a server on your own network.");
  }
}

export function idFromName(name: string): string {
  return name
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40)
    .replace(/-+$/g, "");
}

function usage(p: CustomProviderView): string {
  const { keys, models } = p.in_use;
  if (!keys && !models) return t("orgHome.custom.unused", "Not used yet");
  return t("orgHome.custom.usage", "{keys, plural, one {# key} other {# keys}} · {models, plural, one {# model} other {# models}}", { keys, models });
}

export function deleteConsequence(p: CustomProviderView): ReactNode {
  const { keys, models, projects } = p.in_use;
  const name = <Named>{p.name}</Named>;
  if (!keys && !models) return tRich("orgHome.custom.deleteUnused", "Nothing uses {name} yet; requests are not affected.", { name });
  return tRich(
    "orgHome.custom.deleteUsed",
    "{name} is deleted with its {keys, plural, one {# key} other {# keys}} and {models, plural, one {# model} other {# models}} in {projects, plural, one {# project} other {# projects}}; requests to them fail.",
    { name, keys, models, projects },
  );
}

const ADDRESS_WIDTH = 280;
// One width for the heading and the values, with room before it.
const IN_USE = "w-160 text-right";

const addressText = (url: string) => url.replace(/^https:\/\//, "").replace(/\/$/, "");

function CustomProviderFacts({
  p,
  servers,
  replaces,
  onEdit,
}: {
  p: CustomProviderView;
  servers: readonly ServerView[];
  replaces: ReactNode;
  onEdit?: (() => void) | undefined;
}) {
  const name = serverName(servers, p.server);
  const mark = serverMark(p.server);
  const site = mark && MODEL_SERVER_SITES[mark];
  const software =
    name && site ? (
      <Link href={site} external>
        {name}
      </Link>
    ) : (
      name
    );
  const more = p.more_formats ?? [];
  const also = [
    p.embeddings && t("orgHome.custom.media.embeddings", "Serves embeddings"),
    p.count_tokens || more.some((m) => m.count_tokens) ? t("orgHome.custom.countTokens", "Counts tokens") : null,
    ...p.media.map(mediaLabel),
  ].filter((x) => !!x);
  return (
    <div className="flex flex-col gap-32">
      {replaces && <div>{replaces}</div>}
      <Section
        title={t("orgHome.custom.connection", "Connection")}
        spacing="none"
        actions={
          onEdit && (
            <Button size="sm" onClick={onEdit}>
              {t("common.edit", "Edit")}
            </Button>
          )
        }
      >
        <KeyValue
          items={[
            ...(software ? [{ label: t("orgHome.custom.server", "Server"), value: software }] : []),
            { label: t("orgHome.custom.baseUrl", "Base URL"), value: p.base_url, copy: p.base_url },
            { label: t("orgHome.custom.format", "API format"), value: dialectLabel(p.generation) },
            ...(more.length ? [{ label: t("orgHome.custom.moreFormats", "Other API formats"), value: formatNames(more.map((m) => m.format)) }] : []),
            { label: t("orgHome.custom.sentAs", "Key sent as"), value: authLabel(p.auth) },
          ]}
        />
      </Section>
      {also.length > 0 && (
        <Section title={t("orgHome.custom.also", "Also")} spacing="none">
          <ul className="flex flex-col gap-8">
            {also.map((what) => (
              <li key={what}>
                <Text>{what}</Text>
              </li>
            ))}
          </ul>
        </Section>
      )}
      <Section title={t("orgHome.custom.inUse", "In use")} spacing="none">
        <Text>{usage(p)}</Text>
      </Section>
    </div>
  );
}

export function CustomProvidersTab({
  org,
  adding,
  onAddingChange,
  opened,
  onOpen,
}: {
  org: string;
  adding: boolean;
  onAddingChange: (adding: boolean) => void;
  opened: string | undefined;
  onOpen: (provider: string | undefined) => void;
}) {
  const rights = useOrgRights(org);
  const canManage = rights.has("providers.custom.manage");
  const list = useQuery(customProvidersQuery(org));
  const servers = useServers(org);
  const [editing, setEditing] = useState<CustomProviderView | null>(null);
  const [deleting, setDeleting] = useState<CustomProviderView | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const rows = useMemo(() => list.data ?? [], [list.data]);

  const phone = usePhone();
  const remove = (p: CustomProviderView) => {
    setDeleting(p);
    setDeleteOpen(true);
  };
  const menu = (p: CustomProviderView) =>
    canManage && (
      <Menu>
        <Menu.Trigger>
          <Button variant="ghost" icon={icons.more} aria-label={t("orgHome.custom.actionsFor", "Actions for {name}", { name: p.name })} size="xs" />
        </Menu.Trigger>
        <Menu.Content align="end">
          <Menu.Item icon={icons.edit} onClick={() => setEditing(p)}>
            {t("common.edit", "Edit")}
          </Menu.Item>
          <Menu.Item icon={icons.delete} variant="danger" onClick={() => remove(p)}>
            {t("common.delete", "Delete")}
          </Menu.Item>
        </Menu.Content>
      </Menu>
    );
  const replaces = (p: CustomProviderView) =>
    p.hides_built_in && (
      <Badge
        tone="warning"
        hint={t("orgHome.custom.hidesHint", "Kaeso now has a built-in {name} with this id; this organization keeps using its own.", {
          name: p.hides_built_in,
        })}
      >
        {t("orgHome.custom.hides", "Replaces {name}", { name: p.hides_built_in })}
      </Badge>
    );
  const inUse = (p: CustomProviderView) => (
    <Text variant="small" tone={p.in_use.keys || p.in_use.models ? "secondary" : "tertiary"} {...(phone ? {} : { truncate: true, className: IN_USE })}>
      {usage(p)}
    </Text>
  );
  const row = (p: CustomProviderView): ListItemData => {
    const base = { id: p.id, textValue: p.name, leading: <ProviderBadge provider={`custom:${p.id}`} mark={serverMark(p.server)} size="lg" decorative /> };
    if (phone)
      return {
        ...base,
        title: (
          <Text variant="touch" weight="medium" className="block wrap-anywhere whitespace-normal">
            {p.name}
          </Text>
        ),
        subtitle: (
          <span className="flex min-w-0 flex-col items-start gap-4">
            <span className="wrap-anywhere whitespace-normal">
              {addressText(p.base_url)
                .split(/(?=:\d)/)
                .map((part, i) => (
                  <Fragment key={part}>
                    {i > 0 && <wbr />}
                    {part}
                  </Fragment>
                ))}
            </span>
            {replaces(p)}
          </span>
        ),
        date: inUse(p),
      };
    // A name that says it already, such as "vLLM cluster", needs no second word for it.
    const runs = serverName(servers, p.server);
    const software = runs && !p.name.toLocaleLowerCase().includes(runs.toLocaleLowerCase()) ? runs : undefined;
    return {
      ...base,
      title: p.name,
      badges: (
        <>
          <Text variant="small" tone="tertiary" mono>
            {p.id}
          </Text>
          {software && (
            <Text variant="small" tone="tertiary">
              {software}
            </Text>
          )}
          {replaces(p)}
        </>
      ),
      column: (
        <Text variant="small" tone="inherit" truncate>
          {addressText(p.base_url)}
        </Text>
      ),
      date: dialectLabel(p.generation),
      end: (
        <span className="flex items-center gap-12">
          {inUse(p)}
          {canManage && <span className="flex w-28 justify-end">{menu(p)}</span>}
        </span>
      ),
    };
  };
  const current = rows.find((p) => p.id === opened);
  const failed = list.isError && rows.length === 0;

  return (
    <>
      {failed ? (
        <LoadFailed query={list} title={t("orgHome.custom.failed", "The custom providers couldn't load")} />
      ) : (
        <List
          aria-label={t("orgHome.customProviders", "Custom providers")}
          items={rows.map(row)}
          loading={list.isPending}
          columnWidth={ADDRESS_WIDTH}
          ghost={{ leading: true, subtitle: phone, end: !phone }}
          headings={{
            title: t("common.provider", "Provider"),
            column: t("orgHome.custom.baseUrl", "Base URL"),
            date: t("orgHome.custom.format", "API format"),
            end: (
              <span className="flex gap-12">
                <span className={IN_USE}>{t("orgHome.custom.inUse", "In use")}</span>
                {canManage && <span aria-hidden className="w-28" />}
              </span>
            ),
          }}
          activeRowId={opened}
          onOpen={(item) => onOpen(item.id)}
          empty={
            <Empty
              icon={icons.provider}
              title={t("orgHome.custom.empty", "No custom providers yet")}
              description={t("orgHome.custom.emptyHint", "Add a self-hosted server or an internal proxy that speaks an API format Kaeso knows.")}
              actions={
                <>
                  {canManage && (
                    <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => onAddingChange(true)}>
                      {t("orgHome.custom.add", "Add custom provider")}
                    </Button>
                  )}
                  <Link variant="action" href={docsPage("/console/custom-providers")} external>
                    {t("orgHome.custom.about", "Read about custom providers")}
                  </Link>
                </>
              }
            />
          }
        />
      )}
      <Sheet
        open={!!opened}
        onOpenChange={(o) => !o && onOpen(undefined)}
        modal={false}
        size="md"
        title={
          current ? (
            <span className="flex min-w-0 items-center gap-12">
              <ProviderBadge provider={`custom:${current.id}`} mark={serverMark(current.server)} size="lg" decorative />
              <span className="min-w-0">{current.name}</span>
            </span>
          ) : (
            t("orgHome.custom.one", "Custom provider")
          )
        }
        {...(current ? { subtitle: current.id, actions: menu(current) } : {})}
      >
        {current ? (
          <CustomProviderFacts p={current} servers={servers} replaces={replaces(current)} {...(canManage ? { onEdit: () => setEditing(current) } : {})} />
        ) : list.isPending ? (
          <Skeleton announce shape="fields" />
        ) : failed ? (
          <LoadFailed size="md" query={list} title={t("orgHome.custom.failed", "The custom providers couldn't load")} />
        ) : (
          <Empty size="md" icon={icons.provider} title={t("orgHome.custom.gone", "This provider isn't here anymore.")} />
        )}
      </Sheet>
      {adding && <AddCustomProviderDialog org={org} onClose={() => onAddingChange(false)} />}
      {editing && <CustomProviderDialog org={org} editing={editing} onClose={() => setEditing(null)} />}
      {deleting && (
        <DialogScope open={deleteOpen}>
          <DeleteProviderDialog
            org={org}
            provider={deleting}
            open={deleteOpen}
            onOpenChange={setDeleteOpen}
            onDeleted={() => opened === deleting.id && onOpen(undefined)}
          />
        </DialogScope>
      )}
    </>
  );
}

function DeleteProviderDialog({
  org,
  provider,
  open,
  onOpenChange,
  onDeleted,
}: {
  org: string;
  provider: CustomProviderView;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onDeleted: () => void;
}) {
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/custom-providers/{provider}", {
        params: { path: { org, provider: provider.id }, header: { "If-Match": `"${provider.revision}"` } },
      });
    },
    invalidates: [["orgs", org, "custom-providers"], ["orgs", org, "providers"], ["orgs", org, "credentials"], modelCatalogues],
    onSuccess: () => {
      onOpenChange(false);
      onDeleted();
      toast(t("orgHome.custom.deleted", "{name} deleted", { name: provider.name }));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("orgHome.custom.deleteQuestion", "Delete custom provider?")}
      description={deleteConsequence(provider)}
      confirmLabel={t("orgHome.custom.delete", "Delete provider")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}

interface Draft {
  name: string;
  id: string;
  idTouched: boolean;
  base_url: string;
  auth: CustomAuthView;
  generation: GenerationDialect;
  embeddings: boolean;
  more: GenerationDialect[];
  /** The formats it counts tokens in. */
  counts: GenerationDialect[];
  server: ServerKind | null;
  media: MediaApi[];
  decisions: { format: DecisionsFormat; path: string; media: ImagePlacement };
}

const formatNames = (formats: readonly GenerationDialect[]) => new Intl.ListFormat(locale(), { type: "unit" }).format(formats.map(dialectLabel));

function draftOf(p: CustomProviderView | CustomProviderDetection, idTouched: boolean): Draft {
  const more = p.more_formats ?? [];
  return {
    name: p.name,
    id: p.id,
    idTouched,
    base_url: p.base_url,
    auth: p.auth,
    generation: p.generation,
    embeddings: !!p.embeddings,
    more: more.map((m) => m.format),
    counts: [...(p.count_tokens ? [p.count_tokens] : []), ...more.filter((m) => m.count_tokens).map((m) => m.format)],
    server: p.server ?? null,
    media: [...p.media],
    decisions: decisionsOf("decisions" in p ? p.decisions : null),
  };
}

function decisionsOf(d: CustomProviderView["decisions"]): Draft["decisions"] {
  return d ? { format: d.format, path: d.path, media: d.media ?? "assets" } : { format: "system_one", path: DEFAULT_PATHS.system_one, media: "assets" };
}

function draftProblem(d: Draft): string | undefined {
  if (!d.name.trim()) return t("orgHome.custom.nameNeeded", "Give the provider a name");
  if (!/^[a-z0-9]+(-[a-z0-9]+)*$/.test(d.id)) return t("orgHome.custom.idNeeded", "Give the provider an id of lowercase letters, digits and hyphens");
  if (!/^https?:\/\/\S+$/.test(d.base_url.trim())) return t("orgHome.custom.urlNeeded", "Give the base URL, starting with https://");
  if (d.media.includes("decisions") && !d.decisions.path.trim().startsWith("/"))
    return t("orgHome.custom.decisions.pathNeeded", "Give the decisions path, starting with /");
  return undefined;
}

function settingsOf(d: Draft) {
  const embeddings: EmbeddingsDialect | null = d.embeddings ? "openai_embeddings" : null;
  const counts = (g: GenerationDialect) => COUNTING.has(g) && d.counts.includes(g);
  const count_tokens: GenerationDialect | null = counts(d.generation) ? d.generation : null;
  const more_formats: AnotherFormat[] = GENERATIONS.filter((g) => g !== d.generation && d.more.includes(g)).map((format) => ({
    format,
    count_tokens: counts(format),
  }));
  const { format, path, media } = d.decisions;
  const decisions: DecisionsApiSettings | null = d.media.includes("decisions")
    ? { format, path: path.trim(), ...(format === "system_one" ? { media } : {}) }
    : null;
  const { auth, generation, server } = d;
  return { base_url: d.base_url.trim(), auth, generation, more_formats, embeddings, count_tokens, server, media: d.media, decisions };
}

function toggled(media: readonly MediaApi[], m: MediaApi, on: boolean): MediaApi[] {
  return on ? MEDIA_ORDER.filter((x) => x === m || media.includes(x)) : media.filter((x) => x !== m);
}

function DecisionsFields({ draft, set, error }: { draft: Draft; set: (patch: Partial<Draft>) => void; error: ApiError | null }) {
  const d = draft.decisions;
  const change = (patch: Partial<Draft["decisions"]>) => set({ decisions: { ...d, ...patch } });
  return (
    <div className="flex flex-col gap-16">
      <Select
        label={t("orgHome.custom.decisions.format", "Decisions format")}
        description={
          d.format === "system_one"
            ? t("orgHome.custom.decisions.formatHint", "vLLM, llama.cpp, Ollama and LM Studio serve System One.")
            : t("orgHome.custom.decisions.formatHintOpenai", "OpenAI's own format, which LM Studio and vLLM also serve at /v1/decisions.")
        }
        fullWidth
        value={d.format}
        onValueChange={(v) => {
          const format = v as DecisionsFormat;
          change({ format, path: d.path === DEFAULT_PATHS[d.format] ? DEFAULT_PATHS[format] : d.path });
        }}
        options={DECISION_FORMATS.map((f) => ({ value: f, label: dialectLabel(f) }))}
        error={fieldError(error, "decisions.format")}
      />
      <Input
        label={t("orgHome.custom.decisions.path", "Decisions path")}
        description={t("orgHome.custom.decisions.pathHint", "Kaeso adds it to the base URL, such as {path}.", { path: DEFAULT_PATHS[d.format] })}
        value={d.path}
        onChange={(e) => change({ path: e.target.value })}
        error={fieldError(error, "decisions.path")}
        placeholder={DEFAULT_PATHS[d.format]}
        maxLength={200}
      />
      {d.format === "system_one" && (
        <Select
          label={t("orgHome.custom.decisions.images", "Images")}
          description={placementHint(d.media)}
          fullWidth
          value={d.media}
          onValueChange={(v) => change({ media: v as ImagePlacement })}
          options={PLACEMENTS.map((p) => ({ value: p, label: placementLabel(p) }))}
          error={fieldError(error, "decisions.media")}
        />
      )}
    </div>
  );
}

function SettingsFields({
  draft,
  set,
  error,
  servers,
  editing,
  autoFocus,
}: {
  draft: Draft;
  set: (patch: Partial<Draft>) => void;
  error: ApiError | null;
  servers: readonly ServerView[];
  editing?: CustomProviderView | undefined;
  autoFocus?: boolean | undefined;
}) {
  const formats = GENERATIONS.filter((g) => g === draft.generation || draft.more.includes(g));
  const counting = formats.filter((g) => COUNTING.has(g));
  const keysLeft = editing && draft.auth === "none" && editing.auth !== "none" && editing.in_use.keys > 0;
  return (
    <div className="flex flex-col gap-16">
      <ServerSoftware servers={servers} server={draft.server} />
      <Input
        label={t("common.name", "Name")}
        value={draft.name}
        onChange={(e) => set({ name: e.target.value, ...(draft.idTouched ? {} : { id: idFromName(e.target.value) }) })}
        error={fieldError(error, "name")}
        placeholder={t("orgHome.custom.namePlaceholder", "Research vLLM")}
        maxLength={100}
        autoFocus={autoFocus}
      />
      <Input
        label={t("orgHome.custom.id", "Id")}
        description={
          editing
            ? t("orgHome.custom.idFixed", "The id never changes; model names start with it.")
            : t("orgHome.custom.idHint", "Model names start with it, such as {id}/llama-3.3-70b.", { id: draft.id || "research-vllm" })
        }
        value={draft.id}
        disabled={!!editing}
        onChange={(e) => set({ id: e.target.value.toLowerCase(), idTouched: true })}
        error={fieldError(error, "id")}
        maxLength={40}
      />
      <Input
        label={t("orgHome.custom.baseUrl", "Base URL")}
        description={t("orgHome.custom.baseUrlHint", "Kaeso adds the format's path, such as /v1/chat/completions, to it.")}
        value={draft.base_url}
        onChange={(e) => set({ base_url: e.target.value })}
        error={addressError(error)}
        placeholder={t("orgHome.custom.baseUrlPlaceholder", "https://llm.example.com")}
        maxLength={2048}
        inputMode="url"
      />
      <Select
        label={t("orgHome.custom.server", "Server")}
        description={t("orgHome.custom.serverSelectHint", "Kaeso talks to it the way this software expects.")}
        fullWidth
        value={draft.server ?? OTHER}
        onValueChange={(v) => {
          const server = v === OTHER ? null : (v as ServerKind);
          const documented = servers.find((s) => s.server === server)?.media ?? [];
          set(editing ? { server } : { server, media: MEDIA_ORDER.filter((m) => documented.includes(m) || (m === "decisions" && draft.media.includes(m))) });
        }}
        options={serverOptions(servers)}
        error={fieldError(error, "server")}
      />
      <Select
        label={t("orgHome.custom.format", "API format")}
        description={t("orgHome.custom.formatHint", "vLLM, Ollama, LM Studio, TGI and SGLang speak OpenAI Chat Completions.")}
        fullWidth
        value={draft.generation}
        onValueChange={(v) => {
          const generation = v as GenerationDialect;
          set({ generation, more: draft.more.map((g) => (g === generation ? draft.generation : g)) });
        }}
        options={GENERATIONS.map((g) => ({ value: g, label: dialectLabel(g) }))}
        error={fieldError(error, "generation")}
      />
      <Field
        label={t("orgHome.custom.moreFormats", "Other API formats")}
        description={t("orgHome.custom.moreFormatsHint", "Answered with the same key; each model names its own.")}
        error={fieldError(error, "more_formats")}
      >
        <CheckboxGroup value={draft.more} onValueChange={(v) => set({ more: v as GenerationDialect[] })}>
          {GENERATIONS.filter((g) => g !== draft.generation).map((g) => (
            <Checkbox key={g} value={g} label={dialectLabel(g)} />
          ))}
        </CheckboxGroup>
      </Field>
      <div className="flex flex-col gap-12">
        <Switch
          label={t("orgHome.custom.embeddings", "Also serves embeddings")}
          description={t("orgHome.custom.embeddingsHint", "In the OpenAI Embeddings format, at /v1/embeddings.")}
          error={fieldError(error, "embeddings")}
          checked={draft.embeddings}
          onCheckedChange={(v) => set({ embeddings: v })}
        />
        {counting.map((g) => (
          <Switch
            key={g}
            label={
              formats.length > 1
                ? t("orgHome.custom.countTokensIn", "Counts tokens in {format}", { format: dialectLabel(g) })
                : t("orgHome.custom.countTokens", "Counts tokens")
            }
            description={t("orgHome.custom.countTokensHint", "Apps can ask it to count a request's input tokens.")}
            error={g === draft.generation ? fieldError(error, "count_tokens") : undefined}
            checked={draft.counts.includes(g)}
            onCheckedChange={(v) => set({ counts: v ? [...draft.counts, g] : draft.counts.filter((c) => c !== g) })}
          />
        ))}
        {MEDIA.map((m) => (
          <Switch
            key={m}
            label={mediaLabel(m)}
            description={mediaHint(m)}
            checked={draft.media.includes(m)}
            onCheckedChange={(v) => set({ media: toggled(draft.media, m, v) })}
          />
        ))}
        <Switch
          label={mediaLabel("decisions")}
          description={mediaHint("decisions")}
          error={fieldError(error, "decisions")}
          checked={draft.media.includes("decisions")}
          onCheckedChange={(v) => set({ media: toggled(draft.media, "decisions", v) })}
        />
      </div>
      {draft.media.includes("decisions") && <DecisionsFields draft={draft} set={set} error={error} />}
      <Select
        label={t("orgHome.custom.auth", "Key")}
        description={authHint(draft.auth)}
        fullWidth
        value={draft.auth}
        onValueChange={(v) => set({ auth: v as CustomAuthView })}
        options={AUTHS.map((a) => ({ value: a, label: authLabel(a) }))}
        error={fieldError(error, "auth")}
      />
      {keysLeft && (
        <Text variant="small" tone="secondary">
          {t("orgHome.custom.keysLeft", "Delete its keys under Provider keys first; a provider without a key can't keep any.")}
        </Text>
      )}
    </div>
  );
}

function placeholderFor(servers: readonly ServerView[], software: string | null): string {
  const chosen = servers.find((s) => s.server === software);
  if (!chosen) return t("orgHome.custom.serverUrlPlaceholder", "https://llm.example.com/v1");
  return t("orgHome.custom.localUrlPlaceholder", "http://host.docker.internal:{port}{path}", { port: String(chosen.port), path: chosen.path });
}

const SHOWN_MODELS = 4;

function modelsFound(found: CustomProviderDetection): string {
  if (!found.models) return t("orgHome.custom.noListing", "The server has no model listing; type each model's id when you add it to a project.");
  const count = found.models.length;
  if (!count) return t("orgHome.custom.noModels", "The server lists no models yet.");
  const shown = found.models.slice(0, SHOWN_MODELS).map((m) => m.model_id);
  const names = new Intl.ListFormat(locale(), { type: "unit" }).format(
    count > SHOWN_MODELS ? [...shown, t("orgHome.custom.moreModels", "{count} more", { count: count - SHOWN_MODELS })] : shown,
  );
  return t("orgHome.custom.models", "The server lists {count, plural, one {# model} other {# models}}: {names}.", { count, names });
}

const NOTHING_FOUND: CustomProviderDetection = {
  base_url: "",
  name: "",
  id: "",
  auth: "bearer",
  generation: "openai_chat",
  more_formats: [],
  embeddings: null,
  count_tokens: null,
  server: null,
  media: [],
  models: null,
};

const formatKey = (formats: readonly AnotherFormat[] | undefined) => (formats ?? []).map((m) => `${m.format} ${String(m.count_tokens)}`).join();

function changedFrom(found: CustomProviderDetection, d: Draft): boolean {
  const s = settingsOf(d);
  return (
    s.base_url !== found.base_url ||
    s.auth !== found.auth ||
    s.generation !== found.generation ||
    formatKey(s.more_formats) !== formatKey(found.more_formats) ||
    s.embeddings !== found.embeddings ||
    s.count_tokens !== found.count_tokens
  );
}

/** What runs the server, chosen with one press as a provider is, which also goes on. */
function SoftwareChoice({ servers, value, onChoose }: { servers: readonly ServerView[]; value: string | null; onChoose: (software: string) => void }) {
  const step = useStepDialog();
  const choose = (id: string) => onChoose(servers.find((s) => serverMark(s.server) === id)?.server ?? id);
  return (
    <ProviderPicker
      appearance="grid"
      ordered
      aria-label={t("orgHome.custom.softwareTitle", "What runs the server?")}
      placeholder={t("orgHome.custom.softwareSearch", "Search server software")}
      providers={[
        ...servers.map((s) => ({ id: serverMark(s.server) ?? s.server, name: s.name })),
        {
          id: OTHER,
          name: t("orgHome.custom.otherServer", "Other server or proxy"),
          hint: t("orgHome.custom.otherServerHint", "Kaeso detects the software"),
          icon: icons.instance,
          fallback: true,
        },
      ]}
      value={value === OTHER ? OTHER : (serverMark(value) ?? null)}
      onValueChange={(id) => id && choose(id)}
      onChoose={(id) => {
        choose(id);
        step?.advance();
      }}
      autoFocus
    />
  );
}

// Its sentences name an address or a command to copy.
const addressError = (error: ApiError | null) => {
  const text = fieldError(error, "base_url");
  return text && <CodeText text={text} />;
};

const withHost = (address: string, host: string) =>
  address.trim().replace(/^([a-z][a-z\d+.-]*:\/\/)?(\[[^\]]*\]|[^:/?#]*)/i, (_, scheme = "") => scheme + host);

/** The address Kaeso can reach the same server at, taken over and tried with one press. */
function WorkingAddress({ address, onUse }: { address: string; onUse: (address: string) => void }) {
  const step = useStepDialog();
  return (
    <Button
      size="sm"
      className="max-w-full self-start"
      onClick={() => {
        onUse(address);
        step?.advance();
      }}
    >
      {t("orgHome.custom.useAddress", "Use {address}", { address })}
    </Button>
  );
}

export function AddCustomProviderDialog({ org, onClose }: { org: string; onClose: () => void }) {
  const rights = useOrgRights(org);
  const savesKey = rights.has("provider_credentials.create");
  const servers = useServers(org);
  const [software, setSoftware] = useState<string | null>(null);
  const [server, setServer] = useState({ base_url: "", key: "" });
  const baseUrl = useRef<HTMLInputElement>(null);
  const [found, setFound] = useState<CustomProviderDetection>(NOTHING_FOUND);
  const [draft, setDraft] = useState<Draft>(() => draftOf(NOTHING_FOUND, false));
  const unsaved = useEdited([server, draft]);
  const detect = async (body: CustomProviderDetect) =>
    data(await api.POST("/platform/v1/orgs/{org}/custom-provider-detection", { params: { path: { org } }, body }));
  const detection = useApiMutation({ mutationFn: detect });
  const save = useApiMutation({
    mutationFn: async (): Promise<{ added: CustomProviderView; keySaved: boolean }> => {
      const key = server.key.trim();
      const { media, decisions, ...settings } = settingsOf(draft);
      if (changedFrom(found, draft)) await detect({ ...settings, key: key || null });
      const added = data(
        await api.POST("/platform/v1/orgs/{org}/custom-providers", {
          params: { path: { org } },
          body: { id: draft.id, name: draft.name.trim(), ...settings, media, decisions },
        }),
      );
      if (!key || draft.auth === "none" || !savesKey) return { added, keySaved: false };
      const keySaved = await api
        .POST("/platform/v1/orgs/{org}/credentials", { params: { path: { org } }, body: { provider: added.id, name: added.name, secret: key } })
        .then(
          () => true,
          () => false,
        );
      return { added, keySaved };
    },
    invalidates: [["orgs", org, "custom-providers"], ["orgs", org, "providers"], ["orgs", org, "credentials"], modelCatalogues],
    onSuccess: ({ added, keySaved }) => {
      if (server.key.trim() && draft.auth !== "none" && savesKey && !keySaved)
        toast.error(t("orgHome.custom.keyNotSaved", "{name} added; add its key under Provider keys.", { name: added.name }));
      else toast(t("orgHome.custom.added", "{name} added", { name: added.name }));
      onClose();
    },
  });
  const changeServer = (patch: Partial<typeof server>) => {
    setServer((s) => ({ ...s, ...patch }));
    if (detection.isError) detection.reset();
  };
  const set = (patch: Partial<Draft>) => {
    setDraft((d) => ({ ...d, ...patch }));
    if (save.isError) save.reset();
  };
  const runDetection = async () => {
    try {
      const d = await detection.mutateAsync({
        base_url: server.base_url.trim(),
        key: server.key.trim() || null,
        ...(software && software !== OTHER ? { server: software as ServerKind } : {}),
      });
      setFound(d);
      setDraft(draftOf(d, false));
      return true;
    } catch {
      return false;
    }
  };
  return (
    <StepDialog
      open
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      size="lg"
      title={t("orgHome.custom.add", "Add custom provider")}
      submitLabel={t("orgHome.custom.add", "Add custom provider")}
      submitting={save.isPending}
      onSubmit={() => !draftProblem(draft) && save.mutate()}
      steps={[
        {
          id: "software",
          title: t("orgHome.custom.softwareTitle", "What runs the server?"),
          description: t("orgHome.custom.softwareHint", "Kaeso talks to each server software the way it expects; pick Other for a proxy."),
          blockedReason: software ? undefined : t("orgHome.custom.softwareNeeded", "Choose what runs the server"),
          content: <SoftwareChoice servers={servers} value={software} onChoose={setSoftware} />,
        },
        {
          id: "server",
          title: t("orgHome.custom.serverTitle", "Where is the server?"),
          description: t("orgHome.custom.serverHint", "Kaeso asks it for its format, key style and models; nothing is saved yet."),
          blockedReason: server.base_url.trim() ? undefined : t("orgHome.custom.serverNeeded", "Give the server's base URL"),
          continueLabel: t("orgHome.custom.detect", "Detect settings"),
          onContinue: runDetection,
          content: (
            <div className="flex flex-col gap-16">
              <ServerSoftware servers={servers} server={software} />
              <div className="flex flex-col gap-12">
                <Input
                  ref={baseUrl}
                  label={t("orgHome.custom.baseUrl", "Base URL")}
                  description={t("orgHome.custom.serverUrlHint", "The address you'd give an SDK; Kaeso drops /v1 and endpoint paths.")}
                  value={server.base_url}
                  onChange={(e) => changeServer({ base_url: e.target.value })}
                  error={addressError(detection.error)}
                  placeholder={placeholderFor(servers, software)}
                  maxLength={2048}
                  inputMode="url"
                  autoFocus
                />
                {detection.error?.host && (
                  <WorkingAddress
                    address={withHost(server.base_url, detection.error.host)}
                    onUse={(base_url) => {
                      baseUrl.current?.focus();
                      changeServer({ base_url });
                    }}
                  />
                )}
              </div>
              <Input
                secret
                label={t("orgHome.custom.key", "API key")}
                description={
                  savesKey
                    ? t("orgHome.custom.keyHint", "Leave it empty for a server without one; it's saved as the provider's key.")
                    : t("orgHome.custom.keyOnlyDetects", "Leave it empty for a server without one; it's used only to detect settings.")
                }
                value={server.key}
                onChange={(e) => changeServer({ key: e.target.value })}
                error={fieldError(detection.error, "key")}
                autoComplete="off"
              />
            </div>
          ),
        },
        {
          id: "settings",
          title: t("orgHome.custom.foundTitle", "Check what Kaeso found"),
          description: t("orgHome.custom.foundHint", "Change anything that's wrong; Kaeso checks your changes with the server before adding it."),
          blockedReason: draftProblem(draft),
          content: (
            <div className="flex flex-col gap-16">
              <Banner tone="info">{modelsFound(found)}</Banner>
              <SettingsFields draft={draft} set={set} error={save.error} servers={servers} />
            </div>
          ),
        },
      ]}
    />
  );
}

export function CustomProviderDialog({ org, editing, onClose }: { org: string; editing: CustomProviderView; onClose: () => void }) {
  const servers = useServers(org);
  const [draft, setDraft] = useState<Draft>(() => draftOf(editing, true));
  const unsaved = useEdited(draft);
  const set = (patch: Partial<Draft>) => {
    setDraft((d) => ({ ...d, ...patch }));
    if (save.isError) save.reset();
  };
  const save = useApiMutation({
    mutationFn: async () => {
      return data(
        await api.PATCH("/platform/v1/orgs/{org}/custom-providers/{provider}", {
          params: { path: { org, provider: editing.id }, header: { "If-Match": `"${editing.revision}"` } },
          body: { name: draft.name.trim(), ...settingsOf(draft) },
        }),
      );
    },
    invalidates: [["orgs", org, "custom-providers"], ["orgs", org, "providers"], modelCatalogues],
    onSuccess: (p) => {
      toast(t("orgHome.custom.saved", "{name} saved", { name: p.name }));
      onClose();
    },
  });
  const blocked = draftProblem(draft);
  const submit = () => !blocked && save.mutate();
  return (
    <Dialog
      busy={save.isPending}
      open
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      size="md"
      title={t("orgHome.custom.editTitle", "Edit {name}", { name: editing.name })}
      description={t("orgHome.custom.editHint", "Kaeso calls it with these settings; a new address, key style or format marks its models unchecked.")}
      onSubmit={submit}
      submitLabel={t("common.save", "Save")}
      blockedReason={blocked}
    >
      <SettingsFields draft={draft} set={set} error={save.error} servers={servers} editing={editing} autoFocus />
    </Dialog>
  );
}
