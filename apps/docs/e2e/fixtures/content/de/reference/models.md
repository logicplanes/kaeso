---
title: Modelle
description: Die Modellnamen, die ein Schlüssel aufrufen darf, und ihre Aliasse.
---

Der Katalog eines Projekts listet die Modelle, die seine Schlüssel aufrufen dürfen.

## Namen

Ein Modell wird mit seinem nativen Namen (`claude-haiku-4-5`), mit `provider/model` (`anthropic/claude-haiku-4-5`) oder mit einem Alias aufgerufen.

```bash tab="curl"
curl https://kaeso.example.com/v1/models/fast -H "x-api-key: $KAESO_KEY"
```

```python tab="Python"
print(client.models.retrieve("fast"))
```

## Aliasse

Ein Alias ist ein eigener Name des Projekts, etwa `fast`, der auf ein Modell seines Katalogs zeigt.

## Kontextfenster

Ein Fenster wird als `200K`, `1M` oder `2M` Tokens geschrieben, und `fast`, `claude-haiku-4-5` sowie `anthropic/claude-haiku-4-5` teilen sich das kleinste.

| Name               | Fenster     |
| ------------------ | ----------- |
| `claude-haiku-4-5` | 200K Tokens |
| `fast`             | 200K Tokens |

## Einstellungen

Diese Einstellungen liest das Gateway beim Start:

#### `KAESO_DEFAULT_MODEL`

`models.default` · Text · Standard `claude-haiku-4-5`

Das Modell, das eine Anfrage ohne Feld `model` aufruft.

#### `KAESO_MODEL_REFRESH`

`models.refresh` · Dauer · Standard `1h`

Wie oft das Gateway den Katalog neu lädt.
