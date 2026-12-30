import { Suspense, type ComponentProps } from "react";
import { SettingsRow, Skeleton } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { Contained } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";
import { Missing } from "~/shell/missing";

const Networks = lazyReady(() => import("./allowed-networks").then((m) => m.AllowedNetworks));
void Promise.allSettled([Networks.preload()]);

/** `AllowedNetworks` for a page that shows it among other settings, which stay while its code loads and when it can't be. */
export function AllowedNetworks(props: ComponentProps<typeof Networks>) {
  return (
    <Contained quiet failed={(again) => <Missing size="sm" again={again} />}>
      <Suspense fallback={props.as === "row" ? <RowLoading hint={props.empty} /> : null}>
        <Networks {...props} />
      </Suspense>
    </Contained>
  );
}

const RowLoading = ({ hint }: { hint: string }) => (
  <SettingsRow
    title={t("kaeso.networks.title", "Allowed networks")}
    description={<Skeleton text={hint} />}
    control={<Skeleton shape="control" className="w-64" />}
  />
);
