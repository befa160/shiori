# Roadmap Shiori

Document vivant : il est mis à jour à chaque PR qui fait avancer une phase (cases cochées, décisions, questions résolues). Le détail des phases 1 à 11 (plans, constats, lots, bilans) est dans [ROADMAP-HISTORIQUE.md](ROADMAP-HISTORIQUE.md) ; ici restent l'état, la suite et les décisions.
Légende : ✅ fait · 🚧 en cours · ⏳ à faire · ❓ décision attendue.

| Phase | Contenu | État |
|---|---|---|
| 0 | Outillage (Rust, structure, Ponytail, Graphify, UI/UX Pro Max, MCP shadcn + Playwright) | ✅ |
| 1 | CLI de scan d'intégrité + schéma SQLite + CI linux/windows, puis graphe Graphify | ✅ |
| 2 | API axum + streaming/redimensionnement des images + parseur de noms + job de scan + API d'administration des scans + CBR | ✅ |
| 3 | Lecteur web (sens de lecture, webtoon, doubles pages) + front embarqué + progression de lecture | ✅ |
| 4 | Bibliothèque façon Plex + statuts/filtres + menu d'administration (scans, journaux) + DESIGN_SYSTEM.md | ✅ |
| 5 | Métadonnées web + édition manuelle | ✅ |
| 6 | Distribution : image Docker, PWA finalisée, binaires Linux/Windows en release, Dependabot, documentation (technique, installation, fonctionnelle), thèmes de l'interface (sombre, clair, OLED, sépia) | ✅ |
| 7 | Authentification et comptes : comptes locaux, rôles, progression et réglages par compte, double authentification, jetons d'API, sauvegarde et restauration | ✅ |
| 8 | Lecture des PDF sans marges | ✅ |
| 9 | Maintenance de la bibliothèque (surveillance des dossiers, scan complet périodique, santé) + documentation VitePress bilingue + bilan V1 | ✅ |
| 10 | Retours de la vraie bibliothèque (NAS) : scan tolérant, sources de métadonnées et Wikipédia FR, série lue/non lue, lecture rapide | ✅ |
| 11 | Avant la V1 : hors ligne qui prévient quand il ne marchera pas, « Tome suivant » vers un tome en erreur, promesse de compatibilité et attestations, `v1.0.0-rc.1` | ✅ |
| V1 | Vérifications sur vrai matériel, audit, captures de la documentation, attestations, promesse de compatibilité (voir « Maturité pour une V1 » dans l’historique) ; `v1.0.0` | ✅ |

## Méthode de travail

- **Une branche par lot, une PR par lot**, jamais de commit direct sur `main` (sauf exception validée). Noms de branche : `feat/…`, `fix/…`, `chore/…`, `ci/…`, `docs/…`, `test/…`.
- Chaque PR : description (contexte, changements, tests, captures si UI), CI verte, `cargo fmt` + `cargo clippy -D warnings` propres, **couverture ≥ 80 % lignes et branches** (job `coverage`), ROADMAP.md mis à jour si la PR fait avancer la phase.
- Fusion par toi après relecture ; squash merge par défaut (historique de `main` = une ligne par lot).
- **Graphify** : graphe construit à la fin de la phase 1 ; les hooks git le maintiennent à jour, plus de `GRAPHIFY_SKIP_HOOK`.
- Avant chaque phase : plan détaillé ici (section « Prochaine phase »), validation, puis code ; une phase terminée part dans l'historique avec son bilan.


---

## Prochaine phase : 1.5, consolidation (🚧 plan validé le 2026-12-14)

La 1.4 est terminée : invitations (#159, #160), MangaUpdates (#161), Comic Vine (#162), séries incomplètes (#163), actualisation périodique (#164) ; plan et bilan dans l'historique. Version `1.4.8` (page « Séries » rapide avec des milliers de séries ; tome téléchargé lisible écran tourné quand le réseau ne répond plus ; `1.4.7` : tome téléchargé lisible quand le réseau meurt une fois l'interface ouverte ; `1.4.6` : restauration d'une vraie sauvegarde, trouvée en panne par un exercice de restauration ; `1.4.5` : genres de toutes les sources et rapprochement par ordre des noms ; `1.4.4` : PWA qui s'ouvre sans réseau quand le téléphone se croit en ligne, #187 ; `1.4.3` : administration et compte sur deux colonnes sur PC, #186 ; mises à jour de dépendances, #181 à #184 ; `1.4.2` : synopsis Wikipédia, doubles couvertures, correctifs de l'audit Ponytail et dépendances, #173 à #179 ; `1.4.1` : index alphabétique, #166) ; prochaine étape : la 1.5 ci-dessous.

Aucune fonction nouvelle : vérifier que ce qui existe tient sur de vraies données, sur la durée et sur une plus grande bibliothèque. Point de départ : l'exercice de restauration du 2026-12-14, qui a trouvé la restauration d'une vraie base en panne alors que tous les tests passaient (1.4.6, #189). Ce qui reste fragile se trouve donc là où les tests utilisent des données trop petites ou trop propres.

| Lot | Contenu | Taille | Branche |
|---|---|---|---|
| 1.5a ✅ | Montée d'une vieille base, testée | S | `test/` |
| 1.5b ✅ | CI macOS qui ne démarre plus | S | `ci/` |
| 1.5c ✅ | Audit du service worker et du hors-ligne | S à M | `fix/` |
| 1.5d ✅ | Charge : 5 000 séries | S | `fix/` (`1.4.8`) |
| 1.5e ✅ | Revue des 20 `shortcut:` | S | `docs/`, `fix/` si un seuil est atteint |
| 1.5f | Restes : e2e instable, captures de la documentation | S | `test/`, `docs/` |

**1.5a. Montée d'une vieille base.** La promesse de compatibilité (`docs/installation`) dit que la base se met à jour sans perte ; aujourd'hui, chaque migration est testée seule, et le chemin complet d'une vieille base ne l'est que pour la dernière migration (`previous_version`, à recaler à chaque nouvelle migration).
- Test d'intégration dans `shiori-db` : une base construite avec les seules migrations de la 1.0.0 (0001 à 0022 : `Migrator` dont la liste est coupée à la version voulue), remplie en SQL brut d'au moins une ligne par table (compte avec réglages, TOTP, jeton, bibliothèque, série, tome, pages, progression, sources, sessions), puis `Db::open_backing_up` : sauvegarde `shiori-avant-…` faite, `foreign_key_check` vide, chaque ligne retrouvée.
- Même base passée par `Db::restore` dans une base à jour (le cas de #189 avec toutes les tables, pas seulement les comptes).
- Remplace le recalage manuel de `previous_version` (plus rien à retoucher à chaque migration).

**1.5b. CI macOS.** `backend (macos-latest)` est annulé à chaque run depuis le 2026-12-07 : aucun runner ne le prend, il attend 15 min puis s'arrête, et le run entier passe en échec (`continue-on-error` ne couvre pas une annulation). Le build `aarch64-apple-darwin` de la release, lui, trouve un runner. Chercher la cause (étiquette `macos-latest` qui change d'image, file d'attente, concurrence avec un autre job), puis épingler une étiquette qui démarre. Si rien ne démarre de façon fiable : Q84.

**1.5c. Service worker et hors-ligne** (`web/public/sw.js`, `web/src/offline/`). C'est la partie qui a cassé deux fois en usage réel (1.4.4, 1.4.5).
- Review Ponytail ciblée, sur le code lié et pas seulement sur le dernier diff : délais de navigation et d'API, levée du doute, copies par compte, limites des caches.
- Limite connue à traiter : un réseau qui meurt une fois l'interface ouverte fait encore attendre l'API. Piste : appliquer la même règle (copie d'un tome téléchargé tout de suite, sinon réseau 2 s) dès qu'une requête d'API reste sans réponse, et pas seulement après une navigation.
- Scénarios e2e (`pwa.spec.ts`) pour chaque cas : sans réseau, réseau qui ne répond pas, serveur lent, réseau qui revient.
- Limite gardée sauf avis contraire (Q86) : hors ligne, le service worker sert un tome téléchargé par un autre compte à qui connaît son adresse.

**1.5d. Charge.** La vraie bibliothèque compte 246 séries et 4 941 tomes ; les seuils (liste des séries sans pagination, index alphabétique, mémoire des vignettes) n'ont jamais été mesurés plus haut.
- Script de génération (dans `shiori-testkit`, hors CI) : une bibliothèque de N séries de tomes minuscules, aux noms variés (longs, accents, nombres).
- Mesures à 1 000, 5 000 et 20 000 séries (cible : Q85) : durée du scan complet, taille et durée de `/api/series`, rendu de l'accueil et de la liste des séries sous Playwright avec un processeur ralenti 4× (proche de la Tab A9), mémoire du serveur.
- Résultat noté dans « Limites connues » avec le seuil mesuré. Pagination seulement si la cible est dépassée (elle reste « sur déclencheur » sinon).

**1.5e. Revue des `shortcut:`.** Pour chacun des 20 : le seuil est-il approché par la vraie bibliothèque ? À vérifier sur la base réelle (copie) : chiffres pleine chasse et accents non ASCII dans les noms (`NOCASE`), noms non UTF-8, PDF lus en mémoire (taille du plus gros). Tableau dans « Limites connues » (raccourci, seuil, valeur réelle) ; correction seulement d'un seuil atteint.

**1.5f. Restes.** Test e2e qui a échoué une fois le 2026-12-08 (et « tome suivant », vu en phase 4) : le relancer en boucle (`--repeat-each`) pour trouver l'instable et le corriger ; captures de la documentation refaites avec les fonctions des 1.3 et 1.4 (nouveautés, « À lire », collections, invitations, séries incomplètes), en français et en anglais ; `:root:has()` sur Safari iOS : voir Q87.

**Versions.** Les lots `test/`, `ci/` et `docs/` ne changent pas le comportement livré et ne montent pas la version. Un lot `fix/` monte le correctif (`1.4.7`, …) ; `1.5.0` est posée au dernier lot, avec le bilan dans l'historique.

**Questions** (toutes validées le 2026-12-14, propositions retenues).
- **Q82.** La 1.5 devient la consolidation, et `Remote-User` repart dans le backlog « plus tard » (inutile chez toi). Proposition : oui.
- **Q83.** Plus vieille base dont la montée est testée : celle de la `1.0.0` (migration 22), date de la promesse de compatibilité. Une base d'avant la V1 (0.x) reste montée sans test dédié. Proposition : 1.0.0.
- **Q84.** Si aucune étiquette macOS ne démarre de façon fiable : passer le job en `workflow_dispatch` et une fois par semaine (le principe 9 dit « si possible »), plutôt que de laisser chaque run en échec. Proposition : oui, en dernier recours.
- **Q85.** Taille cible de la mesure de charge : 5 000 séries (vingt fois la bibliothèque réelle) ; 20 000 seulement pour situer le seuil. Proposition : 5 000.
- **Q86.** Tome téléchargé d'un autre compte servi hors ligne à qui connaît son adresse : garder la limite (appareil partagé rare, pages déjà sur l'appareil) ou fermer l'accès (vérifier le compte dans le service worker, plus de code). Proposition : garder.
- **Q87.** Safari iOS (`:root:has()`) : aucun appareil Apple chez toi. Proposition : retirer de la liste à surveiller, et revenir si un utilisateur d'iPhone signale un défaut.

Après la 1.5 : OPDS (backlog, « plus tard »).

## Planning après la V1

Le backlog ci-dessous, rangé par version (S : une PR, M : 2 ou 3 PR, L : une phase). Chaque version garde son plan détaillé validé avant de coder ; l'ordre peut bouger.

| Version | Contenu | Taille |
|---|---|---|
| 1.1 ✅ | Statistiques de lecture (application Android abandonnée après essai) | M |
| 1.2 ✅ | Lecteur : luminosité, marque-pages ; édition d'un tome dans l'interface | S + S + M |
| 1.3 ✅ | Nouveautés suivies ; liste « À lire » par compte ; collections partagées (relations entre séries retirées) | M + S + M |
| 1.4 ✅ | Liens d'invitation ; sources MangaUpdates et Comic Vine ; séries incomplètes ; actualisation périodique des fiches | M + M + M + S |
| 1.5 | Consolidation : montée d'une vieille base, CI macOS, service worker, charge, revue des `shortcut:` (plan ci-dessus) | S × 5 + S à M |
| plus tard | OPDS (lecture et progression, sur les jetons d'API) | M |
| plus tard | En-tête `Remote-User` (pour les autres installations, inutile ici) | S |

Sur déclencheur, sans version : pagination de la liste des séries (quelques milliers de séries), option JPEG des pages (pauses sur le NAS), signature Windows et macOS (décision de budget), application native (essai Android abandonné en 1.1 : il faudrait faire passer le corps des requêtes par un script injecté, voir l'historique), icône dans la zone de notification.

Entretien courant, sans phase : la routine cloud du mardi (10 h, heure d'hiver) regroupe les PR Dependabot dans une PR vérifiée ; une release corrective (`1.0.x`) suit quand elle apporte quelque chose ; le reste (Triage X, e2e instable, registre shadcn) se fait au fil des lots.

## Backlog : idées et demandes (sans ordre, sauf mention)

Regroupe tout ce qui a été noté « plus tard » pendant les phases 1 à 11 (le détail d'origine reste dans l'historique).

### Lecture et bibliothèque

- **Numéro d'un tome modifiable** (aujourd'hui tiré du nom du fichier, qui ordonne les tomes) : écarté de la 1.2 (Q69), renommer le fichier suffit.
- **Pagination de la liste des séries**, quand une bibliothèque dépasse quelques milliers de séries (voir les limites connues).
- Non retenu : EPUB (Shiori lit des images ; le PDF l'est depuis la phase 8).
- Non retenu : rognage des marges blanches (2026-11-25).
- Non retenu : relations entre séries (suite, édition, spin-off ; 2026-11-26).

### Accès et comptes

- **OPDS**, sur les jetons d'API (lecture et progression seulement) : lire depuis Mihon, Panels, KOReader ou une liseuse. Reporté le 2026-11-23 au profit de l'application Android. Points relevés : Basic à accepter pour un jeton (KOReader, Panels), seulement sous `/api/opds` et sans cookie (CSRF), sans `WWW-Authenticate` ailleurs (fenêtre du navigateur) ; PSE met un numéro de page dans l'URL (exception au principe 1, redirection `no-store`) ; téléchargement du fichier d'origine en flux.
- **Liens d'invitation** (conception de la phase 7) : l'administrateur génère `/invite/<jeton>` (256 bits, seul le hash en base, usage unique, 7 jours par défaut) avec le rôle et les bibliothèques du futur compte ; la personne choisit son nom et son mot de passe ; liste et révocation dans Administration → Comptes ; aucune inscription libre.
- **En-tête `Remote-User`** d'un proxy d'authentification (Authelia, Authentik ; Q42, Q54) : option `--auth-header`, refusée sans `--trusted-proxy` (l'en-tête n'est cru que d'un proxy déclaré) ; session ouverte pour le compte de ce nom ; compte inconnu refusé (page de connexion), jamais créé d'office. Pas utile chez l'utilisateur (Nginx Proxy Manager sans authentification devant).

### Métadonnées

- **Sources** : MangaUpdates, Comic Vine.
- **Actualisation périodique** des fiches liées (aujourd'hui : à la demande, bouton Actualiser).

### Distribution

- **Signature Windows** (Authenticode : SignPath Foundation, Azure Trusted Signing ou certificat OV/EV) et **macOS** (Developer ID et notarisation, compte Apple payant) : supprimeraient l'avertissement SmartScreen et l'étape `xattr`. Questions ouvertes : budget annuel, dossier SignPath ou abonnement Azure, compte Apple à quel nom. Les attestations de provenance (gratuites) sont faites depuis la 1.0.
- **Icône dans la zone de notification** (rouvrir, quitter) et fenêtre console masquée sous Windows, si le double-clic ne suffit plus.

### Qualité et entretien

- Format des pages sur une petite machine : AVIF gardé (Q55) ; option JPEG (`--page-format`) seulement si les pauses reviennent en feuilletant sur le NAS.
- Les deux tomes 7z de Triage X sont à reconvertir par l'utilisateur (signalés `unsupported_archive`).
- À surveiller : test e2e « tome suivant » instable vu une fois en CI (phase 4), traité en 1.5f.
- Front : registre shadcn et paquet `cn` (noté en phase 4).

## Limites connues

Décisions assumées, chacune marquée `shortcut:` dans le code avec son seuil (21 ; liste à jour : `/ponytail-debt`). Comparées le 2026-12-15 à une copie de la vraie base, scannée le 2026-11-19 : 246 séries, 4 941 tomes (4 606 CBZ, 335 CBR), 937 465 pages. Aucun seuil n'est atteint. « Usage » : la base ne peut pas le dire, seul un cas vécu le montrerait.

| Raccourci | À revoir si | Vraie bibliothèque |
|---|---|---|
| Doublons d'entrées ZIP comparés par CRC et tailles 32 bits | une entrée dépasse 4 Gio (plafond : 512 Mio) | plus grosse entrée : 46 Mio ; un tome de 5,6 Gio, sans effet |
| Deux lectures du fichier au scan (hash puis entrées) | le premier scan est trop long | 56 min pour 845 Gio, une seule fois |
| PDF lu en entier en mémoire, et gardé tant qu'il est ouvert (2 raccourcis) | un PDF de plusieurs Gio, ou plusieurs gros à la fois | aucun PDF |
| Couleur de peinture d'un masque PDF ignorée | un PDF s'affiche en noir à tort | aucun PDF |
| PDFDocEncoding lu comme du Latin-1 | titre de PDF aux guillemets faux | aucun PDF |
| Chiffres pleine chasse non reconnus dans les noms | un nom en contient | 0 chemin |
| `NOCASE` ne replie que l'ASCII | deux séries ne diffèrent que par la casse d'un accent | 22 séries accentuées, 0 doublon ; toutes ont leur dossier, ce code ne sert donc pas |
| Chemins non UTF-8 convertis avec perte | un nom est mal encodé | 0 chemin |
| Noms de compte sans normalisation Unicode | deux comptes se confondent | 1 compte, ASCII |
| Défaut global de `page_turn` ignoré hors bibliothèque | un tome est hors bibliothèque | 0 tome |
| Liste des séries sans pagination | plusieurs milliers de séries | 246 ; mesurée à 5 000 : 4 à 5 s sur un processeur ralenti 4×, `/api/series` 3,2 s à 20 000 |
| Côté d'une couverture double d'après le type de la bibliothèque | une série de sens contraire a une couverture double | 3 couvertures doubles, aucun sens imposé à une série |
| Résumé replié d'après sa longueur | un bouton « Lire la suite » inutile gêne | 71 résumés sur 370 entre 241 et 400 caractères, où c'est possible sur écran large ; aucun texte coupé sans bouton |
| Cache de lecture borné en nombre (500 images) | un appareil manque de place | pages plus étroites que 1 080 px : 359 Ko en moyenne, soit 175 Mo ; pire tome : 900 Mo |
| Tome téléchargé servi hors ligne à un autre compte de l'appareil | appareil partagé, bibliothèques restreintes | 1 compte |
| 4 rendus d'image en parallèle | serveur plus gros | usage |
| Couvertures rendues sans cache disque | processeur chargé | usage |
| Mémoire des vignettes bornée à 1 000 adresses | vignettes manquantes | usage |
| Port pris supposé tenu par un Shiori déjà lancé | un autre programme le prend | usage |
| Arrêt qui attend la fin d'une identification | l'attente (25 s au plus) gêne | usage |

Sans raccourci dans le code : CBR multivolume refusé ; pages AVIF d'origine jamais redimensionnées (193 pages, 245 Ko en moyenne) ; décalage des doubles pages non retenu.

## Journal des décisions

- 2026-11-11 : dépôt cloné depuis `befa160/shiori` (licence MIT). `graphify-out/` ignoré par git. Hooks Graphify dans `.claude/settings.json` versionné. Playwright MCP en Chromium headless (scope projet).
- 2026-11-11 : travail par branches et PR pour tout le projet.
- 2026-11-11 : plan de la phase 1 validé, propositions Q1 à Q5 retenues.
- 2026-11-11 : fixtures AVIF : une image 8×12 encodée une fois avec `ravif` et intégrée en constante (287 octets), pour ne pas tirer un encodeur AV1 dans les dépendances de test. `shiori-testkit` est exclu de la mesure de couverture (code de test). Dépendances compilées en `opt-level = 3` même en debug pour que les fixtures se génèrent vite.
- 2026-11-11 : toujours les dernières versions stables (Rust stable, Node 26 via `web/.node-version`, dernières crates/paquets/actions), pas de support des versions anciennes. Dependabot (cargo, npm, GitHub Actions) en phase 6.
- 2026-11-11 : couverture minimale 80 % lignes ET branches, imposée par le job CI `coverage` (nightly + `cargo-llvm-cov --branch`, fichiers de tests exclus de la mesure). Tests unitaires déplacés dans des fichiers `tests.rs` voisins.
- 2026-11-11 : `zip` décode en CP437 un nom UTF-8 invalide (pas d'erreur) ; les octets bruts restent la seule base des IDs.
- 2026-11-11 : formule des `page_id` figée par un test d'instantané (`id::tests::page_id_is_frozen`). Ordre naturel : à valeur égale, `9` précède `09` (comportement d'`alphanumeric-sort`, déterministe).
- 2026-11-11 : note CBR ([docs/cbr.md](docs/cbr.md)) et plan de la phase 2 proposés, en attente de validation (Q1, Q6, Q9 bloquantes).
- 2026-11-11 : plan de la phase 2 validé : CBR en phase 2 avec `rars` (lecture directe des RAR non solid, cache d'extraction des solid), images AVIF + JPEG en Rust pur, un dossier par série, défauts Q7, Q8, Q10 retenus.
- 2026-11-12 : CBR solid servi depuis un cache d'extraction en rotation (plafond partagé avec les rendus, le moins récemment lu part en premier, jamais le dernier tome lu), validé sur un vrai CBR solid WinRAR ; phase 2 terminée.
- 2026-11-12 : plan de la phase 3 proposé (lecteur web, front embarqué, progression), en attente de validation (Q11, Q12, Q14 bloquantes).
- 2026-11-12 : plan de la phase 3 validé : progression côté serveur (Q11), type de bibliothèque qui donne le sens de lecture par défaut (Q12), doubles pages coupées en deux moitiés par défaut en mode simple (Q14) ; défauts Q13, Q15 à Q18 retenus.
- 2026-11-12 : interface bilingue français / anglais (lot 3.4b) ; langue enregistrée côté serveur, traduction par l'interface d'après les codes stables de l'API.
- 2026-11-12 : plan de la phase 4 validé : breakpoint `lg` (Q18), statut de publication manuel (Q23), « Continuer la lecture » avec tome suivant (Q24), chemin en champ texte (Q25), statistiques reportées (Q26), tri « Récemment ajoutés » (Q27).
- 2026-11-13 : phase 4 terminée (bibliothèque façon Plex, navigation définitive, administration des bibliothèques et des scans, DESIGN_SYSTEM.md) ; l'accent de l'interface reste ambre, les couleurs du logo lui sont réservées.
- 2026-11-13 : mode clair de l'interface reporté en phase 6 ; plan de la phase 5 préparé dans une nouvelle session (notes de passation dans « Phase 5 »).
- 2026-11-13 : plan de la phase 5 validé (Q28 à Q34) : sources locales + AniList + MangaDex, ordre réglable (par défaut selon la langue de l'interface), source principale par série, identification façon Plex, réseau désactivé par défaut ; une série renommée garde son identité (lot 5.1).
- 2026-11-13 : résumés des sources web en texte brut (le Markdown de MangaDex est retiré, pas de moteur de rendu dans l'interface).
- 2026-11-13 : fiches pour adultes exclues par défaut des recherches web, une case de l'administration les permet.
- 2026-11-13 : phase 5 terminée (métadonnées des fichiers et du web, édition manuelle avec verrouillage par champ, séries qui survivent au renommage, identification façon Plex, couvertures des sources).
- 2026-11-13 : plan de la phase 6 préparé dans une nouvelle session (notes de passation dans « Phase 6 »).
- 2026-11-13 : plan de la phase 6 validé (Q35 à Q41) : Dependabot, release sur tag, image Docker distroless avec `--allowed-host`, système de thèmes (sombre, clair, OLED, sépia) au lieu du seul mode clair, PWA hors ligne limitée aux pages déjà lues, documentation dans `docs/`.
- 2026-11-16 : binaire lancé sans argument (double-clic sous Windows) = `shiori serve`, une erreur reste affichée jusqu'à Entrée ; bascule adresse locale / publique par DNS local (split DNS), la bascule dans l'application attendra une application native.
- 2026-11-16 : PWA recentrée sur le streaming (Q38 révisée) ; hors ligne sur demande, tome par tome, page par page (lot 6.5b) ; 2 pages préchargées, d'après une mesure sur 4G lente.
- 2026-11-16 : tomes téléchargés pour le hors-ligne (lot 6.5b) ; authentification et comptes ajoutés en phase 7 (à planifier).
- 2026-11-16 : signature des binaires (Windows, macOS) et attestations des artefacts (Linux, image Docker) ajoutées à la roadmap, à planifier.
- 2026-11-16 : phase 6 terminée (distribution, thèmes, PWA et hors-ligne, documentation) ; version `v0.1.0`.
- 2026-11-16 : version `v0.1.1` : correctifs de l'audit (dont le scan d'une racine illisible qui vidait la bibliothèque), recherche et filtre par tag, double-clic qui ouvre l'interface, Administration → Données ; plan de la phase 7 proposé.
- 2026-11-17 : plan de la phase 7 validé : comptes créés par l'administrateur (liens d'inscription notés pour plus tard), page d'installation avec jeton, sessions de 90 jours glissants, réglages de lecture des séries par compte, nouvelles bibliothèques fermées aux lecteurs existants ; double authentification (TOTP) et jetons d'API ajoutés à la phase (lots 7.5 et 7.6), `Remote-User` plus tard. Une future application mobile passera par la connexion (session en `Bearer`, tous les droits du compte), pas par un jeton d'API, qui reste limité à la lecture et à la progression.
- 2026-11-17 : lecture des PDF sans marges ajoutée en phase 8 (images incluses servies comme des pages, pas de conversion en CBZ, page sans image ignorée avec un avertissement, pages en plusieurs morceaux recomposées, métadonnées du PDF lues) ; la maintenance devient la phase 9.
- 2026-11-18 : phase 7 terminée (comptes et rôles, progression par compte, double authentification, jetons d'API, sauvegarde quotidienne et restauration dans l'interface) ; version `v0.2.0`.
- 2026-11-18 : phase 8 terminée (lecture des PDF sans marges : images incluses servies comme des pages, pages en plusieurs images recomposées, diagnostics et métadonnées du PDF) ; version `v0.3.0`.
- 2026-11-19 : phase 9 terminée (surveillance des dossiers, scan complet périodique, santé des bibliothèques, documentation VitePress bilingue) ; bilan de maturité pour une V1 proposé.
- 2026-11-19 : correctifs de l'audit avant la V1 (jetons d'API avec mot de passe, progression hors ligne datée, restauration sans scan concurrent, limites de connexion, `--trusted-proxy`) ; version `v0.4.0`.
- 2026-11-20 : phase 10 planifiée d'après le premier essai sur la vraie bibliothèque (NAS) : scan tolérant, sources de métadonnées et Wikipédia FR, série lue/non lue, lecture rapide ; 7z signalé seulement, pastille « Lu » gardée.
- 2026-11-20 : phase 10 terminée (scan tolérant, Wikipédia et métadonnées, série lue, rendu anticipé, zoom au pincement et à la souris) ; version `v0.5.0`.
- 2026-11-21 : titre affiché tiré des fichiers puis des noms de fichiers et de dossiers, plus jamais d'un titre web (remplace Q34) ; retours d'usage de la v0.5.0.
- 2026-11-21 : version `v0.5.1` : titres des séries et « Continuer la lecture » d'un appareil à l'autre (sans rescan).
- 2026-11-22 : plan de la phase 11 validé (avant la V1 : garde du hors ligne, « Tome suivant » marqué en erreur, promesse de compatibilité ; `Remote-User` après la V1, AVIF gardé) ; idées pour après la V1 notées (OPDS, statistiques, listes, nouveautés suivies, marque-pages, réglages d'image).
- 2026-11-22 : phase 11 terminée (garde du hors ligne, « Tome suivant » signalé, promesse de compatibilité, attestations) ; version `1.0.0` dans le code, tag `v1.0.0-rc.1` à poser après l'audit.
- 2026-11-22 : audit avant la V1 (#122) ; préversion `v1.0.0-rc.1` publiée ; captures d'écran de la documentation.
- 2026-11-22 : essai de la rc.1 validé sur les appareils ; version `v1.0.0`.
- 2026-11-23 : audit de sécurité et de qualité après la 1.0 : CSRF `same-site` et retrait du TOTP corrigés (#127), `server.rs` découpé (#128), gestes du lecteur et toasts d'erreur mis en commun (#129) ; `shiori health` et `HEALTHCHECK` dans l'image Docker (Docker ne redémarre pas seul un conteneur `unhealthy`).
- 2026-11-23 : version `v1.0.1` (correctifs de l'audit, health check Docker).
- 2026-11-23 : backlog rangé par version (1.1 statistiques et application Android, OPDS reporté, 1.2 lecteur, 1.3 listes et nouveautés, 1.4 invitations et métadonnées, 1.5 `Remote-User`) ; le reste attend un déclencheur.
- 2026-11-23 : plan de la 1.1 validé (Q58 à Q67) : statistiques personnelles dans le fuseau de l'appareil ; application Android en relais avec cache disque, Wi-Fi nommé pour l'adresse locale, APK par GitHub et Obtainium.
- 2026-11-23 : essai de l'application Android abandonné (PR #135 fermée) : la WebView d'Android perd le corps des POST et PUT interceptés et refuse les 3xx ; retour au split DNS. La 1.1 se limite aux statistiques.
- 2026-11-23 : version `v1.1.0` (statistiques de lecture).
- 2026-11-25 : version `v1.1.1` (mises à jour des dépendances : notify 9, rars 0.13, qrcode 0.15, jest-dom 8).
- 2026-11-25 : rognage des marges blanches retiré de la roadmap (pas d'intérêt pour l'utilisateur) ; la 1.2 se limite à la luminosité, l'édition d'un tome et les marque-pages.
- 2026-11-25 : plan de la 1.2 validé (Q68 à Q71) : luminosité par appareil, numéro d'un tome non modifiable en 1.2, marque-pages dans le lecteur et sur la page de la série, en lecture seule hors ligne.
- 2026-11-25 : luminosité du lecteur (1.2a) : voile noir au-dessus des pages, sous les commandes, retenue par appareil.
- 2026-11-25 : édition d'un tome (1.2b) : titre et couverture seulement (résumé, date et auteurs d'un tome ne sont affichés nulle part) ; les boutons de couverture du lecteur ne s'affichent plus pour un compte lecteur, que le serveur refusait déjà.
- 2026-11-26 : marque-pages, API (1.2c) : un par page et par compte, avec une note de 500 caractères au plus ; supprimés avec leur page (fichier modifié) ou leur compte ; lisibles par un jeton d'API (règle commune des `GET`), pas modifiables.
- 2026-11-26 : marque-pages, interface (1.2c) : bouton « Marquer cette page » (la première page d'une double page dans le sens de lecture), « Annuler » après un retrait, panneau du tome (aller à, note, retirer), section repliée sur la page de la série ; lecture seule hors ligne.
- 2026-11-26 : 1.2 terminée (luminosité, édition d'un tome, marque-pages) ; version `1.2.0`.
- 2026-11-26 : plan de la 1.3 validé (Q72 à Q77) : nouveautés des séries suivies jusqu'à l'ouverture ou « Tout marquer comme vu », suivi par bouton seulement, « À lire » quitté en commençant, collections partagées simples ; relations entre séries retirées.
- 2026-11-26 : nouveautés, API (1.3a) : la date d'arrivée vit sur le tome (`volumes.added_at`), pas sur l'emplacement : les tomes ne sont jamais supprimés de la base, un fichier déplacé ou renommé garde sa date ; un fichier modifié (nouveau hash) est un tome nouveau. `/api/me/new` réservé aux sessions, comme tout `/api/me`. Un tome ouvert une fois ne redevient pas nouveau quand sa progression est effacée (table `volumes_opened`, remplie seulement à l'effacement).
- 2026-11-26 : nouveautés, interface (1.3b) : bouton à bascule « Suivre » (libellé fixe, état par l'icône et `aria-pressed`, confirmé par un message) ; étagère « Nouveautés » à l'accueil juste après « Continuer la lecture », qui reste toujours en premier (demande de l'utilisateur), sans squelette pendant le chargement (le plus souvent vide).
- 2026-11-26 : « À lire » (1.3c) : la date de mise de côté est un champ de la liste des séries (`to_read_at`), pas une route à part ; la série sort aussi de la liste quand elle est marquée lue ; le bouton n'est proposé que pour une série pas commencée. « Suivre » et « À lire » partagent un même bouton à bascule.
- 2026-11-27 : collections, API (1.3d) : `GET /api/collections` rend les identifiants des séries visibles, l'interface prend titres et couvertures dans la liste des séries qu'elle a déjà ; nom de 1 à 100 caractères, unique sans tenir compte de la casse ASCII (`NOCASE`) ; l'administrateur voit aussi les collections vides.
- 2026-11-27 : collections, interface (1.3e) : « Collections… » dans le menu ⋮ d'une série ouvre une case par collection, enregistrée tout de suite, et crée une collection avec la série ; couverture d'une collection = celle de sa première série par titre ; l'étagère de l'accueil ignore les collections vides. `t` typé `TFunction` dans deux écrans d'administration : le catalogue agrandi dépassait la profondeur des types de i18next.
- 2026-11-27 : 1.3 terminée (nouveautés suivies, « À lire », collections partagées) ; version `1.3.0`.
- 2026-11-27 : plan de la 1.4 validé (Q78 à Q81) : invitations en deux lots, MangaUpdates, Comic Vine (clé dans l'interface), actualisation périodique désactivée par défaut ; séries incomplètes ajoutées à la version (lot 1.4e, retirées du backlog).
- 2026-11-27 : invitations, API (1.4a) : bibliothèques d'un lecteur figées à la création de l'invitation (toutes celles du jour si la liste est absente) ; un nom pris ou un mot de passe trop court ne consomme pas le lien ; un lien invalide compte comme un essai raté de l'adresse, le lien se vérifie et se consomme dans une même transaction `IMMEDIATE`.
- 2026-11-27 : invitations, interface (1.4b) : page `/invite/:token` hors de la garde (s'ouvre sans session, même cadre que la connexion), bouton « Inviter » à côté de « Nouveau compte », lien montré une fois avec Copier, « Invitations en attente » sous les comptes (expirées en rouge), révocation confirmée.
- 2026-11-27 : source MangaUpdates (1.4c) : une requête par seconde (aucun débit chiffré, politique : créditer, espacer, garder en cache) ; fiches pour adultes exclues par genre (`Adult`, `Hentai`, `Smut`) ; un résultat de recherche n'a ni auteurs ni statut, la fiche rapprochée est relue entière (comme Wikipédia) ; statut lu sur la première ligne du texte (« 7 Volumes (Complete) »), le booléen `completed` de l'API parlant de la traduction amateur ; adresse de la fiche = identifiant en base 36 ; pas de tags (catégories trop nombreuses).
- 2026-11-27 : source Comic Vine (1.4d) : clé relue des réglages avant chaque appel (`Source::set_key`), jamais sérialisée (`comicvine_key_set` seulement), masquée dans les erreurs ; 401 ou `status_code` 100 → `invalid_key`, pas de clé → `missing_key` sans requête, 420 compté comme « trop de requêtes » ; résumé court (`deck`) d'abord, l'article sinon ; pas d'auteurs (`person_credits` sans rôles) ; `plain` coupe aussi les lignes aux blocs HTML (paragraphes, listes).
- 2026-11-27 : séries incomplètes (1.4e) : nombre officiel `volume_count` dans la vue fusionnée (fichiers, puis sources dans l'ordre, éditable) ; `missing_volumes` dans la liste et le détail, `null` quand rien ne se compare (nombre inconnu, aucun numéro de tome : série en chapitres), une plage « T03-05 » couvre trois numéros, un hors-série décimal ou un chapitre aucun, nombre borné à 2 000 ; filtre « Incomplète » côté interface (terminée et manques), pas un statut de publication ; `<Count>` lu aux prochains scans des tomes (pas de rescan forcé), fiches web liées avant : bouton Actualiser ou actualisation périodique (1.4f).
- 2026-11-27 : actualisation périodique (1.4f) : réglage `metadata_refresh_days` (0, 7, 30 ; 0 par défaut, Q80) ; une tâche relit chaque heure au plus 100 fiches liées plus vieilles que le réglage (`checked_at`, les plus anciennes d'abord), au débit de chaque source : assez pour 16 000 fiches par semaine et sous les 200 requêtes par heure de Comic Vine ; arrêt sur « trop de requêtes » ou source injoignable sans rien noter, autre échec noté (la fiche garde ses données et passe en fin de file).
- 2026-11-27 : index alphabétique (hors plan, demande de l'utilisateur) : liste des séries triée par titre et page d'une bibliothèque, à partir de 30 séries ; colonne de lettres à la souris à partir de `lg`, poignée de défilement façon galerie photo au toucher (tablette comprise, quelle que soit l'orientation, d'où `pointer: coarse` plutôt qu'un breakpoint) ; tri par titre refait côté client (`Intl.Collator`, sans accents ni casse, nombres dans l'ordre) car le serveur trie octet par octet ; `#` d'abord pour chiffres, symboles et autres écritures ; pas de titre de tri (« The », « L' ») pour l'instant.
- 2026-11-27 : version `1.4.1` (index alphabétique, #166) : correctif plutôt que mineure, 1.5 restant réservée à `Remote-User` (décision utilisateur).
- 2026-11-27 : 1.4 terminée (invitations, MangaUpdates, Comic Vine, séries incomplètes, actualisation périodique) ; version `1.4.0`.
- 2026-12-07 : Wikipédia, résumé (hors plan, demande de l'utilisateur) : la fiche liée garde la section synopsis de l'article (« Synopsis », « Résumé », « Histoire », « Intrigue », « Plot », « Premise »… au niveau 2, sous-sections comprises, sans leurs titres) au lieu de l'introduction, qui présente surtout l'auteur et l'édition ; introduction en repli. Article complet en une requête (`exsectionformat=wiki`, sans `exintro`) à la lecture de la fiche seulement : la recherche, 10 articles par requête, garde l'introduction. Fiches déjà liées : « Actualiser » ou l'actualisation périodique.
- 2026-12-07 : limite des essais de connexion (audit Ponytail, hors plan) : un compteur sans échec depuis une heure repart de zéro (celui d'une adresse, jamais remis à zéro par une connexion réussie, finissait par bloquer 15 minutes à chaque faute de frappe) ; adresse du client trouvée en remontant `X-Forwarded-For` tant que l'adresse lue est un proxy (chaîne Cloudflare Tunnel puis Nginx Proxy Manager : tous les clients prenaient l'adresse du tunnel), une adresse illisible arrêtant la remontée.
- 2026-12-07 : correctifs de l'audit Ponytail, backend (hors plan) : un fichier connu devenu illisible le temps d'un scan (coupure SMB, copie en cours) garde son emplacement avec sa taille et sa date d'avant (lecture « à rescanner ») au lieu d'être effacé, ce qui supprimait la série d'un seul tome et, en cascade, sa fiche, ses sources, son suivi et ses collections ; lecture d'une page CBR plafonnée à sa taille déclarée par `rars` (`max_member_output_bytes`, le plus gros membre précédent en solid) ; PDF à décoder chargé une fois par archive ouverte au lieu d'une fois par page ; reprise d'un ComicInfo.xml abîmé en temps linéaire ; chemin des bibliothèques vide pour un lecteur ; `stat` des fichiers d'une page hors des fils de tokio.
- 2026-12-07 : correctifs de l'audit Ponytail, front (hors plan) : en mode moitiés, `key` sur la page (l'erreur d'une page restait sur la suivante) ; file de progression hors ligne gardée sur un mot de passe provisoire (403 `password_change_required` traité comme passager), envois à la suite les uns des autres et page lue pendant un envoi gardée ; tomes téléchargés notés par compte (liste filtrée, pages communes gardées tant qu'un compte les a ; le service worker sert encore un tome d'un autre compte à qui connaît son adresse, limite notée) ; diagnostic d'une page qui ne s'affiche pas coupé dès les en-têtes (`no-store`, hors cache du service worker) et page réaffichée une fois si elle répond.
- 2026-12-07 : titre d'une série tiré de son dossier (audit Ponytail, hors plan) : un nombre nu seul en fin de dossier fait partie du titre (`Golgo 13/Tome 01.cbz` → « Golgo 13 », et non « Golgo », qui empêchait aussi l'identification automatique) ; une plage ou un marqueur restent retirés. `PARSER_VERSION` 2 ; les séries gardent leur identifiant, seul leur nom change au scan suivant.
- 2026-12-07 : doubles couvertures (hors plan, demande de l'utilisateur) : une page de couverture plus large que haute (jaquette dépliée) est cadrée sur sa face avant par `object-position`, sans rogner ni nouvelle URL ; côté d'après le type de bibliothèque (manga à gauche, reliure à droite, vérifié sur deux vrais scans ; BD à droite ; webtoon et couverture de source centrés), pas d'après le sens imposé par une série (non présent dans les listes) ; détection au chargement (`naturalWidth`), puis `srcset` et `sizes` doublés pour garder la moitié visible nette.
- 2026-12-07 : version `1.4.2` (synopsis Wikipédia #173, doubles couvertures #174, correctifs de l'audit Ponytail #175 à #178, dépendances et avis RustSec #179) : correctif plutôt que mineure, 1.5 restant réservée à `Remote-User`.
- 2026-12-08 : version `1.4.3` (administration et compte sur deux colonnes à partir de `xl`, #186 ; dépendances : actions GitHub #182, `combine` 4.6.10 #184) ; correctif, 1.5 restant réservée à `Remote-User`.
- 2026-12-08 : PWA qui ne s'ouvrait pas sans réseau sur un téléphone (signalé par l'utilisateur, hors plan) : le service worker ne servait l'interface gardée que si `navigator.onLine` était faux, or un téléphone qui capte mal ou sans données se croit en ligne ; chaque navigation passe maintenant par lui (réponse du serveur telle quelle, interface gardée si le réseau échoue ou ne répond pas en 4 s) ; antenne sans débit (requêtes qui attendent sans échouer) : après cette navigation restée sans réponse, l'API sert la copie d'un tome téléchargé ou échoue tout de suite pendant 20 s, le temps que l'application démarre hors ligne (pas de délai sur l'API elle-même, une recherche de métadonnées peut dépasser 4 s). Limite notée : un réseau qui meurt une fois l'interface ouverte fait encore attendre l'API ; version `1.4.4` (#187).
- 2026-12-08 : genres absents (signalé par l'utilisateur, hors plan : aucun « Ecchi » dans sa bibliothèque) ; deux causes. Les genres et tags venaient de la première source seule, MangaDex en français, qui n'a pas de genre « Ecchi » (classement « suggestive ») : ils s'additionnent désormais sur toutes les sources liées, sans doublon, les tags limités aux 5 premiers par source (AniList et MangaDex seulement, 10 au plus par série) ; recalculés pour toute la bibliothèque au démarrage. Le rapprochement automatique comparait tous les noms d'un bloc : le titre alternatif « The Beach Stars » (MangaDex) égalait la suite « The!! Beach Stars » chez AniList, la série restait à confirmer ; les noms sont maintenant essayés dans l'ordre (fichiers, dossier, titres alternatifs), et la migration 0032 fait rechercher une fois les séries à confirmer (sauf Comic Vine et liens retirés). Défaut de la 1.4.4 corrigé dans le même lot (e2e des marque-pages en échec) : une navigation sans réponse en 4 s alors qu'aucune interface n'était gardée renvoyait une erreur (serveur seulement occupé, connexions prises par les images) ; elle attend maintenant le serveur, et un serveur lent avec une interface gardée ne coupe plus l'API 20 s : pendant le doute, l'API sert la copie d'un tome téléchargé tout de suite, sinon essaie le réseau 2 s, et le doute est levé dès la réponse du serveur ; version `1.4.5`.
- 2026-12-14 : exercice de restauration (hors plan) sur une vraie sauvegarde du 2026-11-19 (schéma 20, 4 941 tomes, 937 465 pages) : la restauration échouait au commit (`FOREIGN KEY constraint failed`, 500) alors que la base était saine, donc aucune vraie base ne se restaurait. Cause : `INSERT … SELECT *` d'une table entière passe par la copie directe de SQLite (« xfer optimization »), qui ne décompte pas les enfants déjà copiés (`user_settings` avant `users`) dans le compteur des clés étrangères différées ; un `WHERE true` l'écarte. Le test ne restaurait qu'une table sans enfant. Vérifié ensuite de bout en bout : restauration en 46 s (base passée du schéma 20 au 32), puis progression, marque-page, suivi et mot de passe gardés par une seconde sauvegarde restaurée sur une instance neuve. Doc du téléversement corrigée (200 et 422 `invalid_backup`, pas 201 ni 400) ; version `1.4.6`.
- 2026-12-14 : version `1.4.6` publiée (restauration d'une vraie sauvegarde, #189) ; plan de la 1.5 validé : consolidation à la place de `Remote-User`, propositions Q82 à Q87 retenues (montée testée depuis la 1.0.0, macOS hebdomadaire en dernier recours, charge à 5 000 séries, limite du hors-ligne entre comptes gardée, Safari iOS retiré de la surveillance).
- 2026-12-14 : montée d'une vieille base (1.5a) : test d'intégration `shiori-db/tests/upgrade.rs` sur une base construite avec les seules migrations de la 1.0.0 (`Migrator::run_to(22)`) et remplie d'au moins une ligne par table (`shiori-testkit`, `BASE_1_0_0` : noms accentués, fiche liée au format de la 1.0.0, recherche sans résultat, tome fini) ; vérifie la sauvegarde d'avant la montée, chaque ligne retrouvée (sauf la recherche que 0032 fait refaire), la journée de lecture tirée par 0023, la fiche fusionnée relue, puis la restauration de cette sauvegarde dans une base à jour, toutes tables comparées (le test échoue sans le correctif de #189). Remplace `previous_version`, qu'il fallait recaler à chaque migration ; l'ordre des sources de la 1.0.0 reste en tête, MangaUpdates et Comic Vine ajoutées après.
- 2026-12-14 : CI macOS (1.5b) : sur les 30 derniers runs, 10 jobs macOS annulés sans runner, toujours 15 min après leur création (3 autres par un nouveau push) (les autres démarrent par paliers de 5 min) ; problème de capacité des runners macOS hébergés signalé par d'autres projets depuis novembre 2026, sans annonce de GitHub, et changer d'étiquette (`macos-15`) n'aide pas de façon sûre. Q84 appliquée : macOS sort de `ci.yml` et passe dans `macos.yml` (clippy et tests, le lundi à 6 h UTC et à la demande, sans `continue-on-error` pour qu'un vrai échec se voie) ; il n'était pas un check obligatoire de `main`. Le build macOS de la release reste en place (se relance si besoin).
- 2026-12-14 : service worker et hors-ligne (1.5c) : review ciblée de `sw.js` et `src/offline/` ; un seul défaut, la limite notée : une fois l'interface ouverte, un réseau qui ne répond plus (antenne sans débit) faisait attendre sans fin chaque requête d'API, même celles d'un tome téléchargé. Une requête qui a une copie hors ligne laisse maintenant 2 s au réseau puis sert la copie, et met le réseau en doute 20 s (les requêtes sans copie échouent alors en 2 s au lieu d'attendre) ; une requête sans copie hors doute garde son attente illimitée (recherche de métadonnées). Scénario e2e ajouté (échoue sans le correctif). Limite du hors-ligne entre comptes gardée (Q86) ; version `1.4.7`.
- 2026-12-15 : mesure de charge (1.5d), bibliothèques générées (`shiori-testkit`, exemple `big_library` : tomes de deux petites pages, les durées de scan ne valent donc pas pour de vrais fichiers), serveur en release sur la machine de développement. Serveur, à 1 000, 5 000 et 20 000 séries de 3 tomes : scan complet 13 s, 89 s, 6 min 27 ; rescan sans changement 5 s, 31 s, 2 min 18 ; `/api/series` 0,15 s, 0,5 s, 3,2 s (69 ko, 348 ko, 1,4 Mo compressés) ; mémoire au plus 133, 309 et 752 Mo (la dernière sans navigateur) : la cible de 5 000 séries (Q85) est tenue. Interface, Chromium ralenti 4× : accueil 2 à 3 s à 250, 1 000 et 5 000 séries ; page « Séries » 5 à 8 s, 11 à 16 s, 102 à 122 s : cible dépassée. Cause : toutes les cartes sont créées d'un coup (environ 18 éléments chacune, 90 000 et 386 Mo à 5 000), sans fonction anormale au profil ; `content-visibility` seul ne gagne qu'environ 15 %. Correction (`1.4.8`) : seules les cartes proches de l'écran sont créées, au plus 24 ms par image affichée, les autres gardent leur place et leur titre ; les rangées vont par blocs de dix en `content-visibility`, car dans une seule grille chaque carte créée refaisait la mise en page des 5 000 autres. Page « Séries » après correction : 2 à 3 s à 250 et 1 000 séries, 4 à 5 s à 5 000 (10 600 éléments, 21 Mo). Défilement au même ralentissement, avant puis après, en images par seconde : à 1 000 séries, 2 à 3 puis 10 à 15 ; à 250 séries, 9 puis 11 à 13 en lent, 24 puis 12 à 13 en rapide, où les titres passent avant les couvertures (contrepartie acceptée). Ralentissement simulé : à confirmer sur la Tab A9.
- 2026-12-15 : la CI de la 1.5d a révélé un reste du défaut corrigé en `1.4.7` : un tome téléchargé est gardé à la taille de l'écran en portrait ; écran tourné, le lecteur demande une autre taille, et sur un réseau qui ne répond plus la page restait vide. `sw.js` sert maintenant la copie téléchargée après 2 s sans réponse (tout de suite si le réseau est déjà mis en doute). Le scénario e2e tourne l'écran et échoue sans la correction.
- 2026-12-15 : revue des `shortcut:` (1.5e) sur une copie de la vraie base : aucun des 21 seuils n'est atteint, donc aucun code changé ; tableau dans « Limites connues ». Deux commentaires corrigés : la taille du cache de lecture (jusqu'à 1 Go, pas 250 Mo) et le résumé replié (bouton parfois inutile, jamais de texte coupé).
- 2026-12-15 : publication sans dépendre de macOS (demande de l'utilisateur) : la `1.4.8` est restée bloquée, le job macOS de `release.yml` ayant été annulé après 15 min sans runner. Il est maintenant à part, seulement sur un tag ; release et image Docker ne l'attendent plus, et `publish-macos` ajoute le binaire (attestation, `SHA256SUMS`) quand une machine s'est présentée. Hors tag, `macos.yml` (hebdomadaire) reste le contrôle.
