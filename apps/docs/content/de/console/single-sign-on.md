---
title: Single Sign-on
description: Melden Sie Mitglieder über Ihren Identitätsanbieter an, per OpenID Connect oder SAML, und verlangen Sie Single Sign-on.
order: 21
---

Lassen Sie Ihre Mitglieder sich über den Identitätsanbieter Ihrer Organisation statt mit einem Passwort anmelden, legen Sie sie von dort aus an, und verlangen Sie Single Sign-on oder Zwei-Faktor-Authentifizierung. [SAML-Single-Sign-on](../self-hosting/sign-in-saml.md) enthält die Schritte für Okta, Entra ID und Google Workspace.

## Identitätsanbieter verbinden

Mit Single Sign-on melden sich Mitglieder über Ihren Identitätsanbieter an, per OpenID Connect oder SAML 2.0. Legen Sie zuerst beim Anbieter eine App für Kaeso an. Wählen Sie dann unter **Einstellungen** › Ihre Organisation › **Sicherheit** neben **Identitätsanbieter** die Option **Verbinden** und beantworten Sie fünf Schritte. Der erste Schritt wählt das Protokoll; diese Liste folgt OpenID Connect, die Schritte für SAML stehen unter [SAML-Single-Sign-on](../self-hosting/sign-in-saml.md):

1. **Wo ist Ihr Identitätsanbieter?** Der Schritt zeigt die **Weiterleitungs-URL**, die Sie in der App als Callback der Anmeldung eintragen. Geben Sie die Issuer-URL der App ein, etwa `https://login.example.com`.
2. **Welche App meldet Personen an?** Geben Sie ihre Client-ID und ihr Client-Secret ein.
3. **Welche E-Mail-Domains melden sich darüber an?** Die Anmeldeseite leitet Personen mit einer Adresse unter diesen Domains zu Ihrem Anbieter. Internationalisierte Domains funktionieren in beiden Schreibweisen, `bücher.example` oder `xn--bcher-kva.example`.
4. **Beitritt ohne Einladung möglich?** Wählen Sie **Nur mit Einladung** oder die Rolle, mit der Personen ohne Kaeso-Konto beitreten. Diese Rolle kann nicht Inhaber sein.
5. **Wie bietet die Anmeldeseite ihn an?** Tragen Sie unter **Name auf der Schaltfläche** einen Namen ein, etwa `Acme ID` für „Weiter mit Acme ID“. Bleibt das Feld leer, steht auf dem Button „Weiter mit SSO“. Mit **Ohne Klick starten** geht die Anmeldeseite zu Ihrem Anbieter weiter, ohne seinen Button zu zeigen. Das geschieht, wenn jemand eine Adresse an Ihren bestätigten Domains eingibt und der Anbieter sein einziger Weg hinein ist. **Bestätigte Adressen verlangen** weist Tokens ab, die die Adresse nicht als bestätigt kennzeichnen; schalten Sie es nur für einen Anbieter ab, der `email_verified` nie sendet.

Nach dem Verbinden zeigt die Seite die **Weiterleitungs-URL**: Tragen Sie sie beim Anbieter als Callback der Anmeldung ein. Per SAML zeigt sie stattdessen die **ACS-URL** und die **Entitäts-ID**, mit den Signaturzertifikaten des Anbieters. Um Mitglieder aus dem Intranet oder über ein Lesezeichen zu Single Sign-on zu schicken, verlinken Sie die Anmeldeseite Ihrer Installation, etwa `https://kaeso.example.com/sign-in`. Sie fragt zuerst nach der Adresse ([die Anmeldeseite](../self-hosting/sign-in.md#die-anmeldeseite)).

### Eigene Weiterleitungs-URL

Die OpenID-Connect-Verbindung jeder Organisation hat eine eigene Weiterleitungs-URL, `https://kaeso.example.com/platform/v1/auth/oidc/<organization id>/callback`, und Kaeso nimmt dort nur Antworten auf Anmeldungen an, die diese Organisation begonnen hat. Verbindungen, die entstanden sind, bevor Kaeso jeder Organisation eine eigene Adresse gab, nutzen weiter die Adresse, die alle Organisationen teilen, `https://kaeso.example.com/platform/v1/auth/oidc/callback`, und funktionieren weiter; **Sicherheit** zeigt darunter **Eigene Weiterleitungs-URL**. So wechseln Sie eine solche Verbindung:

1. Tragen Sie die **Eigene Weiterleitungs-URL** in der App beim Anbieter ein, neben der geteilten.
2. Wählen Sie **Wechseln** und melden Sie sich einmal beim Anbieter an. Dabei wird niemand bei Kaeso angemeldet.
3. Sobald der Anbieter Sie an die neue Adresse zurückschickt, nutzt die Verbindung sie, und die Seite meldet es. Entfernen Sie nach einigen Minuten, wenn vorher begonnene Anmeldungen abgeschlossen sind, die geteilte Adresse aus der App beim Anbieter.

Lehnt der Anbieter die neue Adresse ab, ändert sich nichts, und die Seite zeigt den Grund. Anmeldungen, die vor dem Wechsel begonnen haben, enden an der Adresse, mit der sie begonnen haben. Der Wechsel braucht **SSO verwalten** und eine kürzliche Anmeldung. Wer die Verbindung mit einem anderen Issuer oder einer anderen Client-ID speichert oder SAML durch OpenID Connect ersetzt, wechselt sie ebenfalls zur eigenen Adresse; tragen Sie diese beim Anbieter ein.

### E-Mail-Domains bestätigen

Single Sign-on meldet nur Adressen bestätigter Domains an und lässt nur sie beitreten, damit keine Organisation eine Domain beansprucht, die ihr nicht gehört. Für jede Domain zeigt **Sicherheit**, ob sie **Bestätigt** oder **Nicht bestätigt** ist, und den TXT-Eintrag, den eine nicht bestätigte braucht. Legen Sie ihn bei Ihrem DNS-Anbieter an und wählen Sie dann **Bestätigen** neben der Domain:

```text
_kaeso-verify.acme.example  TXT  "kaeso-verify=Qm9ZtX3c8L1aV7pK2rN5wE0yH4uJ6sD9fG1bC3xT8eA"
```

DNS-Änderungen brauchen etwas, bis sie sichtbar sind; wählen Sie **Bestätigen** später erneut. Domains öffentlicher Mail-Anbieter wie `gmail.com` lassen sich nicht hinzufügen, ebenso wenig eine Domain, die eine andere Organisation bestätigt hat. Eine Domain, für die das öffentliche DNS nicht antwortet, bestätigt ein Operator auf dem Server mit `kaeso-instance sso verify-domain acme.example`.

**Single Sign-on bearbeiten** ändert die Verbindung. Ein leeres Client-Secret behält das gespeicherte, solange Issuer und Client-ID gleich bleiben. Ein neuer Issuer oder eine neue Client-ID beendet die Sitzungen, die der bisherige Anbieter angemeldet hat, und die Agenten und Portal-Clients, die darin freigegeben wurden. Solange **Single Sign-on verlangen** eingeschaltet ist, lehnt Kaeso ein anderes Protokoll oder einen neuen Issuer ab, da sich die verwalteten Konten sonst nicht mehr anmelden könnten; schalten Sie es zuerst aus. **Trennen** entfernt sie und beendet die Sitzungen, die sie angemeldet hat, samt ihren Agenten und Portal-Clients, und Mitglieder melden sich wieder mit Passwort oder Anmeldelink an. Das ist gesperrt, solange **Single Sign-on verlangen** eingeschaltet ist.

Single Sign-on meldet ein bestehendes Kaeso-Konto erst an, wenn seine Inhaberin oder sein Inhaber es unter **Einstellungen** › **Konto** › **Sicherheit** mit Ihrem Anbieter verknüpft ([Single Sign-on verknüpfen](account.md#single-sign-on-verknüpfen)). Das Konto muss außerdem der Organisation angehören: Laden Sie die Person ein, und sie nimmt die Einladung nach einer Anmeldung auf anderem Weg an. Single Sign-on zu ändern verlangt eine Konsolensitzung mit kürzlicher Anmeldung; Plattform-Schlüssel können es nicht. [Anmeldung und Single Sign-on](../self-hosting/sign-in.md) enthält alle Regeln und beschreibt, wie eine Installation allein mit Single Sign-on läuft.

Mitglieder bestätigen eine kürzliche Anmeldung mit Passwort oder Anmeldelink. Single Sign-on bestätigt nur für Konten ohne anderen Weg, etwa die von der Organisation verwalteten, solange **Single Sign-on verlangen** eingeschaltet ist. Das gelingt nur, wenn Ihr Anbieter auf Anfrage frisch anmeldet und in seinen ID-Tokens `auth_time` sendet.

Kommt eine Bestätigung ohne frische Anmeldung zurück, zeigt **Sicherheit** die Zeile **Kürzliche Anmeldung**, und der Anbieter wird zum Bestätigen nicht mehr angeboten. Ist **Single Sign-on verlangen** eingeschaltet, können die verwalteten Konten dann gar nicht bestätigen ([kürzliche Anmeldungen](../self-hosting/sign-in.md#kürzliche-anmeldungen)).

Sobald die Verbindung steht, verwaltet die Organisation die Konten an ihren bestätigten Domains: Eine Anmeldung über ihren Anbieter öffnet alles, was diese Konten öffnen können, außer der Verwaltung der Instanz ([verwaltete Konten](../self-hosting/single-sign-on-accounts.md#verwaltete-konten)).

### Mitglieder vom Identitätsanbieter bereitstellen

Unter **Sicherheit** › **Bereitstellung** lässt **Token erstellen** Ihren Identitätsanbieter Mitglieder über SCIM hinzufügen und entfernen: Okta, Microsoft Entra ID und andere Anbieter, die SCIM 2.0 sprechen. Ein Mitglied, das der Anbieter deaktiviert, verlässt die Organisation und ihre Projekte, und seine Schlüssel dort werden archiviert, wie bei **Aus Organisation entfernen**. Der Abschnitt zeigt die Basis-URL, wann der Anbieter zuletzt anfragte, wie viele Mitglieder er aktiv hält und den letzten Fehler ([SCIM-Bereitstellung](../api/scim.md)).

### Rollen und Projekte aus den Gruppen Ihres Anbieters

Unter **Sicherheit** › **Single Sign-on** › **Gruppen** geben Regeln den Personen, die sich über Ihren Anbieter anmelden, eine Organisationsrolle und Projektmitgliedschaften nach ihren Gruppen. Dafür braucht es das Recht **SSO verwalten** und eine Konsolensitzung mit kürzlicher Anmeldung.

- **Gruppen-Claim** nennt den Claim des ID-Tokens, der die Gruppen der Person auflistet, standardmäßig `groups`. **Zusätzliche Scopes** sind Scopes, die Kaeso neben `openid email profile` anfragt, etwa `groups` bei Anbietern, die den Claim nur auf Anfrage senden.
- Jede Regel nennt den Wert einer Gruppe, exakt verglichen, mit einer optionalen Organisationsrolle und Projekten mit je einer Rolle. Bis zu 200 Regeln. Die erste passende Regel setzt die Organisationsrolle; ohne Treffer gilt die Rolle, mit der Personen beitreten. Jede passende Regel fügt ihre Projekte hinzu. Ein Projekt, dessen eigene Rolle inzwischen gelöscht wurde, gibt nichts, bis Sie die Regel ändern.
- Eine Regel kann niemanden zum Inhaber machen, und einen Inhaber ändert keine. Eine Regel vergibt nur Rollen, deren Rechte Sie haben. Ein anderer Anbieter, ein anderer Claim und ein neues SCIM-Token brauchen alle Rechte, die Ihre Regeln und die Gruppen des Anbieters geben, denn sie entscheiden, wer in diesen Gruppen ist.
- **Nur hinzufügen** nimmt nie etwas weg. **Abgleichen** nimmt außerdem weg, was eine Regel gab, sobald keine Regel es mehr gibt: Die Rolle fällt auf die zurück, mit der Personen beitreten, und eine Projektmitgliedschaft endet, mit archivierten Schlüsseln der Person in diesem Projekt. Was ein Admin von Hand gab, bleibt immer.

Die Werte des Claims sind auch die [Gruppen](groups.md) der Organisation: Jede Anmeldung setzt die Gruppen der Person auf das, was der Claim auflistet. Die Regeln gelten bei jeder Anmeldung über Ihren Anbieter, eine Änderung an einer Gruppe also bei der nächsten Anmeldung der Person. Ein Token ohne den Claim ändert nichts, und **Sicherheit** zeigt, wann das zuletzt geschah, damit ein beim Anbieter kaputter Claim keinen Zugriff wegnimmt. **Gruppen Ihrer letzten Anmeldung** listet die Werte, die Ihr eigenes Token trug, um die genauen Zeichenketten in Regeln zu kopieren.

Okta sendet Gruppen, sobald die App einen Gruppen-Claim mit Filter hat, etwa **Matches regex** `.*`. Microsoft Entra ID sendet Objekt-IDs der Gruppen, keine Namen. Bei mehr als 200 Gruppen sendet es statt der Liste einen Verweis. Kaeso liest die Gruppen der Person dann mit dem Zugriffstoken der Anmeldung aus Microsoft Graph. Das braucht die delegierte Berechtigung `User.Read` und keinen Scope einer anderen API unter **Zusätzliche Scopes**; lehnt Graph ab, ändert die Anmeldung nichts. Um App-Rollen statt Gruppen zuzuordnen, setzen Sie **Gruppen-Claim** auf `roles`, und Regeln vergleichen die Werte Ihrer App-Rollen.

Graph liefert jede Gruppe und jede Verzeichnisrolle der Person, verschachtelte eingeschlossen. Mit **Security groups** lässt das Token Verteilerlisten und Microsoft-365-Gruppen weg, doch mit `User.Read` kann Kaeso sie in Graph nicht unterscheiden. Eine Regel auf eine solche Gruppe gälte dann nur für Personen in mehr als 200 Gruppen; nennen Sie in Regeln deshalb Sicherheitsgruppen und Verzeichnisrollen.

## Single Sign-on oder Zwei-Faktor-Authentifizierung verlangen

Unter **Sicherheit** legen Sie fest, wie Mitglieder in die Organisation gelangen:

- **Single Sign-on verlangen.** Konten an ihren bestätigten Domains melden sich nur per SSO an; Gäste behalten ihre eigene Anmeldung. Die Konten, die sie verwaltet, können sich nirgends auf der Installation mit Passwort oder Anmeldelink anmelden, und ihre anderen Sitzungen enden, samt den darin freigegebenen Agenten und Portal-Clients. Setzt einen verbundenen Anbieter voraus.
- **Zwei-Faktor-Authentifizierung verlangen.** Mitglieder brauchen eine Anmeldung mit einem Code aus ihrer Authenticator-App, per Passwort oder Anmeldelink. Eine Anmeldung über Single Sign-on reicht ebenfalls, über den eigenen Anbieter der Organisation oder den der Organisation, die das Konto des Mitglieds verwaltet.
- **Maximale Schlüssellaufzeit.** Die längste Laufzeit eines neuen Schlüssels in Tagen, oder **Unbegrenzte Schlüssellaufzeit**. Bestehende Schlüssel behalten ihren Ablauf, und ein Projekt kann ein kürzeres Limit setzen.

Wer **Zwei-Faktor-Authentifizierung verlangen** einschaltet, wird zuerst gefragt und sieht die aktiven Mitglieder ohne Authenticator-App, die es aussperren würde; Konten, die die Organisation verwaltet, während sie Single Sign-on verlangt, zählen nicht dazu.

Wenn Sie eine Anforderung einschalten, die Sie selbst nicht erfüllen, ist die Organisation auch für Sie gesperrt. Das gilt, bis Sie sich über den Anbieter anmelden oder die Zwei-Faktor-Authentifizierung einrichten. Die Konsole fragt vor dem Speichern nach. Wenn Sie Single Sign-on verlangen, bleibt Ihre eigene Sitzung bestehen; ein [Anmeldelink vom Server](../self-hosting/sign-in.md#wieder-hineinkommen) ist also nie Ihr einziger Weg zurück. Bevor Sie den Identitätsanbieter trennen, schalten Sie **Single Sign-on verlangen** aus.

Kaeso schickt den Mitgliedern, die eine neue Anforderung betrifft, eine E-Mail, außer sie haben **Eine Anmelderegel betrifft Sie** abgeschaltet: bei Zwei-Faktor-Authentifizierung den aktiven Mitgliedern ohne Authenticator-App, außer den Konten, die die Organisation verwaltet, während sie Single Sign-on verlangt; bei Single Sign-on den Konten, die sie verwaltet, und wer noch nicht mit ihrem Anbieter verknüpft ist, wird gebeten, einen Admin um Hilfe zu fragen.

## Nächste Schritte

- [Mitglieder und Rollen](members-and-roles.md): Laden Sie Personen ein und geben Sie ihnen Rollen in der Organisation und ihren Projekten.
- [SAML-Single-Sign-on](../self-hosting/sign-in-saml.md): Verbinden Sie Okta, Entra ID oder Google Workspace per SAML 2.0.
- [Anmeldung und Single Sign-on](../self-hosting/sign-in.md): Sehen Sie, was die Anmeldeseite anbietet, und kommen Sie wieder hinein, wenn nichts mehr geht.
