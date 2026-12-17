<h1>
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="web/public/shiori-mark-light.svg" />
    <img src="web/public/shiori-mark.svg" alt="" width="40" height="40" align="absmiddle" />
  </picture>
  Shiori
</h1>

[![CI](https://github.com/befa160/shiori/actions/workflows/ci.yml/badge.svg)](https://github.com/befa160/shiori/actions/workflows/ci.yml)
[![Docs](https://github.com/befa160/shiori/actions/workflows/docs.yml/badge.svg)](https://befa160.github.io/shiori/)
[![Release](https://img.shields.io/github/v/release/befa160/shiori)](https://github.com/befa160/shiori/releases)
[![MIT license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Self-hosted manga, comic and webtoon reader in Rust (CBZ, CBR, PDF).** A single program (Rust binary or Docker image) reads your CBZ, CBR and PDF folders and serves them to an installable web app, designed tablet-first. Your files are never modified.

📖 **Documentation: <https://befa160.github.io/shiori/>** ([français](https://befa160.github.io/shiori/fr/)) · 🇫🇷 [Version française plus bas](#français)

**Stack**: Rust (axum, tokio, sqlx + SQLite) and React 19 + TypeScript + Tailwind, in a single binary. An alternative to Kavita or Komga, written from scratch.

> Not related to [go-shiori/shiori](https://github.com/go-shiori/shiori), a bookmark manager written in Go with the same name.

![Shiori's home screen: "Continue reading", then the library shelves](docs/public/screens/en/ecran_accueil.jpg)

> **Version 1.0**: from one 1.x version to another, an update keeps your database, volume and page IDs, and the API only grows ([what is promised](https://befa160.github.io/shiori/installation/#what-an-update-guarantees-from-1-0)).

## What it does

- **Read anywhere**: right-to-left manga, comics, double pages, webtoon in continuous scroll, pinch zoom; progress follows you from one device to another; installable app (PWA) and downloaded volumes to read offline; next pages prepared ahead so you can flip through without waiting, even on a small NAS.
- **All your formats**: CBZ (zip64 included), CBR (RAR 4 and 5, solid included) and PDF, whose artwork is shown without the page margins; JPEG, PNG, WebP, AVIF, BMP and GIF images. Pages resized to AVIF at the screen's size.
- **A library that keeps itself up to date**: one folder per series, volume and chapter numbers recognised in the names, folder watching that scans what changes on its own, a periodic full scan for network shares.
- **A healthy library**: every page checked when scanned, a dashboard of healthy volumes, warnings and errors, the list of what to repair, each problem explained.
- **Complete entries**: ComicInfo.xml, `index.json`, PDF properties and, if you allow it, AniList, MangaDex, Wikipedia, MangaUpdates and Comic Vine; your own edits always come first.
- **The whole family**: one account per person, libraries opened à la carte, invitation links, two-factor authentication, API tokens, automatic backups and restore from the interface.
- **Other apps**: OPDS catalogue, reading position shared with KOReader, reading in Mihon through a Komga-compatible API.
- **At home**: Linux, Windows, macOS or Docker (amd64, arm64), with provenance attestations to check that a binary really comes from this repository; nothing leaves your network without your consent. Interface in English and French, dark, light, OLED black and sepia themes.

## Why

Existing readers sometimes show the wrong page: a webtoon where page 1 is no longer page 1, a manga that repeats the back cover for sixty pages. These bugs come from a page index that no longer matches the real content of the archive (stale cache, wrong page count).

Shiori is designed so that these defects are impossible:

- **Every page has a stable identity**: a hash of the file and of the entry name in the archive, never a plain number. An image address always means the same image.
- **The scan is the source of truth**: page order, dimensions and type are set once at scan time and stored in the database. The reader makes nothing up.
- **A damaged archive shows**: an unreadable page displays an explicit error in its place, never another image.
- **Source files are never modified.**

## Quick start

With Docker, this `compose.yaml` (the same as [the one in the repository](compose.yaml)):

```yaml
services:
  shiori:
    image: ghcr.io/befa160/shiori:latest
    restart: unless-stopped
    ports:
      - "127.0.0.1:7878:7878"
    volumes:
      - shiori-data:/data
      - shiori-cache:/cache
      - /path/to/manga:/bibliotheques/mangas:ro

volumes:
  shiori-data:
  shiori-cache:
```

```bash
docker compose up -d
docker compose logs shiori   # the setup token
```

Then <http://localhost:7878>: create the administrator account with the setup token, then **Administration → Add a library** with the path `/bibliotheques/mangas`. The scan starts on its own.

Without Docker: download the program for your system from the [Releases](https://github.com/befa160/shiori/releases) and double-click it; it opens the interface in your browser.

Next: [open Shiori to the tablet or the Internet](https://befa160.github.io/shiori/installation/network), [organise your files](https://befa160.github.io/shiori/guide/libraries), [backups](https://befa160.github.io/shiori/installation/backup).

## Documentation

| | English | Français |
|---|---|---|
| Installation | [Quick start](https://befa160.github.io/shiori/installation/) | [Démarrage rapide](https://befa160.github.io/shiori/fr/installation/) |
| Guide | [Using Shiori](https://befa160.github.io/shiori/guide/) | [Utiliser Shiori](https://befa160.github.io/shiori/fr/guide/) |
| Technical | [Architecture](https://befa160.github.io/shiori/technical/) | [Architecture](https://befa160.github.io/shiori/fr/technical/) |
| API | [Reference](https://befa160.github.io/shiori/api/) | [Référence](https://befa160.github.io/shiori/fr/api/) |

The documentation sources are in [`docs/`](docs/), detailed progress in [ROADMAP.md](ROADMAP.md) (in French).

## Development

Rust (axum, tokio, sqlx + SQLite) and React 19 + TypeScript + Tailwind + shadcn/ui, embedded in the binary. Portable code (Linux, Windows, macOS), pure-Rust dependencies where possible, at least 80 % test coverage.

```bash
cd backend && cargo test --workspace
cd web && npm ci && npm run dev
cd web && npm run e2e   # end to end, against a real server
```

Commands, rules and releases: [Contributing](https://befa160.github.io/shiori/development/); full rules in [CLAUDE.md](CLAUDE.md) (in French).

Shiori is built in collaboration with [Claude Code](https://claude.com/claude-code), Anthropic's coding assistant: code, tests and documentation are written with it, then reviewed and approved in each PR.

## License

[MIT](LICENSE)

---

## Français

**Lecteur manga, BD et webtoon auto-hébergé en Rust (CBZ, CBR, PDF).** Un seul programme (binaire Rust ou image Docker) lit vos dossiers de CBZ, CBR et PDF et les sert à une application web installable, pensée d'abord pour la tablette. Vos fichiers ne sont jamais modifiés.

📖 **Documentation : <https://befa160.github.io/shiori/fr/>**

**Stack** : Rust (axum, tokio, sqlx + SQLite) et React 19 + TypeScript + Tailwind, dans un seul binaire. Alternative à Kavita ou Komga, réécrite de zéro.

> Sans lien avec [go-shiori/shiori](https://github.com/go-shiori/shiori), gestionnaire de favoris écrit en Go qui porte le même nom.

![L'accueil de Shiori : « Continuer la lecture », puis les étagères des bibliothèques](docs/public/screens/fr/ecran_accueil.jpg)

> **Version 1.0** : d'une version 1.x à une autre, une mise à jour garde votre base, les identifiants des tomes et des pages, et l'API ne fait que s'enrichir ([ce qui est promis](https://befa160.github.io/shiori/fr/installation/#ce-qu-une-mise-a-jour-garantit-a-partir-de-la-1-0)).

### Ce que ça fait

- **Lire partout** : manga de droite à gauche, BD, doubles pages, webtoon en défilement continu, zoom au pincement ; la progression suit d'un appareil à l'autre ; application installable (PWA) et tomes téléchargés pour lire hors ligne ; pages suivantes préparées d'avance pour feuilleter sans attendre, même sur un petit NAS.
- **Tous vos formats** : CBZ (zip64 compris), CBR (RAR 4 et 5, solide compris) et PDF, dont la planche s'affiche sans les marges de la page ; images JPEG, PNG, WebP, AVIF, BMP et GIF. Pages redimensionnées en AVIF à la taille de l'écran.
- **Une bibliothèque qui se tient à jour** : un dossier par série, les numéros de tomes et chapitres reconnus dans les noms, la surveillance des dossiers qui scanne seule ce qui change, un scan complet périodique pour les partages réseau.
- **Une bibliothèque en bonne santé** : chaque page vérifiée au scan, un tableau de bord des tomes sains, en avertissement ou en erreur, la liste de ce qu'il faut réparer, chaque problème expliqué.
- **Des fiches complètes** : ComicInfo.xml, `index.json`, propriétés des PDF, et si vous l'autorisez AniList, MangaDex, Wikipédia, MangaUpdates et Comic Vine ; vos modifications passent toujours en premier.
- **Toute la famille** : un compte par personne, bibliothèques ouvertes à la carte, liens d'invitation, double authentification, jetons d'API, sauvegardes automatiques et restauration depuis l'interface.
- **D'autres applications** : catalogue OPDS, position de lecture partagée avec KOReader, lecture dans Mihon par une API compatible Komga.
- **Chez vous** : Linux, Windows, macOS ou Docker (amd64, arm64), avec des attestations de provenance pour vérifier qu'un binaire vient bien de ce dépôt ; rien ne quitte votre réseau sans votre accord. Interface en français et en anglais, thèmes sombre, clair, noir OLED et sépia.

### Pourquoi

Les lecteurs existants affichent parfois la mauvaise page : un webtoon où la page 1 n'est plus la page 1, un manga qui répète la 4ᵉ de couverture pendant soixante pages. Ces bugs viennent d'un index de page qui ne correspond plus au contenu réel de l'archive (cache périmé, nombre de pages faux).

Shiori est conçu pour que ces défauts soient impossibles :

- **Chaque page a une identité stable** : un hash du fichier et du nom de l'entrée dans l'archive, jamais un simple numéro. Une adresse d'image désigne toujours la même image.
- **Le scan est la source de vérité** : l'ordre des pages, leurs dimensions et leur type sont établis une fois au scan et stockés en base. Le lecteur n'invente rien.
- **Une archive abîmée se voit** : une page illisible affiche une erreur explicite à sa place, jamais une autre image.
- **Les fichiers sources ne sont jamais modifiés.**

### Démarrage rapide

Avec Docker, le `compose.yaml` ci-dessus (en remplaçant `/path/to/manga` par le dossier de vos mangas), puis :

```bash
docker compose up -d
docker compose logs shiori   # le jeton d'installation
```

Puis <http://localhost:7878> : créez le compte administrateur avec le jeton d'installation, puis **Administration → Ajouter une bibliothèque** avec le chemin `/bibliotheques/mangas`. Le scan démarre tout seul.

Sans Docker : téléchargez le programme de votre système dans les [Releases](https://github.com/befa160/shiori/releases) et double-cliquez dessus ; il ouvre l'interface dans votre navigateur.

Ensuite : [ouvrir Shiori à la tablette ou à Internet](https://befa160.github.io/shiori/fr/installation/network), [ranger ses fichiers](https://befa160.github.io/shiori/fr/guide/libraries), [sauvegardes](https://befa160.github.io/shiori/fr/installation/backup).

### Développement

Commandes, règles et publication : [Contribuer](https://befa160.github.io/shiori/fr/development/) ; règles complètes dans [CLAUDE.md](CLAUDE.md).

Shiori est développé en collaboration avec [Claude Code](https://claude.com/claude-code), l'assistant de programmation d'Anthropic : code, tests et documentation sont écrits avec lui, puis relus et validés à chaque PR.
