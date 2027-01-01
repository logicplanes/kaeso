import { useFormatters as useTasoFormatters } from "@logicplanes/taso/i18n";
import { withGateway, type Formatters } from "../format/index.js";

/** The formatters in the nearest `LocaleProvider`'s language and catalog. Use them in components instead of the plain functions, so a server rendering several requests at once formats each in its own language. Without a provider they are the plain formatters. */
export const useFormatters = (): Formatters => withGateway(useTasoFormatters());
