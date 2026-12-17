# Lire dans une autre application

Deux façons, selon l'application :

- **KOReader** (Android, liseuses) : [télécharger les tomes](#connecter-l-application), puis les lire même sans réseau, en [reprenant à la même page](#reprendre-a-la-meme-page-avec-koreader) ;
- **Mihon** (Android) : [lire directement depuis le serveur](#lire-dans-mihon).

Shiori propose un catalogue **OPDS 1.2** : une application compatible parcourt vos bibliothèques, cherche une série et télécharge les tomes. Le catalogue est prévu pour [KOReader](https://koreader.rocks/) (Android, liseuses) ; une autre application OPDS 1.x devrait convenir.

## Connecter l'application

1. Dans Shiori, **Compte → Jetons d'API**, créez un jeton au nom de l'application et copiez-le : il n'est montré qu'une fois.
2. Au même endroit, copiez l'adresse du **catalogue OPDS**, par exemple `https://shiori.example/api/opds`.
3. Dans l'application, ajoutez un catalogue avec cette adresse. **Nom d'utilisateur** : ce que vous voulez. **Mot de passe** : le jeton, pas celui de votre compte.

Dans KOReader : menu de recherche → **Catalogue OPDS**, puis le bouton d'ajout.

::: warning Hors de chez vous, en HTTPS seulement
L'application envoie le jeton à chaque requête. Sur Internet, l'adresse doit commencer par `https://` ([réseau et HTTPS](/fr/installation/network)).
:::

## Ce que montre le catalogue

- **Continuer la lecture**, **Nouveautés** des séries suivies et **À lire** ;
- **Toutes les séries**, puis chaque bibliothèque et chaque collection que votre compte voit ;
- la **recherche**, dans les titres, les titres alternatifs et les auteurs, sans tenir compte des accents ni des majuscules.

Un tome se télécharge tel qu'il est sur le serveur (CBZ, CBR ou PDF), sans conversion.

## Reprendre à la même page avec KOReader

KOReader peut échanger la page où vous en êtes avec Shiori, dans les deux sens.

1. **Téléchargez le tome par le catalogue OPDS** : c'est ainsi que Shiori le reconnaît ensuite. Un tome copié autrement, ou téléchargé avant la version 1.5.2, doit l'être une fois de plus.
2. Dans Shiori, **Compte → Jetons d'API**, copiez l'adresse de **synchronisation**, par exemple `https://shiori.example/api/koreader`.
3. Dans KOReader, ouvrez un livre, puis le menu **Progress sync** : **Custom sync server** reçoit cette adresse.
4. Au même endroit, **Register / Login**. **Nom d'utilisateur** : le jeton. **Mot de passe** : ce que vous voulez, mais pas vide. Choisissez **Login**, pas Register.
5. Activez **Automatically keep documents in sync** ; sinon, l'échange se fait à la main dans ce menu.

La dernière page envoyée l'emporte. Si vous lisez un tome dans KOReader sans réseau puis le continuez dans Shiori, la page de KOReader arrive plus tard et prend la place de l'autre : KOReader n'envoie pas l'heure de lecture.

À l'ouverture, KOReader propose d'avancer à la page de Shiori. Pour revenir **en arrière**, son réglage par défaut est de ne rien faire (**Sync behavior** dans le même menu).

## Lire dans Mihon

[Mihon](https://mihon.app/) lit vos séries page par page, sans les télécharger d'abord. Shiori se présente à lui comme un serveur Komga : c'est l'extension **Komga** qu'il faut installer.

1. Dans Shiori, **Compte → Jetons d'API**, créez un jeton pour Mihon et copiez-le, puis copiez l'adresse **Lire dans Mihon**, par exemple `https://shiori.example/api/komga`.
2. Dans Mihon, installez l'extension **Komga**. Elle vient d'un dépôt tiers (Keiyoushi), que vous ajoutez vous-même dans les réglages de Mihon.
3. Dans les réglages de l'extension, **Address** reçoit l'adresse et **API key** le jeton. Laissez **Username** et **Password** vides.
4. Pour que les tomes lus reviennent dans Shiori : dans les réglages de Mihon, partie **Suivi**, activez **Komga**.

Ce qui passe entre les deux :

- un **tome terminé** dans Mihon est marqué lu dans Shiori, **et tous ceux d'avant aussi** : Mihon n'envoie que le plus grand numéro lu. Un tome lu dans Shiori l'est aussi dans Mihon quand il actualise le suivi ;
- la **page en cours** ne passe pas : Mihon ne l'envoie pas ;
- « marquer comme non lu » ne passe pas non plus, et les tomes lus dans Mihon n'entrent pas dans vos statistiques.

Quand les numéros se répètent (tomes et chapitres mêlés) ou commencent à 0, Mihon suit la position du tome dans la série ; son nom garde le vrai numéro.

L'extension Komga est écrite par d'autres : une de ses mises à jour peut demander une correction dans Shiori.

## Limites

- Hors KOReader et Mihon, la page où vous en êtes dans l'autre application **ne revient pas** dans Shiori : OPDS ne le prévoit pas.
- KOReader n'affiche pas les pages AVIF d'une archive : Shiori ne lui envoie pas de position sur ces pages.
- Dans KOReader, gardez la reconnaissance des documents par leur contenu (**Binary**, le réglage par défaut), pas par leur nom.
- Les tomes se téléchargent en entier ; la lecture page par page (extension PSE) n'est pas proposée.
- Dans Mihon, la recherche **Books** et l'ouverture d'une série dans le navigateur intégré ne marchent pas ; **Read lists** reste vide, Shiori n'en a pas.
- Supprimer le jeton coupe l'accès de l'application ; les tomes déjà téléchargés y restent.
