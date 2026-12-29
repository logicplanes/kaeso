import { forwardRef } from "react";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { useLazyModuleRetried } from "../../utils/lazy-module.js";
import { Button } from "../button/button.js";
import { Empty } from "../empty/empty.js";
import { Skeleton } from "../skeleton/skeleton.js";
import type { CommandListProps } from "./command-list.js";
import { commandList } from "./load-list.js";

/** A `CommandList` whose code comes when somebody is about to open one, or once the page has been there for a while. */
export const LateList = forwardRef<HTMLInputElement, CommandListProps>(function LateList(props, ref) {
  const t = useUiText();
  const [loaded, retry, failed] = useLazyModuleRetried(commandList, true);
  if (loaded) return <loaded.CommandList ref={ref} {...props} />;
  if (failed)
    return (
      <Empty
        size="compact"
        tone="error"
        icon={icons.warning}
        title={t("dataTable.loadFailed", "Couldn't load these rows")}
        actions={
          <Button size="sm" leadingIcon={icons.retry} onClick={retry}>
            {t("dataTable.tryAgain", "Try again")}
          </Button>
        }
      />
    );
  return (
    <div className="p-16">
      <Skeleton announce shape="line" lines={4} />
    </div>
  );
});
LateList.displayName = "LateList";
