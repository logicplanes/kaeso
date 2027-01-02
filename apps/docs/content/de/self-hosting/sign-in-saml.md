---
title: SAML-Single-Sign-on
nav: SAML
description: Verbinden Sie den Identitätsanbieter einer Organisation per SAML 2.0, mit Schritten für Okta, Microsoft Entra ID und Google Workspace.
order: 10
---

Die Single-Sign-on-Verbindung einer Organisation spricht OpenID Connect oder SAML 2.0. Diese Seite beschreibt, was bei SAML anders ist. Alles nach der Anmeldung funktioniert bei beiden gleich: bestätigte E-Mail-Domains, die Rolle für neue Mitglieder, Gruppenregeln, **Single Sign-on verlangen**, SCIM und verwaltete Konten ([Anmeldung und Single Sign-on](sign-in.md)).

## Was Sie beim Anbieter eintragen

Die Seite **Sicherheit** der Organisation zeigt zwei Adressen, auch bevor Sie etwas verbinden:

| In Kaeso | Beim Anbieter | Beispiel |
| --- | --- | --- |
| **ACS-URL** | Assertion Consumer Service, Antwort-URL oder Single-Sign-on-URL | `https://kaeso.example.com/platform/v1/auth/saml/org_…/acs` |
| **Entitäts-ID** | Zielgruppe, Bezeichner oder SP-Entitäts-ID | `https://kaeso.example.com/platform/v1/auth/saml/org_…/metadata` |

Die Adresse der Entitäts-ID liefert auch Kaesos eigene Metadaten, für Anbieter, die sie importieren. Kaeso sendet seine Anmeldeanfragen unsigniert per HTTP-Redirect und nimmt die Antwort per HTTP-POST an. Es verlangt eine signierte Assertion.

## Den Anbieter verbinden

Wählen Sie unter **Sicherheit** neben **Identitätsanbieter** die Option **Verbinden** und dann **SAML 2.0**:

1. **Wo ist Ihr Identitätsanbieter?** Kopieren Sie die **ACS-URL** und die **Entitäts-ID** in die App Ihres Anbieters.
2. **Wo sind die Metadaten des Anbieters?** Geben Sie die Metadaten-URL der App ein oder fügen Sie ihr Metadaten-XML ein.
3. **Welche Werte benennen die Person?** Wählen Sie das Name-ID-Format und die Attribute wie unten.
4. Die E-Mail-Domains, die Rolle für neue Mitglieder und die Schaltfläche der Anmeldung, wie bei OpenID Connect ([Single Sign-on](../console/single-sign-on.md)).

Wählen Sie beim Anbieter dasselbe Name-ID-Format wie in Kaeso. Kaeso nennt sein Format in jeder Anfrage, und Okta und Google Workspace weisen eine Anfrage ab, deren Format nicht zur App passt.

| Name-ID-Format | Wählen Sie es, wenn |
| --- | --- |
| **E-Mail-Adresse** | die Name-ID die Adresse der Person ist. Das ist die Vorgabe. |
| **Dauerhafte ID** | der Anbieter eine ID hat, die sich nie ändert. Nennen Sie dann auch das E-Mail-Attribut. |
| **Nicht festgelegt** | der Anbieter eine andere Art von Name-ID sendet. |

Die Attribute sind optional. **E-Mail-Attribut** nennt, woher die Adresse kommt; leer ist die Name-ID die Adresse. **Namensattribut** gibt einem neuen Konto seinen Anzeigenamen. **Gruppenattribut** speist die [Gruppenregeln](../console/single-sign-on.md#rollen-und-projekte-aus-den-gruppen-ihres-anbieters); leer liest Kaeso das Attribut, das wie der Claim der Regeln heißt.

Kaeso verknüpft ein Konto mit der Entitäts-ID des Anbieters und der Name-ID der Person, nicht mit der Adresse. Eine transiente Name-ID ändert sich bei jeder Anmeldung, daher weist Kaeso sie ab. Wechselt das Format später, ändern sich alle Name-IDs, und Mitglieder verknüpfen ihre Konten neu. Ein Wechsel zwischen OpenID Connect und SAML oder zu einer anderen Entitäts-ID wirkt ebenso und beendet die Sitzungen, die die alte Verbindung angemeldet hat.

## Zertifikate und Metadaten

Kaeso liest die Anmeldeadresse und die Signaturzertifikate aus den Metadaten des Anbieters. Ihre Herkunft entscheidet, wie ein Zertifikatswechsel Kaeso erreicht:

- **Von einer Adresse** liest Kaeso die Metadaten beim Speichern, alle sechs Stunden und sobald die Signatur einer Antwort nicht stimmt, höchstens alle fünf Minuten. Ein neues Zertifikat funktioniert daher ohne Ihr Zutun. Das Audit-Log hält jede Änderung als `security.sso_update` mit `"by": "metadata"` fest.
- **Eingefügte Metadaten** ändern sich nie von selbst. Ein Inhaber fügt die neuen Metadaten ein, solange der Anbieter das alte und das neue Zertifikat nennt, bevor er mit dem neuen signiert.

Die Zertifikate entscheiden, wessen Anmeldungen gelten. Daher fügen nur Inhaber einem verbundenen Anbieter ein Zertifikat oder eine andere Metadaten-Adresse hinzu; Änderungen von der gespeicherten Adresse brauchen niemanden. Verbindet ein Admin, der kein Inhaber ist, einen SAML-Anbieter, verknüpfen Mitglieder ihre Konten neu, auch unter einer Entitäts-ID, die die Organisation schon einmal nutzte.

Metadaten mit einer anderen Entitäts-ID stammen von einem anderen Anbieter, daher übernimmt Kaeso sie nicht von einer Adresse; speichern Sie die Verbindung neu. Eine Verbindung behält bis zu vier Signaturzertifikate. Die Seite **Sicherheit** zeigt für jedes den SHA-256-Fingerabdruck und das Ablaufdatum. Kaeso prüft die Signatur gegen den Schlüssel, nicht gegen den Ablauf, da SAML-Anbieter oft mit selbstsignierten Zertifikaten signieren.

Kaeso weist Metadaten ab, die signierte Anfragen verlangen (`WantAuthnRequestsSigned="true"`), da es seine eigenen nicht signiert. Metadaten von einer privaten Netzadresse zu lesen braucht [`auth.oidc_allow_private_networks`](configuration.md#anmeldung), wie die Discovery von OpenID Connect.

## Was Kaeso prüft

Jede Antwort muss all das erfüllen, sonst zeigt die Anmeldeseite `answer_unverified`:

- Die Assertion oder die Antwort um sie herum ist mit einem der Zertifikate der Verbindung signiert: RSA oder ECDSA mit SHA-256, SHA-384 oder SHA-512, eine Enveloped-Referenz, exklusive Kanonisierung. Kaeso weist SHA-1, HMAC-Signaturen und jede andere Transformation ab. Jede Signatur in der Antwort muss stimmen.
- Die Antwort enthält genau eine Assertion und keine weitere Signatur. Kaeso weist einen `DOCTYPE`, der Entitäten mitbringt, und eine verschlüsselte Assertion ab.
- `Destination` und `Recipient` sind die **ACS-URL**, die Zielgruppe ist die **Entitäts-ID**, und der Aussteller ist die Entitäts-ID des Anbieters.
- `InResponseTo` nennt die Anfrage, die Kaeso aus diesem Browser gesendet hat. Eine Antwort ohne Anfrage braucht den Schalter unten.
- Die Assertion ist jetzt gültig, mit einer Minute Uhrabweichung, und wurde in den letzten fünf Minuten ausgestellt.
- Jede Assertion meldet nur einmal jemanden an. Kaeso merkt sich ihre ID bis zum Ablauf, über alle Gateways einer Installation.

Kaeso liest die Name-ID und Attributwerte als ihren ganzen Text, daher kann ein Kommentar im Wert keine Adresse kürzen.

## Anmeldung, die beim Anbieter beginnt

Der App-Starter eines Anbieters, etwa das Okta-Dashboard oder Googles App-Raster, sendet eine Antwort, um die keine Anfrage von Kaeso bat. Kaeso weist sie ab, außer die Verbindung hat **Anmeldung aus dem App-Starter des Anbieters erlauben** an. Eine solche Antwort funktioniert in jedem Browser, aus dem sie gesendet wird. Wer eine hat, kann sie in den Browser einer anderen Person senden und diese als sich selbst anmelden. Schalten Sie das nur ein, wenn Personen die Kachel im App-Starter brauchen.

Kaeso setzt die Sitzung einen Schritt später, bei einer Anfrage von seiner eigenen Website im selben Browser. Eine von einer anderen Website gesendete Antwort ersetzt daher nie die Sitzung eines anderen Kontos im Browser; die Anmeldeseite zeigt stattdessen `signed_in_as_other`.

## Kürzliche Anmeldungen

Für eine Aktion, die eine kürzliche Anmeldung verlangt, bittet Kaeso den Anbieter, die Person erneut anzumelden (`ForceAuthn="true"`). Die Antwort zählt nur, wenn ihr `AuthnInstant` höchstens 11 Minuten vor ihrem `IssueInstant` liegt, beide nach der Uhr des Anbieters. Ein Anbieter, der eine ältere Anmeldung wiederverwendet, kann nicht bestätigen, wie bei OpenID Connect ([kürzliche Anmeldungen](sign-in.md#kürzliche-anmeldungen)).

Kaeso sendet `ForceAuthn` auch bei der ersten Anmeldung [nach dem Abmelden](sign-in.md#nach-dem-abmelden). Eine beim Anbieter begonnene Anmeldung geht dann einmal dorthin zurück, um die Person erneut anzumelden. Google Workspace verwendet seine eigene Anmeldung trotzdem wieder; dort geben Personen nach dem Abmelden ihre Adresse auf der Anmeldeseite von Kaeso ein.

## Okta

1. Gehen Sie in der Admin Console zu **Applications** › **Applications** und wählen Sie **Create App Integration**. Wählen Sie **SAML 2.0**.
2. Geben Sie die **ACS-URL** als **Single sign-on URL** und die **Entitäts-ID** als **Audience URI (SP Entity ID)** ein. Behalten Sie **Use this for Recipient URL and Destination URL** bei.
3. Setzen Sie **Name ID format** auf `EmailAddress` und **Application username** auf `Email`, mit **E-Mail-Adresse** in Kaeso.
4. Fügen Sie die Attribute Statements `email` (`user.email`) und `displayName` (`user.displayName`) hinzu. Für Gruppenregeln fügen Sie ein Group Attribute Statement `groups` mit einem Filter hinzu.
5. Kopieren Sie auf dem Tab **Sign On** der App die **Metadata URL** in Kaeso, und weisen Sie auf dem Tab **Assignments** Personen zu.

## Microsoft Entra ID

1. Gehen Sie im Microsoft Entra Admin Center zu **Enterprise applications** › **New application** › **Create your own application**. Wählen Sie **Integrate any other application you don't find in the gallery (Non-gallery)**.
2. Öffnen Sie **Single sign-on**, wählen Sie **SAML** und bearbeiten Sie **Basic SAML Configuration**. Geben Sie die **Entitäts-ID** als **Identifier (Entity ID)** und die **ACS-URL** als **Reply URL (Assertion Consumer Service URL)** ein.
3. Unter **Attributes & Claims** ist die Name-ID standardmäßig der User Principal Name, nicht immer die Adresse. Geben Sie in Kaeso `http://schemas.xmlsoap.org/ws/2005/05/identity/claims/emailaddress` als **E-Mail-Attribut** ein.
4. Für den Namen geben Sie `http://schemas.microsoft.com/identity/claims/displayname` als **Namensattribut** ein. Für Gruppenregeln fügen Sie einen Gruppenclaim hinzu und geben `http://schemas.microsoft.com/ws/2008/06/identity/claims/groups` als **Gruppenattribut** ein. Entra sendet Objekt-IDs von Gruppen, also schreiben Sie die Regeln damit.
5. Kopieren Sie unter **SAML Certificates** die **App Federation Metadata Url** in Kaeso, und weisen Sie unter **Users and groups** Personen zu.

## Google Workspace

1. Gehen Sie in der Google Admin-Konsole zu **Apps** › **Web and mobile apps** › **Add app** › **Add custom SAML app**.
2. Laden Sie auf **Google Identity Provider details** die Metadaten herunter. Google bietet keine Metadaten-Adresse, also fügen Sie das XML der Datei in Kaeso ein.
3. Geben Sie unter **Service provider details** die **ACS-URL** und die **Entitäts-ID** ein. Setzen Sie **Name ID format** auf `EMAIL` und **Name ID** auf **Basic Information** › **Primary email**.
4. Ordnen Sie unter **Attribute mapping** **Primary email** dem Attribut `email` zu. Für Gruppenregeln wählen Sie Gruppen unter **Group membership** und nennen das App-Attribut `groups`.
5. Schalten Sie die App unter **User access** für die Personen ein, die sich bei Kaeso anmelden.

Google sendet nur die Gruppen, die Sie in Schritt 4 wählen. Um sein Zertifikat zu wechseln, fügen Sie das neue in den Einstellungen der App hinzu und lassen dann einen Inhaber die Metadaten erneut einfügen.

## Nächste Schritte

- [Anmeldung und Single Sign-on](sign-in.md): Wer sich über einen Anbieter anmeldet und was die Anmeldung öffnet.
- [Organisationen und Projekte](../console/organizations-and-projects.md): Bestätigen Sie Ihre E-Mail-Domains und richten Sie Gruppenregeln ein.
- [SCIM-Bereitstellung](../api/scim.md): Lassen Sie den Anbieter die Konten hinzufügen und entfernen, die er verwaltet.
