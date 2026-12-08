---
title: Post-Quanten-Kryptografie
description: Was eine Installation vor einem Quantencomputer schützt, was von anderen abhängt und wie Sie es prüfen.
order: 18
---

Ein Quantencomputer, der groß genug ist, RSA und Kryptografie auf elliptischen Kurven zu brechen, würde zweierlei im heutigen Internet brechen. Verkehr, der jetzt mitgeschnitten wird, ließe sich dann entschlüsseln, weil sein Schlüsselaustausch X25519 oder eine andere Kurve nutzte: „Harvest now, decrypt later“. Und Signaturen mit RSA, ECDSA oder Ed25519 ließen sich fälschen, sodass ein gefälschtes Update oder ein gefälschter Modellkatalog echt wirken würde.

Kaeso nutzt die Post-Quanten-Algorithmen aus FIPS 203 und FIPS 204 überall dort, wo es die kryptografische Wahl selbst trifft, und immer neben dem klassischen Algorithmus, sodass eine Schwäche, die in einem der beiden allein gefunden wird, nichts bricht. Keine Installation ist allein immun: Zertifikate, Identitätsanbieter, Modellanbieter und GitHub signieren heute mit klassischen Schlüsseln. Diese Seite nennt, was Kaeso schützt, was von anderen abhängt und wie Sie beides prüfen.

## Was Kaeso schützt

| Was | Geschützt mit |
| --- | --- |
| Verbindungen, die das Gateway und der Updater öffnen: Anbieter, KPMR, Update-Prüfungen, Webhooks, MCP-Server, Identitätsanbieter, PostgreSQL, ClickHouse, Valkey und Mail | Schlüsselaustausch `X25519MLKEM768` (ML-KEM-768 mit X25519) zuerst, dann `SecP256r1MLKEM768`; `x25519`, `secp256r1` und `secp384r1` für eine Gegenseite ohne ML-KEM. TLS 1.3 bevorzugt AES-256-GCM |
| Caddy aus dem Compose-Paket, für eine Domain, die er mit TLS ausliefert | `x25519mlkem768` zuerst, dann `x25519`, `secp256r1` und `secp384r1` ([Schlüsselaustausch](domains-and-tls.md#schlüsselaustausch)) |
| Der Load Balancer der AWS-Vorlage | `ELBSecurityPolicy-TLS13-1-2-PQ-2025-09`: `X25519MLKEM768`, `SecP256r1MLKEM768` und `SecP384r1MLKEM1024` |
| Der Load Balancer der Google-Cloud-Vorlage | `X25519MLKEM768`, das Load Balancer von Google Cloud standardmäßig aushandeln |
| Der KPMR-Katalog | Ed25519, und ML-DSA-87, sobald KPMR damit signiert und das Gateway seinem Schlüssel vertraut ([Signaturen und vertrauenswürdige Schlüssel](../kpmr/sync.md#signaturen-und-vertrauenswürdige-schlüssel)) |
| Release-Manifeste | Die Build-Attestierungen von GitHub, und Ed25519 mit ML-DSA-87 in `release.json.sig`, sobald die Release-Schlüssel von Kaeso in den Updater eingebaut sind ([was der Updater prüft](../development/architecture/updates.md#was-der-updater-prüft)) |
| Anbieter-Schlüssel und andere Geheimnisse in PostgreSQL | AES-256-GCM mit 256-Bit-Datenschlüsseln, verpackt mit 256-Bit-Hauptschlüsseln |
| Sitzungen, API-Schlüssel, Anmeldelinks und der Antwort-Cache | Zufällige 256-Bit-Tokens, gespeichert als SHA-256-Hashes, HMAC-SHA-256 unter 256-Bit-Schlüsseln |
| Passwörter | Argon2 |

Ein Quantencomputer ermöglicht keinen praktischen Angriff auf AES-256, HMAC-SHA-256 oder SHA-256 von zufälligen 256-Bit-Tokens, daher brauchen die Daten, die Kaeso speichert, kein neues Format: Gespeichertes nutzt keine Public-Key-Kryptografie. `kaeso_tls_key_exchanges_total` zählt den Schlüsselaustausch jeder Verbindung, die das Gateway über seine eigenen TLS-Einstellungen öffnet ([Metriken](monitoring.md#metriken)); Verbindungen zu PostgreSQL und ClickHouse bieten dieselben Gruppen an, werden aber nicht gezählt.

## Was von anderen abhängt

Ein hybrider Schlüsselaustausch braucht beide Seiten. Hat eine Gegenseite kein ML-KEM, fällt die Verbindung auf eine klassische Gruppe zurück, und die folgenden Teile bleiben klassisch, bis die Partei, die sie betreibt, sie ändert:

- **Zertifikate.** Jede öffentliche Zertifizierungsstelle, Let's Encrypt eingeschlossen, stellt RSA- und ECDSA-Zertifikate aus. Sie belegen den Namen eines Servers im Moment der Verbindung und zählen daher erst, wenn ein Quantencomputer existiert; dann ließen sie sich in Echtzeit fälschen. Kaeso bietet keine ML-DSA-Zertifikate an, bis Zertifizierungsstellen und Browser sie annehmen.
- **Modellanbieter und Dienste.** Die meisten großen Anbieter handeln bereits `X25519MLKEM768` aus; prüfen Sie Ihre mit dem Befehl unten. Ein selbst betriebener Modellserver oder ein eigener Anbieter hinter einem älteren TLS-Stack fällt auf `x25519` zurück.
- **Ihr Load Balancer oder Ingress.** Hinter Helm, einem Ingress-Controller, Traefik, nginx oder dem Edge einer Plattform hält dieser Proxy die Verbindung zu Apps und Browsern. nginx braucht OpenSSL 3.5 oder neuer und `ssl_ecdh_curve X25519MLKEM768:X25519:prime256v1:secp384r1;`. Traefik und Caddy, gebaut mit Go 1.24 oder neuer, bieten `X25519MLKEM768` an, solange ihre Kurvenliste es nicht auslässt. Die Edges von Fly.io, Render, Railway und DigitalOcean wählt die jeweilige Plattform.
- **PostgreSQL-, ClickHouse- und Valkey-Server.** Das Gateway bietet jedem ML-KEM an, aber eine verwaltete Datenbank antwortet mit ihren eigenen TLS-Einstellungen, und PostgreSQL 18 nimmt nur `X25519:prime256v1` an, solange `ssl_groups` nicht `X25519MLKEM768` nennt. Im Compose-Paket sprechen sie mit dem Gateway über interne Netze ohne TLS.
- **Identitätsanbieter.** ID-Tokens aus OpenID Connect und SAML-Antworten signiert der Identitätsanbieter mit RSA oder ECDSA, und Kaeso prüft, was er signiert. Die Schlüssel von Google-Dienstkonten, mit denen Kaeso Token-Anfragen signiert, sind RSA-Schlüssel, die Google ausstellt.
- **GitHub.** `github.com`, seine API und `ghcr.io`, von denen der Updater Releases, Attestierungen und Images holt, handeln heute einen klassischen Schlüsselaustausch aus, und die Build-Attestierungen sind mit ECDSA-P-256-Zertifikaten signiert. `release.json.sig` ist der Teil eines Releases, der mit ML-DSA-87 in jedem Fall prüfbar bleibt.
- **Apps und Browser.** Die TLS-Bibliothek einer App entscheidet, was sie anbietet: Chrome, Edge, Firefox und Safari bieten `X25519MLKEM768` an, ebenso Go 1.24, OpenSSL 3.5, rustls und Node.js 24. Ältere verbinden sich mit einer klassischen Gruppe.

## Eine Installation prüfen

`kaeso-instance tls check` verbindet sich mit den eigenen TLS-Einstellungen des Gateways mit Adressen und gibt aus, worauf sich jede geeinigt hat. Ohne Adressen prüft es jede TLS-Adresse, die die Einstellungen nennen. Führen Sie es im Gateway-Container aus, mit Ihrer Domain und einem beliebigen Anbieter:

```bash
docker compose exec gateway kaeso-instance tls check https://kaeso.example.com https://api.openai.com
```

```text
ADDRESS	TLS	KEY EXCHANGE	POST-QUANTUM	CERTIFICATE
kaeso.example.com:443	TLS 1.3	X25519MLKEM768	yes	ECDSA P-256
api.openai.com:443	TLS 1.3	X25519MLKEM768	yes	ECDSA P-256
2 of 2 addresses settled on a post-quantum key exchange.
```

Mit `--require-post-quantum` endet es mit 1, wenn sich nicht jede Adresse auf einen Post-Quanten-Schlüsselaustausch geeinigt hat, etwa für eine regelmäßige Prüfung. Mit OpenSSL 3.5 oder neuer gibt `openssl s_client -connect kaeso.example.com:443 -groups X25519MLKEM768` `Negotiated TLS1.3 group: X25519MLKEM768` aus, und `-starttls postgres` oder `-starttls smtp` prüft eine Datenbank oder einen Mailserver genauso.

Um ML-DSA-87 auf dem KPMR-Katalog schon jetzt zu verlangen, fügen Sie den ML-DSA-87-Schlüssel von KPMR unter seiner Schlüssel-ID, `kpmr-2026-10:ml-dsa-87:<base64 key>`, zu `KAESO_KPMR_PUBLIC_KEYS` hinzu ([Konfiguration](configuration.md#kpmr)); der Schlüssel steht mit seinem Algorithmus in `https://kpmr.kaeso.app/v1/keys.json`. Ein Katalog ohne gültige ML-DSA-87-Signatur wird dann abgelehnt, und das Gateway behält die Daten, die es hat.
