use reqwest::Method;

use super::values::{ORG_ROLE, ORG_ROLE_LEFT_OUT, ORG_ROLE_NEVER_GIVEN, PROJECT_ROLES, RIGHT};
use super::words::{
    Noun, act, archive_question, archived, count, create, created, days, delete, email_head,
    expires_head, filter, id, kind_head, list, list_value, name, named, new_name, on_off, paged,
    remove_question, rename, role_head, saved_done, sentence, show, state, state_head, t, text,
    update, used,
};
use crate::i18n::tr;
use crate::resources::engine::PROJECT;
use crate::resources::spec::{Cmd, Col, Group, Kind, Lookup, Param, View, col};

const ORG: Noun = Noun {
    a: ["an organization", "eine Organisation", "组织"],
    many: ["organizations", "Organisationen", "组织"],
};
const PROJECT_NOUN: Noun = Noun {
    a: ["a project", "ein Projekt", "项目"],
    many: ["projects", "Projekte", "项目"],
};
const MEMBER: Noun = Noun {
    a: ["a member", "ein Mitglied", "成员"],
    many: ["members", "Mitglieder", "成员"],
};
const INVITE: Noun = Noun {
    a: ["an invitation", "eine Einladung", "邀请"],
    many: ["invitations", "Einladungen", "邀请"],
};
const ROLE: Noun = Noun {
    a: ["a role", "eine Rolle", "角色"],
    many: ["roles", "Rollen", "角色"],
};
const GROUP: Noun = Noun {
    a: ["a group", "eine Gruppe", "组"],
    many: ["groups", "Gruppen", "组"],
};
const KEY: Noun = Noun {
    a: ["an API key", "einen API-Schlüssel", "API 密钥"],
    many: ["API keys", "API-Schlüssel", "API 密钥"],
};
const PLATFORM_KEY: Noun = Noun {
    a: ["a platform key", "einen Plattform-Schlüssel", "平台密钥"],
    many: ["platform keys", "Plattform-Schlüssel", "平台密钥"],
};
const ACCOUNT: Noun = Noun {
    a: ["a service account", "ein Dienstkonto", "服务账号"],
    many: ["service accounts", "Dienstkonten", "服务账号"],
};
pub const USER: Lookup = Lookup {
    list: "orgs/{org}/members",
    paged: true,
    by: &["/user/email", "/user/name"],
    id: "/user/id",
    prefix: "usr_",
    command: "member list",
};
pub const KEY_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/projects/{project}/keys",
    paged: true,
    by: &["/name"],
    id: "/id",
    prefix: "key_",
    command: "key list",
};
const PLATFORM_KEY_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/platform-keys",
    paged: true,
    by: &["/name"],
    id: "/id",
    prefix: "opk_",
    command: "platform-key list",
};
pub const ACCOUNT_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/projects/{project}/service-accounts",
    paged: true,
    by: &["/name"],
    id: "/id",
    prefix: "svc_",
    command: "service-account list",
};
const INVITE_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/invites",
    paged: true,
    by: &["/email"],
    id: "/id",
    prefix: "inv_",
    command: "invite list",
};
const GROUP_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/groups",
    paged: false,
    by: &["/name", "/external_id"],
    id: "/id",
    prefix: "grp_",
    command: "group list",
};
const ROLE_LOOKUP: Lookup = Lookup {
    list: "orgs/{org}/roles",
    paged: false,
    by: &["/name"],
    id: "/id",
    prefix: "role_",
    command: "role list",
};

fn person(id: &'static str) -> Param {
    Param::arg(
        id,
        t("MEMBER", "MITGLIED", "成员"),
        t(
            "Their email address, name or id",
            "E-Mail-Adresse, Name oder ID",
            "邮箱、姓名或 ID",
        ),
    )
    .lookup(USER)
}

fn role_option(help: String) -> Param {
    text("role", "role", t("ROLE", "ROLLE", "角色"), help)
}

fn rights() -> [Param; 2] {
    [
        text(
            "add-right",
            "rights_added",
            list_value(),
            t(
                "Rights on top of the role",
                "Rechte zusätzlich zur Rolle",
                "在角色之外额外授予的权限",
            ),
        )
        .many(),
        text(
            "remove-right",
            "rights_removed",
            list_value(),
            t(
                "Rights taken from the role",
                "Rechte, die der Rolle genommen werden",
                "从角色中去除的权限",
            ),
        )
        .many(),
    ]
}

fn networks(help: String) -> Param {
    text(
        "allowed-networks",
        "allowed_networks",
        "CIDR,CIDR".to_owned(),
        help,
    )
    .many()
}

fn org_fields() -> Vec<Col> {
    vec![
        name(),
        id(),
        state(),
        col(t("CURRENCY", "WÄHRUNG", "货币"), "/currency"),
        col(
            t("LIMITS TIME ZONE", "ZEITZONE DER LIMITS", "限额时区"),
            "/limits_time_zone",
        ),
        col(
            t(
                "TWO-FACTOR REQUIRED",
                "ZWEI FAKTOREN PFLICHT",
                "强制双重验证",
            ),
            "/require_2fa",
        ),
        col(t("SSO REQUIRED", "SSO PFLICHT", "强制 SSO"), "/require_sso"),
        created(),
        col(
            t("DELETION DUE", "LÖSCHUNG AM", "计划删除时间"),
            "/deletion_due_at",
        )
        .date(),
    ]
}

pub fn org() -> Group {
    Group::new("org", String::new())
        .cmd(show(ORG, "orgs/{org}", org_fields()))
        .cmd(
            update(ORG, "orgs/{org}", org_fields())
                .param(rename())
                .param(text(
                    "currency",
                    "currency",
                    t("CODE", "CODE", "代码"),
                    t(
                        "The currency costs are shown in, such as EUR",
                        "Die Währung, in der Kosten gezeigt werden, etwa EUR",
                        "显示费用所用的货币，如 EUR",
                    ),
                ))
                .param(text(
                    "limits-time-zone",
                    "limits_time_zone",
                    t("ZONE", "ZONE", "时区"),
                    t(
                        "The time zone budgets reset in, such as Europe/Berlin",
                        "Die Zeitzone, in der Budgets zurückgesetzt werden, etwa Europe/Berlin",
                        "预算重置所依据的时区，如 Europe/Berlin",
                    ),
                )),
        )
        .cmd(
            Cmd::new(
                "delete",
                Method::DELETE,
                "orgs/{org}",
                t(
                    "Schedule an organization for deletion",
                    "Eine Organisation zur Löschung vormerken",
                    "计划删除组织",
                ),
                super::words::item(org_fields()),
            )
            .alias("rm")
            .confirm(|_| {
                t(
                    "Schedule this organization for deletion? Its keys stop working at once.",
                    "Diese Organisation zur Löschung vormerken? Ihre Schlüssel funktionieren sofort nicht mehr.",
                    "计划删除此组织？其密钥将立即失效。",
                )
            })
            .done(t(
                "Scheduled for deletion; `kaeso org restore` brings it back until then.",
                "Zur Löschung vorgemerkt; bis dahin holt `kaeso org restore` sie zurück.",
                "已计划删除；在此之前可用 `kaeso org restore` 恢复。",
            )),
        )
        .cmd(act(
            "restore",
            Method::POST,
            "orgs/{org}/restore",
            t(
                "Take back an organization's deletion",
                "Die Löschung einer Organisation zurücknehmen",
                "撤销组织的删除计划",
            ),
            org_fields(),
            t("Restored.", "Wiederhergestellt.", "已恢复。"),
        ))
        .cmd(
            Cmd::new(
                "leave",
                Method::DELETE,
                "me/memberships/{org}",
                t(
                    "Leave an organization",
                    "Eine Organisation verlassen",
                    "退出组织",
                ),
                View::Gone { flag: "left" },
            )
            .confirm(|_| {
                t(
                    "Leave this organization? You lose access to everything in it.",
                    "Diese Organisation verlassen? Sie verlieren den Zugriff auf alles darin.",
                    "退出此组织？您将失去其中所有内容的访问权限。",
                )
            })
            .done(t("You left.", "Sie sind ausgetreten.", "您已退出。")),
        )
}

fn project_fields() -> Vec<Col> {
    vec![
        name(),
        id(),
        col(t("RETRIES", "WIEDERHOLUNGEN", "重试次数"), "/retries"),
        col(
            t("CONTENT LOGGING", "INHALTE PROTOKOLLIEREN", "记录内容"),
            "/content_logging",
        ),
        col(
            t("ALLOWED NETWORKS", "ERLAUBTE NETZE", "允许的网络"),
            "/allowed_networks",
        ),
        created(),
        col(t("ARCHIVED", "ARCHIVIERT", "归档时间"), "/archived_at").date(),
    ]
}

pub fn project() -> Group {
    let one = || named("project", PROJECT);
    Group::new("project", String::new())
        .cmd(
            show(
                PROJECT_NOUN,
                "orgs/{org}/projects/{project}",
                project_fields(),
            )
            .param(one()),
        )
        .cmd(create(PROJECT_NOUN, "orgs/{org}/projects", project_fields()).param(new_name()))
        .cmd(
            update(
                PROJECT_NOUN,
                "orgs/{org}/projects/{project}",
                project_fields(),
            )
            .param(one())
            .param(rename())
            .param(
                text(
                    "retries",
                    "retries",
                    count(),
                    t(
                        "How often a failed provider call is tried again, 0 to 5",
                        "Wie oft ein fehlgeschlagener Anbieteraufruf wiederholt wird, 0 bis 5",
                        "服务商调用失败后的重试次数，0 到 5",
                    ),
                )
                .int(),
            ),
        )
        .cmd(
            act(
                "archive",
                Method::POST,
                "orgs/{org}/projects/{project}/archive",
                t("Archive a project", "Ein Projekt archivieren", "归档项目"),
                project_fields(),
                t("Archived.", "Archiviert.", "已归档。"),
            )
            .param(one())
            .confirm(archive_question),
        )
}

fn member_columns() -> Vec<Col> {
    vec![
        col(t("NAME", "NAME", "姓名"), "/user/name"),
        col(email_head(), "/user/email"),
        col(role_head(), "/grant/role"),
        col(t("JOINED", "BEIGETRETEN", "加入时间"), "/joined_at").date(),
        col("ID".to_owned(), "/user/id"),
    ]
}

fn member_fields() -> Vec<Col> {
    let mut fields = member_columns();
    fields.push(col(
        t("RIGHTS ADDED", "ZUSÄTZLICHE RECHTE", "额外权限"),
        "/grant/rights_added",
    ));
    fields.push(col(
        t("RIGHTS REMOVED", "ENTZOGENE RECHTE", "去除的权限"),
        "/grant/rights_removed",
    ));
    fields
}

pub fn member() -> Group {
    const ORG_PATH: &str = "orgs/{org}/members/{user}";
    const PROJECT_PATH: &str = "orgs/{org}/projects/{project}/members/{user}";
    let role = || {
        role_option(tr!(
            "The role: a built-in role's name such as {ORG_ROLE}, or a custom role's id",
            "Die Rolle: der Name einer eingebauten Rolle wie {ORG_ROLE} oder die ID einer eigenen",
            "角色：内置角色名（如 {ORG_ROLE}），或自定义角色的 ID"
        ))
    };
    Group::new(
        "member",
        t(
            "Work with the members of an organization or a project",
            "Mit den Mitgliedern einer Organisation oder eines Projekts arbeiten",
            "管理组织或项目的成员",
        ),
    )
    .alias("members")
    .cmd(
        paged(MEMBER, "orgs/{org}/members", "members", member_columns())
            .alt("project", "orgs/{org}/projects/{project}/members")
            .param(
                filter(
                    "role",
                    "role",
                    t("ROLE", "ROLLE", "角色"),
                    t(
                        "Only members with this organization role",
                        "Nur Mitglieder mit dieser Organisationsrolle",
                        "仅列出具有此组织角色的成员",
                    ),
                )
                .off("project"),
            ),
    )
    .cmd(
        show(MEMBER, ORG_PATH, member_fields())
            .alt("project", PROJECT_PATH)
            .param(person("user")),
    )
    .cmd(
        Cmd::new(
            "add",
            Method::POST,
            "orgs/{org}/projects/{project}/members",
            t(
                "Add a member of the organization to a project",
                "Ein Mitglied der Organisation in ein Projekt aufnehmen",
                "将组织成员加入项目",
            ),
            super::words::item(member_fields()),
        )
        .param(
            Param::body_arg(
                "user_id",
                t("MEMBER", "MITGLIED", "成员"),
                t(
                    "Their email address, name or id",
                    "E-Mail-Adresse, Name oder ID",
                    "邮箱、姓名或 ID",
                ),
            )
            .lookup(USER),
        )
        .param(role())
        .params(rights().into())
        .done(t("Added.", "Aufgenommen.", "已加入。")),
    )
    .cmd(
        update(MEMBER, ORG_PATH, member_fields())
            .alt("project", PROJECT_PATH)
            .param(person("user"))
            .param(role())
            .params(rights().into()),
    )
    .cmd(
        Cmd::new(
            "remove",
            Method::DELETE,
            ORG_PATH,
            t(
                "Remove a member from the organization or a project",
                "Ein Mitglied aus der Organisation oder einem Projekt entfernen",
                "将成员移出组织或项目",
            ),
            View::Gone { flag: "removed" },
        )
        .alias("rm")
        .alt("project", PROJECT_PATH)
        .param(person("user"))
        .confirm(remove_question)
        .done(t("Removed.", "Entfernt.", "已移除。")),
    )
}

fn invite_fields() -> Vec<Col> {
    vec![
        col(email_head(), "/email"),
        col(role_head(), "/role"),
        col(state_head(), "/status"),
        col(expires_head(), "/expires_at").date(),
        id(),
    ]
}

fn not_emailed() -> String {
    t(
        "The invitation is there, but this install sends no email, so nobody is told. Its operator prints the link with `kaeso-instance user invite-link <email>` where the gateway runs.",
        "Die Einladung liegt bereit, aber diese Installation verschickt keine E-Mails, daher erfährt niemand davon. Den Link gibt ihr Betreiber mit `kaeso-instance user invite-link <email>` dort aus, wo das Gateway läuft.",
        "邀请已创建，但此实例不发送邮件，因此不会通知任何人。运维人员可在网关运行的位置执行 `kaeso-instance user invite-link <email>` 打印链接。",
    )
}

pub fn invite() -> Group {
    let one = || {
        Param::arg(
            "invite",
            t("INVITATION", "EINLADUNG", "邀请"),
            t(
                "The invited email address or the invitation's id",
                "Die eingeladene E-Mail-Adresse oder die ID der Einladung",
                "受邀邮箱或邀请的 ID",
            ),
        )
        .lookup(INVITE_LOOKUP)
    };
    Group::new(
        "invite",
        t(
            "Work with invitations to an organization",
            "Mit Einladungen in eine Organisation arbeiten",
            "管理组织邀请",
        ),
    )
    .alias("invites")
    .cmd(
        paged(INVITE, "orgs/{org}/invites", "invites", invite_fields()).param(
            filter(
                "pending",
                "pending",
                String::new(),
                t(
                    "Only invitations still waiting for an answer",
                    "Nur Einladungen, die noch auf Antwort warten",
                    "仅列出尚未答复的邀请",
                ),
            )
            .switch(),
        ),
    )
    .cmd(show(INVITE, "orgs/{org}/invites/{invite}", invite_fields()).param(one()))
    .cmd(
        create(INVITE, "orgs/{org}/invites", invite_fields())
            .param(Param::body_arg(
                "email",
                t("EMAIL", "E-MAIL", "邮箱"),
                t(
                    "The address to invite",
                    "Die Adresse, die eingeladen wird",
                    "要邀请的邮箱",
                ),
            ))
            .param(role_option(tr!(
                "The organization role they get, such as {ORG_ROLE}; by default {ORG_ROLE_LEFT_OUT}",
                "Die Organisationsrolle, die sie bekommen, etwa {ORG_ROLE}; ohne Angabe {ORG_ROLE_LEFT_OUT}",
                "其获得的组织角色，如 {ORG_ROLE}；默认 {ORG_ROLE_LEFT_OUT}"
            )))
            .done(t(
                "Invited; the invitation is on its way by email.",
                "Eingeladen; die Einladung ist per E-Mail unterwegs.",
                "已邀请；邀请邮件已发出。",
            ))
            .done_unless("/sends_email", not_emailed()),
    )
    .cmd(
        act(
            "resend",
            Method::POST,
            "orgs/{org}/invites/{invite}/resend",
            t(
                "Send an invitation again",
                "Eine Einladung erneut senden",
                "重新发送邀请",
            ),
            invite_fields(),
            t("Sent again.", "Erneut gesendet.", "已重新发送。"),
        )
        .param(one())
        .done_unless("/sends_email", not_emailed()),
    )
    .cmd(delete(INVITE, "orgs/{org}/invites/{invite}").param(one()))
}

fn group_columns() -> Vec<Col> {
    vec![
        name(),
        col(t("SOURCE", "QUELLE", "来源"), "/source"),
        col(t("MEMBERS", "MITGLIEDER", "成员"), "/members").count(),
        id(),
    ]
}

fn group_fields() -> Vec<Col> {
    let mut fields = group_columns();
    fields.push(col(
        t("PROVIDER ID", "ANBIETER-ID", "身份提供方 ID"),
        "/external_id",
    ));
    fields.push(col(t("SYNCED", "ABGEGLICHEN", "同步于"), "/synced_at").ago());
    fields.push(col(role_head(), "/grants/role"));
    fields.push(col(t("PROJECTS", "PROJEKTE", "项目"), "/grants/projects").with(project_grants));
    fields.push(col(t("PEOPLE", "PERSONEN", "人员"), "/people").with(people));
    fields
}

fn project_grants(item: &serde_json::Value) -> String {
    item.as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let models = match p["models"].as_array() {
                Some(m) => format!(" ({} models)", m.len()),
                None => String::new(),
            };
            format!(
                "{}={}{models}",
                p["project"].as_str().unwrap_or_default(),
                p["role"].as_str().unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn people(item: &serde_json::Value) -> String {
    item.as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            p["email"]
                .as_str()
                .or(p["name"].as_str())
                .or(p["user"].as_str())
                .unwrap_or_default()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn group() -> Group {
    const ONE: &str = "orgs/{org}/groups/{group}";
    const PERSON: &str = "orgs/{org}/groups/{group}/members/{user}";
    let one = || named("group", GROUP_LOOKUP);
    let external = |help: String| text("external-id", "external_id", t("ID", "ID", "ID"), help);
    Group::new(
        "group",
        t(
            "Work with an organization's groups: from SCIM, sign-ins or made in Kaeso",
            "Mit den Gruppen einer Organisation arbeiten: aus SCIM, Anmeldungen oder in Kaeso erstellt",
            "管理组织的组：来自 SCIM、登录或在 Kaeso 中创建",
        ),
    )
    .alias("groups")
    .cmd(
        list(GROUP, "orgs/{org}/groups", "groups", group_columns()).param(
            filter(
                "member",
                "member",
                t("MEMBER", "MITGLIED", "成员"),
                t(
                    "Only the groups this member is in, by id",
                    "Nur die Gruppen dieses Mitglieds, per ID",
                    "仅列出此成员所在的组（按 ID）",
                ),
            )
            .lookup(USER),
        ),
    )
    .cmd(show(GROUP, ONE, group_fields()).param(one()))
    .cmd(
        create(GROUP, "orgs/{org}/groups", group_fields())
            .param(new_name())
            .param(external(t(
                "For a group sign-ins name: the value of their group claim",
                "Für eine Gruppe, die Anmeldungen nennen: der Wert ihres Gruppen-Claims",
                "对于登录所指定的组：其组声明的值",
            ))),
    )
    .cmd(
        update(GROUP, ONE, group_fields())
            .param(one())
            .param(rename())
            .param(external(t(
                "A new identity provider id, for a group sign-ins name",
                "Eine neue Anbieter-ID, für eine Gruppe, die Anmeldungen nennen",
                "新的身份提供方 ID（适用于登录所指定的组）",
            ))),
    )
    .cmd(
        act(
            "grants",
            Method::PUT,
            "orgs/{org}/groups/{group}/grants",
            t(
                "Set what a group gives its members; what you leave out it no longer gives",
                "Festlegen, was eine Gruppe ihren Mitgliedern gibt; was fehlt, gibt sie nicht mehr",
                "设置组授予其成员的内容；未列出的将不再授予",
            ),
            group_fields(),
            saved_done(),
        )
        .param(one())
        .param(role_option(tr!(
            "The organization role, such as {ORG_ROLE}; never {ORG_ROLE_NEVER_GIVEN}. Left out, the group gives none",
            "Die Organisationsrolle, etwa {ORG_ROLE}; nie {ORG_ROLE_NEVER_GIVEN}. Ohne Angabe gibt die Gruppe keine",
            "组织角色，如 {ORG_ROLE}；不能是 {ORG_ROLE_NEVER_GIVEN}。省略时该组不授予组织角色"
        )))
        .param(
            text(
                "projects",
                "projects",
                "JSON".to_owned(),
                t(
                    r#"Roles in projects, as [{"project":"prj_…","role":"developer","models":["model_…"]}]. Left out, the group gives none"#,
                    r#"Rollen in Projekten, als [{"project":"prj_…","role":"developer","models":["model_…"]}]. Ohne Angabe gibt die Gruppe keine"#,
                    r#"项目中的角色，格式如 [{"project":"prj_…","role":"developer","models":["model_…"]}]。省略时该组不授予项目角色"#,
                ),
            )
            .json(),
        ),
    )
    .cmd(
        act(
            "add",
            Method::PUT,
            PERSON,
            t(
                "Add a member of the organization to a group made in Kaeso",
                "Ein Mitglied der Organisation in eine in Kaeso erstellte Gruppe aufnehmen",
                "将组织成员加入在 Kaeso 中创建的组",
            ),
            group_fields(),
            t("Added.", "Aufgenommen.", "已加入。"),
        )
        .param(one())
        .param(person("user")),
    )
    .cmd(
        act(
            "remove",
            Method::DELETE,
            PERSON,
            t(
                "Take someone out of a group made in Kaeso",
                "Jemanden aus einer in Kaeso erstellten Gruppe nehmen",
                "将某人移出在 Kaeso 中创建的组",
            ),
            group_fields(),
            t("Removed.", "Entfernt.", "已移除。"),
        )
        .alias("rm-member")
        .param(one())
        .param(person("user")),
    )
    .cmd(delete(GROUP, ONE).param(one()))
}

fn role_fields() -> Vec<Col> {
    vec![
        name(),
        col(t("SCOPE", "GELTUNG", "范围"), "/scope"),
        col(kind_head(), "/kind"),
        col(t("HOLDERS", "INHABER", "持有者"), "/holders").count(),
        id(),
    ]
}

fn role_details() -> Vec<Col> {
    let mut fields = role_fields();
    fields.push(col(
        t("DESCRIPTION", "BESCHREIBUNG", "描述"),
        "/description",
    ));
    fields.push(col(t("RIGHTS", "RECHTE", "权限"), "/rights"));
    fields.push(col(
        t("PROJECT RIGHTS", "PROJEKTRECHTE", "项目权限"),
        "/project_rights",
    ));
    fields
}

pub fn role() -> Group {
    let one = || named("role", ROLE_LOOKUP);
    let scope = |help: String| {
        Param::query("scope", "scope", "org|project".to_owned(), help).choices(&["org", "project"])
    };
    let description = || {
        text(
            "description",
            "description",
            t("TEXT", "TEXT", "文本"),
            t(
                "What the role is for",
                "Wofür die Rolle da ist",
                "角色的用途",
            ),
        )
    };
    let rights = |required: bool| {
        let param = text(
            "rights",
            "rights",
            list_value(),
            tr!(
                "The rights it holds, such as {RIGHT}; `kaeso api get orgs/ORG/rights` lists them",
                "Die Rechte der Rolle, etwa {RIGHT}; `kaeso api get orgs/ORG/rights` listet sie",
                "角色拥有的权限，如 {RIGHT}；`kaeso api get orgs/ORG/rights` 可列出全部"
            ),
        )
        .many();
        if required { param.required() } else { param }
    };
    let project_rights = || {
        text(
            "project-rights",
            "project_rights",
            list_value(),
            t(
                "For an organization role: the project rights it holds in every project",
                "Für eine Organisationsrolle: die Projektrechte, die sie in jedem Projekt hat",
                "对组织角色：其在每个项目中拥有的项目权限",
            ),
        )
        .many()
    };
    Group::new(
        "role",
        t("Work with roles", "Mit Rollen arbeiten", "管理角色"),
    )
    .alias("roles")
    .cmd(
        list(ROLE, "orgs/{org}/roles", "roles", role_fields()).param(scope(t(
            "Only roles of this scope",
            "Nur Rollen dieser Geltung",
            "仅列出此范围的角色",
        ))),
    )
    .cmd(show(ROLE, "orgs/{org}/roles/{role}", role_details()).param(one()))
    .cmd(
        create(ROLE, "orgs/{org}/roles", role_details())
            .param(new_name())
            .param(
                text(
                    "scope",
                    "scope",
                    "org|project".to_owned(),
                    t(
                        "What it is a role in: the organization or a project",
                        "Worin die Rolle gilt: in der Organisation oder in einem Projekt",
                        "角色的适用范围：组织或项目",
                    ),
                )
                .choices(&["org", "project"])
                .required(),
            )
            .param(rights(true))
            .param(project_rights())
            .param(description()),
    )
    .cmd(
        update(ROLE, "orgs/{org}/roles/{role}", role_details())
            .param(one())
            .param(rename())
            .param(rights(false))
            .param(project_rights())
            .param(description()),
    )
    .cmd(delete(ROLE, "orgs/{org}/roles/{role}").param(one()))
}

fn key_columns() -> Vec<Col> {
    vec![
        name(),
        col(t("KEY", "SCHLÜSSEL", "密钥"), "/redacted"),
        state(),
        used(),
        col(expires_head(), "/expires_at").date(),
        id(),
    ]
}

fn key_fields() -> Vec<Col> {
    let mut fields = key_columns();
    fields.push(col(t("OWNER", "INHABER", "所有者"), "/principal"));
    fields.push(col(
        t("ALLOWED NETWORKS", "ERLAUBTE NETZE", "允许的网络"),
        "/allowed_networks",
    ));
    fields.push(created());
    fields
}

fn lifetime() -> [Param; 3] {
    [
        text(
            "expires",
            "expires_in_days",
            t("DAYS|DATE|never", "TAGE|DATUM|never", "天数|日期|never"),
            t(
                "When it stops working: after 1, 7, 30 or 90 days, when a day such as 2027-03-31 starts in the instance's time zone, or never; by default never, which a project can forbid",
                "Wann er aufhört zu gelten: nach 1, 7, 30 oder 90 Tagen, mit dem Beginn eines Tages wie 2027-03-31 in der Zeitzone der Instanz oder mit never nie; ohne Angabe nie, was ein Projekt verbieten kann",
                "失效时间：1、7、30 或 90 天后，某日（例如 2027-03-31，按实例时区）开始时，或 never（永不）；默认永不失效，项目可禁止这样做",
            ),
        )
        .kind(Kind::Expiry),
        text(
            "expires-in-days",
            "expires_in_days",
            days(),
            t(
                "Stop working after 1, 7, 30 or 90 days; by default never",
                "Nach 1, 7, 30 oder 90 Tagen nicht mehr funktionieren; ohne Angabe nie",
                "在 1、7、30 或 90 天后失效；默认永不失效",
            ),
        )
        .int(),
        text(
            "expires-on",
            "expires_on",
            t("DATE", "DATUM", "日期"),
            t(
                "Stop working when this day starts in the instance's time zone, as 2026-12-31",
                "Mit dem Beginn dieses Tages in der Zeitzone der Instanz nicht mehr funktionieren, als 2026-12-31",
                "在该日（按实例时区）开始时失效，格式如 2026-12-31",
            ),
        ),
    ]
}

fn grace() -> Param {
    text(
        "grace-hours",
        "grace_hours",
        t("HOURS", "STUNDEN", "小时"),
        t(
            "How long the old key keeps working: 0, 1, 24 or 168 hours; by default 0",
            "Wie lange der alte Schlüssel weiter funktioniert: 0, 1, 24 oder 168 Stunden; ohne Angabe 0",
            "旧密钥继续有效的时长：0、1、24 或 168 小时；默认 0",
        ),
    )
    .int()
}

fn key_networks() -> Param {
    networks(t(
        "Only take requests from these networks",
        "Nur Anfragen aus diesen Netzen annehmen",
        "仅接受来自这些网络的请求",
    ))
}

fn secret(done: String, at: &'static str, fields: Vec<Col>) -> (View, String) {
    (
        View::Secret {
            secret: "/secret",
            at,
            fields,
        },
        done,
    )
}

fn switches(
    group: Group,
    base: &'static [&'static str; 3],
    one: &dyn Fn() -> Param,
    fields: &dyn Fn() -> Vec<Col>,
    noun: Noun,
) -> Group {
    let [enable, disable, archive] = *base;
    group
        .cmd(
            act(
                "enable",
                Method::POST,
                enable,
                sentence("Turn on", "einschalten", "启用", noun.one()),
                fields(),
                t("Turned on.", "Eingeschaltet.", "已启用。"),
            )
            .param(one()),
        )
        .cmd(
            act(
                "disable",
                Method::POST,
                disable,
                sentence("Turn off", "ausschalten", "停用", noun.one()),
                fields(),
                t("Turned off.", "Ausgeschaltet.", "已停用。"),
            )
            .param(one()),
        )
        .cmd(
            act(
                "archive",
                Method::POST,
                archive,
                sentence("Archive", "archivieren", "归档", noun.one()),
                fields(),
                t("Archived.", "Archiviert.", "已归档。"),
            )
            .param(one())
            .confirm(archive_question),
        )
}

pub fn key() -> Group {
    const ONE: &str = "orgs/{org}/projects/{project}/keys/{key}";
    let one = || named("key", KEY_LOOKUP);
    let (created_view, created_text) = secret(
        t("Created the key:", "Schlüssel angelegt:", "已创建密钥："),
        "",
        key_fields(),
    );
    let (rotated_view, rotated_text) = secret(
        t(
            "Rotated; the new key:",
            "Rotiert; der neue Schlüssel:",
            "已轮换；新密钥：",
        ),
        "",
        key_fields(),
    );
    let group = Group::new(
        "key",
        t(
            "Work with a project's API keys",
            "Mit den API-Schlüsseln eines Projekts arbeiten",
            "管理项目的 API 密钥",
        ),
    )
    .alias("keys")
    .cmd(
        paged(
            KEY,
            "orgs/{org}/projects/{project}/keys",
            "keys",
            key_columns(),
        )
        .alt("mine", "me/keys")
        .param(
            Param::arg(
                "mine",
                String::new(),
                t(
                    "Your own keys in every project instead",
                    "Stattdessen Ihre eigenen Schlüssel in allen Projekten",
                    "改为列出您在所有项目中的密钥",
                ),
            )
            .flagged()
            .switch(),
        )
        .param(
            filter(
                "user",
                "user",
                t("MEMBER", "MITGLIED", "成员"),
                t(
                    "Only this member's keys",
                    "Nur die Schlüssel dieses Mitglieds",
                    "仅列出此成员的密钥",
                ),
            )
            .lookup(USER)
            .off("mine"),
        )
        .param(
            filter(
                "service-account",
                "service_account",
                t("ACCOUNT", "KONTO", "账户"),
                t(
                    "Only this service account's keys",
                    "Nur die Schlüssel dieses Dienstkontos",
                    "仅列出此服务账号的密钥",
                ),
            )
            .lookup(ACCOUNT_LOOKUP)
            .off("mine"),
        )
        .param(archived()),
    )
    .cmd(show(KEY, ONE, key_fields()).param(one()))
    .cmd(
        Cmd::new(
            "create",
            Method::POST,
            "orgs/{org}/projects/{project}/keys",
            t(
                "Create an API key for yourself or a service account",
                "Einen API-Schlüssel für sich oder ein Dienstkonto anlegen",
                "为自己或服务账号创建 API 密钥",
            ),
            created_view,
        )
        .alt(
            "service-account",
            "orgs/{org}/projects/{project}/service-accounts/{service-account}/keys",
        )
        .param(new_name())
        .param(
            Param::arg(
                "service-account",
                t("ACCOUNT", "KONTO", "账户"),
                t(
                    "Make it this service account's key instead of your own",
                    "Den Schlüssel diesem Dienstkonto statt Ihnen selbst geben",
                    "将密钥归属于此服务账号而非您本人",
                ),
            )
            .flagged()
            .lookup(ACCOUNT_LOOKUP),
        )
        .params(lifetime().into())
        .param(key_networks())
        .param(
            text(
                "models",
                "models",
                list_value(),
                t(
                    "Only let it use these models, by their catalogue ids",
                    "Nur diese Modelle erlauben, nach ihren Katalog-IDs",
                    "仅允许使用这些模型（目录 ID）",
                ),
            )
            .many(),
        )
        .param(
            text(
                "tools",
                "tools",
                on_off(),
                t(
                    "Whether it may call tools through the project's MCP portal",
                    "Ob er über das MCP-Portal des Projekts Werkzeuge aufrufen darf",
                    "是否可通过项目的 MCP 门户调用工具",
                ),
            )
            .bool(),
        )
        .done(created_text),
    )
    .cmd(
        act(
            "rename",
            Method::PATCH,
            ONE,
            t(
                "Give an API key another name",
                "Einem API-Schlüssel einen anderen Namen geben",
                "重命名 API 密钥",
            ),
            key_fields(),
            saved_done(),
        )
        .param(one())
        .param(Param::body_arg(
            "name",
            t("NEW-NAME", "NEUER-NAME", "新名称"),
            t("The new name", "Der neue Name", "新名称"),
        )),
    )
    .cmd(
        Cmd::new(
            "rotate",
            Method::POST,
            "orgs/{org}/projects/{project}/keys/{key}/rotate",
            t(
                "Replace an API key with a new one",
                "Einen API-Schlüssel durch einen neuen ersetzen",
                "用新密钥替换 API 密钥",
            ),
            rotated_view,
        )
        .param(one())
        .param(grace())
        .params(lifetime().into())
        .fixed("grace_hours", serde_json::json!(0))
        .done(rotated_text),
    )
    .cmd(
        act(
            "networks",
            Method::PUT,
            "orgs/{org}/projects/{project}/keys/{key}/allowed-networks",
            t(
                "Set the networks an API key takes requests from",
                "Die Netze festlegen, aus denen ein API-Schlüssel Anfragen annimmt",
                "设置 API 密钥接受请求的网络",
            ),
            key_fields(),
            saved_done(),
        )
        .param(one())
        .param(
            Param::body_arg(
                "allowed_networks",
                "CIDR,CIDR".to_owned(),
                t(
                    "The networks, such as 203.0.113.0/24; \"\" for every network",
                    "Die Netze, etwa 203.0.113.0/24; \"\" für jedes Netz",
                    "网络，如 203.0.113.0/24；\"\" 表示任意网络",
                ),
            )
            .many(),
        ),
    );
    let mut group = switches(
        group,
        &[
            "orgs/{org}/projects/{project}/keys/{key}/enable",
            "orgs/{org}/projects/{project}/keys/{key}/disable",
            "orgs/{org}/projects/{project}/keys/{key}/archive",
        ],
        &one,
        &key_fields,
        KEY,
    );
    // Everyone may archive a key of their own; the project's path is for those who manage all.
    if let Some(archive) = group.commands.iter_mut().find(|c| c.name == "archive") {
        archive.alt.push(("mine", "me/keys/{key}/archive"));
        archive.params.push(
            Param::arg(
                "mine",
                String::new(),
                t(
                    "Your own key, in any project; needs no right to manage the project's keys",
                    "Ihr eigener Schlüssel in jedem Projekt; braucht kein Recht, die Schlüssel des Projekts zu verwalten",
                    "您在任意项目中的密钥；无需管理项目密钥的权限",
                ),
            )
            .flagged()
            .switch(),
        );
    }
    group
}

fn platform_key_fields() -> Vec<Col> {
    let mut fields = key_columns();
    fields.push(col(
        t("ALLOWED NETWORKS", "ERLAUBTE NETZE", "允许的网络"),
        "/allowed_networks",
    ));
    fields.push(created());
    fields
}

pub fn platform_key() -> Group {
    let one = || named("key", PLATFORM_KEY_LOOKUP);
    let group = Group::new(
        "platform-key",
        t(
            "Work with an organization's keys for the Platform API",
            "Mit den Schlüsseln einer Organisation für die Platform API arbeiten",
            "管理组织的 Platform API 密钥",
        ),
    )
    .alias("platform-keys")
    .cmd(
        paged(
            PLATFORM_KEY,
            "orgs/{org}/platform-keys",
            "keys",
            key_columns(),
        )
        .param(archived()),
    )
    .cmd(
        show(
            PLATFORM_KEY,
            "orgs/{org}/platform-keys/{key}",
            platform_key_fields(),
        )
        .param(one()),
    );
    switches(
        group,
        &[
            "orgs/{org}/platform-keys/{key}/enable",
            "orgs/{org}/platform-keys/{key}/disable",
            "orgs/{org}/platform-keys/{key}/archive",
        ],
        &one,
        &platform_key_fields,
        PLATFORM_KEY,
    )
}

fn account_fields() -> Vec<Col> {
    vec![
        name(),
        col(role_head(), "/grant/role"),
        created(),
        col(t("ARCHIVED", "ARCHIVIERT", "归档时间"), "/archived_at").date(),
        id(),
    ]
}

fn project_role_help() -> String {
    let [admin, developer, viewer] = PROJECT_ROLES;
    tr!(
        "Its project role: {admin}, {developer}, {viewer}, or a custom role's id",
        "Seine Projektrolle: {admin}, {developer}, {viewer} oder die ID einer eigenen Rolle",
        "其项目角色：{admin}、{developer}、{viewer}，或自定义角色的 ID"
    )
}

pub fn service_account() -> Group {
    const ONE: &str = "orgs/{org}/projects/{project}/service-accounts/{account}";
    let one = || named("account", ACCOUNT_LOOKUP);
    let role = || role_option(project_role_help());
    Group::new(
        "service-account",
        t(
            "Work with a project's service accounts",
            "Mit den Dienstkonten eines Projekts arbeiten",
            "管理项目的服务账号",
        ),
    )
    .alias("service-accounts")
    .cmd(
        paged(
            ACCOUNT,
            "orgs/{org}/projects/{project}/service-accounts",
            "service_accounts",
            account_fields(),
        )
        .param(archived()),
    )
    .cmd(show(ACCOUNT, ONE, account_fields()).param(one()))
    .cmd(
        create(
            ACCOUNT,
            "orgs/{org}/projects/{project}/service-accounts",
            account_fields(),
        )
        .param(new_name())
        .param(role())
        .params(rights().into()),
    )
    .cmd(
        update(ACCOUNT, ONE, account_fields())
            .param(one())
            .param(rename())
            .param(text(
                "role",
                "grant/role",
                t("ROLE", "ROLLE", "角色"),
                project_role_help(),
            )),
    )
    .cmd(
        act(
            "archive",
            Method::POST,
            "orgs/{org}/projects/{project}/service-accounts/{account}/archive",
            t(
                "Archive a service account and its keys",
                "Ein Dienstkonto und seine Schlüssel archivieren",
                "归档服务账号及其密钥",
            ),
            account_fields(),
            t("Archived.", "Archiviert.", "已归档。"),
        )
        .param(one())
        .confirm(archive_question),
    )
}
