import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Avatar, Button, Combobox, Dialog, DialogScope, Input, KeyValue, SettingsGroup, SettingsRow, Section, StepDialog, Text } from "@logicplanes/kaeso-ui";
import { SettingsLoading } from "~/shell/settings-page";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { MemberView } from "~/api/generated/types";
import { orgMembersQuery, orgQuery, orgViewKey } from "~/api/queries/orgs";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights, useSession } from "~/auth/session";
import { common } from "~/i18n/common";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { PictureControl, toPictureUpload } from "~/kaeso/picture";
import { CopyValue, SavedField, refusal, useDraft } from "~/kaeso/setting-controls";
import { CurrencySelect } from "./currency-select";
import { currencyName } from "~/format/prices";
import { offsetOf, timeZoneNames } from "~/format/time-zones";
import { useInstanceZone } from "~/api/instance-zone";
import { LoadFailed } from "./load-failed";
import { OrgPage } from "./org-page";
import { useNeedsRight } from "~/auth/needs-right";

export function OrgGeneralPage({ org }: { org: string }) {
  const session = useSession();
  const rights = useOrgRights(org);
  const view = useQuery(orgQuery(org));
  const o = view.data;
  const transfers = rights.has("org.ownership.transfer");
  const deletes = rights.has("org.delete") && o?.state === "active" && session.org_deletion.allowed;
  return (
    <OrgPage
      org={org}
      title={t("org.general.title", "General")}
      plain
      description={t("org.general.hint", "The organization's name, picture and id, who owns it, and its deletion.")}
      hidden={t("org.general.hidden", "You can't see the general settings here")}
      right="org.view"
    >
      {view.isError ? (
        <LoadFailed query={view} title={t("org.general.loadFailed", "The organization couldn't load")} />
      ) : !o ? (
        <SettingsLoading
          sections={[
            {
              title: common.organization(),
              rows: [
                { title: t("org.general.picture", "Picture"), control: "select" },
                { title: common.name(), control: "field" },
                { title: t("org.general.id", "Organization id"), control: "id" },
                { title: common.created(), control: "value" },
              ],
            },
            {
              title: t("org.general.currencyAndZone", "Currency and time zone"),
              rows: [
                {
                  title: t("org.general.currency", "Currency"),
                  hint: t("org.general.currencyHint", "Spend, prices and budgets show in it, at the ECB's rates."),
                  control: "select",
                },
                {
                  title: t("org.general.limitsZone", "Time zone for limits"),
                  hint: t("org.general.limitsZoneHint", "Daily, weekly and monthly limits start over in it."),
                  control: "field",
                },
              ],
            },
          ]}
        />
      ) : (
        <>
          <Section spacing="settings" title={common.organization()}>
            <SettingsGroup>
              <PictureRow org={org} name={o.name} src={o.avatar_url} canUpdate={rights.has("org.update")} />
              <NameRow org={org} name={o.name} canUpdate={rights.has("org.update")} />
              <SettingsRow
                title={t("org.general.id", "Organization id")}
                control={<CopyValue value={o.id} label={t("org.general.copyId", "Copy organization id")} />}
              />
              <SettingsRow title={common.created()} control={<Text tone="secondary">{formatDate(o.created_at)}</Text>} />
            </SettingsGroup>
          </Section>
          <Section spacing="settings" title={t("org.general.currencyAndZone", "Currency and time zone")}>
            <SettingsGroup>
              <CurrencyRow org={org} currency={o.currency} canUpdate={rights.has("org.update")} />
              <LimitsZoneRow org={org} zone={o.limits_time_zone ?? null} canUpdate={rights.has("org.update")} />
            </SettingsGroup>
          </Section>
          {(transfers || deletes) && (
            <Section spacing="settings">
              <SettingsGroup>
                {transfers && <TransferOwnership org={org} />}
                {deletes && <DeleteOrg org={org} name={o.name} />}
              </SettingsGroup>
            </Section>
          )}
        </>
      )}
    </OrgPage>
  );
}

function PictureRow({ org, name, src, canUpdate }: { org: string; name: string; src: string | null | undefined; canUpdate: boolean }) {
  const needs = useNeedsRight(org);
  const path = { params: { path: { org } } };
  const set = useApiMutation({
    mutationFn: async (file: File) => data(await api.PUT("/platform/v1/orgs/{org}/avatar", { ...path, body: await toPictureUpload(file) })),
    invalidates: [orgViewKey(org), ["session"], ["me", "memberships"]],
    onSuccess: () => toast.success(t("org.general.pictureSaved", "Picture saved")),
  });
  const remove = useApiMutation({
    mutationFn: async () => data(await api.DELETE("/platform/v1/orgs/{org}/avatar", path)),
    invalidates: [orgViewKey(org), ["session"], ["me", "memberships"]],
    onSuccess: () => toast(t("org.general.pictureRemoved", "Picture removed")),
  });
  return (
    <SettingsRow
      title={t("org.general.picture", "Picture")}
      control={
        <PictureControl
          name={name}
          src={src}
          kind="org"
          onPick={(f) => set.mutate(f)}
          onRemove={() => remove.mutate()}
          busy={set.isPending || remove.isPending}
          disabledReason={canUpdate ? undefined : needs("org.update")}
        />
      }
    />
  );
}

function NameRow({ org, name, canUpdate }: { org: string; name: string; canUpdate: boolean }) {
  const needs = useNeedsRight(org);
  const draft = useDraft(name);
  const save = useApiMutation({
    mutationFn: async (next: string) => data(await api.PATCH("/platform/v1/orgs/{org}", { params: { path: { org } }, body: { name: next } })),
    invalidates: [orgViewKey(org), ["session"], ["me", "memberships"]],
    onSuccess: () => toast.success(t("org.general.nameSaved", "Name saved")),
  });
  const next = draft.value.trim();
  return (
    <SettingsRow
      title={common.name()}
      description={canUpdate ? undefined : needs("org.update")}
      control={
        <SavedField
          changed={draft.changed}
          reason={next ? undefined : t("org.general.enterName", "Enter a name")}
          error={save.variables === next ? refusal(save.error) : undefined}
          saving={save.isPending}
          onSave={() => {
            draft.edit(next);
            if (next !== name) save.mutate(next);
          }}
          onReset={draft.reset}
        >
          <Input
            aria-label={t("org.general.name", "Organization name")}
            size="sm"
            value={draft.value}
            maxLength={100}
            disabled={!canUpdate}
            onChange={(e) => draft.edit(e.target.value)}
          />
        </SavedField>
      }
    />
  );
}

function CurrencyRow({ org, currency, canUpdate }: { org: string; currency: string; canUpdate: boolean }) {
  const save = useApiMutation({
    mutationFn: async (code: string) => data(await api.PATCH("/platform/v1/orgs/{org}", { params: { path: { org } }, body: { currency: code } })),
    // Every amount the organization shows is in its currency, so all of it reads again.
    invalidates: [["orgs", org], ["me", "memberships"], ["session"]],
    onSuccess: (o) => toast.success(t("org.general.currencySaved", "Amounts now show in {currency}", { currency: o.currency })),
  });
  return (
    <SettingsRow
      title={t("org.general.currency", "Currency")}
      description={t("org.general.currencyHint", "Spend, prices and budgets show in it, at the ECB's rates.")}
      control={
        canUpdate ? (
          <CurrencySelect value={currency} disabled={save.isPending} onChange={(code) => code !== currency && save.mutate(code)} />
        ) : (
          <Text tone="secondary">{t("org.general.currencyValue", "{code} · {name}", { code: currency, name: currencyName(currency) })}</Text>
        )
      }
    />
  );
}

// The Combobox's value for "the instance's time zone"; no IANA name is a single word in lowercase.
const INSTANCE_ZONE = "instance";

function LimitsZoneRow({ org, zone, canUpdate }: { org: string; zone: string | null; canUpdate: boolean }) {
  const instance = useInstanceZone();
  const followInstance = instance
    ? t("org.general.limitsZoneInstanceNamed", "{zone} (instance)", { zone: instance })
    : t("org.general.limitsZoneInstance", "The instance's time zone");
  const options = useMemo(() => {
    const now = new Date();
    return [
      { value: INSTANCE_ZONE, label: followInstance },
      ...timeZoneNames(zone ?? "UTC").map((name) => ({ value: name, label: name, meta: offsetOf(name, now) })),
    ];
  }, [zone, followInstance]);
  const save = useApiMutation({
    mutationFn: async (next: string | null) =>
      data(await api.PATCH("/platform/v1/orgs/{org}", { params: { path: { org } }, body: { limits_time_zone: next } })),
    // Every limit's window moves with it, so the organization's limits read again too.
    invalidates: [["orgs", org]],
    onSuccess: (o) =>
      toast.success(
        o.limits_time_zone
          ? t("org.general.limitsZoneSaved", "Limits now start over in {zone}", { zone: o.limits_time_zone })
          : t("org.general.limitsZoneFollows", "Limits now start over in the instance's time zone"),
      ),
  });
  return (
    <SettingsRow
      title={t("org.general.limitsZone", "Time zone for limits")}
      description={t("org.general.limitsZoneHint", "Daily, weekly and monthly limits start over in it.")}
      control={
        canUpdate ? (
          <div className="w-full sm:w-240">
            <Combobox
              aria-label={t("org.general.limitsZone", "Time zone for limits")}
              size="sm"
              value={zone ?? INSTANCE_ZONE}
              options={options}
              disabled={save.isPending}
              emptyText={t("instance.noTimeZone", "No time zone matches")}
              onValueChange={(v: string | null) => v && v !== (zone ?? INSTANCE_ZONE) && save.mutate(v === INSTANCE_ZONE ? null : v)}
            />
          </div>
        ) : (
          <Text tone="secondary">{zone ?? followInstance}</Text>
        )
      }
    />
  );
}

function TransferOwnership({ org }: { org: string }) {
  const session = useSession();
  const rights = useOrgRights(org);
  const members = useQuery({ ...orgMembersQuery(org), enabled: rights.has("members.view") });
  const candidates = (members.data ?? []).filter((m) => m.user.id !== session.user.id && m.user.state === "active");
  const [open, setOpen] = useState(false);
  return (
    <>
      <SettingsRow
        title={t("org.ownership.transfer", "Transfer ownership")}
        description={t("org.ownership.transferHint", "Make another member an owner; you become an admin.")}
        control={
          <Button size="sm" aria-label={t("org.ownership.transfer", "Transfer ownership")} onClick={() => setOpen(true)}>
            {t("org.ownership.transferShort", "Transfer")}
          </Button>
        }
      />
      <DialogScope open={open}>
        <TransferDialog org={org} candidates={candidates} loading={members.isPending} open={open} onOpenChange={setOpen} />
      </DialogScope>
    </>
  );
}

function TransferDialog({
  org,
  candidates,
  loading,
  open,
  onOpenChange: setOpen,
}: {
  org: string;
  candidates: MemberView[];
  loading: boolean;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [user, setUser] = useState<string | null>(null);
  const chosen = candidates.find((m) => m.user.id === user);
  const transfer = useApiMutation({
    mutationFn: async (id: string) => data(await api.POST("/platform/v1/orgs/{org}/ownership-transfer", { params: { path: { org } }, body: { user_id: id } })),
    invalidates: [["orgs", org, "members"], ["session"], ["me", "memberships"]],
    onSuccess: (m) => {
      setOpen(false);
      toast.success(t("org.ownership.transferred", "{name} is an owner now; you're an admin", { name: m.user.name }));
    },
  });
  return (
    <Dialog
      busy={transfer.isPending}
      open={open}
      onOpenChange={setOpen}
      size="sm"
      title={t("org.ownership.transfer", "Transfer ownership")}
      description={
        chosen
          ? t("org.ownership.becomes", "{name} becomes an owner and you become an admin.", { name: chosen.user.name })
          : t("org.ownership.choose", "Choose the member who becomes an owner; you become an admin.")
      }
      onSubmit={() => user && transfer.mutate(user)}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!user}
            {...(user ? {} : { disabledReason: t("org.ownership.chooseMember", "Choose a member") })}
            loading={transfer.isPending}
            onClick={() => user && transfer.mutate(user)}
          >
            {t("org.ownership.transfer", "Transfer ownership")}
          </Button>
        </>
      }
    >
      <Combobox
        label={t("org.ownership.newOwner", "New owner")}
        placeholder={loading ? t("org.ownership.loadingMembers", "Loading members…") : t("org.ownership.chooseMember", "Choose a member")}
        options={candidates.map((m) => ({
          value: m.user.id,
          label: m.user.name,
          description: m.user.email ?? undefined,
          leading: <Avatar name={m.user.name} {...(m.user.avatar_url ? { src: m.user.avatar_url } : {})} size={20} decorative />,
        }))}
        value={user}
        onValueChange={(v: string | null) => setUser(v)}
      />
    </Dialog>
  );
}

function DeleteOrg({ org, name }: { org: string; name: string }) {
  const session = useSession();
  const [open, setOpen] = useState(false);
  const grace = t("org.days", "{count, plural, one {# day} other {# days}}", { count: session.org_deletion.grace_days });
  return (
    <>
      <SettingsRow
        title={t("org.delete.title", "Delete organization")}
        description={t("org.delete.rowHint", "Keys stop at once; it stays restorable for {grace}.", { grace })}
        control={
          <Button size="sm" variant="danger-secondary" aria-label={t("org.delete.title", "Delete organization")} onClick={() => setOpen(true)}>
            {common.delete()}
          </Button>
        }
      />
      <DialogScope open={open}>
        <DeleteOrgDialog org={org} name={name} grace={grace} open={open} onOpenChange={setOpen} />
      </DialogScope>
    </>
  );
}

function DeleteOrgDialog({
  org,
  name,
  grace,
  open,
  onOpenChange,
}: {
  org: string;
  name: string;
  grace: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [typed, setTyped] = useState("");
  const remove = useApiMutation({
    mutationFn: async () => data(await api.DELETE("/platform/v1/orgs/{org}", { params: { path: { org } } })),
    invalidates: [orgViewKey(org), ["session"], ["me", "memberships"]],
    onSuccess: (o) => {
      onOpenChange(false);
      toast(t("org.delete.scheduled", "{name} is scheduled for deletion", { name: o.name }));
    },
    onError: () => onOpenChange(false),
  });
  const matches = typed.trim() === name;
  return (
    <StepDialog
      open={open}
      onOpenChange={onOpenChange}
      title={t("org.delete.dialog", "Delete {name}", { name })}
      tone="danger"
      submitLabel={t("org.delete.title", "Delete organization")}
      submitting={remove.isPending}
      onSubmit={() => matches && remove.mutate()}
      steps={[
        {
          id: "what",
          title: t("org.delete.what", "What happens"),
          description: t("org.delete.whatHint", "Members are told by email; it's deleted for good after {grace}.", { grace }),
          content: (
            <KeyValue
              items={[
                {
                  label: t("org.delete.atOnce", "At once"),
                  value: t("org.delete.atOnceText", "Every API key of the organization stops working."),
                  wrap: true,
                },
                {
                  label: t("org.delete.during", "For {grace}", { grace }),
                  value: t("org.delete.duringText", "Members still see everything, read-only; an owner can restore it."),
                  wrap: true,
                },
                {
                  label: t("org.delete.then", "Then"),
                  value: t("org.delete.thenText", "Projects, keys, provider keys, settings, usage and logs are removed."),
                  wrap: true,
                },
              ]}
            />
          ),
        },
        {
          id: "confirm",
          title: t("org.delete.confirm", "Type its name to confirm"),
          blockedReason: matches ? undefined : t("org.delete.typeName", "Type {name} to confirm", { name }),
          content: (
            <Input
              aria-label={t("org.general.name", "Organization name")}
              placeholder={name}
              value={typed}
              onChange={(e) => setTyped(e.target.value)}
              autoComplete="off"
            />
          ),
        },
      ]}
    />
  );
}
