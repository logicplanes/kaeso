import { useQuery } from "@tanstack/react-query";
import { signInMethodsQuery } from "./sign-in-api";

/** Whether this install sends email at all; a gateway that doesn't say yet counts as one that does. */
export const useSendsEmail = (): boolean => useQuery(signInMethodsQuery).data?.sends_email !== false;
