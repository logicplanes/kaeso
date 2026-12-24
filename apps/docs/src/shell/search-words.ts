import type { Locale } from "~/i18n/locales";

export interface SearchWords {
  // Words of a question that say nothing about what is asked: "how do I …".
  empty: ReadonlySet<string>;
  // What readers type and the words the pages use for it; a * at the end stands for any ending.
  also: Readonly<Record<string, readonly string[]>>;
}

export const SEARCH_WORDS: Readonly<Record<Locale, SearchWords>> = {
  en: {
    empty: new Set(
      "a an and are be can do does for from how i in into is it kaeso me my of on or should the this to use using what when where which why with your".split(
        " ",
      ),
    ),
    also: {
      "2fa": ["two-factor"],
      cert: ["tls"],
      forgot: ["change", "reset"],
      k8s: ["kubernetes"],
      local: ["self-hosted"],
      login: ["sign-in", "sign in"],
      logout: ["sign out"],
      mfa: ["two-factor"],
      "migrat*": ["move"],
      pii: ["personal data"],
      reset: ["change"],
      spend: ["budget"],
      spending: ["budget"],
      ssl: ["tls"],
      sso: ["single sign-on"],
      uninstall: ["remove"],
      "updat*": ["upgrade"],
      user: ["member"],
      vision: ["image"],
    },
  },
  de: {
    empty: new Set(
      "als am an auf aus bei das dem den der des die ein eine einem einen einer es für geht ich im in ist kaeso kann man mein meine meinen mit nach oder und vom von wann warum was welche wie wo zu zum zur über".split(
        " ",
      ),
    ),
    also: {
      "2fa": ["zwei-faktor"],
      "aktualisier*": ["upgrade", "update"],
      ausgabenlimit: ["budget"],
      "ausweich*": ["fallback"],
      benutzer: ["mitglied"],
      "deinstallier*": ["entfern"],
      "einlogg*": ["anmeld"],
      hauptschlüssel: ["master-key"],
      kennwort: ["passwort"],
      login: ["anmeld"],
      "lokal*": ["selbst betrieben"],
      "migrier*": ["umsteigen"],
      nutzer: ["mitglied"],
      sicherung: ["backup"],
      ssl: ["tls"],
      sso: ["single sign-on"],
      update: ["upgrade"],
      vergessen: ["ändern", "zurücksetzen"],
      zurück: ["ändern"],
      zurücksetzen: ["ändern"],
      zwischenspeicher: ["cache"],
    },
  },
  "zh-CN": {
    empty: new Set(["kaeso", "如何", "怎么", "怎样", "什么", "的"]),
    also: {
      "2fa": ["双重验证"],
      sso: ["单点登录"],
      ssl: ["tls"],
      供应商: ["服务商"],
      卸载: ["移除"],
      忘记: ["更改", "重置"],
      提供商: ["服务商"],
      故障排查: ["故障排除"],
      更新: ["升级"],
      本地: ["自托管"],
      用户: ["成员"],
      重置: ["更改"],
      配额: ["限额"],
    },
  },
};
