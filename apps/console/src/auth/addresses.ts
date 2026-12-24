import { useSession } from "./session";

/** Where people, agents and callers of the Platform API reach this install: the console's own address. */
export const instanceOrigin = (): string => window.location.origin;

/** Where apps reach the model API: a hostname of its own when the install has one, or else the install's. */
export function useModelApiOrigin(): string {
  return useSession().api_url ?? instanceOrigin();
}
