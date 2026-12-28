---
title: Mitglieder und Rollen
description: Laden Sie Personen ein, geben Sie ihnen Rollen und Rechte, und erstellen Sie Dienstkonten für Software.
order: 22
---

Jede Person in einer Organisation hat eine Organisationsrolle und in jedem Projekt, dem sie angehört, eine Projektrolle. Eine Rolle ist eine Menge von Rechten, und Sie können einem Mitglied zusätzlich einzelne Rechte geben oder nehmen. [Gruppen](groups.md) fügen Rollen hinzu, in der Organisation und in Projekten. [Rechte](../concepts/rights.md) listet jedes Recht und die Rollen, die es enthalten.

Was Sie in der Konsole sehen, hängt von Ihren Rechten ab. Eine Seite, für die Ihnen das Recht fehlt, erscheint nicht in der Seitenleiste. Eine Aktion, die Sie nicht ausführen dürfen, ist deaktiviert, und ihr Tooltip nennt das nötige Recht und wer es Ihnen geben kann.

![Die Seite Mitglieder einer Organisation mit sechs Mitgliedern, ihrer E-Mail-Adresse, ihrer Rolle und ihrem Beitrittsdatum](images/members.webp "Mitglieder: alle in der Organisation mit ihrer Organisationsrolle.")

## Personen einladen

Öffnen Sie **Einstellungen** › Ihre Organisation › **Mitglieder** und wählen Sie **Mitglieder einladen**:

1. Geben Sie unter **E-Mail-Adressen** eine oder mehrere Adressen ein oder fügen Sie sie ein. Eine Adresse zählt, sobald sie eingegeben ist; eine, die keine E-Mail-Adresse ist, bleibt markiert, bis Sie sie entfernen oder korrigieren.
2. Wählen Sie ihre **Rolle in der Organisation**.
3. Fügen Sie unter **Projekte** die Projekte hinzu, denen sie beitreten, jeweils mit einer Rolle. Anderen Projekten treten sie nicht bei; weitere können Sie später hinzufügen.

**Einladung senden** schickt jeder Person einen Link, der 21 Tage gilt. **Einladungen** listet die offenen Einladungen, die Sie mit **Erneut senden** oder **Widerrufen** bearbeiten.

Auf einer Installation, die [keine E-Mails sendet](../self-hosting/email.md#kaeso-ohne-mailserver-ausprobieren), sagt die Seite das: **Einladung erstellen** legt die Einladung an, und niemand erfährt davon. **Befehl für den Link kopieren** in ihrem Menü kopiert den Befehl, der den Link auf dem Server ausgibt; wer die Installation betreibt, leitet ihn weiter ([Einen Link statt einer E-Mail ausgeben](../self-hosting/email.md#einen-link-statt-einer-e-mail-ausgeben)).

Angenommene, widerrufene und abgelaufene Einladungen stehen unter **Alle**. Dort schickt **Erneut senden** eine abgelaufene Einladung mit einem neuen Link. **Erneut einladen** öffnet für eine widerrufene **Mitglieder einladen** mit ihrer Adresse und ihren Rollen, ohne seither archivierte Projekte.

Um mehrere offene Einladungen auf einmal zu widerrufen, wählen Sie sie aus und wählen **Widerrufen** in der Auswahlleiste; es fragt einmal und nennt alle, die nicht widerrufen werden konnten.

Sobald jemand eine Einladung annimmt, widerruft Kaeso seine anderen offenen Einladungen in die Organisation. Eine Einladung ändert nie die Rollen von jemandem, der schon Mitglied ist. Unter **Mitglieder** suchen Sie nach Name oder E-Mail-Adresse oder wählen eine Rolle, um zu sehen, wer sie hat.

Eine Organisation mit [Single Sign-on](single-sign-on.md) kann Personen ihrer E-Mail-Domains auch ohne Einladung beitreten lassen. Das gilt nur für Personen, die neu bei Kaeso sind. Wer schon ein Konto hat, braucht eine Einladung und verknüpft das Konto unter **Einstellungen** › **Konto** › **Sicherheit** mit dem Identitätsanbieter.

In einer Organisation mit Single Sign-on kennzeichnet **Mitglieder** jedes Mitglied, dessen Adresse nicht zu einer ihrer bestätigten Domains gehört, als **Gast**. Die Konten der übrigen Mitglieder verwaltet die Organisation, und **Single Sign-on verlangen** gilt nur für sie; Gäste behalten ihren eigenen Weg der Anmeldung ([verwaltete Konten](../self-hosting/single-sign-on-accounts.md#verwaltete-konten)).

## Rolle wählen

Organisationen haben sechs integrierte Rollen: **Inhaber**, **Admin**, **Abrechnung**, **Entwickler**, **Prüfer** und **Mitglied**. Projekte haben drei: **Admin**, **Entwickler** und **Betrachter**. Die Konsole beschreibt jede Rolle dort, wo Sie eine wählen, und integrierte Rollen lassen sich nicht ändern.

- Inhaber haben jedes Recht, auch die Rechte, die spätere Versionen hinzufügen. Nur Inhaber ernennen, ändern oder entfernen Inhaber, und eine Organisation behält immer mindestens einen.
- Inhaber und Admins haben jedes Recht in jedem Projekt.
- Alle anderen arbeiten nur in den Projekten, zu denen man sie hinzufügt.

Für jede Ihrer Änderungen gelten zwei Regeln. Sie können nur Rechte vergeben, die Sie selbst haben. Und Sie können nur Mitglieder ändern, die kein Recht haben, das Ihnen fehlt.

## Rolle oder Rechte eines Mitglieds ändern

Wählen Sie unter **Mitglieder** ein Mitglied, um sein Sheet zu öffnen:

- **Rolle** zeigt seine Rolle. **Anpassen** gibt oder nimmt einzelne Rechte. Ein Recht, das ein anderes seiner Rechte voraussetzt, kommt und geht mit diesem.
- **Ansehen als** zeigt Ihnen die Konsole mit den Rechten des Mitglieds, damit Sie prüfen können, was es sieht. Bis Sie **Ansicht beenden** wählen, lässt sich nichts ändern.
- **Zugriff** listet jedes Recht des Mitglieds und die Rolle oder das Recht, aus dem es stammt.
- Unter seinen Projekten steht seine Rolle in jedem Projekt.
- Unter **Nutzung** erstellt **Teilen** einen schreibgeschützten Link zu seiner Nutzung der letzten 30 Tage ([Nutzung ablesen und teilen](share-usage.md)).
- **Inhaberschaft übertragen**, für Inhaber, macht das Mitglied zum Inhaber und Sie zum Admin.
- **Aus der Organisation entfernen** nimmt es aus jedem Projekt und archiviert seine Schlüssel in der Organisation. In Ihrem eigenen Sheet heißt das **Organisation verlassen**.

![Die Übersicht der Organisation in der Ansicht als Mitglied Lin Park, mit einer Leiste oben, die das Mitglied nennt und die Schaltfläche Ansicht beenden enthält](images/view-as.webp "Ansicht als Mitglied: Die Leiste oben bleibt, bis Sie Ansicht beenden wählen.")

Mit Gruppenregeln kann auch eine Anmeldung über Ihren Identitätsanbieter Rolle und Projektmitgliedschaften setzen. Eine Änderung von Hand bleibt: **Abgleichen** nimmt nur weg, was eine Regel gab ([Rollen und Projekte aus den Gruppen Ihres Anbieters](single-sign-on.md#rollen-und-projekte-aus-den-gruppen-ihres-anbieters)).

## Eigene Rolle erstellen

Öffnen Sie **Einstellungen** › Ihre Organisation › **Mitglieder** › **Rollen** und wählen Sie **Rolle erstellen**. Eine Rolle gilt für die Organisation oder für Projekte und beginnt bei einer integrierten Rolle oder ohne Rechte. Eine Organisationsrolle kann zusätzlich Rechte in jedem Projekt geben. Um bei einer integrierten Rolle zu beginnen, öffnen Sie diese und wählen Sie **Duplizieren**.

- Eine Organisation hat höchstens 50 eigene Rollen.
- Eine Änderung an einer Rolle gilt sofort für alle, die sie haben.
- Die Konsole lehnt eine Änderung ab, die einem Träger der Rolle ein Recht ohne ein Recht ließe, das dieses voraussetzt. Die Meldung nennt beide Rechte und wie viele Träger betroffen sind.
- Eine Rolle, die jemand hat, können Sie nicht löschen. Geben Sie den Personen zuerst eine andere Rolle.

## Personen zu einem Projekt hinzufügen

Wählen Sie auf der Seite **Mitglieder** eines Projekts **Mitglied hinzufügen** und wählen Sie jemanden aus der Organisation mit einer Projektrolle. Laden Sie Personen außerhalb der Organisation zuerst in die Organisation ein. Über der Liste findet das Suchfeld Mitglieder nach Name oder E-Mail, und die Rollenauswahl zeigt nur die Mitglieder einer Rolle.

Das Sheet eines Projektmitglieds enthält auch seinen [Modellzugriff](#modelle-einschränken-die-jemand-aufrufen-darf) und seine [Limits](limits-and-budgets.md) sowie Links zu seinen Anfragen (**Anfragen ansehen**) und seinen Schlüsseln (**Ihre Schlüssel**), jeweils für alle, die sie sehen dürfen. **Aus Projekt entfernen** archiviert seine Schlüssel im Projekt, und in der Organisation bleibt es. In Ihrem eigenen Sheet heißt das **Projekt verlassen**.

Rechte aus der Organisationsrolle eines Mitglieds zählen mit: Sie können es nur ändern oder entfernen, wenn Sie alle seine Rechte im Projekt haben. Nur Inhaber ändern oder entfernen Inhaber.

## Dienstkonto erstellen

Ein Dienstkonto ist ein Projektmitglied für Software, etwa ein Deployment, einen Job oder eine Pipeline. Seine Schlüssel funktionieren weiter, wenn die Personen gehen, die sie erstellt haben.

1. Wählen Sie auf der Seite **Dienstkonten** eines Projekts **Dienstkonto erstellen**.
2. Geben Sie an, was es verwendet, etwa `checkout-production`.
3. Wählen Sie seine Projektrolle. Seine Schlüssel handeln mit den Rechten dieser Rolle.

Sein Sheet enthält seine Schlüssel mit **Schlüssel erstellen**, seinen Modellzugriff und seine Limits, und **Anfragen ansehen** und **Verlauf** öffnen seine Anfragen und seine Audit-Ereignisse. **Dienstkonto archivieren** archiviert es samt Schlüsseln endgültig.

Ein Dienstkonto zu erstellen erfordert das Recht **Dienstkonten erstellen**, seine Schlüssel zu erstellen **Dienstkonto-Schlüssel erstellen**.

## Modelle einschränken, die jemand aufrufen darf

Mitglieder und Dienstkonten dürfen jedes Modell im Katalog des Projekts aufrufen, ein Schlüssel jedes Modell, das sein Inhaber aufrufen darf. Um das einzuschränken, öffnen Sie **Modelle** im Sheet eines Mitglieds, Dienstkontos oder Schlüssels und wählen Sie bestimmte Modelle.

Ein Schlüssel ruft nie ein Modell auf, das sein Inhaber nicht darf. Wenn Sie die Modelle eines Mitglieds einschränken, schränken sich die Listen seiner Schlüssel mit ein. Den Modellzugriff zu ändern erfordert das Recht **Limits verwalten**.

## Nächste Schritte

- [Gruppen](groups.md): Übernehmen Sie die Gruppen Ihres Identitätsanbieters in Kaeso.
- [API-Schlüssel](api-keys.md): Erstellen Sie Schlüssel für Mitglieder und Dienstkonten.
- [Limits und Budgets](limits-and-budgets.md): Begrenzen Sie, was ein Mitglied, ein Dienstkonto oder ein Schlüssel ausgeben darf.
- [Rechte](../concepts/rights.md): Schlagen Sie jedes Recht nach und die Rollen, die es enthalten.
