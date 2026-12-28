import { useQueryClient } from "@tanstack/react-query";
import { useRouter, type ErrorComponentProps } from "@tanstack/react-router";
import { useEffect } from "react";
import { AppFrame, Button, Empty, PageHeader, icons } from "@logicplanes/kaeso-ui";
import { toast } from "~/shell/toast";
import { isApiError } from "~/api/errors";
import { toastApiError } from "~/api/toast-error";
import { t } from "~/i18n";
import { askAnew, isLostPart } from "./late";
import { Missing } from "./missing";

export function RouteError({ error, reset }: ErrorComponentProps) {
  const router = useRouter();
  const queryClient = useQueryClient();
  useEffect(() => {
    if (isApiError(error)) {
      if (error.type !== "not_found" && error.type !== "permission_denied") toastApiError(error, { id: `load:${error.type}:${error.message}` });
    } else if (!isLostPart(error))
      toast.error(t("shell.routeError.unexpected", "This page hit an unexpected error; reload to try again."), { id: "route-error" });
  }, [error]);
  const retry = async () => {
    askAnew(error);
    await queryClient.invalidateQueries({ predicate: (query) => query.state.status === "error" });
    reset();
    await router.invalidate();
  };
  const home = (
    <Button variant="primary" href="/">
      {t("shell.goToOverview", "Go to the overview")}
    </Button>
  );
  if (isApiError(error) && error.type === "not_found") {
    return (
      <>
        <PageHeader start={<AppFrame.MenuButton />} title={t("shell.notFound", "Not found")} />
        <AppFrame.Body>
          <Empty
            size="lg"
            icon={icons.search}
            title={t("shell.routeError.gone", "This doesn't exist or was removed")}
            description={error.message}
            actions={home}
          />
        </AppFrame.Body>
      </>
    );
  }
  if (isApiError(error) && error.type === "permission_denied") {
    return (
      <>
        <PageHeader start={<AppFrame.MenuButton />} title={t("shell.routeError.noAccess", "No access")} />
        <AppFrame.Body>
          <Empty
            size="lg"
            icon={icons.security}
            title={t("shell.routeError.noAccessTitle", "You don't have access to this page")}
            description={error.message}
            actions={home}
          />
        </AppFrame.Body>
      </>
    );
  }
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} title={t("shell.routeError.header", "Couldn't load this page")} />
      <AppFrame.Body>
        {isLostPart(error) ? (
          <Missing again={() => void retry()} />
        ) : (
          <Empty
            size="lg"
            tone="error"
            icon={icons.warning}
            title={t("shell.routeError.title", "This page couldn't load")}
            description={isApiError(error) ? error.message : t("shell.routeError.description", "Try again in a moment.")}
            actions={
              <Button size="sm" leadingIcon={icons.retry} onClick={() => void retry()}>
                {t("common.tryAgain", "Try again")}
              </Button>
            }
          />
        )}
      </AppFrame.Body>
    </>
  );
}
