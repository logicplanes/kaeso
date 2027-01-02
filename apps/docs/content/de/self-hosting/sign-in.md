---
title: Anmeldung und Single Sign-on
nav: Anmeldung und SSO
description: Legen Sie Anmeldemethoden fest, betreiben Sie Kaeso ohne Passwörter und kommen Sie wieder hinein, wenn nichts geht.
order: 8
---

Personen melden sich an der Konsole mit einem Passwort an, mit einem Anmeldelink per E-Mail oder über den Identitätsanbieter ihrer Organisation per OpenID Connect oder SAML 2.0 ([SAML-Single-Sign-on](sign-in-saml.md)). Zwei [Einstellungen zur Anmeldung](configuration.md#anmeldung) schalten Passwörter und Anmeldelinks für die ganze Installation ein oder aus. Single Sign-on richtet jede Organisation selbst ein, nicht die Installation: Der Admin jeder Organisation kann ihren Identitätsanbieter auf der Seite **Sicherheit** der Organisation verbinden ([Organisationen und Projekte](../console/organizations-and-projects.md)).

## Die Anmeldeseite

Die Anmeldeseite fragt immer zuerst nach der E-Mail-Adresse. Dann bietet sie an, was für diese Adresse funktioniert: ein Passwort, einen Anmeldelink und Single Sign-on. Single Sign-on funktioniert für eine Adresse an einer bestätigten E-Mail-Domain einer Organisation mit Identitätsanbieter ([E-Mail-Domains bestätigen](../console/single-sign-on.md#e-mail-domains-bestätigen)). Einer Adresse an einer anderen Domain oder an einer Domain, die ihre Organisation noch nicht bestätigt hat, bietet die Seite nie Single Sign-on an.

Auf dem Button steht **Weiter mit** und der Name, den der Admin dem Anbieter gegeben hat, ohne Namen **Weiter mit SSO**. Ist Single Sign-on der einzige Weg hinein für die Adresse und hat die Verbindung **Ohne Klick starten** eingeschaltet, überspringt die Seite den Button. Sie geht gleich nach der Adresse zum Anbieter weiter. Nach einer Abmeldung oder wenn der Anbieter eine Anmeldung abgelehnt hat, fragt die Seite erneut nach der Adresse und zeigt den Grund.

Die Seite bietet Single Sign-on erst nach der Adresse an, und kein Link startet es für eine Organisation. So kann ein Link auf einer anderen Website einen Browser nicht über einen Identitätsanbieter in das Konto einer anderen Person bringen. Für ein Lesezeichen oder eine Intranetseite verlinken Sie die Anmeldeseite, etwa `https://kaeso.example.com/sign-in`. Mit **Ohne Klick starten** gehen Mitglieder zum Anbieter weiter, sobald sie ihre Adresse eingegeben haben.

Single Sign-on ersetzt auch nie die Sitzung eines anderen Kontos. Kommt vom Anbieter ein anderes Konto zurück, während der Browser angemeldet ist, bleibt er angemeldet, und die Seite meldet `signed_in_as_other`. Um das Konto zu wechseln, [melden Sie sich zuerst ab](#nach-dem-abmelden).

Kaeso nimmt eine OpenID-Connect-Antwort nur vom Anbieter der Organisation an, deren Anmeldung sie abschließt. Die eigene Weiterleitungs-URL einer Organisation nimmt nur Anmeldungen an, die diese Organisation begonnen hat ([eigene Weiterleitungs-URL](../console/single-sign-on.md#eigene-weiterleitungs-url)). Nennt die Antwort ihren Issuer (`iss`, [RFC 9207](https://www.rfc-editor.org/rfc/rfc9207)), muss das genau der Issuer des Anbieters sein. Ein Anbieter, dessen Discovery-Dokument `iss` zusagt, muss ihn jedes Mal senden. Sonst zeigt die Anmeldeseite `answer_unverified`, und Kaeso schickt den Code der Antwort an keinen Anbieter. Keycloak sagt `iss` zu; lassen Sie dort für den Client von Kaeso **Exclude Issuer From Authentication Response** ausgeschaltet.

Nach der Anmeldung kehren Personen zu der Konsolenseite zurück, die sie zuerst geöffnet hatten, auch über den Identitätsanbieter.

## Nach dem Abmelden

Das Abmelden beendet die Sitzung von Kaeso, nicht die Sitzung, die der Identitätsanbieter in diesem Browser behält. Deshalb bittet das nächste Single Sign-on dort den Anbieter, die Person erneut anzumelden, wer auch immer es ist. Per OpenID Connect sendet Kaeso `prompt=login` und `max_age=0`, per SAML `ForceAuthn`. Dasselbe geschieht, wenn eine Sitzung auf andere Weise endete, etwa von einem anderen Browser aus oder mit ihrem Konto.

Manche Anbieter, darunter Google, melden eine Person trotz der Bitte nicht erneut an, und manche lassen weg, wann sie sich angemeldet hat (`auth_time`). Kaeso richtet sich dann nach der eingegebenen Adresse und meldet nur diese Person an. Wer die Adresse der vorherigen Person eingibt, kommt dort weiterhin in deren Konto; melden Sie sich an einem gemeinsam genutzten Computer deshalb auch beim Anbieter ab.

Keycloak nimmt keine zweite Person an, solange die erste dort angemeldet ist, und sagt das auf seiner eigenen Seite; melden Sie die erste dort ab.

Kaeso vergleicht die eingegebene Adresse mit dem Konto, für das der Anbieter antwortet, auch ohne vorheriges Abmelden. Unterscheiden sie sich, wird niemand angemeldet, und Kaeso bittet den Anbieter noch einmal, die Person erneut anzumelden. Wer sich dort anmeldet, kommt in das eigene Konto; ein Alias einer Adresse funktioniert also auch. Antwortet der Anbieter ohne neue Anmeldung wieder für die andere Adresse, zeigt die Seite `other_address`; melden Sie sich dort ab oder geben Sie diese Adresse ein. Eine Antwort passt über ihre E-Mail-Adresse, `preferred_username`, `upn` oder die SAML-Name-ID oder über die Adresse des verknüpften Kontos.

Eine beim Anbieter begonnene Anmeldung nennt keine Adresse. Nach dem Abmelden zählt sie nur mit einer neuen Anmeldung dort; sonst zeigt die Seite `not_asked_again`. Geben Sie Ihre Adresse auf der Anmeldeseite von Kaeso ein oder melden Sie sich zuerst beim Anbieter ab.

## Kürzliche Anmeldungen

Verlangt eine Aktion eine kürzliche Anmeldung, bittet die Konsole den Anbieter, die Person erneut anzumelden (`prompt=login`, `max_age=0`), wie OpenID Connect es vorsieht. Per SAML sendet sie `ForceAuthn` ([kürzliche Anmeldungen per SAML](sign-in-saml.md#kürzliche-anmeldungen)). Nur eine Antwort, nach der sich die Person während der Bestätigung angemeldet hat, zählt; eine Bestätigung bedeutet also immer eine frische Anmeldung.

Ein Anbieter kann eine Person auch ohne Nachfrage mit einer eigenen, älteren Sitzung anmelden. Eine Sitzung aus Single Sign-on zählt deshalb ab dem `auth_time` des Anbieters, nicht ab der Rückkehr zu Kaeso. Sie gilt nur als kürzliche Anmeldung, solange dieser Zeitpunkt höchstens 15 Minuten zurückliegt.

Kaeso misst ihn am Ausstellungszeitpunkt `iat` des Tokens, auf der Uhr des Anbieters; die Uhren beider Server müssen also nicht übereinstimmen. Ohne `auth_time` gilt die Sitzung von Anfang an als älter als 15 Minuten.

Manche Anbieter können keine kürzliche Anmeldung bestätigen: Sie lassen `auth_time` weg, oder sie ignorieren `max_age=0` und antworten mit einer eigenen, älteren Anmeldung. OpenID Connect verlangt eine frische Anmeldung und `auth_time`, sobald `max_age` gesendet wird, doch Kaeso erkennt einen Anbieter, der das ignoriert, erst an einer gescheiterten Bestätigung. Die Konsole bietet Single Sign-on zum Bestätigen deshalb nur an, wenn das Konto keinen anderen Weg hat: kein Passwort, keinen Anmeldelink und keinen Link, um ein Passwort festzulegen.

Kaeso lehnt eine Bestätigung ohne frische Anmeldung mit `cannot_confirm` ab und vermerkt an der Verbindung, dass der Anbieter nicht bestätigen kann. Die Konsole bietet ihn dann nicht mehr an, und die Seite **Sicherheit** der Organisation zeigt **Kürzliche Anmeldung**. Für ein Konto, dessen Organisation Single Sign-on verlangt ([verwaltete Konten](single-sign-on-accounts.md#verwaltete-konten)), bestätigt sonst nichts; es kann Aktionen, die eine kürzliche Anmeldung verlangen, also nicht ausführen. Kaeso vergisst den Vermerk, wenn sich Issuer oder Client-ID ändern; andere Anmeldungen vermerken nichts, da ein Anbieter ohne `max_age` seine Anmeldung wiederverwenden darf.

## Die Kaeso-Apps

Die Kaeso-Apps melden sich über den Browser der Person an, nicht in einem eigenen Fenster. Dort funktionieren Single Sign-on, die Passkeys des Identitätsanbieters, gespeicherte Passwörter und Passwortmanager wie im Web.

Die App öffnet die Seite `/sign-in/app` der Installation mit einer PKCE-Challenge ([RFC 7636](https://www.rfc-editor.org/rfc/rfc7636), `S256`). Ein abgemeldeter Browser meldet sich zuerst wie gewohnt an. Danach fragt die Seite, ob die App mit diesem Konto geöffnet werden soll.

```mermaid
sequenceDiagram
  accTitle: Eine Kaeso-App anmelden
  accDescr: Die App öffnet die Anmeldeseite der Installation im Browser mit einer PKCE-Challenge. Sobald die Person bestätigt, holt die Konsole beim Gateway einen einmaligen Code und übergibt ihn der App, die ihn mit ihrem Verifier gegen eine eigene Sitzung eintauscht.
  participant App as Kaeso-App
  participant Browser
  participant Gateway
  App->>Browser: /sign-in/app mit einer Challenge öffnen
  Browser->>Gateway: Wie gewohnt anmelden
  Browser->>Gateway: POST /platform/v1/auth/app-handoff
  Gateway-->>Browser: Einmaliger Code
  Browser->>App: kaeso://sign-in mit dem Code
  App->>Gateway: POST /platform/v1/auth/app-handoff/exchange<br>Code und Verifier
  Gateway-->>App: Eine eigene Sitzung der App
```

Der Code funktioniert einmal, innerhalb von 60 Sekunden, und nur mit dem Verifier, den die App behalten hat. Eine andere App, die den Link `kaeso://` abfängt, kann ihn also nicht nutzen. Ein falscher Verifier verbraucht den Code. Kaeso speichert nur einen Hash des Codes. Nur eine Konsolensitzung, die das Konto der Person öffnet, kann einen Code anfordern, und ein Konto erhält 10 Codes in 15 Minuten.

Die Sitzung der App übernimmt die Anmeldung des Browsers: wie sich die Person angemeldet hat, ob Zwei-Faktor-Authentifizierung sie bestätigt hat, die Organisation, deren Identitätsanbieter sie angemeldet hat, und wann. Eine Organisation, die Single Sign-on verlangt, bleibt der App also offen. Die Sitzung der App endet spätestens mit der des Browsers, und **Sitzungen** listet sie neben der des Browsers ([andere Browser abmelden](../console/account.md#andere-browser-abmelden)). Meldet sich der Browser danach ab, bleibt die App angemeldet.

Eine [kürzliche Anmeldung](#kürzliche-anmeldungen) bestätigt die App ebenfalls über den Browser; im eigenen Fenster der App ist ein Passwort der einzige andere Weg. Ist die Anmeldung des Browsers älter als 15 Minuten, verlangt der Browser zuerst eine neue. Die App tauscht ihre Sitzung dann gegen eine, die diese neue Anmeldung übernimmt, und die Aktion läuft auf derselben Seite weiter. Ein Code, der in einem Browser mit einem anderen Konto bestätigt wurde, ist danach verbraucht, und die App bleibt angemeldet wie zuvor.

Einzuschalten ist nichts: Die App fragt `GET /platform/v1/auth/methods` und meldet sich über den Browser an, wenn die Antwort `app_handoff: true` enthält. Eine schreibgeschützte Demo antwortet `false`, und ein älteres Gateway lässt das Feld weg. Dort meldet sich die App in ihrem eigenen Fenster an.

## Wer sich über Single Sign-on anmeldet

Über den Identitätsanbieter einer Organisation melden sich nur Adressen an ihren verifizierten E-Mail-Domains an, und die Organisation verwaltet diese Konten. Meldet sich ein solches Konto über ihren Anbieter an, öffnet das jede Organisation, der die Person angehört; der Anbieter besitzt die Adresse, und die Organisation kann Single Sign-on verlangen. [Konten mit Single Sign-on](single-sign-on-accounts.md) enthält die Regeln, was jede Art der Anmeldung öffnet und wie sich Instanz-Admins über Single Sign-on anmelden.

## Ohne Passwörter und Anmeldelinks betreiben

Damit sich Personen nur über die Identitätsanbieter von Organisationen anmelden, schalten Sie vor dem ersten Start Passwörter und Anmeldelinks ab:

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_AUTH_PASSWORD: "false"
      KAESO_AUTH_MAGIC_LINK: "false"
```

1. Geben Sie dem ersten Admin eine Adresse unter einer Domain, die der Identitätsanbieter abdecken wird, damit er sich später darüber anmelden kann.
2. Öffnen Sie den Einrichtungslink. Die Einrichtungsseite fragt nach keinem Passwort und öffnet danach die Seite **Sicherheit** der Organisation.
3. Verbinden Sie den Identitätsanbieter in derselben Sitzung.
4. Wählen Sie unter **Einstellungen** › **Konto** › **Sicherheit** die Option **Verknüpfen** neben der Organisation und melden Sie sich beim Anbieter an. Das verknüpft Ihr Konto und prüft, dass die Verbindung funktioniert.

Die Anmeldeseite fragt weiterhin zuerst nach der E-Mail-Adresse und bietet den Anbieter ihrer Organisation an. Eine Adresse an keiner bestätigten Domain einer Organisation kommt nicht hinein, und die Seite sagt das.

Eine Anmeldung über Single Sign-on verwaltet die Instanz erst, wenn ein Instanz-Admin die Organisation dafür wählt ([Instanz-Admins](single-sign-on-accounts.md#instanz-admins)). Bis dahin melden Sie sich für die Verwaltung der Instanz mit einem [einmaligen Anmeldelink](#wieder-hineinkommen) vom Server an.

> [!IMPORTANT]
> Lassen Sie **Single Sign-on verlangen** ausgeschaltet, bis die Verbindung funktioniert. Auf einer Installation ohne Passwörter bringt es nichts. Außerdem sperrt es die Organisation für jede Sitzung ihrer verwalteten Konten, die nicht von ihrem Anbieter stammt, auch für eine über den Anmeldelink eines Betreibers.

## Wieder hineinkommen

Wenn kein Weg hinein funktioniert, geben Sie auf dem Server einen einmaligen Anmeldelink für ein bestehendes Konto aus. Das hilft, wenn der Identitätsanbieter ausgefallen oder falsch eingerichtet ist oder die Einrichtungssitzung endete, bevor Single Sign-on funktionierte. Um die Adresse eines Instanz-Admins zu finden, listen Sie die Instanz-Admins zuerst auf; `kaeso-instance user list` ohne `--instance-admins` listet jedes Konto, und `--search` grenzt nach Adresse oder Name ein. Jede Zeile nennt Adresse, Name, Zustand, ob das Konto Instanz-Admin ist und Zwei-Faktor-Authentifizierung nutzt, und wann es erstellt wurde:

```bash
docker compose exec gateway kaeso-instance user list --instance-admins
docker compose exec gateway kaeso-instance user sign-in-link owner@example.com
```

Der Link funktioniert einmal, innerhalb von 15 Minuten, auch wenn Anmeldelinks per E-Mail abgeschaltet sind; Passwörter müssen Sie also nie wieder einschalten. Wer den Link hat, kann sich als diese Person anmelden. Kaeso gibt ihn nur in Ihrem Terminal aus und protokolliert oder sendet ihn nie. Das Audit-Log hält ihn als `user.sign_in_link` fest.

Der Link meldet an, zum Ändern des Passworts braucht es aber weiter das aktuelle. Hat jemand seines vergessen, geben Sie mit `kaeso-instance user password-link` einen Link für ein neues aus ([Einen Link statt einer E-Mail ausgeben](email.md#einen-link-statt-einer-e-mail-ausgeben)).

Ein deaktiviertes Konto erhält erst einen Link, wenn Sie es wieder aktivieren. Bei eingeschalteter Zwei-Faktor-Authentifizierung fragt auch der Link nach einem Code. Hat die Person ihren Authenticator verloren, entfernen Sie ihn zuerst mit `kaeso-instance user reset-2fa`.

Der Link meldet ein verwaltetes Konto auch an, während seine Organisation Single Sign-on verlangt. Diese Sitzung öffnet das Konto der Person, ihre anderen Organisationen und, bei einem Instanz-Admin, die Verwaltung der Instanz; die Organisation, die Single Sign-on verlangt, bleibt für sie gesperrt.

## Nächste Schritte

- [Konten mit Single Sign-on](single-sign-on-accounts.md): Sehen Sie, wer sich über den Anbieter einer Organisation anmeldet und welche Konten sie verwaltet.
- [Instanzverwaltung](../console/instance-administration.md): Verwalten Sie Benutzer, Organisationen und die Einstellungen der Instanz.
- [Fehlerbehebung](troubleshooting.md): Beheben Sie häufige Probleme einer Installation.
