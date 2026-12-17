# Synchronisation KOReader

Le protocole du greffon « Progress sync » de KOReader, sous `/api/koreader`. Guide : [lire dans une autre application](/fr/guide/other-apps#reprendre-a-la-meme-page-avec-koreader).

## Authentification

| En-tête | Valeur |
|---|---|
| `x-auth-user` | un [jeton d'API](/fr/api/account#jetons-d-api) |
| `x-auth-key` | ignoré (KOReader y met le MD5 du mot de passe) |

Sans jeton valide : 401 `unauthenticated`. Ni cookie ni `Authorization` ici, et `x-auth-user` n'ouvre rien d'autre. La création de compte (`POST /users/create`) n'existe pas.

## Documents et pages

- `document` est l'empreinte que KOReader calcule : le MD5 des extraits de 1 Kio pris à 0, 1 Kio, 4 Kio, 16 Kio… 1 Gio. Shiori la retient quand un tome est téléchargé par [`/api/opds/volumes/{id}/file`](/fr/api/opds).
- `progress` est le numéro de page de KOReader, à partir de 1. Il suit l'ordre de MuPDF et saute les pages AVIF ; Shiori le traduit en identifiant de page.

## Routes

### `GET /api/koreader/users/auth`

200 `{ "authorized": "OK" }` si le jeton est valide.

### `PUT /api/koreader/syncs/progress`

```json
{ "document": "0b229176d4e8db7f6d2b5a4952368d7a", "progress": "42", "percentage": 0.23, "device": "Tab A9", "device_id": "…" }
```

Enregistre la page dans la progression du compte. `percentage` est ignoré ; au-delà de la dernière page, c'est la dernière. Réponse : 200 `{ "document": "…" }`, **aussi pour un document inconnu**, où rien n'est enregistré : KOReader s'arrête à la première position refusée et n'enverrait plus les suivantes.

**Erreurs** : 400 `invalid_body`.

### `GET /api/koreader/syncs/progress/{document}`

```json
{ "document": "…", "progress": 42, "percentage": 0.23, "device": "Shiori", "device_id": "shiori", "timestamp": 1797449969 }
```

`device` est l'appareil KOReader qui a envoyé cette position, ou `Shiori`. Objet vide si le document est inconnu, jamais ouvert, ou si la page n'existe pas dans KOReader.
