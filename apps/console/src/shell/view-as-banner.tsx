import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Banner, Button } from "@logicplanes/kaeso-ui";
import { PROJECT_RIGHTS_KEY } from "~/auth/session";
import { setViewAs, useViewAs } from "~/auth/view-as";
import { t } from "~/i18n";

export default function ViewAsBanner() {
  const view = useViewAs();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  if (!view) return null;
  const stop = async () => {
    setViewAs(null);
    queryClient.removeQueries({ queryKey: PROJECT_RIGHTS_KEY });
    await queryClient.invalidateQueries();
    await navigate({ to: "/settings/orgs/$org/members", params: { org: view.org }, search: view.kind === "role" ? { tab: "roles" } : {} });
  };
  return (
    <Banner
      layout="full"
      tone="info"
      actions={
        <Button size="sm" onClick={() => void stop()}>
          {t("auth.viewAs.stop", "Stop viewing")}
        </Button>
      }
    >
      {view.kind === "role"
        ? t("auth.viewAs.role", "Viewing as the {name} role. You see what it allows; nothing here can be changed.", { name: view.name })
        : t("auth.viewAs.member", "Viewing as {name}. You see what they are allowed to; nothing here can be changed.", { name: view.name })}
    </Banner>
  );
}
