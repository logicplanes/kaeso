import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { LoadFailed } from "~/features/org/load-failed";
import { Badge, Button, Code, DialogScope, Empty, Link, List, Menu, Text, Tooltip, VisuallyHidden, icons } from "@logicplanes/kaeso-ui";
import { docsPage } from "~/format/docs";
import { modelName } from "~/format/models";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import type { AliasView, RouteModel, UnreadableAliasView } from "~/api/generated/types";
import { aliasListQuery, catalogueQuery } from "~/api/queries/models";
import { locale, t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { common } from "~/i18n/common";
import { CodeText } from "~/kaeso/code-text";
import { DeleteAliasDialog } from "./delete-alias-dialog";
import { routeSummary } from "./route-summary";
import { usePhone } from "~/shell/use-phone";

const MODEL_FIELD = "model";

const listed = (names: string[]) => new Intl.ListFormat(locale(), { type: "conjunction" }).format(names);

const shadowText = (name: string) => t("models.alias.shadows", "Apps that send `{name}` get this alias, not the model with the same name.", { name });

const unreadableText = (name: string) =>
  t("models.alias.unreadableHint", "A newer version of Kaeso saved this alias; requests for `{name}` are refused until you update Kaeso or delete the alias.", {
    name,
  });

const clashText = (others: string[]) =>
  t("models.alias.nameClashHint", "Apps that send a display name can't tell this alias from {others}; only case, `_` or `-` differ, so rename one.", {
    others: listed(others.map((name) => `\`${name}\``)),
  });

export function AliasesTab({ org, project, canManage }: { org: string; project: string; canManage: boolean }) {
  const navigate = useNavigate();
  const aliases = useQuery(aliasListQuery(org, project));
  const catalogue = useQuery(catalogueQuery(org, project));
  const models = new Map(catalogue.data?.map((m) => [m.id, m]));
  const [deleting, setDeleting] = useState<AliasView | UnreadableAliasView | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const open = (alias: string) => void navigate({ to: "/orgs/$org/projects/$project/models/aliases/$alias", params: { org, project, alias } });
  const create = () => void navigate({ to: "/orgs/$org/projects/$project/models/aliases/$alias", params: { org, project, alias: "new" } });
  const phone = usePhone();
  const list = aliases.data?.data ?? [];
  const unreadable = aliases.data?.unreadable ?? [];
  const named = (m: RouteModel) => {
    const model = models.get(m.catalogue_model_id);
    return model ? modelName(model) : m.target;
  };
  const askToDelete = (alias: AliasView | UnreadableAliasView) => {
    setDeleting(alias);
    setDeleteOpen(true);
  };
  return (
    <>
      {aliases.isError ? (
        <LoadFailed query={aliases} title={t("models.alias.loadFailed", "The aliases couldn't load")} />
      ) : (
        <List
          aria-label={t("models.aliases", "Aliases")}
          loading={aliases.isPending}
          ghost={{ meta: 1 }}
          empty={
            <Empty
              title={t("models.alias.empty", "No aliases yet")}
              description={tRich("models.alias.emptyHint", "A name like {name} that apps send as {field}; it falls back when a model fails.", {
                name: <Code>{t("models.alias.nameExample", "fast")}</Code>,
                field: <Code>{MODEL_FIELD}</Code>,
              })}
              actions={
                <>
                  {canManage && (
                    <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={create}>
                      {t("models.createAlias", "Create alias")}
                    </Button>
                  )}
                  <Link variant="action" href={docsPage("/concepts/alias-routes")} external>
                    {t("models.alias.readAbout", "Read about aliases")}
                  </Link>
                </>
              }
            />
          }
          onOpen={(item) => open(item.id)}
          items={[
            ...unreadable.map((a) => ({
              id: a.id,
              textValue: a.name,
              title: <Text mono>{a.name}</Text>,
              subtitle: (
                <Text variant="small" tone="secondary" truncate>
                  {listed(a.models.flatMap((m) => named(m) ?? []))}
                </Text>
              ),
              meta: (
                <Tooltip content={<CodeText text={unreadableText(a.name)} />}>
                  <Badge tone="danger" tabIndex={0}>
                    {t("models.alias.unreadable", "Needs a newer Kaeso")}
                  </Badge>
                </Tooltip>
              ),
              actions: canManage ? (
                <Menu>
                  <Menu.Trigger>
                    <Button variant="ghost" icon={icons.more} aria-label={t("models.alias.actionsFor", "Actions for {name}", { name: a.name })} size="xs" />
                  </Menu.Trigger>
                  <Menu.Content align="end">
                    <Menu.Item icon={icons.delete} variant="danger" onClick={() => askToDelete(a)}>
                      {common.delete()}
                    </Menu.Item>
                  </Menu.Content>
                </Menu>
              ) : undefined,
            })),
            ...list.map((a) => {
              const removed = a.models.some((m) => !m.target);
              const clash = a.spelled_like.length > 0;
              const wrong = [
                ...(removed ? [{ label: t("models.alias.modelRemoved", "Model removed"), hint: undefined }] : []),
                ...(a.shadows_model ? [{ label: t("models.alias.shadowsModel", "Shadows a model"), hint: shadowText(a.name) }] : []),
                ...(clash ? [{ label: t("models.alias.nameClash", "Name clash"), hint: clashText(a.spelled_like) }] : []),
              ];
              return {
                id: a.id,
                textValue: a.name,
                title: <Text mono>{a.name}</Text>,
                subtitle: (
                  <Text variant="small" tone="secondary" truncate>
                    {routeSummary(a.route, models)}
                  </Text>
                ),
                ...(wrong.length
                  ? {
                      meta: (
                        <span className="flex items-center gap-6">
                          {(phone ? wrong.slice(0, 1) : wrong).map(({ label, hint }) =>
                            hint ? (
                              <Tooltip key={label} content={<CodeText text={hint} />}>
                                <Badge tone="warning" tabIndex={0}>
                                  {label}
                                </Badge>
                              </Tooltip>
                            ) : (
                              <Badge key={label} tone="danger">
                                {label}
                              </Badge>
                            ),
                          )}
                          {/* The worst leads in a phone's row; how many more there are says to open it. */}
                          {phone && wrong.length > 1 && (
                            <>
                              <Badge aria-hidden>{`+${wrong.length - 1}`}</Badge>
                              <VisuallyHidden>
                                {wrong
                                  .slice(1)
                                  .map((w) => w.label)
                                  .join(", ")}
                              </VisuallyHidden>
                            </>
                          )}
                        </span>
                      ),
                    }
                  : {}),
                date: formatRelative(a.updated_at),
                actions: canManage ? (
                  <Menu>
                    <Menu.Trigger>
                      <Button variant="ghost" icon={icons.more} aria-label={t("models.alias.actionsFor", "Actions for {name}", { name: a.name })} size="xs" />
                    </Menu.Trigger>
                    <Menu.Content align="end">
                      <Menu.Item icon={icons.edit} onClick={() => open(a.id)}>
                        {t("models.alias.editRoute", "Edit route")}
                      </Menu.Item>
                      <Menu.Item
                        icon={icons.copy}
                        onClick={() =>
                          void navigate({
                            to: "/orgs/$org/projects/$project/models/aliases/$alias",
                            params: { org, project, alias: "new" },
                            search: { from: a.id },
                          })
                        }
                      >
                        {t("models.alias.duplicate", "Duplicate")}
                      </Menu.Item>
                      <Menu.Item icon={icons.delete} variant="danger" onClick={() => askToDelete(a)}>
                        {common.delete()}
                      </Menu.Item>
                    </Menu.Content>
                  </Menu>
                ) : undefined,
              };
            }),
          ]}
        />
      )}
      {deleting && (
        <DialogScope open={deleteOpen}>
          <DeleteAliasDialog org={org} project={project} alias={deleting} unreadable={!("route" in deleting)} open={deleteOpen} onOpenChange={setDeleteOpen} />
        </DialogScope>
      )}
    </>
  );
}
