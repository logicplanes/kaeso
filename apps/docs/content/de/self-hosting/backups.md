---
title: Backups und Hauptschlüssel
description: Sichern Sie Datenbanken und Hauptschlüssel, stellen Sie sie wieder her und rotieren Sie den Hauptschlüssel.
nav: Backups
order: 12
---

Sichern Sie drei Dinge, bei ausgeschalteten Anfrageprotokollen zwei, und bewahren Sie die Hauptschlüssel getrennt von den Datenbank-Backups auf:

| Was | Enthält | Ohne Backup |
| --- | --- | --- |
| PostgreSQL | Benutzer, Organisationen, Projekte, Schlüssel, verschlüsselte Anbieter-Schlüssel, Kataloge, Limits, Nutzung und Audit-Logs | Die Installation ist verloren |
| ClickHouse | Anfrageprotokolle | Der Protokollverlauf ist verloren; Nutzung, Limits und Budgets hängen nicht davon ab |
| Hauptschlüssel | Die Schlüssel, die gespeicherte Anbieter-Schlüssel verschlüsseln | Jeder Anbieter-Schlüssel muss neu eingegeben werden |

Valkey enthält nur Zähler, Caches und kurzlebige Daten und braucht kein Backup. Das Gateway baut fehlende Budgetzähler aus PostgreSQL neu auf, und Ratenfenster beginnen von vorn.

## PostgreSQL sichern

Sichern Sie die Datenbank, während Kaeso läuft:

```bash
docker compose exec -T postgres \
  pg_dump -U kaeso -Fc kaeso > kaeso-$(date +%F).dump
```

## PostgreSQL wiederherstellen

Stellen Sie einen Dump in einer leeren Datenbank wieder her, nie über der laufenden. `pg_restore --clean` ersetzt nur, was der Dump kennt. Über einer Datenbank, die ein neueres Release migriert hat, bleiben Tabellen beider Releases zurück, und kein späteres Update kann sie mehr migrieren.

Diese Befehle stellen den Dump in einer neuen Datenbank neben der alten wieder her und tauschen die beiden, sobald der ganze Dump darin ist. Sie funktionieren auf einer bestehenden Installation und auf einem neuen Server gleich:

```bash
docker compose stop gateway
docker compose exec -T postgres createdb -U postgres -O kaeso kaeso_restored &&
  docker compose exec -T postgres \
    pg_restore -U kaeso -d kaeso_restored --exit-on-error < kaeso-2026-10-15.dump &&
  docker compose exec -T postgres psql -U postgres -v ON_ERROR_STOP=1 \
    -c 'ALTER DATABASE kaeso RENAME TO kaeso_before' \
    -c 'ALTER DATABASE kaeso_restored RENAME TO kaeso' &&
  docker compose exec -T valkey valkey-cli flushall
```

Der letzte Befehl gibt `OK` aus. Starten Sie dann das Gateway des Releases, aus dem der Dump stammt, oder eines neueren, das die wiederhergestellte Datenbank migriert. Um zu einem älteren Release zurückzugehen, lassen Sie das Gateway angehalten und machen mit dem [Downgrade](upgrades.md#downgrade) weiter.

```bash
docker compose start gateway
```

- **Schlägt ein Befehl fehl,** laufen die folgenden nicht, und `kaeso` ist noch die Datenbank von vorher. Beheben Sie die Ursache, entfernen Sie die unfertige Kopie mit `docker compose exec postgres dropdb -U postgres --if-exists kaeso_restored` und führen Sie die Befehle noch einmal aus.
- **Die Datenbank von vorher** bleibt als `kaeso_before` erhalten; auf dem Datenträger muss daher Platz für beide sein. Sobald Sie sich angemeldet und ein Modell aufgerufen haben, entfernen Sie sie mit `docker compose exec postgres dropdb -U postgres kaeso_before`. Die nächste Wiederherstellung braucht ihren Namen.
- **Haben Sie früher mit `pg_restore --clean` über einer neueren Datenbank wiederhergestellt,** läuft das ältere Release, aber das nächste Update bricht mit einem Fehler wie `relation "org_groups" already exists` ab. Stellen Sie denselben Dump mit diesen Befehlen noch einmal wieder her; danach lässt sich die Installation wieder aktualisieren. Was seit der ersten Wiederherstellung hinzukam, geht verloren.

So stellen Sie auf einem neuen Server wieder her:

1. Legen Sie `compose.yaml`, `.env`, `master-keys` und, falls vorhanden, `compose.override.yaml` zurück in den Ordner der Installation, und übergeben Sie `master-keys` dem Benutzer des Gateways wie unter [Den Hauptschlüssel erzeugen](installation.md#den-hauptschlüssel-erzeugen).
2. Starten Sie nur die nötigen Datenspeicher mit `docker compose up -d --wait postgres valkey`.
3. Stellen Sie den Dump mit den Befehlen oben wieder her.
4. Starten Sie den Rest mit `docker compose up -d --wait`.

### Was eine Wiederherstellung ändert

- **PostgreSQL** ist auf dem Stand des Backups. Alles seitdem ist verloren: Nutzung, Audit-Logs sowie neue oder geänderte Personen, Projekte, Schlüssel und Einstellungen. Was Sie seitdem entfernt haben, ist wieder da; widerrufen Sie also diese Schlüssel und entfernen Sie diese Mitglieder erneut. Ein Anbieterkonto, bei dem Sie sich anmelden, statt Kaeso einen Schlüssel zu geben, müssen Sie womöglich neu verbinden.
- **Valkey** beginnt leer. Das Gateway baut die Budgetzähler aus der wiederhergestellten Nutzung neu auf, sodass Ausgaben seit dem Backup nicht mehr zählen. Ratenfenster beginnen von vorn, und laufende Unterhaltungen gehen ohne die Überlegungen weiter, die Kaeso für sie aufbewahrt hat. Ohne `flushall` könnten Schlüssel und Limits aus der Zeit nach dem Backup noch eine Weile gelten.
- **ClickHouse** gehört nicht zum Dump und behält seine Anfrageprotokolle, auch die seit dem Backup. Nur für ein älteres Release müssen Sie auch [ClickHouse zurücksetzen](#clickhouse-zurücksetzen).

### PostgreSQL, das Sie selbst betreiben

Halten Sie bei einem verwalteten PostgreSQL oder einem eigenen Server zuerst jedes Gateway an. Können Sie dort Datenbanken anlegen, legen Sie eine leere an, die dem Benutzer des Gateways gehört, stellen Sie den Dump darin wieder her und tragen Sie sie in `KAESO_POSTGRES_URL` ein:

```bash
pg_restore -d "$NEW_DATABASE_URL" --no-owner --exit-on-error < kaeso-2026-10-15.dump
```

Können Sie das nicht, leeren Sie die vorhandene. Der erste Befehl behält eine Kopie davon, die Sie auf demselben Weg wiederherstellen können, falls etwas schiefgeht:

```bash
pg_dump -Fc "$KAESO_POSTGRES_URL" > kaeso-before.dump &&
  psql "$KAESO_POSTGRES_URL" -v ON_ERROR_STOP=1 --single-transaction \
    -c 'SET client_min_messages TO warning' \
    -c 'DROP SCHEMA public CASCADE' -c 'CREATE SCHEMA public' &&
  pg_restore -d "$KAESO_POSTGRES_URL" --no-owner --exit-on-error < kaeso-2026-10-15.dump
```

Die Datenbank darf nichts außer Kaeso enthalten und muss dem Benutzer gehören. Leeren Sie dann Valkey, oder löschen Sie die Schlüssel unter [`KAESO_VALKEY_KEY_PREFIX`](configuration.md#datenbanken), wenn auch andere es verwenden, und starten Sie die Gateways.

## ClickHouse sichern

Eine Installation mit ausgeschalteten Anfrageprotokollen hat kein ClickHouse zu sichern, und eine mit Ihrem eigenen ClickHouse sichert es mit dem Rest davon ([festlegen, wie Anfrageprotokolle gespeichert werden](installation.md#festlegen-wie-anfrageprotokolle-gespeichert-werden)).

Für das mitgelieferte ClickHouse verwenden Sie den `BACKUP`-Befehl von ClickHouse mit einem für Backups eingerichteten Datenträger oder ein Werkzeug wie `clickhouse-backup`. Auf einer kleinen Installation können Sie ClickHouse auch anhalten und sein Volume kopieren:

```bash
docker compose stop clickhouse
```

Kopieren Sie das Volume `clickhouse` mit Ihrer üblichen Volume-Sicherung und führen Sie dann `docker compose start clickhouse` aus. Solange ClickHouse nicht läuft, funktionieren Anfragen weiter, und ihre Protokollzeilen warten im Speicher des Gateways, bis zu `KAESO_LOGS_BUFFER_SIZE`.

## ClickHouse zurücksetzen

Ein älteres Release schreibt keine Anfrageprotokolle in eine ClickHouse-Datenbank, die ein neueres migriert hat. Tun Sie bei angehaltenem Gateway eines davon:

- **Mit einer Kopie von vor dem Upgrade:** Halten Sie ClickHouse an, legen Sie die Kopie als gesamten Inhalt des Volumes `clickhouse` zurück und starten Sie ClickHouse wieder. Protokolle seit der Kopie sind verloren.
- **Ohne Kopie:** Legen Sie die neuere Datenbank beiseite und beginnen Sie mit einer leeren, in der das Gateway seine Tabellen anlegt. Die Konsole zeigt dann keine Anfrageprotokolle von vorher; Nutzung, Limits und Budgets hängen nicht davon ab.

```bash
docker compose exec -T clickhouse clickhouse-client \
  -q 'RENAME DATABASE kaeso TO kaeso_before; CREATE DATABASE kaeso'
```

Die Protokolle von vorher bleiben in `kaeso_before` und belegen Speicherplatz, bis Sie `docker compose exec clickhouse clickhouse-client -q 'DROP DATABASE kaeso_before'` ausführen; das nächste Mal brauchen Sie den Namen wieder. Bei einem eigenen ClickHouse legen Sie stattdessen eine leere Datenbank an und nennen sie in `KAESO_CLICKHOUSE_DATABASE`.

## Hauptschlüssel sicher aufbewahren

Die Hauptschlüssel sind die Datei `master-keys` neben der `compose.yaml`. Ein gespeicherter Anbieter-Schlüssel vermerkt nur die ID des Hauptschlüssels, der ihn verschlüsselt; ohne seine Hauptschlüssel kann ein Datenbank-Backup also keine Anbieter-Schlüssel entschlüsseln. Bewahren Sie eine Kopie in einem Passwortmanager oder Secret-Store auf, nicht neben den Datenbank-Dumps.

## Hauptschlüssel rotieren

`master-keys` enthält einen oder mehrere Schlüssel, durch Kommas getrennt, den aktiven zuerst: `k7c21e9d04a:…,k3f9a01bc2d:…`. Kaeso verschlüsselt neue Secrets mit dem ersten Schlüssel und entschlüsselt ältere mit ihrem eigenen.

1. Erzeugen Sie einen neuen Schlüssel und schreiben Sie ihn vor den alten. Weil der Befehl in die bestehende Datei schreibt, behält sie ihren Eigentümer und ihre Rechte. Er schreibt nur, wenn beide Schlüssel gelesen wurden, und danach vergisst die Shell beide:

```bash
new=$(docker compose exec -T gateway kaeso-instance master-key generate) &&
  old=$(sudo cat master-keys) &&
  printf '%s,%s\n' "$new" "$old" | sudo tee master-keys > /dev/null
unset new old
```

2. Erstellen Sie das Gateway neu, damit es die neue Datei liest:

```bash
docker compose up -d --wait --force-recreate gateway
```

3. Verschlüsseln Sie jedes gespeicherte Secret mit dem neuen Schlüssel neu:

```bash
docker compose exec gateway kaeso-instance master-key rewrap
```

Der Befehl meldet, wie viele Secrets jede Schlüssel-ID noch verschlüsselt und welche alten IDs nichts mehr verwendet.

4. Entfernen Sie den unbenutzten alten Schlüssel aus `master-keys` und erstellen Sie das Gateway mit dem Befehl aus Schritt 2 neu. Bei mehreren Gateway-Instanzen warten Sie damit, bis jede Instanz mit der neuen Liste läuft. Die Abmeldelinks in E-Mails, die vor dem Wechsel versandt wurden, sind mit dem alten Schlüssel signiert und funktionieren nicht mehr, sobald er entfernt ist; Sie können ihn dafür noch eine Weile behalten.

> [!WARNING]
> Das Gateway startet nicht, solange gespeicherte Secrets eine Schlüssel-ID verwenden, die nicht konfiguriert ist. Entfernen Sie einen Schlüssel nie, bevor `rewrap` ihn als unbenutzt meldet.

## Nächste Schritte

- [Upgrades](upgrades.md): Aktualisieren Sie auf ein neues Release, mit einem Backup, zu dem Sie zurückkehren können.
- [Zustand und Metriken](monitoring.md): Behalten Sie die Installation im Blick.
