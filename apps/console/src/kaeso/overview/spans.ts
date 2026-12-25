/** The width of each small cell of a glance: three to a row, and the last fills what its row has left. */
export function cellSpan(index: number, count: number): string {
  const left = index === count - 1 ? 3 - (index % 3) : 1;
  return left === 3 ? "@dashboard-3:col-span-3" : left === 2 ? "@dashboard-3:col-span-2" : "@dashboard-3:col-span-1";
}
