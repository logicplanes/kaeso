---
title: Konten mit Single Sign-on
nav: SSO-Konten
description: Wer sich über den Identitätsanbieter einer Organisation anmeldet, welche Konten sie verwaltet und wie sie Single Sign-on verlangt.
order: 9
---

Wenn eine Organisation ihren Identitätsanbieter verbindet, entscheidet Kaeso bei jeder Anmeldung, wer ihn nutzen darf und was die Anmeldung öffnet. Diese Seite enthält die Regeln für Betreiber und Sicherheitsprüfungen: wer sich über Single Sign-on anmeldet, welche Konten die Organisation verwaltet, wie sie Single Sign-on verlangt und wie sich Instanz-Admins darüber anmelden. Wie Sie einen Anbieter verbinden, steht unter [Single Sign-on](../console/single-sign-on.md).

## Wer sich über Single Sign-on anmeldet

- Nur Adressen unter den bestätigten E-Mail-Domains der Verbindung ([E-Mail-Domains bestätigen](../console/single-sign-on.md#e-mail-domains-bestätigen)). Jede Domain bestätigt auf einer Installation eine Organisation.
- Per OpenID Connect nur Adressen, die der Anbieter mit `email_verified` als bestätigt kennzeichnet. Für einen Anbieter, der den Claim nie sendet, kann eine Verbindung **Bestätigte Adressen verlangen** abschalten; eine als unbestätigt gekennzeichnete Adresse bleibt abgewiesen.
- Wer neu bei Kaeso ist, tritt der Organisation mit einer Einladung an seine Adresse bei oder mit der Rolle, die die Verbindung Personen ohne Einladung gibt. Ohne beides erhält er keinen Zugang. Kaeso legt das Konto auch an, wo die [Einstellung zur Kontoerstellung](../console/instance-administration.md#installationseinstellungen-ändern) keine Registrierungen erlaubt, denn der Anbieter der Organisation bürgt für die Person.
- Kaeso verknüpft jedes Konto mit seiner Identität beim Anbieter: dem Aussteller und dem Subjekt, oder per SAML der Entitäts-ID und der Name-ID. Spätere Anmeldungen folgen dieser Verknüpfung, nicht der E-Mail-Adresse.
- Ein bestehendes Konto meldet sich über Single Sign-on nur dort an, wo es Mitglied ist, und erst, wenn seine Inhaberin oder sein Inhaber es verknüpft. Dazu meldet sich die Person auf anderem Weg an und verknüpft es unter **Einstellungen** › **Konto** › **Sicherheit** ([Single Sign-on verknüpfen](../console/account.md#single-sign-on-verknüpfen)). Um eine Einladung anzunehmen, meldet sich das Konto zuerst auf anderem Weg an.
- Eine Adresse unter einer anderen Domain, etwa der eines öffentlichen Mail-Anbieters, kann sich nicht über den Anbieter der Organisation anmelden, auch nicht mit Einladung.

Was eine Anmeldung über einen Anbieter öffnet, hängt davon ab, ob seine Organisation das Konto verwaltet ([verwaltete Konten](#verwaltete-konten)).

Eine Verbindung kann keine Domain eines öffentlichen Mail-Anbieters wie `gmail.com` enthalten: Jede Adresse dort würde sich über den Anbieter einer einzigen Organisation anmelden.

## Verwaltete Konten

Eine Organisation mit Single Sign-on verwaltet die Konten an ihren bestätigten E-Mail-Domains. Kaeso ermittelt das bei jeder Anfrage aus der Adresse des Kontos; eine neue Adresse, eine Domain, die ihre Bestätigung verliert, oder eine entfernte Verbindung ändert es also sofort. Jede Domain bestätigt eine Organisation, sodass höchstens eine Organisation ein Konto verwaltet. Die übrigen Mitglieder der Organisation sind Gäste: Personen, die ihr angehören, deren Adresse aber an einer anderen Domain liegt.

Die Anmeldung eines verwalteten Kontos über den Anbieter seiner Organisation ist eine vollständige Anmeldung, wie bei einem Arbeitskonto, das zu einem Unternehmen gehört. Sie öffnet jede Organisation, der die Person angehört, jede mit ihren eigenen Anforderungen, und Änderungen am Konto. Eine Anmeldung über den Anbieter einer Organisation, die das Konto nicht verwaltet, öffnet nur diese Organisation. Das geschieht, wenn die Adresse an einer anderen Domain liegt, etwa nachdem sie sich geändert hat, oder wenn die Domain nicht mehr bestätigt ist.

| | Verwaltetes Konto, über den Anbieter seiner Organisation | Über den Anbieter einer anderen Organisation | Passwort oder Anmeldelink |
| --- | --- | --- | --- |
| Organisationen | Jede, der die Person angehört | Nur die Organisation des Anbieters | Jede, außer einer, die das Konto verwaltet und Single Sign-on verlangt |
| Zwei-Faktor-Pflicht einer Organisation | Durch den Anbieter erfüllt | In der Organisation des Anbieters erfüllt | Braucht einen Code |
| Änderungen am Konto | Erlaubt, mit kürzlicher Anmeldung | Brauchen ein Passwort oder einen Anmeldelink | Erlaubt, mit kürzlicher Anmeldung |
| Verwaltung der Instanz | Nur über die Organisation, die für Instanz-Admins gewählt ist | Braucht ein Passwort oder einen Anmeldelink | Für Instanz-Admins erlaubt |

Die Adresse eines verwalteten Kontos gehört dem Anbieter. `POST me/email` lehnt eine Änderung mit `Your organization manages this address; change it at its identity provider.` ab, und ein Link zur Bestätigung einer früheren Änderung funktioniert nicht mehr.

Bringt eine Anmeldung über den Anbieter eine andere Adresse an einer der bestätigten Domains der Organisation, ändert Kaeso die Adresse des Kontos darauf. Das geht, weil Issuer und Subjekt das Konto verknüpfen, nicht die Adresse. Das Audit-Log der Organisation hält die Änderung als `user.email_change` fest. Anmeldelinks und Links zum Zurücksetzen des Passworts, die an die frühere Adresse gingen, funktionieren nicht mehr.

Kaeso übernimmt nie eine Adresse, die ein anderes Konto hat, und der Anbieter einer Organisation, die das Konto nicht verwaltet, ändert sie nie.

Für den Namen gilt dasselbe, wenn der Anbieter oder das Verzeichnis einen liefert. Der Name aus dem Verzeichnis, der über SCIM kommt, geht dem Namen aus einer Anmeldung vor. Jede Übertragung und jede Anmeldung setzt ihn neu, auch über einen früher selbst gewählten Namen. `PATCH me` lehnt einen anderen Namen mit `Your organization manages this name; change it at its identity provider.` ab, und `name_managed` in `GET me` sagt das vorher.

Sendet der Anbieter keinen Namen oder an dessen Stelle die Adresse, wählt die Person den Namen selbst. Tragen mehrere Personen einer Liste denselben Namen, steht in den Analysen, bei den API-Schlüsseln und im Audit-Log die Adresse daneben.

**Einstellungen** › **Konto** › **Profil** zeigt **Verwaltet von** und den Namen der Organisation, und die Seite **Mitglieder** einer Organisation kennzeichnet Gäste ([nach einer Anmeldung über Single Sign-on](../console/account.md#nach-einer-anmeldung-über-single-sign-on)).

Der Identitätsanbieter der Organisation kann die Konten, die sie verwaltet, auch über SCIM hinzufügen und entfernen, sodass Mitgliedschaft und Schlüssel einer Person enden, wenn der Anbieter sie deaktiviert. SCIM berührt nie einen Gast ([SCIM-Bereitstellung](../api/scim.md)).

Eine Organisation kann Rolle und Projektmitgliedschaften der Konten, die sie verwaltet, auch nach den Gruppen ihres Anbieters setzen, bei jeder Anmeldung darüber ([Rollen und Projekte aus den Gruppen Ihres Anbieters](../console/single-sign-on.md#rollen-und-projekte-aus-den-gruppen-ihres-anbieters)). Gäste melden sich nie darüber an, also ändern Regeln sie nie.

### Single Sign-on verlangen

Ist **Single Sign-on verlangen** eingeschaltet, melden sich die Konten, die eine Organisation verwaltet, überall auf der Installation nur über ihren Anbieter an. Die Anmeldeseite bietet ihnen allein den Anbieter an. Ein Passwort, einen Anmeldelink, eine Registrierung oder eine Einladung ohne Konto lehnt Kaeso mit `Your organization requires single sign-on; continue with its identity provider.` ab.

Das Einschalten der Pflicht beendet ihre Sitzungen aus einem Passwort oder einem Anmeldelink und die darin freigegebenen Agenten und Portal-Clients, außer der Sitzung, die sie einschaltet. Das Bestätigen einer weiteren Domain, während die Pflicht gilt, tut dasselbe.

Gäste behalten ihre eigene Anmeldung und öffnen die Organisation damit, unter ihrer Zwei-Faktor-Pflicht. Ein Anmeldelink vom Server meldet ein verwaltetes Konto weiterhin an ([wieder hineinkommen](sign-in.md#wieder-hineinkommen)).

### Instanz-Admins

Standardmäßig verwaltet der Identitätsanbieter keiner Organisation die Instanz; wer den Anbieter einer Organisation verwaltet, kann sich also nicht selbst zum Admin der Instanz machen. Um es einer Organisation zu erlauben, wählen Sie sie unter **Einstellungen** › **Instanz** › **Allgemein** › **Single Sign-on für Instanz-Admins** ([Installationseinstellungen ändern](../console/instance-administration.md#installationseinstellungen-ändern)). Die Anmeldung eines Instanz-Admins über den Anbieter dieser Organisation verwaltet dann die Instanz, solange die Organisation sein Konto verwaltet.

Die Wahl verlangt die kürzliche Anmeldung eines Instanz-Admins mit Passwort oder Anmeldelink, nie eine über Single Sign-on. Das Audit-Log der Instanz hält die Wahl als `instance.admin_sso_update` fest. Sie können nur eine Organisation mit Verbindung wählen. Verliert sie ihre Verbindung später, bleibt die Einstellung wirkungslos, und **Allgemein** weist darauf hin.

Kann sich kein Instanz-Admin so anmelden, wählt ein Operator die Organisation stattdessen auf dem Server über ihre ID. Es gelten dieselben Regeln und derselbe Audit-Eintrag, und `none` wählt keine:

```bash
docker compose exec gateway kaeso-instance sso instance-admins org_…
```

## Nächste Schritte

- [Single Sign-on](../console/single-sign-on.md): Verbinden Sie den Identitätsanbieter einer Organisation und verifizieren Sie ihre E-Mail-Domains.
- [SAML-Single-Sign-on](sign-in-saml.md): Verbinden Sie Okta, Entra ID oder Google Workspace per SAML 2.0.
- [SCIM-Bereitstellung](../api/scim.md): Lassen Sie den Identitätsanbieter die Konten anlegen und entfernen, die er verwaltet.
- [Anmeldung und Single Sign-on](sign-in.md): Sehen Sie, was die Anmeldeseite anbietet, und kommen Sie wieder hinein, wenn nichts mehr geht.
