import type { QueryClient } from "@tanstack/react-query";
import { inTime } from "~/api/in-time";
import { allKeysQuery } from "~/api/queries/keys";
import { catalogueQuery } from "~/api/queries/models";

/**
 * Asks early for the lists a new project has nothing in: their cells hold a sentence then, and on a phone everything under
 * them would move up. A project in use has both, and hundreds of keys or models are no reason to hold its page.
 */
export const emptyCells = (client: QueryClient, org: string, project: string, rights: ReadonlySet<string>) =>
  Promise.all([
    rights.has("models.view") && inTime(client, catalogueQuery(org, project)),
    rights.has("keys.all.view") && inTime(client, allKeysQuery(org, project)),
  ]);
