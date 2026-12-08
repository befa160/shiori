//! Métadonnées éditables des séries et des tomes (lot 5.3) : la vue des sources, recouverte
//! par les champs édités à la main. Un champ édité est verrouillé : aucune source ne le
//! remplace tant qu'il n'est pas rendu (`unlock`).

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use shiori_core::{Author, LocalMetadata, MetadataSource, VolumeId};
use shiori_meta::{SourceId, Text, WebMetadata, normalize};
use sqlx::Row;

use crate::{Db, Error, Language, PublicationStatus, Settings, from_db, to_db};

/// Champs édités : nom → valeur (`null` compris, c'est une valeur verrouillée).
pub type Edited = Map<String, Value>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeriesMetadata {
    /// Titre affiché ; vide : le nom tiré du dossier.
    pub title: Option<String>,
    pub alt_titles: Vec<String>,
    pub summary: Option<String>,
    pub authors: Vec<Author>,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub year: Option<i32>,
    pub publisher: Option<String>,
    pub age_rating: Option<String>,
    pub publication_status: Option<PublicationStatus>,
    /// Nombre officiel de tomes (fichiers, puis sources) ; comparé aux tomes présents (1.4e).
    pub volume_count: Option<u32>,
    pub links: Vec<String>,
    /// Page choisie comme couverture ; vide : page 0 du premier tome.
    pub cover_page_id: Option<String>,
    /// Couverture d'une source, gardée par le serveur (`/api/covers/{id}`) ; l'emporte sur la page.
    pub cover_image_id: Option<String>,
    /// Source qui passe en premier pour cette série (« Source principale ») ; vide : l'ordre réglé.
    pub main_source: Option<SourceId>,
    /// Sens de lecture proposé par les fichiers : une suggestion, jamais imposée, pas éditable.
    pub right_to_left: Option<bool>,
}

const SERIES_FIELDS: &[&str] = &[
    "title",
    "alt_titles",
    "summary",
    "authors",
    "genres",
    "tags",
    "year",
    "publisher",
    "age_rating",
    "publication_status",
    "volume_count",
    "links",
    "cover_page_id",
    "cover_image_id",
    "main_source",
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VolumeMetadata {
    pub title: Option<String>,
    /// Numéro écrit dans le fichier : affiché seulement, l'ordre vient du scan (principe 3).
    pub number: Option<String>,
    pub summary: Option<String>,
    pub release_date: Option<String>,
    pub authors: Vec<Author>,
    /// Page choisie comme couverture du tome ; vide : sa page 0.
    pub cover_page_id: Option<String>,
}

const VOLUME_FIELDS: &[&str] = &[
    "title",
    "summary",
    "release_date",
    "authors",
    "cover_page_id",
];

#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Db(#[from] Error),
}

/// Vue des fichiers locaux d'une série nommée `name` (`locals` dans l'ordre de ses tomes).
/// Pour chaque champ : le premier `index.json` qui l'a (il décrit la série), sinon le premier
/// `ComicInfo.xml`, sinon le premier PDF. Titre : celui des fichiers, sinon (plus tard le web, puis) le nom du
/// dossier ; les autres titres, nom du dossier compris, restent cherchables en alternatifs.
fn from_locals(name: &str, locals: &[(MetadataSource, LocalMetadata)]) -> SeriesMetadata {
    let of = |source| locals.iter().filter(move |(s, _)| *s == source);
    let ordered: Vec<&LocalMetadata> = of(MetadataSource::IndexJson)
        .chain(of(MetadataSource::Comicinfo))
        .chain(of(MetadataSource::Pdf))
        .map(|(_, m)| m)
        .collect();
    let text = |f: fn(&LocalMetadata) -> &Option<String>| ordered.iter().find_map(|m| f(m).clone());
    let list = |f: fn(&LocalMetadata) -> &Vec<String>| {
        ordered
            .iter()
            .map(|m| f(m))
            .find(|l| !l.is_empty())
            .cloned()
            .unwrap_or_default()
    };
    let title = text(|m| &m.series);
    let shown = title.as_deref().unwrap_or(name).to_owned();
    let mut alt_titles: Vec<String> = Vec::new();
    let candidates = ordered
        .iter()
        .flat_map(|m| m.series.iter().chain(&m.alt_titles));
    for t in candidates.chain([&name.to_owned()]) {
        let known = |a: &String| a.eq_ignore_ascii_case(t);
        if !t.eq_ignore_ascii_case(&shown) && !alt_titles.iter().any(known) {
            alt_titles.push(t.clone());
        }
    }
    SeriesMetadata {
        title,
        alt_titles,
        summary: text(|m| &m.summary),
        authors: ordered
            .iter()
            .map(|m| &m.authors)
            .find(|a| !a.is_empty())
            .cloned()
            .unwrap_or_default(),
        genres: list(|m| &m.genres),
        tags: list(|m| &m.tags),
        year: ordered
            .iter()
            .find_map(|m| known_date(&m.release_date)?.get(..4)?.parse().ok()),
        publisher: text(|m| &m.publisher),
        age_rating: text(|m| &m.age_rating),
        publication_status: ordered
            .iter()
            .find_map(|m| from_db(m.status.as_deref()?).ok()),
        // Le plus grand : chaque tome a son `<Count>`, celui d'un tome ancien date d'avant la suite.
        volume_count: ordered.iter().filter_map(|m| m.volume_count).max(),
        links: list(|m| &m.links),
        cover_page_id: None,
        cover_image_id: None,
        main_source: None,
        right_to_left: ordered.iter().find_map(|m| m.right_to_left),
    }
}

/// Tags gardés par source : AniList en donne des dizaines, triés du plus au moins pertinent.
/// Seuls AniList et MangaDex en donnent : 10 au plus par série.
const TAGS_PER_SOURCE: usize = 5;

/// Les listes bout à bout, chaque mot une fois (casse ignorée, la première écriture gardée).
fn union<'a>(lists: impl Iterator<Item = &'a [String]>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in lists.flatten() {
        if !out.iter().any(|w| w.eq_ignore_ascii_case(word)) {
            out.push(word.clone());
        }
    }
    out
}

/// Complète la vue des fichiers avec les fiches web liées, `webs` dans l'ordre des sources
/// (Q28 : les fichiers d'abord, puis le web). Titre (retour d'usage du 2026-11-21, remplace Q34) :
/// celui des fichiers, sinon le nom du dossier `name` (à l'affichage) ; une fiche ne donne que
/// l'écriture de ce même nom s'il est tout en minuscules (« one-piece » → « One Piece »), jamais un
/// autre titre : le romaji
/// (« Appurushīdo » pour Appleseed) ou une traduction mot à mot de MangaDex n'est pas le titre
/// français. Ses autres titres restent des titres alternatifs, que la recherche trouve. Résumé : celui des fichiers, sinon dans la
/// langue de l'interface, sinon en anglais, sinon le premier. La langue passe avant la source
/// (lot 10.2) : un résumé français de la dernière source l'emporte sur l'anglais de la première.
/// Les autres titres, les liens, les genres et les tags (5 par source) s'additionnent ; les
/// autres champs vides prennent la première fiche qui les a. `main` : la première fiche est la source principale choisie pour la série ;
/// à langue égale, titre et résumé viennent d'elle d'abord.
fn with_web(
    mut meta: SeriesMetadata,
    name: &str,
    webs: &[WebMetadata],
    lang: &str,
    main: bool,
) -> SeriesMetadata {
    let pick = |texts: fn(&WebMetadata) -> &Vec<Text>, langs: &[&str]| {
        let first = &webs[..webs.len().min(usize::from(main))];
        // Chaque langue voulue dans toutes les fiches (la principale d'abord), puis n'importe laquelle.
        let find = |pool: &[WebMetadata], lang: Option<&str>| {
            pool.iter()
                .flat_map(texts)
                .find(|t| lang.is_none_or(|l| t.lang.as_deref() == Some(l)))
                .map(|t| t.text.clone())
        };
        langs
            .iter()
            .map(|l| Some(*l))
            .chain([None])
            .find_map(|l| find(first, l).or_else(|| find(webs, l)))
    };
    // Un nom écrit avec des majuscules est gardé tel quel (« City Hunter », pas « CITY HUNTER ») ;
    // seul un nom tout en minuscules (« one-piece ») prend l'écriture d'une fiche.
    if meta.title.is_none() && !name.chars().any(char::is_uppercase) {
        let same = normalize(name);
        meta.title = webs
            .iter()
            .flat_map(|w| &w.titles)
            .find(|t| normalize(&t.text) == same)
            .map(|t| t.text.clone());
    }
    let shown = meta.title.clone().unwrap_or_else(|| name.to_owned());
    for t in webs.iter().flat_map(|w| &w.titles) {
        let known = |a: &String| a.eq_ignore_ascii_case(&t.text);
        if !t.text.eq_ignore_ascii_case(&shown)
            && !t.text.eq_ignore_ascii_case(name)
            && !meta.alt_titles.iter().any(known)
        {
            meta.alt_titles.push(t.text.clone());
        }
    }
    if meta.summary.is_none() {
        meta.summary = pick(|w| &w.summaries, &[lang, "en"]);
    }
    let first = |empty: bool, f: fn(&WebMetadata) -> bool| {
        empty.then(|| webs.iter().find(|w| f(w))).flatten()
    };
    if let Some(w) = first(meta.authors.is_empty(), |w| !w.authors.is_empty()) {
        meta.authors = w.authors.clone();
    }
    // Genres et tags s'additionnent : chaque source a son vocabulaire (« Ecchi » chez AniList,
    // absent de MangaDex), la première seule en perdrait.
    if meta.genres.is_empty() {
        meta.genres = union(webs.iter().map(|w| &w.genres[..]));
    }
    if meta.tags.is_empty() {
        meta.tags = union(
            webs.iter()
                .map(|w| &w.tags[..w.tags.len().min(TAGS_PER_SOURCE)]),
        );
    }
    meta.year = meta.year.or_else(|| webs.iter().find_map(|w| w.year));
    meta.publication_status = meta
        .publication_status
        .or_else(|| webs.iter().find_map(|w| from_db(w.status.as_deref()?).ok()));
    meta.volume_count = meta
        .volume_count
        .or_else(|| webs.iter().find_map(|w| w.volume_count));
    for link in webs.iter().flat_map(|w| &w.links) {
        if !meta.links.contains(link) {
            meta.links.push(link.clone());
        }
    }
    meta
}

/// Une date de fichier, sauf janvier 1970 : la date vide d'un outil de création mal convertie
/// (horodatage zéro), vue dans les `ComicInfo.xml` de vrais tomes (Cagaster : 1970-01-21). Filtrée
/// à la fusion, recalculée à chaque démarrage, pour ne pas imposer de rescan.
fn known_date(date: &Option<String>) -> Option<&str> {
    date.as_deref().filter(|d| !d.starts_with("1970-01"))
}

/// Vue d'un tome : son `ComicInfo.xml` ou, pour un PDF, son dictionnaire `Info` (l'`index.json`
/// décrit la série, pas le tome).
fn volume_from_locals(locals: &[(MetadataSource, LocalMetadata)]) -> VolumeMetadata {
    let own = |(s, _): &&(MetadataSource, LocalMetadata)| {
        matches!(s, MetadataSource::Comicinfo | MetadataSource::Pdf)
    };
    let Some((_, m)) = locals.iter().find(own) else {
        return VolumeMetadata::default();
    };
    VolumeMetadata {
        title: m.title.clone(),
        number: m.number.clone(),
        summary: m.summary.clone(),
        release_date: known_date(&m.release_date).map(str::to_owned),
        authors: m.authors.clone(),
        cover_page_id: None,
    }
}

/// `base` recouvert par les champs édités ; une valeur du mauvais type est une erreur.
fn overlay<T: Serialize + DeserializeOwned>(base: T, edited: &Edited) -> Result<T, String> {
    let mut value = serde_json::to_value(base).expect("une structure se sérialise");
    if let Value::Object(fields) = &mut value {
        fields.extend(edited.clone());
    }
    serde_json::from_value(value).map_err(|e| e.to_string())
}

/// Chaque champ de `patch` est édité (donc verrouillé) ; ceux de `unlock` sont rendus aux sources.
fn apply(edited: &mut Edited, patch: Edited, fields: &[&str]) -> Result<(), String> {
    let known = |name: &str| match fields.contains(&name) {
        true => Ok(()),
        false => Err(format!("champ inconnu : {name}")),
    };
    for (name, value) in patch {
        if name == "unlock" {
            let names: Vec<String> = serde_json::from_value(value)
                .map_err(|_| "unlock : liste de noms de champs attendue".to_owned())?;
            for name in names {
                known(&name)?;
                edited.remove(&name);
            }
        } else {
            known(&name)?;
            edited.insert(name, tidy(value));
        }
    }
    Ok(())
}

/// Texte saisi sans espaces autour ; un texte vide vaut `null` (le titre retombe alors sur
/// le nom du dossier au lieu d'afficher une série sans nom), un élément de liste vide disparaît.
fn tidy(value: Value) -> Value {
    match value {
        Value::String(s) if s.trim().is_empty() => Value::Null,
        Value::String(s) => Value::String(s.trim().to_owned()),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(tidy)
                .filter(|v| !v.is_null())
                .collect(),
        ),
        other => other,
    }
}

fn parse_edited(text: Option<&str>) -> Result<Edited, Error> {
    serde_json::from_str(text.unwrap_or("{}")).map_err(|e| Error::Decode(Box::new(e)))
}

fn decode(e: String) -> Error {
    Error::Decode(e.into())
}

fn local(row: &sqlx::sqlite::SqliteRow) -> Result<(MetadataSource, LocalMetadata), Error> {
    let data = serde_json::from_str(row.get("data")).map_err(|e| Error::Decode(Box::new(e)))?;
    Ok((from_db(row.get("source"))?, data))
}

impl Db {
    /// Recalcule la vue fusionnée des séries d'une bibliothèque (toutes si `None`).
    pub async fn refresh_metadata(&self, library: Option<i64>) -> Result<(), Error> {
        self.refresh(library, None).await
    }

    pub(crate) async fn refresh_series_metadata(&self, series: i64) -> Result<(), Error> {
        self.refresh(None, Some(series)).await
    }

    async fn refresh(&self, library: Option<i64>, series: Option<i64>) -> Result<(), Error> {
        macro_rules! filter {
            () => {
                "(?1 IS NULL OR s.library_id = ?1) AND (?2 IS NULL OR s.id = ?2)"
            };
        }
        let settings = self.settings().await?;
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let rows = sqlx::query(concat!(
            "SELECT s.id, s.name, m.edited FROM series s
             LEFT JOIN series_metadata m ON m.series_id = s.id WHERE ",
            filter!()
        ))
        .bind(library)
        .bind(series)
        .fetch_all(&mut *tx)
        .await?;
        let mut locals: HashMap<i64, Vec<(MetadataSource, LocalMetadata)>> = HashMap::new();
        // Ordre des tomes approché par leur numéro puis leur chemin : il ne départage que des
        // fichiers qui se contredisent.
        let sql = concat!(
            "SELECT l.series_id, v.source, v.data FROM file_locations l
             JOIN volume_metadata v ON v.volume_id = l.volume_id
             JOIN series s ON s.id = l.series_id WHERE ",
            filter!(),
            " ORDER BY l.number IS NULL, l.number, l.path"
        );
        for row in sqlx::query(sql)
            .bind(library)
            .bind(series)
            .fetch_all(&mut *tx)
            .await?
        {
            locals
                .entry(row.get("series_id"))
                .or_default()
                .push(local(&row)?);
        }
        let mut webs: HashMap<i64, Vec<(SourceId, WebMetadata)>> = HashMap::new();
        let sql = concat!(
            "SELECT w.series_id, w.source, w.data FROM series_sources w
             JOIN series s ON s.id = w.series_id WHERE w.data IS NOT NULL AND ",
            filter!()
        );
        for row in sqlx::query(sql)
            .bind(library)
            .bind(series)
            .fetch_all(&mut *tx)
            .await?
        {
            let source: SourceId = from_db(row.get("source"))?;
            let data =
                serde_json::from_str(row.get("data")).map_err(|e| Error::Decode(Box::new(e)))?;
            webs.entry(row.get("series_id"))
                .or_default()
                .push((source, data));
        }
        for row in rows {
            let id: i64 = row.get("id");
            let name: &str = row.get("name");
            let base = from_locals(name, locals.get(&id).map_or(&[], Vec::as_slice));
            let edited = parse_edited(row.get("edited"))?;
            // La source principale de la série passe devant l'ordre réglé.
            let main: Option<SourceId> = edited
                .get("main_source")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            let linked = webs.remove(&id).unwrap_or_default();
            // Seulement si elle est liée : une source principale déliée ne pèse plus.
            let main = main.filter(|m| linked.iter().any(|(s, _)| s == m));
            // Une vue par langue de l'interface (Q34) : titre, résumé et ordre des sources.
            let mut views = Vec::new();
            for language in [Language::Fr, Language::En] {
                let order = settings.order_for(language);
                // Une source retirée de l'ordre ne compte plus.
                let mut ranked: Vec<(usize, &SourceId, &WebMetadata)> = linked
                    .iter()
                    .filter_map(|(s, w)| Some((order.iter().position(|o| o == s)?, s, w)))
                    .collect();
                ranked.sort_by_key(|(rank, source, _)| (Some(**source) != main, *rank));
                let webs: Vec<WebMetadata> =
                    ranked.into_iter().map(|(_, _, w)| w.clone()).collect();
                let lang = Settings::code(language);
                let base = with_web(base.clone(), name, &webs, lang, main.is_some());
                let mut merged = overlay(base, &edited).map_err(decode)?;
                // Une couverture choisie disparaît avec sa page (fichier modifié : nouveaux IDs).
                if let Some(page) = &merged.cover_page_id
                    && !page_in_series(&mut tx, page, id).await?
                {
                    merged.cover_page_id = None;
                }
                views.push(merged);
            }
            let [fr, en] = <[SeriesMetadata; 2]>::try_from(views).expect("deux langues");
            sqlx::query(
                "INSERT INTO series_metadata (series_id, merged, merged_en) VALUES (?, ?, ?)
                 ON CONFLICT (series_id) DO UPDATE SET merged = excluded.merged,
                   merged_en = excluded.merged_en",
            )
            .bind(id)
            .bind(serde_json::to_string(&fr).expect("une structure se sérialise"))
            .bind(serde_json::to_string(&en).expect("une structure se sérialise"))
            .execute(&mut *tx)
            .await?;
            // Le statut sert aux filtres : celui de la langue de l'instance.
            let status = match settings.language {
                Some(Language::En) => &en.publication_status,
                _ => &fr.publication_status,
            };
            sqlx::query("UPDATE series SET publication_status = ? WHERE id = ?")
                .bind(status.as_ref().map(to_db))
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await
    }

    /// Modifie les métadonnées d'une série ; `false` si elle n'existe pas.
    pub async fn edit_series(&self, id: i64, patch: Edited) -> Result<bool, EditError> {
        // Lecture et écriture dans une même transaction : deux appareils qui éditent des
        // champs différents en même temps ne s'effacent pas.
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let Some(row) = sqlx::query(
            "SELECT m.edited FROM series s LEFT JOIN series_metadata m ON m.series_id = s.id
             WHERE s.id = ?",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(false);
        };
        let mut edited = parse_edited(row.get("edited"))?;
        // Une seule couverture choisie : une page, ou une image d'une source.
        let (page, image) = (
            patch.contains_key("cover_page_id"),
            patch.contains_key("cover_image_id"),
        );
        apply(&mut edited, patch, SERIES_FIELDS).map_err(EditError::Invalid)?;
        if page != image {
            edited.remove(if page {
                "cover_image_id"
            } else {
                "cover_page_id"
            });
        }
        let check = overlay(SeriesMetadata::default(), &edited).map_err(EditError::Invalid)?;
        if let Some(page) = &check.cover_page_id
            && !page_in_series(&mut tx, page, id).await?
        {
            return Err(EditError::Invalid(format!(
                "la page {page} n'est pas dans cette série"
            )));
        }
        if let Some(cover) = &check.cover_image_id {
            let known = sqlx::query("SELECT 1 FROM covers WHERE id = ?")
                .bind(cover)
                .fetch_optional(&mut *tx)
                .await?;
            if known.is_none() {
                return Err(EditError::Invalid(format!("couverture {cover} inconnue")));
            }
        }
        sqlx::query(
            "INSERT INTO series_metadata (series_id, edited) VALUES (?, ?)
             ON CONFLICT (series_id) DO UPDATE SET edited = excluded.edited",
        )
        .bind(id)
        .bind(Value::Object(edited).to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.refresh(None, Some(id)).await?;
        Ok(true)
    }

    /// Métadonnées fusionnées d'une série et ses champs verrouillés.
    pub(crate) async fn series_metadata(
        &self,
        id: i64,
        language: Language,
    ) -> Result<(SeriesMetadata, Vec<String>), Error> {
        let row = sqlx::query(
            "SELECT edited, CASE WHEN ? = 'en' THEN merged_en ELSE merged END AS merged
             FROM series_metadata WHERE series_id = ?",
        )
        .bind(to_db(&language))
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(Default::default());
        };
        let merged =
            serde_json::from_str(row.get("merged")).map_err(|e| Error::Decode(Box::new(e)))?;
        Ok((
            merged,
            parse_edited(row.get("edited"))?
                .into_iter()
                .map(|(k, _)| k)
                .collect(),
        ))
    }

    /// Modifie les métadonnées d'un tome ; `false` s'il n'existe pas.
    pub async fn edit_volume(&self, id: &VolumeId, patch: Edited) -> Result<bool, EditError> {
        let id = id.to_string();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let Some(row) = sqlx::query(
            "SELECT e.edited FROM volumes v LEFT JOIN volume_edits e ON e.volume_id = v.id
             WHERE v.id = ?",
        )
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(false);
        };
        let mut edited = parse_edited(row.get("edited"))?;
        apply(&mut edited, patch, VOLUME_FIELDS).map_err(EditError::Invalid)?;
        let check = overlay(VolumeMetadata::default(), &edited).map_err(EditError::Invalid)?;
        if let Some(page) = &check.cover_page_id {
            let found = sqlx::query("SELECT 1 FROM pages WHERE id = ? AND volume_id = ?")
                .bind(page)
                .bind(&id)
                .fetch_optional(&mut *tx)
                .await?;
            if found.is_none() {
                return Err(EditError::Invalid(format!(
                    "la page {page} n'est pas dans ce tome"
                )));
            }
        }
        sqlx::query(
            "INSERT INTO volume_edits (volume_id, edited) VALUES (?, ?)
             ON CONFLICT (volume_id) DO UPDATE SET edited = excluded.edited",
        )
        .bind(&id)
        .bind(Value::Object(edited).to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Métadonnées fusionnées d'un tome et ses champs verrouillés.
    /// Titre de chaque tome d'une série qui en a un, par la même fusion que
    /// [`Db::volume_metadata`], en deux requêtes pour toute la série (une série peut compter
    /// des milliers de chapitres).
    pub(crate) async fn volume_titles(
        &self,
        series: i64,
    ) -> Result<HashMap<String, String>, Error> {
        let mut locals: HashMap<String, Vec<(MetadataSource, LocalMetadata)>> = HashMap::new();
        let rows = sqlx::query(
            "SELECT volume_id, source, data FROM volume_metadata
             WHERE volume_id IN (SELECT volume_id FROM file_locations WHERE series_id = ?)",
        )
        .bind(series)
        .fetch_all(&self.pool)
        .await?;
        for row in &rows {
            locals
                .entry(row.get("volume_id"))
                .or_default()
                .push(local(row)?);
        }
        let mut edits: HashMap<String, Edited> = HashMap::new();
        let rows = sqlx::query(
            "SELECT volume_id, edited FROM volume_edits
             WHERE volume_id IN (SELECT volume_id FROM file_locations WHERE series_id = ?)",
        )
        .bind(series)
        .fetch_all(&self.pool)
        .await?;
        for row in &rows {
            edits.insert(row.get("volume_id"), parse_edited(Some(row.get("edited")))?);
        }
        let ids: std::collections::HashSet<String> =
            locals.keys().chain(edits.keys()).cloned().collect();
        let mut titles = HashMap::new();
        for id in ids {
            let base = volume_from_locals(locals.get(&id).map_or(&[][..], Vec::as_slice));
            let merged = overlay(base, edits.get(&id).unwrap_or(&Edited::new())).map_err(decode)?;
            if let Some(title) = merged.title {
                titles.insert(id, title);
            }
        }
        Ok(titles)
    }

    pub(crate) async fn volume_metadata(
        &self,
        id: &str,
    ) -> Result<(VolumeMetadata, Vec<String>), Error> {
        let locals = sqlx::query("SELECT source, data FROM volume_metadata WHERE volume_id = ?")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(local)
            .collect::<Result<Vec<_>, Error>>()?;
        let edited = sqlx::query("SELECT edited FROM volume_edits WHERE volume_id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        let edited = parse_edited(edited.as_ref().map(|r| r.get("edited")))?;
        let merged = overlay(volume_from_locals(&locals), &edited).map_err(decode)?;
        Ok((merged, edited.into_iter().map(|(k, _)| k).collect()))
    }
}

async fn page_in_series(
    conn: &mut sqlx::SqliteConnection,
    page: &str,
    series: i64,
) -> Result<bool, Error> {
    let found = sqlx::query(
        "SELECT 1 FROM pages p JOIN file_locations l ON l.volume_id = p.volume_id
         WHERE p.id = ? AND l.series_id = ?",
    )
    .bind(page)
    .bind(series)
    .fetch_optional(conn)
    .await?;
    Ok(found.is_some())
}

#[cfg(test)]
mod tests;
