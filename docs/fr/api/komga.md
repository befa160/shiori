# Compatibilité Komga (Mihon)

Sous `/api/komga`, la partie de l'API REST de [Komga](https://komga.org/) que l'extension Komga de Mihon et son suivi utilisent. Guide : [lire dans Mihon](/fr/guide/other-apps#lire-dans-mihon).

::: warning Au mieux
Ces routes suivent une extension tierce : elles sont hors de la [promesse de stabilité](/fr/api/) et peuvent changer avec elle. Pour un autre logiciel, préférez le reste de l'API.
:::

## Authentification

`X-API-Key` : un [jeton d'API](/fr/api/account#jetons-d-api). Ni cookie ni `Authorization` ici, et cet en-tête n'ouvre rien d'autre. Sans jeton valide : 401 `unauthenticated`.

## Routes

Préfixe `/api/komga`. Un tome est un « book », son identifiant est le hash du fichier.

| Route | Contenu |
|---|---|
| `GET /api/v1/libraries` | bibliothèques du compte |
| `GET /api/v1/collections` | collections, en une page |
| `GET /api/v1/genres` | genres et tags ensemble |
| `GET /api/v1/authors` | auteurs, tous avec le rôle `author` |
| `GET /api/v1/tags`, `GET /api/v1/publishers`, `GET /api/v1/readlists` | toujours vides |
| `POST /api/v1/series/list` | séries, 50 par page ; `page` (à partir de 0), `sort` |
| `GET /api/v1/series/{id}` | fiche d'une série |
| `GET /api/v1/series/{id}/thumbnail` | couverture, 480 px de large au plus |
| `GET /api/v1/series/{id}/books` | tomes lisibles, en une page |
| `GET /api/v1/books/{id}/pages` | pages d'un tome |
| `GET /api/v1/books/{id}/pages/{n}` | image d'origine de la page `n` (à partir de 1) ; un BMP est servi en JPEG |
| `GET /api/v2/series/{id}/read-progress/tachiyomi` | nombre de tomes lus, dernier numéro lu sans trou |
| `PUT /api/v2/series/{id}/read-progress/tachiyomi` | `{ "lastBookNumberSortRead": 5 }` : marque lus les tomes jusqu'à ce numéro |

**Recherche** (`series/list`) : `fullTextSearch` cherche dans les titres et les auteurs. `condition` accepte `allOf`, `anyOf`, `libraryId`, `collectionId`, `readStatus`, `seriesStatus`, `genre` et `author`, avec l'opérateur `is` ; une autre condition est ignorée. `sort` : `createdDate`, `lastModifiedDate` (dernier tome ajouté) ou `random`, suivi de `,asc` ou `,desc` ; par titre sinon.

**Numéro de suivi** (`numberSort`) : celui du tome si tous les tomes ont un numéro, distincts, croissants et au-dessus de 0 ; sinon la position dans la série.

**Images** : l'adresse porte un numéro et non l'identité de la page, donc `Cache-Control: private, no-cache` avec un `ETag`. Erreurs comme pour [les images de pages](/fr/api/volumes).
