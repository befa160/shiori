# KOReader sync

The protocol of KOReader's "Progress sync" plugin, under `/api/koreader`. Guide: [reading in another app](/en/guide/other-apps#resuming-at-the-same-page-with-koreader).

## Authentication

| Header | Value |
|---|---|
| `x-auth-user` | an [API token](/en/api/account#api-tokens) |
| `x-auth-key` | ignored (KOReader puts the MD5 of the password there) |

Without a valid token: 401 `unauthenticated`. Neither the cookie nor `Authorization` works here, and `x-auth-user` opens nothing else. Account creation (`POST /users/create`) does not exist.

## Documents and pages

- `document` is the fingerprint KOReader computes: the MD5 of the 1 KiB samples taken at 0, 1 KiB, 4 KiB, 16 KiB… 1 GiB. Shiori remembers it when a volume is downloaded through [`/api/opds/volumes/{id}/file`](/en/api/opds).
- `progress` is KOReader's page number, starting at 1. It follows MuPDF's order and skips AVIF pages; Shiori translates it into a page identifier.

## Routes

### `GET /api/koreader/users/auth`

200 `{ "authorized": "OK" }` if the token is valid.

### `PUT /api/koreader/syncs/progress`

```json
{ "document": "0b229176d4e8db7f6d2b5a4952368d7a", "progress": "42", "percentage": 0.23, "device": "Tab A9", "device_id": "…" }
```

Saves the page in the account's progress. `percentage` is ignored; past the last page, the last one is used. Response: 200 `{ "document": "…" }`, **also for an unknown document**, where nothing is saved: KOReader stops at the first refused position and would never send the following ones.

**Errors**: 400 `invalid_body`.

### `GET /api/koreader/syncs/progress/{document}`

```json
{ "document": "…", "progress": 42, "percentage": 0.23, "device": "Shiori", "device_id": "shiori", "timestamp": 1797449969 }
```

`device` is the KOReader device that sent this position, or `Shiori`. Empty object if the document is unknown, never opened, or if the page does not exist in KOReader.
