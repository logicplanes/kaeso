import { useState } from "react";
import { useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, Field, RolePicker, Select, Skeleton, StepDialog, TagInput, Text, icons } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { isApiError, type ApiError } from "~/api/errors";
import { orgProjectsQuery } from "~/api/queries/projects";
import { rolesQuery } from "~/api/queries/rights";
import { useApiMutation } from "~/auth/mutation";
import { useOrgGiver } from "~/auth/givers";
import { useSendsEmail } from "~/auth/sends-email";
import { projectRightsQuery, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { common } from "~/i18n/common";
import { useCatalogue } from "~/kaeso/catalogue";
import { NoEmail, inviteLinkCommand } from "~/kaeso/no-email";
import { roleOptions, rolesOfScope } from "~/kaeso/roles";
import { toast } from "~/shell/toast";
import { LoadFailed } from "./load-failed";

export type ProjectRole = { project_id: string; role: string };

/** An invitation to send again: its address, org role and project roles. */
export interface InviteDraft {
  email: string;
  role: string;
  projectRoles: ProjectRole[];
}

type Batch = { emails: string[]; sent: string[]; refused: string[] };

const looksLikeEmail = (s: string) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(s);
const refusedAddress = (error: unknown): error is ApiError =>
  isApiError(error) && (error.type === "conflict" || (error.type === "invalid_request" && error.param === "email"));

export function InviteDialog({ org, onClose, from }: { org: string; onClose: () => void; from?: InviteDraft | undefined }) {
  const projects = useQuery(orgProjectsQuery(org));
  const session = useSession();
  const mails = useSendsEmail();
  const cat = useCatalogue(org);
  const rolesLoad = useQuery(rolesQuery(org));
  const allRoles = rolesLoad.data;
  const giver = useOrgGiver(org);
  const queryClient = useQueryClient();
  const [emails, setEmails] = useState<string[]>(from ? [from.email] : []);
  const [draft, setDraft] = useState("");
  const [role, setRole] = useState(from?.role ?? "member");
  const [roles, setRoles] = useState<ProjectRole[]>(from?.projectRoles ?? []);
  const unsaved = useEdited([emails, draft, role, roles]);
  const held = useQueries({ queries: roles.map((r) => projectRightsQuery(session, org, r.project_id)) });
  const orgRoles = rolesOfScope(allRoles, "org");
  const projectRoles = rolesOfScope(allRoles, "project");
  const available = projects.data ?? [];
  // Until the names are here, an id would stand in the field.
  const onTheirWay = (value: string) => [{ value, label: t("org.invite.loading", "Loading…") }];
  const chosen = orgRoles?.find((r) => r.id === role);

  const send = useApiMutation({
    mutationFn: async (batch: Batch) => {
      for (const email of batch.emails) {
        if (batch.sent.includes(email) || batch.refused.includes(email)) continue;
        try {
          await api.POST("/platform/v1/orgs/{org}/invites", { params: { path: { org } }, body: { email, role, project_roles: roles } }).then(data);
          batch.sent.push(email);
        } catch (error) {
          if (!refusedAddress(error)) throw error;
          batch.refused.push(email);
          toast.error(t("org.invite.failed", "{email}: {message}", { email, message: error.message }));
        }
      }
      return batch.sent;
    },
    invalidates: [["orgs", org, "invites"]],
    onSuccess: (sent, batch) => {
      const [first, ...others] = sent;
      if (!first) return;
      toast.success(
        others.length === 0
          ? mails
            ? t("org.invite.sent", "Invitation sent to {email}", { email: first })
            : t("org.invite.created", "Invitation for {email} created", { email: first })
          : mails
            ? t("org.invite.sentMany", "{count, plural, one {# invitation sent} other {# invitations sent}}", { count: sent.length })
            : t("org.invite.createdMany", "{count, plural, one {# invitation created} other {# invitations created}}", { count: sent.length }),
      );
      if (sent.length === batch.emails.length) onClose();
      else setEmails((list) => list.filter((e) => !sent.includes(e)));
    },
    onSettled: (_sent, error, batch) => {
      if (!error || !batch.sent.length) return;
      setEmails((list) => list.filter((e) => !batch.sent.includes(e)));
      void queryClient.invalidateQueries({ queryKey: ["orgs", org, "invites"] });
    },
  });

  const typed = [...new Set([...emails, ...draft.split(/[\s,;]+/).flatMap((e) => (e ? [e.toLowerCase()] : []))])];
  const invalid = typed.filter((e) => !looksLikeEmail(e));
  const nextProject = available.find((p) => !roles.some((r) => r.project_id === p.id));
  const rolesFailed = t("org.invite.rolesFailed", "The roles couldn't load");
  const reason = !typed.length
    ? t("org.invite.addEmail", "Add at least one email address")
    : invalid.length
      ? t("org.invite.notEmails", "{count, plural, one {{addresses} isn't an email address} other {{addresses} aren't email addresses}}", {
          count: invalid.length,
          addresses: invalid.join(", "),
        })
      : rolesLoad.isLoadingError
        ? rolesFailed
        : undefined;

  return (
    <StepDialog
      open
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      title={t("org.invite.title", "Invite members")}
      submitLabel={
        typed.length > 1
          ? mails
            ? t("org.invite.sendMany", "{count, plural, one {Send # invitation} other {Send # invitations}}", { count: typed.length })
            : t("org.invite.createMany", "{count, plural, one {Create # invitation} other {Create # invitations}}", { count: typed.length })
          : mails
            ? t("org.invite.send", "Send invitation")
            : t("org.invite.create", "Create invitation")
      }
      submitting={send.isPending}
      onSubmit={() => !reason && send.mutate({ emails: typed, sent: [], refused: [] })}
      steps={[
        {
          id: "invite",
          description: mails
            ? t("org.invite.whoHint", "Each gets a link by email that works for 21 days.")
            : t("org.invite.whoHintNoMail", "Each invitation works for 21 days."),
          blockedReason: reason,
          content: (
            <div className="flex flex-col gap-16">
              {!mails && (
                <NoEmail commands={(typed.length ? typed : ["name@example.com"]).map(inviteLinkCommand)}>
                  {t("org.invite.noMail", "Nobody is told of an invitation. Once it exists, this prints its link where the gateway runs, for you to pass on.")}
                </NoEmail>
              )}
              {/* Enter ends an address here, so one press too many must not send the invitations. */}
              <div role="presentation" onKeyDown={(e) => e.key === "Enter" && !e.metaKey && !e.ctrlKey && e.stopPropagation()}>
                <TagInput
                  label={t("org.invite.emails", "Email addresses")}
                  placeholder={t("org.invite.emailExample", "name@example.com")}
                  inputMode="email"
                  value={emails}
                  onValueChange={(next) => setEmails([...new Set(next.map((e) => e.toLowerCase()))])}
                  onInputValueChange={setDraft}
                  validate={(e) => looksLikeEmail(e) || t("org.invite.notAnEmail", "Not an email address; remove it or fix it")}
                  description={t("org.invite.emailsHint", "One or more, separated by commas or spaces.")}
                />
              </div>
              {rolesLoad.isLoadingError ? (
                <LoadFailed size="compact" query={rolesLoad} title={rolesFailed} />
              ) : (
                <div className="flex flex-col gap-6">
                  <RolePicker
                    appearance="select"
                    label={t("org.invite.orgRole", "Role in the organization")}
                    fullWidth
                    roles={allRoles ? roleOptions(cat, orgRoles, giver) : onTheirWay(role)}
                    value={role}
                    onValueChange={setRole}
                  />
                  {allRoles ? (
                    chosen?.description && (
                      <Text variant="small" tone="secondary">
                        {chosen.description}
                      </Text>
                    )
                  ) : (
                    // The lines of what Member says of itself, so nothing under it moves when the roles arrive.
                    <Text variant="small">
                      <Skeleton
                        text={t("rights.role.org.member.description", "Sees the organization and its members; works in the projects they are added to.")}
                      />
                    </Text>
                  )}
                </div>
              )}
              <Field label={t("org.invite.projects", "Projects")} optional>
                {projects.isLoadingError ? (
                  <LoadFailed size="compact" query={projects} title={t("orgHome.projectsFailed", "The projects couldn't load")} />
                ) : (
                  <div className="flex flex-col gap-12">
                    {roles.map((pr, i) => (
                      <div key={pr.project_id} className="flex flex-wrap items-center gap-8 sm:flex-nowrap">
                        <div className="min-w-0 flex-1 basis-full sm:basis-140">
                          <Select
                            aria-label={common.project()}
                            fullWidth
                            value={pr.project_id}
                            onValueChange={(project_id) => setRoles(roles.map((r, j) => (j === i ? { ...r, project_id } : r)))}
                            options={
                              projects.data
                                ? available
                                    .filter((p) => p.id === pr.project_id || !roles.some((r) => r.project_id === p.id))
                                    .map((p) => ({ value: p.id, label: p.name }))
                                : onTheirWay(pr.project_id)
                            }
                          />
                        </div>
                        <div className="min-w-0 flex-1 basis-140">
                          <RolePicker
                            appearance="select"
                            aria-label={t("org.invite.projectRole", "Role in the project")}
                            fullWidth
                            value={pr.role}
                            onValueChange={(next) => setRoles(roles.map((r, j) => (j === i ? { ...r, role: next } : r)))}
                            roles={
                              allRoles
                                ? roleOptions(cat, projectRoles, held[i]?.data ? { held: held[i].data.rights, isOwner: giver.isOwner } : null)
                                : onTheirWay(pr.role)
                            }
                          />
                        </div>
                        <Button
                          variant="ghost"
                          icon={icons.close}
                          aria-label={t("org.invite.removeProject", "Remove this project")}
                          size="sm"
                          onClick={() => setRoles(roles.filter((_, j) => j !== i))}
                        />
                      </div>
                    ))}
                    {nextProject || !projects.data ? (
                      <div className="flex">
                        <Button
                          size="sm"
                          leadingIcon={icons.add}
                          disabled={!nextProject}
                          onClick={() => nextProject && setRoles([...roles, { project_id: nextProject.id, role: "developer" }])}
                        >
                          {t("org.invite.addProject", "Add a project")}
                        </Button>
                      </div>
                    ) : (
                      roles.length === 0 && (
                        <Text variant="small" tone="secondary">
                          {t("org.invite.noProjects", "The organization has no projects yet.")}
                        </Text>
                      )
                    )}
                  </div>
                )}
              </Field>
            </div>
          ),
        },
      ]}
    />
  );
}
