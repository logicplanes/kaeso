---
title: Gruppen
description: Geben Sie den Gruppen Ihres Identitätsanbieters Rollen in der Organisation und ihren Projekten, aus SCIM, Anmeldungen oder von Hand.
order: 23
---

Gruppen bringen die Struktur Ihres Identitätsanbieters nach Kaeso, damit Sie Teams nicht von Hand nachbauen. Eine Gruppe kommt über SCIM, über den Gruppen-Claim einer Anmeldung, oder Sie erstellen sie in der Konsole, und sie gibt ihren Mitgliedern eine Organisationsrolle und Rollen in Projekten. Jede Gruppe ist ein einziges Objekt, egal auf welchem Weg sie kommt.

## Woher Gruppen kommen

Öffnen Sie **Einstellungen** › Ihre Organisation › **Mitglieder** › **Gruppen**. Die Liste zeigt für jede Gruppe den Namen, die Herkunft, wie viele Personen darin sind und wann sie zuletzt abgeglichen wurde.

| Herkunft | Mitglieder kommen aus | In Kaeso änderbar |
| --- | --- | --- |
| **Über SCIM** | Den Übertragungen Ihres Identitätsanbieters ([SCIM-Provisionierung](../api/scim.md)) | Nichts; ändern Sie sie beim Anbieter |
| **Aus Anmeldungen** | Dem Gruppen-Claim der letzten Anmeldung jeder Person über Single Sign-on | Name und ID beim Identitätsanbieter |
| **In Kaeso erstellt** | Mitgliedern, die Sie von Hand hinzufügen | Name und Mitglieder |

Eine Anmeldung liest Gruppen, sobald **Sicherheit** › **Single Sign-on** › **Gruppen** den Claim nennt, der sie auflistet ([Single Sign-on](single-sign-on.md#rollen-und-projekte-aus-den-gruppen-ihres-anbieters)). Jeder Wert des Claims ist eine Gruppe: Microsoft Entra ID sendet Objekt-IDs von Gruppen, Okta sendet Gruppennamen. Ein Wert, den noch keine Gruppe hat, wird zu einer Gruppe mit diesem Namen. Jede Anmeldung setzt dann die Gruppen der Person aus Anmeldungen genau auf das, was der Claim auflistet; eine Anmeldung ohne den Claim ändert nichts.

## Wie SCIM und Anmeldungen zusammenfinden

Dieselbe Gruppe kommt oft auf beiden Wegen: SCIM überträgt sie, und das Token der Person nennt sie bei der Anmeldung. Kaeso behält eine Gruppe, indem es die ID des Identitätsanbieters für sie abgleicht.

- Ein Wert im Claim passt zur Gruppe mit dieser **ID beim Identitätsanbieter**, sonst zur Gruppe, die SCIM unter diesem Namen übertragen hat.
- Überträgt SCIM eine Gruppe, die Anmeldungen schon genannt haben, übernimmt Kaeso diese Gruppe, statt eine zweite anzulegen. Es gleicht zuerst über `externalId` ab, dann über `displayName`. Entra ID sendet die Objekt-ID der Gruppe als `externalId`, und Okta benennt Gruppen in Übertragungen und Claim gleich.
- Ab dann bestimmt allein SCIM die Mitglieder der Gruppe. Die Gruppe übernimmt die `externalId` von SCIM und den Namen, den Ihr Anbieter ihr gibt, sodass der Claim sie auch nach einer Umbenennung beim Anbieter findet.

Gruppen einer Organisation passen nie zu etwas in einer anderen: Jede Suche bleibt in der Organisation, und SCIM nimmt nur Mitglieder der Organisation und die von ihr provisionierten Personen in eine Gruppe auf.

## Was eine Gruppe gibt

Öffnen Sie eine Gruppe und legen Sie **Was sie gibt** fest: eine **Organisationsrolle** und eine Rolle in einzelnen Projekten. Wählen Sie **Speichern**; es gilt sofort für alle in der Gruppe.

- Ein Mitglied hat, was seine eigenen Rollen und alle seine Gruppen zusammen geben. Eine Gruppe fügt Rechte hinzu; sie nimmt nie, was die eigene Rolle oder eine andere Gruppe gibt.
- Eine Gruppe macht niemanden zum Inhaber. Sie geben nur Rollen, deren Rechte Sie selbst haben, und ändern die Mitglieder einer Gruppe oder was sie gibt nur, solange Sie jedes Recht haben, das sie gibt.
- Ihr Identitätsanbieter bestimmt, wer in SCIM- und Anmeldegruppen ist. Mit **SSO verwalten**, das SCIM und den Anbieter einrichtet, erreicht man daher jede Rolle, die Ihre Gruppen geben. Geben Sie es nur Personen, denen Sie diese Rollen anvertrauen würden.
- Ein Projekt, das nur eine Gruppe gibt, zeigt das Mitglied mit der Rolle **Aus Gruppen**. **Zugriff** auf der Seite des Mitglieds nennt die Gruppe hinter jedem Recht.
- Jedes Projekt, in dem eine Gruppe eine Rolle gibt, kann eine Liste von **Modellen** aus dem Katalog des Projekts tragen. Sie beschränkt nur Personen, die allein die Gruppe dort zu Mitgliedern macht: Bei mehreren Gruppen addieren sich ihre Listen, eine Gruppe ohne Liste gibt jedes Modell, und eine eigene Rolle der Person, eine Anmelderegel, die sie ins Projekt aufnimmt, oder die Rolle Inhaber oder Admin der Organisation erreicht jedes Modell. Ihre Schlüssel reichen nicht weiter als die Liste. Die eigene Modellliste des Mitglieds schränkt weiter ein. Ein aus dem Katalog entferntes Modell verlässt die Liste.
- Wer aus einem Projekt entfernt wird, behält, was seine Gruppen dort geben; um das Projekt zu nehmen, ändern Sie die Gruppen oder was sie geben.

Verlässt jemand eine Gruppe, wird die Gruppe gelöscht oder ändert sich, was sie gibt, setzt Kaeso das im selben Moment um. Eine Projektmitgliedschaft, die nur Gruppen gaben, endet, und die Schlüssel der Person in diesem Projekt werden archiviert, wie bei **Aus Projekt entfernen**. Das gilt, egal woher die Änderung kommt: eine SCIM-Übertragung, eine Anmeldung, deren Claim die Gruppe nicht mehr nennt, oder eine Änderung in der Konsole.

Eine eigene Rolle, die eine Gruppe gibt, bleibt in Gebrauch: Ändern Sie ihre Rechte, ändern sie sich für die Mitglieder der Gruppe, und sie lässt sich nicht löschen, solange eine Gruppe sie gibt.

Die Gruppenregeln unter **Sicherheit** › **Single Sign-on** › **Gruppen** wirken weiter wie bisher: Sie setzen Rollen bei jeder Anmeldung. Die eigenen Rollen einer Gruppe gelten sofort, auch für Gruppen aus SCIM; nehmen Sie sie für neue Einrichtungen.

## Eine Gruppe erstellen

1. Wählen Sie im Tab **Gruppen** **Gruppe erstellen**.
2. Geben Sie einen Namen mit bis zu 256 Zeichen ein.
3. Wählen Sie unter **Wer die Mitglieder bestimmt** **Sie, von Hand**, oder **Die Anmeldungen** mit der **ID beim Identitätsanbieter** der Gruppe, um sie einzurichten, bevor sich jemand darin anmeldet.
4. Wählen Sie **Gruppe erstellen**. Die Gruppe öffnet sich; fügen Sie unter **Personen** Mitglieder der Organisation hinzu.

Dafür brauchen Sie das Recht **Rollen zuweisen**. Gruppen zu sehen braucht **Mitglieder ansehen**.

## Wenn Personen gehen

- Wer aus der Organisation entfernt wird, verlässt ihre in Kaeso erstellten Gruppen und die aus Anmeldungen. SCIM behält die Person in seinen Gruppen, wie der Anbieter sie überträgt, markiert als **Kein Mitglied**.
- Eine gelöschte Gruppe verschwindet mit ihren Mitgliedern. Eine Gruppe aus Anmeldungen kommt mit der nächsten Anmeldung zurück, deren Claim sie nennt. Gruppen von SCIM löscht nur der Anbieter.

Das Audit-Log zeichnet `group.create`, `group.update`, `group.delete`, `group.member_add` und `group.member_remove` auf, mit `via` gleich `scim` oder `sso`, wenn der Identitätsanbieter die Änderung vorgenommen hat.

## Im Anfrageprotokoll

Jede Anfrage hält die Gruppen fest, in denen die sendende Person zu dem Zeitpunkt war; eine Änderung an den Gruppen einer Person zeigt sich innerhalb einer Minute. Öffnen Sie eine Anfrage, um sie zu sehen, filtern Sie das Protokoll nach **Gruppe**, oder fragen Sie den Nutzungsverlauf mit `group_by=group` ab, wo eine Anfrage für jede ihrer Gruppen zählt. Exporte haben eine Spalte `groups`. Anfragen von Dienstkonten und früher protokollierte haben keine.

## Grenzen

Eine Organisation hat bis zu 5.000 Gruppen. Eine Anmeldung wird für bis zu 1.000 Werte ihres Claims gelesen; Werte über 256 Zeichen bleiben außen vor. Hat die Organisation 5.000 Gruppen, legen Anmeldungen keine neuen mehr an.

## Nächste Schritte

- [Single Sign-on](single-sign-on.md): Verbinden Sie Ihren Identitätsanbieter und nennen Sie seinen Gruppen-Claim.
- [SCIM-Provisionierung](../api/scim.md): Lassen Sie Ihren Anbieter Mitglieder und Gruppen übertragen.
- [Mitglieder und Rollen](members-and-roles.md): Geben Sie Personen Rollen in der Organisation und ihren Projekten.
