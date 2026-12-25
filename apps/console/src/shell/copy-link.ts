import { copyText } from "@logicplanes/kaeso-ui/utils";
import { t } from "~/i18n";
import { toast } from "./toast";

export function copyLink(url: string) {
  void copyText(url).then((copied) => copied && toast(t("shell.linkCopied", "Link copied")));
}
