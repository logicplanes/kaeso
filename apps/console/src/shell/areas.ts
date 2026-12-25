export type Area = "home" | "project" | "settings" | "account";

/** Where an address is in the console. The rail follows the address itself, so an area is marked while its page still loads. */
export interface Place {
  area: Area;
  org?: string | undefined;
  project?: string | undefined;
}

export function placeOf(pathname: string): Place {
  const [, top, first, second, project] = pathname.split("/");
  if (top === "orgs") return second === "projects" && project ? { area: "project", org: first, project } : { area: "home", org: first };
  if (top !== "settings") return { area: "home" };
  return first === "account" || first === "about" ? { area: "account" } : { area: "settings", org: first === "orgs" ? second : undefined };
}

export const AREAS_KEY = "kaeso:areas";

/** Option and a number open the rail's areas, except in a browser on Linux, where they are the browser's own tabs. */
export const areaKeys = () => "kaesoShell" in window || !/Linux/.test(navigator.platform);
