use reqwest::Method;

use super::words::{
    Noun, act, capped, created, days, email_head, filter, id, list_value, name, new_name,
    on_off, paged, saved_done, show, state, t, text,
};
use crate::resources::spec::{Cmd, Col, Group, Lookup, Param, View, col};

const USER: Noun = Noun {
    a: ["a user of the instance", "einen Benutzer der Instanz", "实例的用户"],
    many: ["the users of the instance", "die Benutzer der Instanz", "实例的用户"],
};
const ORG: Noun = Noun {
    a: ["any organization of the instance", "eine beliebige Organisation der Instanz", "实例中的任一组织"],
    many: ["every organization of the instance", "alle Organisationen der Instanz", "实例中的所有组织"],
};
const EVENT: Noun = Noun {
    a: ["an audit event of the instance", "ein Audit-Ereignis der Instanz", "实例的审计事件"],
    many: ["the audit events of the instance, newest first", "die Audit-Ereignisse der Instanz, neueste zuerst", "实例的审计事件，最新的在前"],
};

const USER_LOOKUP: Lookup = Lookup {
    list: "instance/users",
    paged: true,
    by: &["/email"],
    id: "/id",
    prefix: "usr_",
    command: "admin user list",
};
const ORG_LOOKUP: Lookup = Lookup {
    list: "instance/orgs",
    paged: true,
    by: &["/name"],
    id: "/id",
    prefix: "org_",
    command: "admin org list",
};

fn settings_fields() -> Vec<Col> {
    vec![
        col(t("ACCOUNT CREATION", "KONTOERSTELLUNG", "账号创建"), "/account_creation"),
        col(t("ORGANIZATION CREATION", "ORGANISATIONSERSTELLUNG", "组织创建"), "/org_creation"),
        col(t("ALLOWED DOMAINS", "ERLAUBTE DOMAINS", "允许的域名"), "/allowed_domains"),
        col(t("TIME ZONE", "ZEITZONE", "时区"), "/timezone"),
        col(t("METADATA KEPT (DAYS)", "METADATEN AUFBEWAHRT (TAGE)", "元数据保留（天）"), "/metadata_retention_days"),
        col(t("CONTENT KEPT (DAYS)", "INHALTE AUFBEWAHRT (TAGE)", "内容保留（天）"), "/content_retention_days"),
        col(t("ORGANIZATION DELETION", "ORGANISATIONSLÖSCHUNG", "组织删除"), "/org_deletion"),
        col(t("DELETION GRACE (DAYS)", "LÖSCHFRIST (TAGE)", "删除宽限期（天）"), "/org_deletion_grace_days"),
        col(t("SHARED LINKS", "GETEILTE LINKS", "分享链接"), "/shared_links"),
    ]
}

fn settings() -> Group {
    let whole = |id: &'static str, field: &'static str, en: &str, de: &str, zh: &str| {
        text(id, field, days(), t(en, de, zh)).int()
    };
    let switch = |id: &'static str, field: &'static str, en: &str, de: &str, zh: &str| {
        text(id, field, on_off(), t(en, de, zh)).bool()
    };
    Group::new(
        "settings",
        t(
            "See and change the instance's settings",
            "Die Einstellungen der Instanz ansehen und ändern",
            "查看和更改实例设置",
        ),
    )
    .cmd(
        Cmd::new(
            "show",
            Method::GET,
            "instance/settings",
            t(
                "Show the instance's settings",
                "Die Einstellungen der Instanz anzeigen",
                "查看实例设置",
            ),
            super::words::item(settings_fields()),
        )
        .alias("get"),
    )
    .cmd(
        act(
            "update",
            Method::PATCH,
            "instance/settings",
            t(
                "Change the instance's settings",
                "Die Einstellungen der Instanz ändern",
                "更改实例设置",
            ),
            settings_fields(),
            saved_done(),
        )
        .param(
            text(
                "account-creation",
                "account_creation",
                t("WHO", "WER", "范围"),
                t(
                    "Who may create an account without an invitation",
                    "Wer ohne Einladung ein Konto anlegen darf",
                    "谁可以不经邀请创建账号",
                ),
            )
            .choices(&["invitation_only", "allowed_domains", "everyone"]),
        )
        .param(
            text(
                "org-creation",
                "org_creation",
                t("WHO", "WER", "范围"),
                t(
                    "Who may create organizations",
                    "Wer Organisationen anlegen darf",
                    "谁可以创建组织",
                ),
            )
            .choices(&["instance_admins", "allowed_domains", "everyone"]),
        )
        .param(
            text(
                "allowed-domains",
                "allowed_domains",
                list_value(),
                t(
                    "The email domains that count as allowed, such as example.com",
                    "Die E-Mail-Domains, die als erlaubt gelten, etwa example.com",
                    "视为允许的邮箱域名，如 example.com",
                ),
            )
            .many(),
        )
        .param(text(
            "timezone",
            "timezone",
            t("ZONE", "ZONE", "时区"),
            t(
                "The instance's time zone, such as Europe/Berlin",
                "Die Zeitzone der Instanz, etwa Europe/Berlin",
                "实例的时区，如 Europe/Berlin",
            ),
        ))
        .param(whole(
            "metadata-retention-days",
            "metadata_retention_days",
            "How long request metadata is kept",
            "Wie lange Metadaten von Anfragen aufbewahrt werden",
            "请求元数据的保留时长",
        ))
        .param(whole(
            "content-retention-days",
            "content_retention_days",
            "How long request content is kept",
            "Wie lange Inhalte von Anfragen aufbewahrt werden",
            "请求内容的保留时长",
        ))
        .param(switch(
            "org-deletion",
            "org_deletion",
            "Whether owners may delete their organization",
            "Ob Inhaber ihre Organisation löschen dürfen",
            "所有者是否可以删除其组织",
        ))
        .param(whole(
            "org-deletion-grace-days",
            "org_deletion_grace_days",
            "How long a deleted organization can be restored",
            "Wie lange sich eine gelöschte Organisation wiederherstellen lässt",
            "已删除组织可恢复的时长",
        ))
        .param(switch(
            "shared-links",
            "shared_links",
            "Whether organizations may share usage through links",
            "Ob Organisationen Nutzung über Links teilen dürfen",
            "组织是否可以通过链接分享用量",
        )),
    )
}

fn user_fields() -> Vec<Col> {
    vec![
        name(),
        col(email_head(), "/email"),
        state(),
        col(t("ADMIN", "ADMIN", "管理员"), "/is_instance_admin"),
        col(t("LAST SIGN-IN", "LETZTE ANMELDUNG", "上次登录"), "/last_signed_in_at").ago(),
        id(),
    ]
}

fn user() -> Group {
    let one = || {
        Param::arg(
            "user",
            t("USER", "BENUTZER", "用户"),
            t(
                "Their email address or id",
                "E-Mail-Adresse oder ID",
                "邮箱或 ID",
            ),
        )
        .lookup(USER_LOOKUP)
    };
    Group::new(
        "user",
        t(
            "Work with the users of the instance",
            "Mit den Benutzern der Instanz arbeiten",
            "管理实例的用户",
        ),
    )
    .alias("users")
    .cmd(
        paged(USER, "instance/users", "users", user_fields())
            .param(filter(
                "search",
                "search",
                t("TEXT", "TEXT", "文本"),
                t(
                    "Only users whose name or email address contains this",
                    "Nur Benutzer, deren Name oder E-Mail-Adresse dies enthält",
                    "仅姓名或邮箱包含此文本的用户",
                ),
            ))
            .param(
                filter(
                    "state",
                    "state",
                    t("STATE", "STATUS", "状态"),
                    t("Only users in this state", "Nur Benutzer in diesem Status", "仅此状态的用户"),
                )
                .choices(&["active", "deactivated", "deleted"]),
            ),
    )
    .cmd(show(USER, "instance/users/{user}", user_fields()).param(one()))
    .cmd(
        act(
            "deactivate",
            Method::POST,
            "instance/users/{user}/deactivate",
            t(
                "Lock a user out of the instance",
                "Einen Benutzer aus der Instanz aussperren",
                "停用用户，使其无法使用实例",
            ),
            user_fields(),
            t("Deactivated.", "Deaktiviert.", "已停用。"),
        )
        .param(one())
        .confirm(|target| match crate::i18n::lang() {
            crate::i18n::Lang::En => {
                format!("Deactivate {target}? They are signed out and their keys stop working.")
            }
            crate::i18n::Lang::De => format!(
                "{target} deaktivieren? Die Person wird abgemeldet und ihre Schlüssel funktionieren nicht mehr."
            ),
            crate::i18n::Lang::Zh => format!("停用 {target}？其将被登出，密钥也将失效。"),
        }),
    )
    .cmd(
        act(
            "reactivate",
            Method::POST,
            "instance/users/{user}/reactivate",
            t(
                "Let a deactivated user back in",
                "Einen deaktivierten Benutzer wieder hereinlassen",
                "重新启用已停用的用户",
            ),
            user_fields(),
            t("Reactivated.", "Reaktiviert.", "已重新启用。"),
        )
        .param(one()),
    )
    .cmd(
        act(
            "admin",
            Method::PUT,
            "instance/users/{user}/instance-admin",
            t(
                "Make a user an instance admin, or take that away",
                "Einen Benutzer zum Instanz-Admin machen oder ihm das nehmen",
                "将用户设为实例管理员或取消其管理员身份",
            ),
            user_fields(),
            saved_done(),
        )
        .param(one())
        .param(
            Param::body_arg(
                "is_instance_admin",
                on_off(),
                t(
                    "An admin (true) or not (false)",
                    "Admin (true) oder nicht (false)",
                    "是管理员（true）或不是（false）",
                ),
            )
            .bool(),
        ),
    )
    .cmd(
        Cmd::new(
            "delete",
            Method::DELETE,
            "instance/users/{user}",
            t(
                "Delete a user and their personal data",
                "Einen Benutzer und seine persönlichen Daten löschen",
                "删除用户及其个人数据",
            ),
            View::Gone { flag: "deleted" },
        )
        .alias("rm")
        .param(one())
        .confirm(super::words::delete_question)
        .done(super::words::deleted_done()),
    )
}

fn org_fields() -> Vec<Col> {
    vec![
        name(),
        state(),
        col(t("MEMBERS", "MITGLIEDER", "成员数"), "/members").count(),
        col(super::words::projects_head(), "/projects").count(),
        created(),
        id(),
    ]
}

fn org() -> Group {
    let one = || {
        Param::arg(
            "org",
            t("ORG", "ORG", "组织"),
            t("Its name or id", "Name oder ID", "名称或 ID"),
        )
        .lookup(ORG_LOOKUP)
    };
    Group::new(
        "org",
        t(
            "Work with every organization of the instance",
            "Mit allen Organisationen der Instanz arbeiten",
            "管理实例中的所有组织",
        ),
    )
    .alias("orgs")
    .cmd(
        paged(ORG, "instance/orgs", "organizations", org_fields()).param(filter(
            "search",
            "search",
            t("TEXT", "TEXT", "文本"),
            t(
                "Only organizations whose name contains this",
                "Nur Organisationen, deren Name dies enthält",
                "仅名称包含此文本的组织",
            ),
        )),
    )
    .cmd(show(ORG, "instance/orgs/{org}", org_fields()).param(one()))
    .cmd(
        act(
            "create",
            Method::POST,
            "instance/orgs",
            t(
                "Create an organization for someone",
                "Eine Organisation für jemanden anlegen",
                "为他人创建组织",
            ),
            org_fields(),
            super::words::created_done(),
        )
        .param(new_name())
        .param(
            text(
                "owner",
                "owner",
                t("USER", "BENUTZER", "用户"),
                t(
                    "Who owns it, by email address or id; by default you",
                    "Wem sie gehört, nach E-Mail-Adresse oder ID; ohne Angabe Ihnen",
                    "所有者的邮箱或 ID；默认为您",
                ),
            )
            .lookup(USER_LOOKUP),
        ),
    )
    .cmd(
        act(
            "rename",
            Method::PATCH,
            "instance/orgs/{org}",
            t(
                "Give an organization another name",
                "Einer Organisation einen anderen Namen geben",
                "重命名组织",
            ),
            org_fields(),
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
        act(
            "delete",
            Method::POST,
            "instance/orgs/{org}/schedule-deletion",
            t(
                "Schedule an organization for deletion",
                "Eine Organisation zur Löschung vormerken",
                "计划删除组织",
            ),
            org_fields(),
            t(
                "Scheduled for deletion; `kaeso admin org restore` brings it back until then.",
                "Zur Löschung vorgemerkt; bis dahin holt `kaeso admin org restore` sie zurück.",
                "已计划删除；在此之前可用 `kaeso admin org restore` 恢复。",
            ),
        )
        .alias("rm")
        .param(one())
        .confirm(|target| match crate::i18n::lang() {
            crate::i18n::Lang::En => {
                format!("Schedule {target} for deletion? Its keys stop working at once.")
            }
            crate::i18n::Lang::De => format!(
                "{target} zur Löschung vormerken? Ihre Schlüssel funktionieren sofort nicht mehr."
            ),
            crate::i18n::Lang::Zh => format!("计划删除 {target}？其密钥将立即失效。"),
        }),
    )
    .cmd(
        act(
            "restore",
            Method::POST,
            "instance/orgs/{org}/restore",
            t(
                "Take back an organization's deletion",
                "Die Löschung einer Organisation zurücknehmen",
                "撤销组织的删除计划",
            ),
            org_fields(),
            t("Restored.", "Wiederhergestellt.", "已恢复。"),
        )
        .param(one()),
    )
}

fn system() -> Cmd {
    Cmd::new(
        "system",
        Method::GET,
        "instance/system",
        t(
            "Show the instance's version and the health of its parts",
            "Die Version der Instanz und den Zustand ihrer Teile anzeigen",
            "查看实例版本及各组件的健康状况",
        ),
        super::words::item(vec![
            col(t("VERSION", "VERSION", "版本"), "/version"),
            col(t("STATE", "STATUS", "状态"), "/status"),
            col("PostgreSQL".to_owned(), "/postgres"),
            col("ClickHouse".to_owned(), "/clickhouse"),
            col("Valkey".to_owned(), "/valkey"),
        ]),
    )
}

fn audit() -> Cmd {
    let only = |id: &'static str, field: &'static str, value: String, en: &str, de: &str, zh: &str| {
        filter(id, field, value, t(en, de, zh))
    };
    let mut cmd = capped(
        EVENT,
        "instance/audit-log",
        "events",
        super::observe::event_columns(),
        Some(20),
    )
    .params(vec![
        only("actor", "actor", "ID".to_owned(), "Only what this user or key did, by id", "Nur was dieser Benutzer oder Schlüssel tat, nach ID", "仅此用户或密钥的操作（ID）"),
        only("action", "action", t("ACTION", "AKTION", "操作"), "Only this action, such as instance.settings_changed", "Nur diese Aktion, etwa instance.settings_changed", "仅此操作，如 instance.settings_changed"),
        super::words::from(),
        super::words::to(),
    ]);
    cmd.name = "audit";
    cmd.aliases.clear();
    cmd
}

pub fn admin() -> Group {
    Group::new(
        "admin",
        t(
            "Run an instance as its admin: settings, users, organizations",
            "Eine Instanz als Admin betreiben: Einstellungen, Benutzer, Organisationen",
            "以管理员身份运维实例：设置、用户、组织",
        ),
    )
    .group(settings())
    .group(user())
    .group(org())
    .cmd(system())
    .cmd(audit())
}
