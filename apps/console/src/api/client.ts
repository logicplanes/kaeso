import createClient, { type Middleware } from "openapi-fetch";
import { locale, t } from "~/i18n";
import type { paths } from "./generated/schema";
import { askOrTakeEarly } from "./early";
import { ApiError, errorFromResponse, networkError } from "./errors";
import { rememberInstanceZone } from "./instance-zone";
import { viewingAs } from "~/auth/view-as";

const throwOnError: Middleware = {
  async onResponse({ response }) {
    if (!response.ok) throw await errorFromResponse(response);
    return response;
  },
  onError() {
    return networkError();
  },
};

const READS = new Set(["GET", "HEAD", "OPTIONS"]);

const previewChangesNothing: Middleware = {
  onRequest({ request, schemaPath }) {
    const view = viewingAs();
    if (!view || READS.has(request.method) || schemaPath.startsWith("/platform/v1/auth/")) return undefined;
    throw new ApiError({
      type: "permission_denied",
      status: 0,
      message: t("auth.viewAs.blocked", "Stop viewing as {name} to change things.", { name: view.name }),
    });
  },
};

const AS_LOGGED = /\/(logs|audit-log|playground)(\/|$)/;

const translateGatewayWords: Middleware = {
  async onResponse({ response, schemaPath }) {
    if (locale() === "en" || !response.ok || AS_LOGGED.test(schemaPath)) return undefined;
    if (!(response.headers.get("content-type") ?? "").includes("application/json")) return undefined;
    let body: unknown;
    try {
      const [{ translateBody }, parsed] = await Promise.all([import("./vocabulary"), response.clone().json() as Promise<unknown>]);
      if (!(await translateBody(parsed))) return undefined;
      body = parsed;
    } catch {
      return undefined;
    }
    const headers = new Headers(response.headers);
    headers.delete("content-length");
    return new Response(JSON.stringify(body), { status: response.status, statusText: response.statusText, headers });
  },
};

export const api = createClient<paths>({ baseUrl: "", credentials: "include", fetch: askOrTakeEarly });
api.use(previewChangesNothing, throwOnError, translateGatewayWords, rememberInstanceZone);

export function data<T>(result: { data?: T }): T {
  if (result.data === undefined)
    throw new ApiError({ type: "internal", status: 0, message: t("errors.emptyAnswer", "The gateway sent an empty answer. Try again.") });
  return result.data;
}

export const ifMatch = (resource: { revision: number } | undefined): { "If-Match"?: string } => (resource ? { "If-Match": `"${resource.revision}"` } : {});
