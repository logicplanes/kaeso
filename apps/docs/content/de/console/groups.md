---
title: Gruppen
description: Übernehmen Sie die Gruppen Ihres Identitätsanbieters über SCIM oder Anmeldungen, oder erstellen Sie eigene.
order: 23
---

Gruppen bringen die Struktur Ihres Identitätsanbieters nach Kaeso, damit Sie Teams nicht von Hand nachbauen. Eine Gruppe kommt über SCIM, über den Gruppen-Claim einer Anmeldung, oder Sie erstellen sie in der Konsole. Jede Gruppe ist ein einziges Objekt, egal auf welchem Weg sie kommt.

## Woher Gruppen kommen

Öffnen Sie **Organisationseinstellungen** › **Mitglieder** › **Gruppen**. Die Liste zeigt für jede Gruppe den Namen, die Herkunft, wie viele Personen darin sind und wann sie zuletzt abgeglichen wurde.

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

## Grenzen

Eine Organisation hat bis zu 5.000 Gruppen. Eine Anmeldung wird für bis zu 1.000 Werte ihres Claims gelesen; Werte über 256 Zeichen bleiben außen vor. Hat die Organisation 5.000 Gruppen, legen Anmeldungen keine neuen mehr an.

## Nächste Schritte

- [Single Sign-on](single-sign-on.md): Verbinden Sie Ihren Identitätsanbieter und nennen Sie seinen Gruppen-Claim.
- [SCIM-Provisionierung](../api/scim.md): Lassen Sie Ihren Anbieter Mitglieder und Gruppen übertragen.
- [Mitglieder und Rollen](members-and-roles.md): Geben Sie Personen Rollen in der Organisation und ihren Projekten.
