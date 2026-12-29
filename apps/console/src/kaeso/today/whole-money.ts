import type { Money } from "~/format/currency";

/** A budget as people set it: without cents where it has none. */
export const wholeMoney = (money: Money, amount: string): string => (Number(amount) % 1 === 0 ? money.format(amount, { decimals: 0 }) : money.period(amount));
