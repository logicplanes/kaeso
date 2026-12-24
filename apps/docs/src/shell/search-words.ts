import type { Locale } from "~/i18n/locales";

type Words = Readonly<Record<string, readonly string[]>>;

export interface SearchWords {
  // Words of a question that say nothing about what is asked: "how do I …".
  empty: ReadonlySet<string>;
  // What readers type and what the pages call the same thing. A * after what is typed stands for any ending; what the pages
  // say are whole words, each form of its own.
  same: Words;
  // What the pages say where a reader types something close to it: a forgotten password is changed. It counts beside another
  // word of the query, or where no page has the word itself.
  near: Words;
}

export const SEARCH_WORDS: Readonly<Record<Locale, SearchWords>> = {
  en: {
    empty: new Set(
      "a an and are be can do does for from how i in into is it kaeso me my of on or should the this to use using what when where which why with your".split(
        " ",
      ),
    ),
    same: {
      "2fa": ["two-factor"],
      cert: ["tls"],
      k8s: ["kubernetes"],
      login: ["sign-in", "sign in"],
      logout: ["sign out"],
      mfa: ["two-factor"],
      "migrat*": ["move"],
      pii: ["personal data"],
      ssl: ["tls"],
      sso: ["single sign-on"],
      uninstall: ["remove"],
      "updat*": ["upgrade"],
    },
    near: {
      forgot: ["change", "reset"],
      local: ["self-hosted"],
      reset: ["change"],
      spend: ["budget"],
      spending: ["budget"],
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
    same: {
      "2fa": ["zwei-faktor"],
      "aktualisier*": ["upgrade", "update"],
      ausgabenlimit: ["budget"],
      "ausweich*": ["fallback"],
      "deinstallier*": ["entfernen", "entfernt"],
      "einlogg*": ["anmelden", "anmeldung"],
      hauptschlüssel: ["master-key"],
      kennwort: ["passwort"],
      login: ["anmelden", "anmeldung"],
      "migrier*": ["umsteigen"],
      sicherung: ["backup"],
      ssl: ["tls"],
      sso: ["single sign-on"],
      update: ["upgrade"],
      zwischenspeicher: ["cache"],
    },
    near: {
      benutzer: ["mitglied", "mitglieder"],
      "lokal*": ["selbst betrieben", "selbst betriebene", "selbst betriebenen"],
      nutzer: ["mitglied", "mitglieder"],
      vergessen: ["ändern", "zurücksetzen"],
      zurück: ["ändern"],
      zurücksetzen: ["ändern"],
    },
  },
  "zh-CN": {
    empty: new Set(["kaeso", "如何", "怎么", "怎样", "什么", "的"]),
    same: {
      "2fa": ["双重验证"],
      sso: ["单点登录"],
      ssl: ["tls"],
      供应商: ["服务商"],
      卸载: ["移除"],
      提供商: ["服务商"],
      故障排查: ["故障排除"],
      更新: ["升级"],
      部署: ["安装"],
      配额: ["限额"],
    },
    near: {
      忘记: ["更改", "重置"],
      本地: ["自托管"],
      用户: ["成员"],
      重置: ["更改"],
    },
  },
};
