import { forwardRef } from "react";
import { ShareBar as TasoShareBar, type ShareBarProps as TasoShareBarProps } from "@logicplanes/taso/charts/share-bar";
import { useUiText } from "@logicplanes/taso/i18n";
import { useFormatters } from "../../i18n/formatters.js";
import { TOKEN_KIND_ORDER, tokenKindColor, tokenKindLabel, type TokenKind } from "./token-kinds.js";

export {
  TASO_SHARE_BAR_DEFAULT_VARIANTS as KAESO_SHARE_BAR_DEFAULT_VARIANTS,
  TASO_SHARE_BAR_VARIANTS as KAESO_SHARE_BAR_VARIANTS,
} from "@logicplanes/taso/charts/share-bar";
export type { Slice } from "@logicplanes/taso/charts/share-bar";

export type ShareBarProps =
  | (TasoShareBarProps & { tokens?: undefined })
  | (Omit<TasoShareBarProps, "slices" | "aria-label"> & {
      slices?: undefined;
      /** In place of `slices`, the kinds of tokens by count, each always in its own colour. */
      tokens: Partial<Record<TokenKind, number>>;
      "aria-label"?: string | undefined;
    });

export const ShareBar = forwardRef<HTMLDivElement, ShareBarProps>(function ShareBar(props, ref) {
  const t = useUiText();
  const { formatTokens } = useFormatters();
  if (!props.tokens) {
    const { tokens: _, ...slices } = props;
    return <TasoShareBar ref={ref} {...slices} />;
  }
  const { tokens, slices: _, loading, formatShort, "aria-label": label = t("shareBar.tokens", "Tokens"), ...rest } = props;
  return (
    <TasoShareBar
      ref={ref}
      {...rest}
      aria-label={label}
      loading={loading ? "values" : loading}
      formatShort={formatShort ?? (rest.formatValue ? undefined : formatTokens)}
      slices={TOKEN_KIND_ORDER.filter((kind) => tokens[kind] !== undefined).map((kind) => ({
        id: kind,
        label: tokenKindLabel(kind, t),
        value: tokens[kind] ?? 0,
        color: tokenKindColor(kind),
      }))}
    />
  );
});
ShareBar.displayName = "ShareBar";
