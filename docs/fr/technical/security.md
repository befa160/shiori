# Sécurité

## Authentification

- **Sessions** : jeton aléatoire de 256 bits, seul son hash BLAKE3 est gardé ; cookie `shiori_session` `HttpOnly`, `SameSite=Lax`, `Secure` quand le proxy annonce `X-Forwarded-Proto: https` ; 90 jours glissants. Une application native peut demander le jeton dans la réponse (`client: "app"`) et l'envoyer en `Authorization: Bearer`.
- **Mots de passe** : Argon2id, 8 caractères au moins, longueur plafonnée (un mot de passe de plusieurs Mo ne fait pas travailler Argon2 pour rien).
- **Essais ratés** comptés par nom depuis une adresse (5 libres) et par adresse (20 libres), puis pause qui double jusqu'à 15 minutes (429 `rate_limited`, `Retry-After`) sans calculer le hash ; un compteur sans échec depuis une heure repart de zéro ; et par nom toutes adresses confondues (50 libres, pause d'une minute au plus) : celui qui se trompe exprès sur votre nom ne vous bloque pas. L'adresse est celle de la connexion, ou, quand la connexion vient d'un reverse proxy, la dernière adresse de `X-Forwarded-For` qui n'est pas elle-même un proxy (la liste se remonte : Cloudflare Tunnel puis Nginx Proxy Manager, par exemple). Proxy : ceux de `--trusted-proxy` s'il y en a (donnez alors chacun d'eux), sinon toute adresse locale (loopback ou réseau privé).
- **Installation** : tant qu'aucun compte n'existe, le premier administrateur se crée avec un jeton tiré au hasard à chaque démarrage et affiché dans la console (même avec `--quiet`).
- **Double authentification** : TOTP (`totp-rs`) SHA-1, 6 chiffres, 30 s, un pas de tolérance, un code ne sert qu'une fois ; défi de 5 minutes entre le mot de passe et le code ; 10 codes de secours (hash BLAKE3, usage unique).
- **Jetons d'API** : `shiori_t_` + 256 bits, seul le hash est gardé, expiration facultative, mot de passe exigé pour en créer un (il survit au changement de mot de passe) ; ils n'ouvrent que la lecture et la progression (403 `token_forbidden` ailleurs). Le catalogue OPDS (`/api/opds`) n'accepte qu'eux, aussi en `Basic` : le cookie y est ignoré, et la fenêtre de connexion du navigateur (`WWW-Authenticate`) n'apparaît nulle part ailleurs. Sous `/api/koreader`, le jeton est le nom d'utilisateur (`x-auth-user`), seul champ que KOReader envoie tel quel : il s'affiche donc dans son menu. Sous `/api/komga`, c'est la clé d'API (`X-API-Key`) de l'extension de Mihon.
- **Mot de passe provisoire** : tant qu'il n'est pas changé, seules `/api/me` et `/api/me/password` répondent.


```mermaid
sequenceDiagram
  participant N as Navigateur
  participant S as Shiori
  N->>S: POST /api/auth/login (nom, mot de passe)
  S->>S: pause en cours pour ce nom ou cette adresse ? (429)
  S->>S: Argon2id
  alt double authentification active
    S-->>N: 200 { totp_required, challenge } (5 min)
    N->>S: POST /api/auth/totp (challenge, code)
  end
  S-->>N: 200 + cookie shiori_session (HttpOnly, SameSite=Lax, Secure derrière HTTPS)
```

## Autorisations

Un lecteur ne voit que les bibliothèques qui lui sont ouvertes (404 pour le reste, sans dire qu'elles existent) ; les routes d'administration lui répondent 403 `forbidden`. Le dernier administrateur actif ne peut être ni rétrogradé, ni désactivé, ni supprimé.

## Parades

- **DNS rebinding** : en écoute locale, seul un `Host` local est accepté ; `--allowed-host` / `SHIORI_ALLOWED_HOSTS` ajoute des noms et active ce contrôle en écoute réseau (l'image Docker le fait pour `localhost`). Sinon : 403 `invalid_host`.
- **CSRF** : écritures refusées si `Sec-Fetch-Site` n'est ni `same-origin` ni `none` (403 `cross_site`), en plus du cookie `SameSite=Lax` : un autre sous-domaine ou un autre port (`same-site`) reçoit ce cookie, il est donc refusé aussi.
- **Chemins** : un scan ne vise qu'un chemin sous la racine d'une bibliothèque, sans `..` ni lien symbolique (`path_outside_library`).
- **Archives hostiles** : tailles déclarées vérifiées, plafonds d'entrées, de pixels et de mémoire, paniques des décodeurs isolées par fichier.
- **SSRF** : couvertures des sources téléchargées depuis leurs seuls hôtes connus, sans suivre de redirection.
- **Lenteur** : 10 s pour recevoir les en-têtes d'une requête.
- **Vie privée** : les sources web ne reçoivent que le titre d'une série, avec un nom de client générique.

## Signaler une faille

Ouvrez un [avis de sécurité privé](https://github.com/befa160/shiori/security/advisories/new) sur GitHub plutôt qu'un ticket public.
