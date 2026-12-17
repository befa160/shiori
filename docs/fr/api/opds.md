# Catalogue OPDS

Flux Atom **OPDS 1.2** sous `/api/opds`, en lecture seule, pour une autre application. Guide : [lire dans une autre application](/fr/guide/other-apps).

## Authentification

Un [jeton d'API](/fr/api/account#jetons-d-api), et rien d'autre : ni cookie ni jeton de session.

| En-tête | Valeur |
|---|---|
| `Authorization: Basic …` | nom libre, jeton comme mot de passe |
| `Authorization: Bearer shiori_t_…` | le jeton |

Sans jeton valide : 401 `unauthenticated`, avec `WWW-Authenticate: Basic`. `Basic` n'est accepté que sous `/api/opds`.

```bash
curl -u "koreader:shiori_t_…" https://shiori.example/api/opds
```

## Flux

Titres dans la langue du compte, bibliothèques du compte seulement. Les flux paginés ont 50 entrées par page et un lien `rel="next"` tant qu'il en reste.

| Route | Contenu |
|---|---|
| `GET /api/opds` | racine |
| `GET /api/opds/series` | séries ; `library`, `collection` (identifiants), `to_read=true`, `q` (recherche), `page` |
| `GET /api/opds/series/{id}` | tomes d'une série, dans son ordre ; `page` |
| `GET /api/opds/continue` | « Continuer la lecture », 50 entrées au plus |
| `GET /api/opds/new` | nouveautés des séries suivies ; `page` |
| `GET /api/opds/search.xml` | description OpenSearch |

**Erreurs** : 400 `invalid_query` ou `invalid_id`, 404 `not_found` (aussi pour ce que le compte ne voit pas).

## Fichiers et images

### `GET /api/opds/volumes/{id}/file`

Le fichier d'origine, en flux, avec reprise (`Range`). Types : `application/vnd.comicbook+zip`, `application/vnd.comicbook-rar` ou `application/pdf`.

**Erreurs** : 404 `not_found`, 409 `volume_changed` (fichier modifié depuis le scan), 410 `volume_unavailable` (fichier disparu).

### `GET /api/opds/pages/{id}/image`, `GET /api/opds/covers/{id}`

Les mêmes réponses que [`/api/pages/{id}/image` et `/api/covers/{id}`](/fr/api/volumes), pour les couvertures du catalogue.
