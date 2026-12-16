//! Lectures pour l'API : bibliothèques, séries, tomes et pages, dans l'ordre établi par le
//! scan et le parseur. Le lecteur n'infère rien : tout ordre vient d'ici (principe 3).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use shiori_core::{
    Issue, IssueCode, NameKind, PageId, PageStatus, ParsedName, Status, VolumeId,
    compare_entry_names, compare_in_series,
};
use sqlx::Row;
use sqlx::sqlite::SqliteRow;

use crate::reading::visible;
use crate::{
    Db, Error, LibraryKind, Progress, ReadingSettings, SeriesMetadata, Stamp, Viewer,
    VolumeMetadata, from_db, stamp, to_db,
};

#[derive(Debug, Serialize)]
pub struct LibrarySummary {
    pub id: i64,
    pub name: String,
    pub root: String,
    pub kind: LibraryKind,
    pub watch: bool,
    pub series_count: i64,
    pub volume_count: i64,
}

#[derive(Debug, Serialize)]
pub struct SeriesSummary {
    pub id: i64,
    pub library_id: i64,
    /// Titre affiché : le titre des métadonnées, sinon le nom tiré du dossier.
    pub name: String,
    /// Pour la recherche : titres alternatifs et noms des auteurs.
    pub alt_titles: Vec<String>,
    pub authors: Vec<String>,
    /// Genres puis tags, sans doublon : recherche et filtre par tag.
    pub tags: Vec<String>,
    pub volume_count: usize,
    /// Tomes de la série dont la dernière page a été atteinte.
    pub read_count: usize,
    /// Pages de tous ses tomes, et pages lues : un tome fini compte en entier, un tome en cours
    /// jusqu'à la page atteinte. Donne l'avancement de la série, même d'un seul tome (webtoon).
    pub page_count: i64,
    pub pages_read: i64,
    pub reading_status: ReadingStatus,
    pub publication_status: Option<PublicationStatus>,
    pub created_at: String,
    /// Ajout du tome le plus récent, pour Mihon ; absent du JSON.
    #[serde(skip)]
    pub last_added_at: Option<String>,
    /// Dernière page enregistrée dans un tome de la série.
    pub last_read_at: Option<String>,
    /// Mise dans « À lire » par ce compte, à cette date (1.3c) ; `None` sinon.
    pub to_read_at: Option<String>,
    /// Page choisie comme couverture, sinon page 0 du premier tome de la série.
    pub cover_page_id: Option<String>,
    /// Couverture d'une source choisie (`/api/covers/{id}`) : l'emporte sur la page.
    pub cover_image_id: Option<String>,
    /// Tome qu'ouvre « Lire » : voir [`resume`].
    pub resume_volume_id: Option<String>,
    /// Numéros des tomes manquants d'après le nombre officiel : voir [`missing_volumes`] ;
    /// `None` : rien à comparer.
    pub missing_volumes: Option<Vec<u32>>,
}

/// Où en est la lecture d'une série, calculé d'après la progression de ses tomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingStatus {
    /// Aucun tome ouvert.
    Unread,
    InProgress,
    /// Tous les tomes lus jusqu'au bout.
    Read,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublicationStatus {
    Ongoing,
    Completed,
    Hiatus,
    Cancelled,
}

/// Une entrée de « Continuer la lecture » : une par série, voir [`up_next`].
#[derive(Debug, Serialize)]
pub struct ContinueItem {
    pub series_id: i64,
    pub series_name: String,
    pub library_id: i64,
    pub volume: SeriesVolume,
    /// Dernière lecture dans la série : l'ordre de la liste.
    pub updated_at: String,
}

/// Un tome nouveau d'une série suivie (1.3a) : voir [`Db::new_volumes`].
#[derive(Debug, Serialize)]
pub struct NewVolume {
    pub series_id: i64,
    pub series_name: String,
    pub library_id: i64,
    pub volume: SeriesVolume,
    pub added_at: String,
}

#[derive(Debug, Serialize)]
pub struct SeriesDetail {
    pub id: i64,
    pub library_id: i64,
    /// Comme dans [`SeriesSummary`].
    pub name: String,
    pub folder: Option<String>,
    pub metadata: SeriesMetadata,
    /// Champs édités à la main, que les sources ne remplacent plus.
    pub locked: Vec<String>,
    /// Sources web de la série : liées, à confirmer ou en échec.
    pub sources: Vec<crate::SourceState>,
    pub publication_status: Option<PublicationStatus>,
    pub settings: ReadingSettings,
    /// Suivie par ce compte : ses tomes ajoutés apparaissent dans les nouveautés.
    pub followed: bool,
    /// Dans « À lire » pour ce compte (1.3c).
    pub to_read: bool,
    /// Collections partagées qui la contiennent, par nom (1.3d).
    pub collections: Vec<crate::CollectionRef>,
    /// Tome qu'ouvre « Lire » : même règle que dans [`SeriesSummary`].
    pub resume_volume_id: Option<String>,
    /// Comme dans [`SeriesSummary`].
    pub page_count: i64,
    pub pages_read: i64,
    /// Comme dans [`SeriesSummary`] ; le nombre officiel est `metadata.volume_count`.
    pub missing_volumes: Option<Vec<u32>>,
    pub volumes: Vec<SeriesVolume>,
}

/// Un tome dans sa série. Deux copies identiques d'un fichier n'apparaissent qu'une fois.
#[derive(Debug, Clone, Serialize)]
pub struct SeriesVolume {
    pub volume_id: String,
    pub kind: NameKind,
    pub number: Option<f64>,
    pub number_end: Option<f64>,
    pub status: Status,
    pub page_count: i64,
    pub cover_page_id: Option<String>,
    pub file_name: String,
    /// `cbz`, `cbr` ou `pdf`, taille et date d'ajout : pour les autres applications, absents du JSON.
    #[serde(skip)]
    pub format: String,
    #[serde(skip)]
    pub size: i64,
    #[serde(skip)]
    pub added_at: Option<String>,
    /// Rempli seulement dans le détail d'une série.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
    /// Titre du tome (ComicInfo, `index.json` ou édité) ; rempli seulement dans le détail d'une série.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Plus grand nombre officiel de tomes pris en compte : une valeur absurde d'une source ne fait
/// pas calculer des millions de numéros.
const MAX_VOLUMES: u32 = 2000;

/// Numéros de tome de 1 à `count` qu'aucun fichier ne couvre (un fichier « T01-03 » couvre trois
/// numéros ; un numéro décimal, un hors-série, ne compte pas). `None` si le nombre est inconnu ou
/// si aucun fichier n'a de numéro de tome (une série rangée en chapitres ne se compare pas).
pub(crate) fn missing_volumes<'a>(
    count: Option<u32>,
    volumes: impl IntoIterator<Item = &'a SeriesVolume>,
) -> Option<Vec<u32>> {
    let count = count?.min(MAX_VOLUMES);
    let mut present = vec![false; count as usize + 1];
    let mut numbered = false;
    for v in volumes {
        let Some(start) = v
            .number
            .filter(|_| matches!(v.kind, NameKind::Volume | NameKind::Unknown))
        else {
            continue;
        };
        numbered = true;
        let end = v.number_end.unwrap_or(start).min(f64::from(count));
        let mut n = start.ceil().max(1.0);
        while n <= end {
            present[n as usize] = true;
            n += 1.0;
        }
    }
    numbered.then(|| (1..=count).filter(|n| !present[*n as usize]).collect())
}

#[derive(Debug, Serialize)]
pub struct VolumeDetail {
    pub id: String,
    pub size: i64,
    pub format: String,
    pub status: Status,
    pub page_count: i64,
    pub scanned_at: String,
    pub locations: Vec<VolumeLocation>,
    pub issues: Vec<Issue>,
    /// Réglages de sa série (la première par chemin), défaut d'une bibliothèque de manga sinon.
    pub settings: ReadingSettings,
    pub progress: Option<Progress>,
    pub metadata: VolumeMetadata,
    /// Comme dans [`SeriesDetail`].
    pub locked: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct VolumeLocation {
    pub path: String,
    pub library_id: Option<i64>,
    pub series_id: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct PageInfo {
    pub id: String,
    pub ordinal: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub media_type: Option<String>,
    pub status: PageStatus,
}

/// Page trouvée par sa position : voir [`Db::page_at`].
#[derive(Debug, sqlx::FromRow)]
pub struct PageAt {
    pub id: String,
    pub media_type: Option<String>,
}

/// Où lire une page, et de quoi vérifier qu'il s'agit bien d'elle.
#[derive(Debug)]
pub struct PageSource {
    pub volume_id: VolumeId,
    pub status: PageStatus,
    pub media_type: Option<String>,
    pub width: Option<u32>,
    pub archive_index: usize,
    pub entry_name_raw: Vec<u8>,
    pub crc32: u32,
    /// Taille décompressée déclarée par l'archive.
    pub size: u64,
    pub file: PageFile,
}

/// État des fichiers connus du tome d'une page.
#[derive(Debug, PartialEq, Eq)]
pub enum PageFile {
    /// Un emplacement a encore la taille et la date (ns) du scan.
    Ready(PathBuf, (i64, i64)),
    /// Les fichiers existent mais ont changé depuis le scan : il faut rescanner.
    Changed,
    /// Aucun emplacement connu n'existe plus.
    Missing,
}

/// Emplacements rattachés à des séries, avec leur tome et sa couverture.
macro_rules! located_volumes {
    ($filter:literal) => {
        concat!(
            "SELECT l.series_id, l.path, l.kind, l.number, l.number_end, v.id AS volume_id,
                    v.status, v.page_count, v.added_at, v.format, v.size,
                    COALESCE(
                      (SELECT p.id FROM volume_edits e
                       JOIN pages p ON p.id = json_extract(e.edited, '$.cover_page_id')
                                   AND p.volume_id = v.id
                       WHERE e.volume_id = v.id),
                      (SELECT p.id FROM pages p WHERE p.volume_id = v.id AND p.ordinal = 0)
                    ) AS cover
             FROM file_locations l JOIN volumes v ON v.id = l.volume_id
             WHERE ",
            $filter
        )
    };
}

struct Located {
    series_id: i64,
    path: String,
    parsed: ParsedName,
    volume: SeriesVolume,
}

fn located(row: &SqliteRow) -> Result<Located, Error> {
    let path: String = row.get("path");
    let kind = from_db(row.get::<&str, _>("kind"))?;
    let (number, number_end) = (row.get("number"), row.get("number_end"));
    let file_name = path.rsplit('/').next().unwrap_or_default().to_owned();
    Ok(Located {
        series_id: row.get("series_id"),
        parsed: ParsedName {
            folder: None,
            series: String::new(),
            kind,
            number,
            number_end,
        },
        volume: SeriesVolume {
            volume_id: row.get("volume_id"),
            kind,
            number,
            number_end,
            status: from_db(row.get::<&str, _>("status"))?,
            page_count: row.get("page_count"),
            cover_page_id: row.get("cover"),
            file_name,
            format: row.get("format"),
            size: row.get("size"),
            added_at: row.get("added_at"),
            progress: None,
            title: None,
        },
        path,
    })
}

/// Id, bibliothèque et titre affiché des séries, dans la langue `?2` ; à suivre d'un filtre.
macro_rules! series_names {
    () => {
        "SELECT s.id, s.library_id, COALESCE(json_extract(
                  CASE WHEN ?2 = 'en' THEN m.merged_en ELSE m.merged END, '$.title'),
                s.name) AS name
         FROM series s LEFT JOIN series_metadata m ON m.series_id = s.id WHERE "
    };
}

/// Trie dans l'ordre de la série et garde une seule entrée par tome.
fn in_series_order(mut rows: Vec<Located>) -> Vec<Located> {
    rows.sort_by(|a, b| {
        a.series_id
            .cmp(&b.series_id)
            .then_with(|| compare_in_series(&a.parsed, &a.path, &b.parsed, &b.path))
    });
    let mut seen = HashSet::new();
    rows.retain(|r| seen.insert((r.series_id, r.volume.volume_id.clone())));
    rows
}

/// Tomes de chaque série, dans l'ordre de la série.
fn by_series(rows: &[Located]) -> HashMap<i64, Vec<&Located>> {
    let mut out: HashMap<i64, Vec<&Located>> = HashMap::new();
    for row in rows {
        out.entry(row.series_id).or_default().push(row);
    }
    out
}

fn finished(progress: &HashMap<String, Progress>, volume: &Located) -> bool {
    progress
        .get(&volume.volume.volume_id)
        .is_some_and(|p| p.finished)
}

/// Suite de la lecture d'une série (Q24) : le tome ouvert en dernier s'il n'est pas arrêté sur
/// sa dernière page (une relecture compte, même si le tome a déjà été fini), sinon le suivant
/// dans l'ordre qui n'est ni lu ni en erreur. Renvoie aussi la date de cette
/// dernière lecture. `None` si aucun tome n'a été ouvert, ou s'il n'y a pas de suite.
fn up_next<'a>(
    volumes: &[&'a Located],
    progress: &HashMap<String, Progress>,
) -> Option<(&'a Located, String)> {
    let (last, p) = volumes
        .iter()
        .enumerate()
        .filter_map(|(i, v)| progress.get(&v.volume.volume_id).map(|p| (i, p)))
        .max_by(|a, b| a.1.updated_at.cmp(&b.1.updated_at))?;
    if p.ordinal + 1 < p.page_count {
        return Some((volumes[last], p.updated_at.clone()));
    }
    volumes[last + 1..]
        .iter()
        .find(|v| v.volume.status != Status::Error && !finished(progress, v))
        .map(|v| (*v, p.updated_at.clone()))
}

/// Pages lues et pages en tout : un tome fini compte en entier, un tome en cours jusqu'à la
/// page atteinte. Une seule règle pour la liste des séries et leur détail.
fn pages(volumes: &[&Located], progress: &HashMap<String, Progress>) -> (i64, i64) {
    volumes.iter().fold((0, 0), |(read, total), v| {
        let n = v.volume.page_count;
        let done = match progress.get(&v.volume.volume_id) {
            Some(p) if p.finished => n,
            Some(p) => p.ordinal + 1,
            None => 0,
        };
        (read + done, total + n)
    })
}

/// Tome qu'ouvre « Lire » : la suite de la lecture, sinon le premier tome ni lu ni en erreur,
/// sinon (tout est lu) le premier tome, pour relire.
fn resume(volumes: &[&Located], progress: &HashMap<String, Progress>) -> Option<String> {
    up_next(volumes, progress)
        .map(|(v, _)| v)
        .or_else(|| {
            volumes
                .iter()
                .find(|v| v.volume.status != Status::Error && !finished(progress, v))
                .copied()
        })
        .or_else(|| volumes.first().copied())
        .map(|v| v.volume.volume_id.clone())
}

fn by_name(a: &str, b: &str) -> Ordering {
    compare_entry_names(a, a.as_bytes(), b, b.as_bytes())
}

impl Db {
    /// Bibliothèques visibles du compte.
    pub async fn library_summaries(&self, viewer: &Viewer) -> Result<Vec<LibrarySummary>, Error> {
        let rows = sqlx::query(concat!(
            "SELECT b.id, b.name, b.root, b.kind, b.watch,
                    (SELECT COUNT(*) FROM series s WHERE s.library_id = b.id) AS series_count,
                    (SELECT COUNT(DISTINCT l.volume_id) FROM file_locations l
                     WHERE l.library_id = b.id) AS volume_count
             FROM libraries b WHERE ",
            visible!("b.id", "?1", "?2"),
            " ORDER BY b.name, b.id"
        ))
        .bind(viewer.admin)
        .bind(viewer.user)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(LibrarySummary {
                    id: r.get("id"),
                    name: r.get("name"),
                    // Chemin sur le serveur : utile à l'administration seulement.
                    root: match viewer.admin {
                        true => r.get("root"),
                        false => String::new(),
                    },
                    kind: from_db(r.get("kind"))?,
                    watch: r.get("watch"),
                    series_count: r.get("series_count"),
                    volume_count: r.get("volume_count"),
                })
            })
            .collect()
    }

    /// Séries d'une bibliothèque, triées par nom (tri naturel) ; `None` si elle n'existe pas.
    pub async fn series_of(
        &self,
        viewer: &Viewer,
        library_id: i64,
    ) -> Result<Option<Vec<SeriesSummary>>, Error> {
        if sqlx::query(concat!(
            "SELECT 1 FROM libraries b WHERE b.id = ?1 AND ",
            visible!("b.id", "?2", "?3")
        ))
        .bind(library_id)
        .bind(viewer.admin)
        .bind(viewer.user)
        .fetch_optional(&self.pool)
        .await?
        .is_none()
        {
            return Ok(None);
        }
        self.summaries(viewer, Some(library_id)).await.map(Some)
    }

    /// Séries de toutes les bibliothèques, triées par nom (tri naturel).
    pub async fn all_series(&self, viewer: &Viewer) -> Result<Vec<SeriesSummary>, Error> {
        self.summaries(viewer, None).await
    }

    // shortcut: liste complète sans pagination (recherche et filtres côté client), suffisant pour quelques milliers de séries ; paginer et filtrer côté serveur au-delà.
    async fn summaries(
        &self,
        viewer: &Viewer,
        library: Option<i64>,
    ) -> Result<Vec<SeriesSummary>, Error> {
        let series = sqlx::query(concat!(
            "SELECT s.id, s.library_id, s.name, s.publication_status, s.created_at,
                    CASE WHEN ?2 = 'en' THEN m.merged_en ELSE m.merged END AS merged,
                    (SELECT t.added_at FROM to_read t WHERE t.user_id = ?4 AND t.series_id = s.id)
                      AS to_read_at
             FROM series s LEFT JOIN series_metadata m ON m.series_id = s.id
             WHERE (?1 IS NULL OR s.library_id = ?1) AND ",
            visible!("s.library_id", "?3", "?4")
        ))
        .bind(library)
        .bind(to_db(&viewer.language))
        .bind(viewer.admin)
        .bind(viewer.user)
        .fetch_all(&self.pool)
        .await?;
        let rows = sqlx::query(located_volumes!(
            "l.series_id IN (SELECT s.id FROM series s WHERE (?1 IS NULL OR s.library_id = ?1)
             AND (?2 OR s.library_id IN (SELECT library_id FROM user_libraries WHERE user_id = ?3)))"
        ))
        .bind(library)
        .bind(viewer.admin)
        .bind(viewer.user)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(located)
        .collect::<Result<Vec<_>, _>>()?;
        let rows = in_series_order(rows);
        let volumes = by_series(&rows);
        let progress = self.progress_in_libraries(viewer, library).await?;
        let mut out = series
            .iter()
            .map(|s| {
                let id: i64 = s.get("id");
                let meta: SeriesMetadata =
                    serde_json::from_str(s.get::<Option<&str>, _>("merged").unwrap_or("{}"))
                        .map_err(|e| Error::Decode(Box::new(e)))?;
                let vols = volumes.get(&id).map_or(&[][..], Vec::as_slice);
                let read_count = vols.iter().filter(|v| finished(&progress, v)).count();
                let (pages_read, page_count) = pages(vols, &progress);
                let read_at = vols
                    .iter()
                    .filter_map(|v| progress.get(&v.volume.volume_id))
                    .map(|p| &p.updated_at)
                    .max();
                // Un tome sans page (illisible) ne peut pas être lu : il ne retient pas la série.
                let readable = vols.iter().filter(|v| v.volume.page_count > 0).count();
                let reading_status = match read_at {
                    None => ReadingStatus::Unread,
                    Some(_) if read_count >= readable => ReadingStatus::Read,
                    Some(_) => ReadingStatus::InProgress,
                };
                Ok(SeriesSummary {
                    id,
                    library_id: s.get("library_id"),
                    name: meta.title.unwrap_or_else(|| s.get("name")),
                    alt_titles: meta.alt_titles,
                    authors: meta.authors.into_iter().map(|a| a.name).collect(),
                    tags: {
                        let mut tags = meta.genres;
                        for tag in meta.tags {
                            if !tags.contains(&tag) {
                                tags.push(tag);
                            }
                        }
                        tags
                    },
                    volume_count: vols.len(),
                    read_count,
                    page_count,
                    pages_read,
                    reading_status,
                    publication_status: s
                        .get::<Option<&str>, _>("publication_status")
                        .map(from_db)
                        .transpose()?,
                    created_at: s.get("created_at"),
                    last_added_at: vols.iter().filter_map(|v| v.volume.added_at.clone()).max(),
                    last_read_at: read_at.cloned(),
                    to_read_at: s.get("to_read_at"),
                    cover_image_id: meta.cover_image_id,
                    cover_page_id: meta
                        .cover_page_id
                        .or_else(|| vols.first().and_then(|r| r.volume.cover_page_id.clone())),
                    resume_volume_id: resume(vols, &progress),
                    missing_volumes: missing_volumes(
                        meta.volume_count,
                        vols.iter().map(|v| &v.volume),
                    ),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        out.sort_by(|a, b| by_name(&a.name, &b.name).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    /// « Continuer la lecture » : la suite de chaque série commencée ([`up_next`]), de la
    /// lecture la plus récente à la plus ancienne.
    pub async fn continue_reading(
        &self,
        viewer: &Viewer,
        limit: usize,
    ) -> Result<Vec<ContinueItem>, Error> {
        // Séries dont le compte `?1` a ouvert au moins un tome.
        macro_rules! started {
            () => {
                "(SELECT l2.series_id FROM file_locations l2
                  JOIN reading_progress r ON r.volume_id = l2.volume_id AND r.user_id = ?1)"
            };
        }
        let series = sqlx::query(concat!(
            series_names!(),
            visible!("s.library_id", "?3", "?1"),
            " AND s.id IN ",
            started!()
        ))
        .bind(viewer.user)
        .bind(to_db(&viewer.language))
        .bind(viewer.admin)
        .fetch_all(&self.pool)
        .await?;
        let rows = sqlx::query(concat!(located_volumes!("l.series_id IN "), started!()))
            .bind(viewer.user)
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(located)
            .collect::<Result<Vec<_>, _>>()?;
        let rows = in_series_order(rows);
        let volumes = by_series(&rows);
        let progress = self.progress_in_libraries(viewer, None).await?;
        let mut out: Vec<ContinueItem> = series
            .iter()
            .filter_map(|s| {
                let id: i64 = s.get("id");
                let (next, updated_at) = up_next(volumes.get(&id)?, &progress)?;
                Some(ContinueItem {
                    series_id: id,
                    series_name: s.get("name"),
                    library_id: s.get("library_id"),
                    volume: SeriesVolume {
                        progress: progress.get(&next.volume.volume_id).cloned(),
                        ..next.volume.clone()
                    },
                    updated_at,
                })
            })
            .collect();
        out.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then(a.series_id.cmp(&b.series_id))
        });
        out.truncate(limit);
        Ok(out)
    }

    /// Nouveautés du compte (Q72) : tomes des séries qu'il suit et voit, ajoutés après le
    /// dernier « Tout marquer comme vu » (ou le suivi) et qu'il n'a jamais ouverts (même si leur
    /// progression a été effacée depuis). Les séries
    /// viennent de la plus récemment complétée à la plus ancienne, chacune dans son ordre.
    pub async fn new_volumes(&self, viewer: &Viewer) -> Result<Vec<NewVolume>, Error> {
        let rows = sqlx::query(located_volumes!(
            "(?2 OR l.library_id IN (SELECT library_id FROM user_libraries WHERE user_id = ?1))
             AND EXISTS (SELECT 1 FROM series_follows f WHERE f.user_id = ?1
                         AND f.series_id = l.series_id AND v.added_at > f.seen_at)
             AND NOT EXISTS (SELECT 1 FROM reading_progress r
                             WHERE r.user_id = ?1 AND r.volume_id = v.id)
             AND NOT EXISTS (SELECT 1 FROM volumes_opened o
                             WHERE o.user_id = ?1 AND o.volume_id = v.id)"
        ))
        .bind(viewer.user)
        .bind(viewer.admin)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(located)
        .collect::<Result<Vec<_>, _>>()?;
        let names: HashMap<i64, (i64, String)> = sqlx::query(concat!(
            series_names!(),
            "s.id IN (SELECT series_id FROM series_follows WHERE user_id = ?1)"
        ))
        .bind(viewer.user)
        .bind(to_db(&viewer.language))
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|r| (r.get("id"), (r.get("library_id"), r.get("name"))))
        .collect();
        let rows = in_series_order(rows);
        let mut latest: HashMap<i64, &str> = HashMap::new();
        for r in &rows {
            let at = r.volume.added_at.as_deref().unwrap_or_default();
            let e = latest.entry(r.series_id).or_default();
            *e = (*e).max(at);
        }
        let mut out: Vec<NewVolume> = rows
            .iter()
            .filter_map(|r| {
                let (library_id, name) = names.get(&r.series_id)?;
                Some(NewVolume {
                    series_id: r.series_id,
                    series_name: name.clone(),
                    library_id: *library_id,
                    volume: r.volume.clone(),
                    added_at: r.volume.added_at.clone()?,
                })
            })
            .collect();
        // Tri stable : l'ordre de la série tient à l'intérieur de chaque série.
        out.sort_by(|a, b| {
            latest[&b.series_id]
                .cmp(latest[&a.series_id])
                .then(a.series_id.cmp(&b.series_id))
        });
        Ok(out)
    }

    pub async fn series_detail(
        &self,
        viewer: &Viewer,
        id: i64,
    ) -> Result<Option<SeriesDetail>, Error> {
        if !self.series_visible(viewer, id).await? {
            return Ok(None);
        }
        let Some(series) = sqlx::query(
            "SELECT library_id, name, folder, publication_status FROM series WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        let mut progress = self.progress_in_series(viewer, id).await?;
        let rows = sqlx::query(located_volumes!("l.series_id = ?"))
            .bind(id)
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(located)
            .collect::<Result<Vec<_>, _>>()?;
        let rows = in_series_order(rows);
        let all: Vec<&Located> = rows.iter().collect();
        let resume_volume_id = resume(&all, &progress);
        let (pages_read, page_count) = pages(&all, &progress);
        let (metadata, locked) = self.series_metadata(id, viewer.language).await?;
        let metadata_count = metadata.volume_count;
        let settings = self.series_settings(viewer, id).await?.unwrap_or_default();
        let mut titles = self.volume_titles(id).await?;
        Ok(Some(SeriesDetail {
            id,
            library_id: series.get("library_id"),
            name: metadata.title.clone().unwrap_or_else(|| series.get("name")),
            folder: series.get("folder"),
            metadata,
            locked,
            sources: self.source_states(id).await?,
            publication_status: series
                .get::<Option<&str>, _>("publication_status")
                .map(from_db)
                .transpose()?,
            settings,
            followed: self.followed(viewer, id).await?,
            to_read: self.in_to_read(viewer, id).await?,
            collections: self.series_collections(id).await?,
            resume_volume_id,
            page_count,
            pages_read,
            missing_volumes: missing_volumes(metadata_count, rows.iter().map(|r| &r.volume)),
            volumes: rows
                .into_iter()
                .map(|r| SeriesVolume {
                    progress: progress.remove(&r.volume.volume_id),
                    title: titles.remove(&r.volume.volume_id),
                    ..r.volume
                })
                .collect(),
        }))
    }

    pub async fn volume_detail(
        &self,
        viewer: &Viewer,
        volume: &VolumeId,
    ) -> Result<Option<VolumeDetail>, Error> {
        if !self.volume_visible(viewer, volume).await? {
            return Ok(None);
        }
        let id = volume.to_string();
        let Some(v) = sqlx::query(
            "SELECT size, format, status, page_count, scanned_at FROM volumes WHERE id = ?",
        )
        .bind(&id)
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        // Un lecteur ne voit que les emplacements de ses bibliothèques.
        let locations = sqlx::query(concat!(
            "SELECT path, library_id, series_id FROM file_locations WHERE volume_id = ?1 AND ",
            visible!("library_id", "?2", "?3"),
            " ORDER BY path"
        ))
        .bind(&id)
        .bind(viewer.admin)
        .bind(viewer.user)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|r| VolumeLocation {
            path: r.get("path"),
            library_id: r.get("library_id"),
            series_id: r.get("series_id"),
        })
        .collect();
        let issues = sqlx::query(
            "SELECT code, entry_name, message FROM scan_issues WHERE volume_id = ? ORDER BY id",
        )
        .bind(&id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|r| {
            let code: IssueCode = from_db(r.get("code"))?;
            Ok(Issue {
                code,
                severity: code.severity(),
                entry: r.get("entry_name"),
                message: r.get("message"),
            })
        })
        .collect::<Result<_, Error>>()?;
        let settings = self.volume_settings(viewer, &id).await?;
        let progress = self.progress(viewer, volume).await?;
        let (metadata, locked) = self.volume_metadata(&id).await?;
        Ok(Some(VolumeDetail {
            id,
            size: v.get("size"),
            format: v.get("format"),
            status: from_db(v.get::<&str, _>("status"))?,
            page_count: v.get("page_count"),
            scanned_at: v.get("scanned_at"),
            locations,
            issues,
            settings,
            progress,
            metadata,
            locked,
        }))
    }

    /// Page et fichier où la lire ; `None` si l'ID est inconnu ou le tome invisible du compte.
    /// Les `count` pages lisibles qui suivent `id` dans son tome, dans l'ordre de lecture (rendu
    /// anticipé, lot 10.4) ; la visibilité est celle de la page demandée, vérifiée par l'appelant.
    pub async fn next_pages(&self, id: &PageId, count: i64) -> Result<Vec<PageId>, Error> {
        sqlx::query_scalar::<_, String>(
            "SELECT n.id FROM pages p JOIN pages n ON n.volume_id = p.volume_id
             WHERE p.id = ? AND n.ordinal > p.ordinal AND n.status = 'ok'
             ORDER BY n.ordinal LIMIT ?",
        )
        .bind(id.to_string())
        .bind(count)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(|id| id.parse().map_err(|e| Error::Decode(Box::new(e))))
        .collect()
    }

    /// Où lire un tome : le premier emplacement resté tel que scanné. La visibilité est vérifiée
    /// par l'appelant.
    pub async fn volume_file(&self, volume: &VolumeId) -> Result<PageFile, Error> {
        let locations = sqlx::query(
            "SELECT path, size, mtime_ns FROM file_locations WHERE volume_id = ? ORDER BY path",
        )
        .bind(volume.to_string())
        .fetch_all(&self.pool)
        .await?;
        let locations: Vec<(PathBuf, Stamp)> = locations
            .iter()
            .map(|l| {
                let path = PathBuf::from(l.get::<String, _>("path"));
                (path, (l.get("size"), l.get("mtime_ns")))
            })
            .collect();
        // Un `stat` sur un NAS lent bloquerait un fil de tokio, donc toute l'API.
        tokio::task::spawn_blocking(move || {
            let mut file = PageFile::Missing;
            for (path, known) in locations {
                match stamp(&path) {
                    Some(found) if found == known => return PageFile::Ready(path, found),
                    Some(_) => file = PageFile::Changed,
                    None => {}
                }
            }
            file
        })
        .await
        .map_err(|e| Error::Io(std::io::Error::other(e)))
    }

    pub async fn page_source(
        &self,
        viewer: &Viewer,
        id: &PageId,
    ) -> Result<Option<PageSource>, Error> {
        let Some(page) = sqlx::query(
            "SELECT volume_id, status, media_type, width, archive_index, entry_name_raw, crc32, size
             FROM pages WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        if !self
            .volume_visible_str(viewer, page.get("volume_id"))
            .await?
        {
            return Ok(None);
        }
        let volume_id = super::from_hex(page.get("volume_id"))?;
        let file = self.volume_file(&volume_id).await?;
        Ok(Some(PageSource {
            volume_id,
            status: from_db(page.get::<&str, _>("status"))?,
            media_type: page.get("media_type"),
            width: page.get("width"),
            archive_index: page.get::<i64, _>("archive_index") as usize,
            entry_name_raw: page.get("entry_name_raw"),
            crc32: page.get("crc32"),
            size: page.get::<i64, _>("size") as u64,
            file,
        }))
    }

    /// Page à cette position (à partir de 0). La visibilité n'est pas vérifiée ici : l'image l'est.
    pub async fn page_at(&self, volume: &VolumeId, ordinal: i64) -> Result<Option<PageAt>, Error> {
        sqlx::query_as("SELECT id, media_type FROM pages WHERE volume_id = ? AND ordinal = ?")
            .bind(volume.to_string())
            .bind(ordinal)
            .fetch_optional(&self.pool)
            .await
    }

    /// Pages d'un tome par ordinal ; `None` si le tome n'existe pas.
    pub async fn pages_of(
        &self,
        viewer: &Viewer,
        id: &VolumeId,
    ) -> Result<Option<Vec<PageInfo>>, Error> {
        if !self.volume_visible(viewer, id).await? {
            return Ok(None);
        }
        let id = id.to_string();
        let rows = sqlx::query(
            "SELECT id, ordinal, width, height, media_type, status FROM pages
             WHERE volume_id = ? ORDER BY ordinal",
        )
        .bind(&id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(PageInfo {
                    id: r.get("id"),
                    ordinal: r.get("ordinal"),
                    width: r.get("width"),
                    height: r.get("height"),
                    media_type: r.get("media_type"),
                    status: from_db(r.get::<&str, _>("status"))?,
                })
            })
            .collect::<Result<_, Error>>()
            .map(Some)
    }
}

#[cfg(test)]
mod tests;
