import { Empty, ProviderBadge, Sheet, Skeleton, Text, icons } from "@logicplanes/kaeso-ui";
import type { ReactNode } from "react";
import type { CredentialView } from "~/api/generated/types";
import { LoadFailed, type Retryable } from "~/features/org/load-failed";
import { t } from "~/i18n";
import type { Providers } from "~/kaeso/providers";
import { onPress } from "~/shell/on-press";
import { ending, signsIn } from "./provider-key-facts";

export const ProviderKeyBody = onPress(
  () => import("./provider-key-body"),
  (m) => m.ProviderKeyBody,
  () => <Skeleton announce shape="fields" />,
);

export function ProviderKeySheet({
  open,
  shown,
  oneOfMany,
  loading,
  failed,
  providers,
  actions,
  children,
  onClose,
}: {
  open: boolean;
  shown: CredentialView | undefined;
  /** The provider has other keys too, so the key's own name leads, as in its row. */
  oneOfMany: boolean;
  loading: boolean;
  failed: Retryable | undefined;
  providers: Providers;
  actions: ReactNode;
  children: ReactNode;
  onClose: () => void;
}) {
  return (
    <Sheet
      open={open}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="md"
      title={
        shown ? (
          <span className="flex min-w-0 items-center gap-12">
            <ProviderBadge provider={shown.provider} size="lg" decorative />
            <span className="min-w-0">{oneOfMany ? shown.name : providers.name(shown.provider)}</span>
          </span>
        ) : (
          t("orgHome.providerKey", "Provider key")
        )
      }
      {...(shown
        ? {
            subtitle: (
              <span className="flex flex-wrap items-baseline gap-x-8 wrap-anywhere">
                {oneOfMany ? providers.name(shown.provider) : shown.name}
                <Text mono={!signsIn(shown)} variant="small" tone="tertiary">
                  {ending(shown, providers)}
                </Text>
              </span>
            ),
            actions,
          }
        : {})}
    >
      {open &&
        (shown ? (
          children
        ) : loading ? (
          <Skeleton announce shape="fields" />
        ) : failed ? (
          <LoadFailed size="md" query={failed} title={t("orgHome.providerKeysFailed", "The provider keys couldn't load")} />
        ) : (
          <Empty size="md" icon={icons.providerKey} title={t("orgHome.keyGone", "This key isn't here anymore.")} />
        ))}
    </Sheet>
  );
}
