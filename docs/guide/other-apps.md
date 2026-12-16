# Lire dans une autre application

Shiori propose un catalogue **OPDS 1.2** : une application compatible parcourt vos bibliothèques, cherche une série et télécharge les tomes. Le catalogue est prévu pour [KOReader](https://koreader.rocks/) (Android, liseuses) ; une autre application OPDS 1.x devrait convenir.

## Connecter l'application

1. Dans Shiori, **Compte → Jetons d'API**, créez un jeton au nom de l'application et copiez-le : il n'est montré qu'une fois.
2. Au même endroit, copiez l'adresse du **catalogue OPDS**, par exemple `https://shiori.example/api/opds`.
3. Dans l'application, ajoutez un catalogue avec cette adresse. **Nom d'utilisateur** : ce que vous voulez. **Mot de passe** : le jeton, pas celui de votre compte.

Dans KOReader : menu de recherche → **Catalogue OPDS**, puis le bouton d'ajout.

::: warning Hors de chez vous, en HTTPS seulement
L'application envoie le jeton à chaque requête. Sur Internet, l'adresse doit commencer par `https://` ([réseau et HTTPS](/installation/network)).
:::

## Ce que montre le catalogue

- **Continuer la lecture**, **Nouveautés** des séries suivies et **À lire** ;
- **Toutes les séries**, puis chaque bibliothèque et chaque collection que votre compte voit ;
- la **recherche**, dans les titres, les titres alternatifs et les auteurs, sans tenir compte des accents ni des majuscules.

Un tome se télécharge tel qu'il est sur le serveur (CBZ, CBR ou PDF), sans conversion.

## Limites

- La page où vous en êtes dans l'autre application **ne revient pas** dans Shiori : OPDS ne le prévoit pas.
- Les tomes se téléchargent en entier ; la lecture page par page (extension PSE) n'est pas proposée.
- Supprimer le jeton coupe l'accès de l'application ; les tomes déjà téléchargés y restent.
