# OPDS catalog

**OPDS 1.2** Atom feeds under `/api/opds`, read-only, for another app. Guide: [reading in another app](/en/guide/other-apps).

## Authentication

An [API token](/en/api/account#api-tokens), and nothing else: neither cookie nor session token.

| Header | Value |
|---|---|
| `Authorization: Basic …` | any name, token as the password |
| `Authorization: Bearer shiori_t_…` | the token |

Without a valid token: 401 `unauthenticated`, with `WWW-Authenticate: Basic`. `Basic` is only accepted under `/api/opds`.

```bash
curl -u "koreader:shiori_t_…" https://shiori.example/api/opds
```

## Feeds

Titles in the account's language, the account's libraries only. Paginated feeds have 50 entries per page and a `rel="next"` link while some remain.

| Route | Content |
|---|---|
| `GET /api/opds` | root |
| `GET /api/opds/series` | series; `library`, `collection` (identifiers), `to_read=true`, `q` (search), `page` |
| `GET /api/opds/series/{id}` | volumes of a series, in its order; `page` |
| `GET /api/opds/continue` | "Continue reading", 50 entries at most |
| `GET /api/opds/new` | new volumes of followed series; `page` |
| `GET /api/opds/search.xml` | OpenSearch description |

**Errors**: 400 `invalid_query` or `invalid_id`, 404 `not_found` (also for what the account cannot see).

## Files and images

### `GET /api/opds/volumes/{id}/file`

The original file, streamed, resumable (`Range`). Types: `application/vnd.comicbook+zip`, `application/vnd.comicbook-rar` or `application/pdf`.

**Errors**: 404 `not_found`, 409 `volume_changed` (file modified since the scan), 410 `volume_unavailable` (file gone).

### `GET /api/opds/pages/{id}/image`, `GET /api/opds/covers/{id}`

The same responses as [`/api/pages/{id}/image` and `/api/covers/{id}`](/en/api/volumes), for the catalog's covers.
