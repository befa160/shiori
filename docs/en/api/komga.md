# Komga compatibility (Mihon)

Under `/api/komga`, the part of [Komga](https://komga.org/)'s REST API that Mihon's Komga extension and its tracker use. Guide: [reading in Mihon](/en/guide/other-apps#reading-in-mihon).

::: warning Best effort
These routes follow a third-party extension: they are outside the [stability promise](/en/api/) and may change with it. For other software, prefer the rest of the API.
:::

## Authentication

`X-API-Key`: an [API token](/en/api/account#api-tokens). Neither the cookie nor `Authorization` works here, and this header opens nothing else. Without a valid token: 401 `unauthenticated`.

## Routes

Prefix `/api/komga`. A volume is a "book", its identifier is the hash of the file.

| Route | Content |
|---|---|
| `GET /api/v1/libraries` | the account's libraries |
| `GET /api/v1/collections` | collections, in one page |
| `GET /api/v1/genres` | genres and tags together |
| `GET /api/v1/authors` | authors, all with the role `author` |
| `GET /api/v1/tags`, `GET /api/v1/publishers`, `GET /api/v1/readlists` | always empty |
| `POST /api/v1/series/list` | series, 50 per page; `page` (from 0), `sort` |
| `GET /api/v1/series/{id}` | details of a series |
| `GET /api/v1/series/{id}/thumbnail` | cover, at most 480 px wide |
| `GET /api/v1/series/{id}/books` | readable volumes, in one page |
| `GET /api/v1/books/{id}/pages` | pages of a volume |
| `GET /api/v1/books/{id}/pages/{n}` | original image of page `n` (from 1); a BMP is served as JPEG |
| `GET /api/v2/series/{id}/read-progress/tachiyomi` | number of volumes read, last number read without a gap |
| `PUT /api/v2/series/{id}/read-progress/tachiyomi` | `{ "lastBookNumberSortRead": 5 }`: marks volumes up to this number as read |

**Search** (`series/list`): `fullTextSearch` looks in titles and authors. `condition` accepts `allOf`, `anyOf`, `libraryId`, `collectionId`, `readStatus`, `seriesStatus`, `genre` and `author`, with the `is` operator; any other condition is ignored. `sort`: `createdDate`, `lastModifiedDate` (latest volume added) or `random`, followed by `,asc` or `,desc`; by title otherwise.

**Tracking number** (`numberSort`): the volume's own number if every volume has one and they are distinct, increasing and above 0; otherwise its position in the series.

**Images**: the address carries a number, not the identity of the page, hence `Cache-Control: private, no-cache` with an `ETag`. Errors as for [page images](/en/api/volumes).
