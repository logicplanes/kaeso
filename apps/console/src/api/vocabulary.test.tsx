import { screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { setFormatLocale } from "@logicplanes/kaeso-ui/format";
import { type Locale } from "~/i18n";
import { applyLanguage } from "~/test/language";
import german from "~/i18n/locales/de/rights.json";
import english from "~/i18n/locales/en/rights.json";
import { ORG, PROJECT, catalogue, signedIn } from "~/test/fixtures";
import { member, paged } from "~/test/fixtures/org";
import { agents } from "~/test/fixtures/agents";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";
import { api, data } from "./client";
import { rightEnglish, translateBody } from "./vocabulary";
import { agentRightIds } from "./vocabulary-agents";

const speak = async (l: Locale) => {
  await applyLanguage(l);
  setFormatLocale(l);
};
afterEach(() => speak("en"));

const camel = (id: string) => id.replace(/[._]([a-z0-9])/g, (_, c: string) => c.toUpperCase());
const deleted = () =>
  member({
    user: { id: "usr_gone", name: "Deleted user", email: null },
    grant: {
      role: { id: "deleted", kind: "custom", name: "Deleted role" },
      rights: [],
      project_rights: [],
      rights_added: [],
      rights_removed: [],
      group_rights: [],
    },
  });

describe("the gateway's words in a German session", () => {
  it("name the built-in roles in German on the roles page", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([]));
    await renderApp(`/settings/orgs/${ORG}/members?tab=roles`, { locale: "de" });
    expect((await screen.findAllByText("Inhaber")).length).toBeGreaterThan(0);
    expect(screen.getAllByText("Entwickler").length).toBeGreaterThan(0);
  });

  it("name and describe every right of the catalogue in German", async () => {
    await speak("de");
    on("GET", "orgs/:org/rights", catalogue);
    const got = data(await api.GET("/platform/v1/orgs/{org}/rights", { params: { path: { org: ORG } } }));
    const catalog: Record<string, string> = german;
    const rights = [...got.org.categories, ...got.project.categories].flatMap((c) => c.rights);
    expect(rights.length).toBeGreaterThan(60);
    for (const right of rights) {
      const [englishName] = rightEnglish(right.id);
      expect(right.name, right.id).toBe(catalog[`rights.${camel(right.id)}.name`]);
      expect(right.name, right.id).not.toBe(englishName);
      expect(right.description, right.id).toBe(catalog[`rights.${camel(right.id)}.description`]);
    }
  });

  it("name the agent presets, instance presets and new rights in German", async () => {
    await speak("de");
    on("GET", "me/agents/catalogue", agents);
    const got = data(await api.GET("/platform/v1/me/agents/catalogue"));
    expect(got.presets.map((p) => p.name)).toEqual(["Observer", "Builder", "Operator", "Vollzugriff"]);
    expect(got.presets[0]?.description).toBe("Liest Nutzung, Kosten, Modelle, Limits, Log-Metadaten und Audit-Logs; nie Prompts oder Ausgaben.");
    expect(got.instance_presets.map((p) => p.name)).toEqual(["Keine", "Lesen", "Konfigurieren", "Admin"]);
    expect(got.instance.categories[0]?.name).toBe("Instanz");
    expect(got.instance.categories[0]?.rights[0]?.name).toBe("System ansehen");
    expect(got.account.categories[0]?.rights[0]?.name).toBe("Konto ansehen");
  });

  it("leave a preset the gateway already named in another way as it is", async () => {
    await speak("de");
    const renamed = { ...agents, presets: agents.presets.map((p) => ({ ...p, name: `${p.name}!`, description: "" })) };
    on("GET", "me/agents/catalogue", renamed);
    const got = data(await api.GET("/platform/v1/me/agents/catalogue"));
    expect(got.presets[0]).toMatchObject({ name: "Observer!", description: "" });
  });

  it("translate a right's description also when the gateway gave it another name", async () => {
    await speak("de");
    const english = agents.account.categories[0]?.rights[0]?.description;
    on("GET", "me/agents/catalogue", agents);
    const german = data(await api.GET("/platform/v1/me/agents/catalogue")).account.categories[0]?.rights[0]?.description;
    const categories = agents.account.categories.map((c) => ({ ...c, rights: c.rights.map((r) => ({ ...r, name: `${r.name}!` })) }));
    on("GET", "me/agents/catalogue", { ...agents, account: { ...agents.account, categories } });
    const got = data(await api.GET("/platform/v1/me/agents/catalogue")).account.categories[0]?.rights[0];
    expect(got).toMatchObject({ name: `${agents.account.categories[0]?.rights[0]?.name}!`, description: german });
    expect(german).not.toBe(english);
  });

  it("name deleted people and roles in German, except in logged records", async () => {
    await speak("de");
    on("GET", "orgs/:org/members", paged([deleted()]));
    on("GET", "orgs/:org/projects/:project/audit-log", paged([{ actor_name: "Deleted user", id: "evt_1", name: "Deleted user" }]));
    const members = data(await api.GET("/platform/v1/orgs/{org}/members", { params: { path: { org: ORG } } })).data;
    expect(members[0]?.user.name).toBe("Gelöschter Benutzer");
    expect(members[0]?.grant.role.name).toBe("Gelöschte Rolle");
    const logged = data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/audit-log", { params: { path: { org: ORG, project: PROJECT } } }));
    expect(JSON.stringify(logged)).toContain("Deleted user");
  });

  it("translate a status message the console knows", async () => {
    await speak("de");
    on("POST", "auth/magic-link", { status: "sent", message: "No such project, or you cannot see it." });
    const sent = data(await api.POST("/platform/v1/auth/magic-link", { body: { email: "ada@example.com" } }));
    expect(sent).toEqual({ status: "sent", message: "Projekt nicht gefunden oder nicht sichtbar." });
  });

  it("leave names and messages it doesn't know as the gateway wrote them", async () => {
    await speak("de");
    const body = [
      { id: "org.view", name: "Look around", description: "Our own words.", needs: [] },
      { id: "organization", name: "Everything else", rights: [] },
      { id: "owner", kind: "builtin", scope: "org", name: "Boss", description: "Runs the place." },
      { id: "nobody", kind: "builtin", scope: "org", name: "Nobody" },
    ];
    expect(await translateBody(body)).toBe(false);
    expect(body.map((n) => n.name)).toEqual(["Look around", "Everything else", "Boss", "Nobody"]);
    const status = { status: "sent", message: "Something the console has never seen." };
    expect(await translateBody(status)).toBe(false);
    expect(status.message).toBe("Something the console has never seen.");
  });
});

it("has the words of every right an agent may be given, not only of those a catalogue names today", async () => {
  await speak("de");
  const words = (texts: Record<string, string>, id: string) => ["name", "description"].map((what) => texts[`rights.${camel(id)}.${what}`]);
  const [first] = agents.account.categories;
  const rights = agentRightIds().map((id) => ({ ...first?.rights[0], id, name: words(english, id)[0], description: words(english, id)[1] }));
  on("GET", "me/agents/catalogue", { ...agents, account: { ...agents.account, categories: [{ ...first, rights }] } });
  const got = data(await api.GET("/platform/v1/me/agents/catalogue")).account.categories[0]?.rights;
  expect(got?.map((right) => [right.id, right.name, right.description])).toEqual(agentRightIds().map((id) => [id, ...words(german, id)]));
});
