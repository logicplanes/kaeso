import { Button, Empty, icons } from "@logicplanes/kaeso-ui";
import { isApiError } from "~/api/errors";
import { t } from "~/i18n";

export interface Retryable {
  error: unknown;
  isFetching: boolean;
  refetch: () => unknown;
}

export function loadFailedReason(error: unknown): string {
  return isApiError(error) ? error.message : t("common.unreachable", "Can't reach the gateway; try again.");
}

export function LoadFailed({ title, size, query }: { title: string; size?: "md" | "compact" | undefined; query: Retryable }) {
  return (
    <Empty
      size={size ?? "lg"}
      tone="error"
      icon={icons.warning}
      title={title}
      description={loadFailedReason(query.error)}
      actions={
        <Button size="sm" leadingIcon={icons.retry} loading={query.isFetching} onClick={() => void query.refetch()}>
          {t("common.tryAgain", "Try again")}
        </Button>
      }
    />
  );
}
