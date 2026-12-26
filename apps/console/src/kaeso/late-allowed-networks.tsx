import type { ComponentProps } from "react";
import { Contained } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";
import { Missing } from "~/shell/missing";

const Networks = lazyReady(() => import("./allowed-networks").then((m) => m.AllowedNetworks));
void Promise.allSettled([Networks.preload()]);

/** `AllowedNetworks` for a page that shows it among other settings, which stay when its code can't be loaded. */
export function AllowedNetworks(props: ComponentProps<typeof Networks>) {
  return (
    <Contained quiet failed={(again) => <Missing size="sm" again={again} />}>
      <Networks {...props} />
    </Contained>
  );
}
