# Security

## Authentication

- **Sessions**: random 256-bit token, only its BLAKE3 hash is kept; `shiori_session` cookie `HttpOnly`, `SameSite=Lax`, `Secure` when the proxy announces `X-Forwarded-Proto: https`; 90 days sliding. A native app can ask for the token in the response (`client: "app"`) and send it as `Authorization: Bearer`.
- **Passwords**: Argon2id, 8 characters at least, capped length (a multi-MB password does not make Argon2 work for nothing).
- **Failed attempts** counted per name from one address (5 free) and per address (20 free), then a pause that doubles up to 15 minutes (429 `rate_limited`, `Retry-After`) without computing the hash; a counter with no failure for an hour starts again from zero; and per name from any address (50 free, a pause of one minute at most): someone failing on purpose with your name does not lock you out. The address is the connection's, or, when the connection comes from a reverse proxy, the last address of `X-Forwarded-For` that is not itself a proxy (the list is walked back: Cloudflare Tunnel then Nginx Proxy Manager, for instance). Proxy: those of `--trusted-proxy` if any (then give each of them), otherwise any local address (loopback or private network).
- **Setup**: while no account exists, the first administrator is created with a token drawn at random at each start and printed in the console (even with `--quiet`).
- **Two-factor authentication**: TOTP (`totp-rs`) SHA-1, 6 digits, 30 s, one step of tolerance, a code works only once; 5-minute challenge between the password and the code; 10 recovery codes (BLAKE3 hash, single use).
- **API tokens**: `shiori_t_` + 256 bits, only the hash is kept, optional expiry, password required to create one (it outlives a password change); they only open reading and progress (403 `token_forbidden` elsewhere). The OPDS catalog (`/api/opds`) accepts nothing else, also as `Basic`: the cookie is ignored there, and the browser's own sign-in window (`WWW-Authenticate`) appears nowhere else. Under `/api/koreader`, the token is the user name (`x-auth-user`), the only field KOReader sends as is: it therefore shows in its menu. Under `/api/komga`, it is the API key (`X-API-Key`) of Mihon's extension.
- **Temporary password**: until it is changed, only `/api/me` and `/api/me/password` answer.

```mermaid
sequenceDiagram
  participant N as Browser
  participant S as Shiori
  N->>S: POST /api/auth/login (name, password)
  S->>S: pause running for this name or address? (429)
  S->>S: Argon2id
  alt two-factor authentication on
    S-->>N: 200 { totp_required, challenge } (5 min)
    N->>S: POST /api/auth/totp (challenge, code)
  end
  S-->>N: 200 + shiori_session cookie (HttpOnly, SameSite=Lax, Secure behind HTTPS)
```

## Authorization

A reader only sees the libraries open to them (404 for the rest, without saying they exist); administration routes answer 403 `forbidden`. The last active administrator can be neither demoted, nor disabled, nor deleted.

## Protections

- **DNS rebinding**: when listening locally, only a local `Host` is accepted; `--allowed-host` / `SHIORI_ALLOWED_HOSTS` adds names and enables this check when listening on the network (the Docker image does it for `localhost`). Otherwise: 403 `invalid_host`.
- **CSRF**: writes refused unless `Sec-Fetch-Site` is `same-origin` or `none` (403 `cross_site`), on top of the `SameSite=Lax` cookie: another subdomain or port (`same-site`) receives that cookie, so it is refused too.
- **Paths**: a scan only targets a path under a library root, without `..` or symbolic link (`path_outside_library`).
- **Hostile archives**: declared sizes checked, caps on entries, pixels and memory, decoder panics isolated per file.
- **SSRF**: source covers downloaded only from their known hosts, without following redirects.
- **Slowness**: 10 s to receive a request's headers.
- **Privacy**: web sources only receive a series' title, with a generic client name.

## Reporting a vulnerability

Open a [private security advisory](https://github.com/befa160/shiori/security/advisories/new) on GitHub rather than a public issue.
