import {
  createFormatters as createTasoFormatters,
  plainFormatters as plainTasoFormatters,
  type FormatSettings,
  type Formatters as TasoFormatters,
} from "@logicplanes/taso/format";

export * from "@logicplanes/taso/format";

/** Taso's formatters and those for what a gateway counts: tokens, context windows and prices per million tokens. */
export interface Formatters extends Omit<TasoFormatters, "formatCompact"> {
  formatTokens(value: number): string;
  /** A model's context or output limit as models are named: a multiple of 1,024 in binary thousands ("128K" for 131,072, "1M" for 1,048,576), anything else in decimal ones ("128K" for 128,000, "200K"). */
  formatContext(tokens: number): string;
  /** A price per million tokens, exactly as set: at least two decimals and up to six ("$0.075", "$4.00", "$1.25"). */
  formatPrice(amount: string): string;
}

const made = new WeakMap<TasoFormatters, Formatters>();

/** The same set each time for the same one of Taso's, so it can stand among a hook's dependencies. */
export function withGateway(taso: TasoFormatters): Formatters {
  const known = made.get(taso);
  if (known) return known;
  const { formatCompact, formatNumber, formatUSD } = taso;
  const formatters: Formatters = {
    ...taso,
    get locale() {
      return taso.locale;
    },
    formatTokens: formatCompact,
    formatContext(tokens: number): string {
      const binary = tokens % 1000 !== 0 && tokens % 1024 === 0;
      const k = binary ? tokens / 1024 : tokens / 1000;
      const unit = binary ? 1024 : 1000;
      if (tokens < 1000) return formatNumber(tokens, { maximumFractionDigits: 0 });
      if (k >= unit) return `${formatNumber(k / unit, { maximumFractionDigits: 1 })}M`;
      return `${formatNumber(k, { maximumFractionDigits: k < 10 ? 1 : 0 })}K`;
    },
    formatPrice(amount: string): string {
      const frac = /\.(\d*?)0*\s*$/.exec(amount)?.[1] ?? "";
      return formatUSD(amount, { decimals: Math.min(6, Math.max(2, frac.length)) });
    },
  };
  made.set(taso, formatters);
  return formatters;
}

/** Formatters bound to one language and catalog, for code outside React (a server handler, a worker) that knows its request's language. In components, `useFormatters` takes them from the nearest `LocaleProvider`. */
export const createFormatters = (settings: FormatSettings): Formatters => withGateway(createTasoFormatters(settings));

/** The plain formatters as one set, in the language set with `setFormatLocale`. */
export const plainFormatters = (): Formatters => withGateway(plainTasoFormatters());

export function formatTokens(value: number): string {
  return plainFormatters().formatTokens(value);
}

/** A model's context or output limit as models are named: a multiple of 1,024 in binary thousands ("128K" for 131,072, "1M" for 1,048,576), anything else in decimal ones ("128K" for 128,000, "200K"). */
export function formatContext(tokens: number): string {
  return plainFormatters().formatContext(tokens);
}

/** A price per million tokens, exactly as set: at least two decimals and up to six ("$0.075", "$4.00", "$1.25"). */
export function formatPrice(amount: string): string {
  return plainFormatters().formatPrice(amount);
}
