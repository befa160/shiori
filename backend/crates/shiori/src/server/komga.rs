//! Compatibilité avec Mihon (1.6c) : sous `/api/komga`, la partie de l'API REST de Komga que
//! l'extension « Komga » de Mihon et son suivi utilisent, écrite d'après leurs requêtes. « Au
//! mieux » (Q93) : hors de la promesse de stabilité de l'API. Jeton d'API en `X-API-Key`.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};
use shiori_db::{
    Collection, Language, PublicationStatus, ReadingStatus, SeriesDetail, SeriesSummary,
    SeriesVolume,
};
use shiori_meta::normalize;

use super::auth::Me;
use super::images::{ImageQuery, cover, page_image};
use super::opds::{PER_PAGE, found, media_type, volume_label};
use super::series::series_or_404;
use super::{ApiError, ApiResult, App, int_id, invalid_body, invalid_query, volume_id};

pub(super) async fn libraries(State(app): State<Arc<App>>, Me(me): Me) -> ApiResult<Value> {
    let libraries = app.db.library_summaries(&me).await?;
    let libraries = libraries.iter();
    Ok(Json(
        libraries
            .map(|l| json!({ "id": l.id.to_string(), "name": l.name }))
            .collect(),
    ))
}

pub(super) async fn collections(State(app): State<Arc<App>>, Me(me): Me) -> ApiResult<Value> {
    let collections = app.db.collections(&me).await?;
    let content = collections.iter().map(|c| {
        json!({
            "id": c.id.to_string(),
            "name": c.name,
            "ordered": false,
            "seriesIds": c.series_ids.iter().map(i64::to_string).collect::<Vec<_>>(),
            "createdDate": "",
            "lastModifiedDate": "",
            "filtered": false,
        })
    });
    Ok(Json(whole(content.collect())))
}

/// Genres et tags ensemble, comme dans nos filtres.
pub(super) async fn genres(State(app): State<Arc<App>>, Me(me): Me) -> ApiResult<BTreeSet<String>> {
    let series = app.db.all_series(&me).await?;
    Ok(Json(series.into_iter().flat_map(|s| s.tags).collect()))
}

pub(super) async fn authors(State(app): State<Arc<App>>, Me(me): Me) -> ApiResult<Value> {
    let series = app.db.all_series(&me).await?;
    let names: BTreeSet<String> = series.into_iter().flat_map(|s| s.authors).collect();
    let names = names.into_iter();
    Ok(Json(
        names
            .map(|name| json!({ "name": name, "role": "author" }))
            .collect(),
    ))
}

/// Ce que Shiori n'a pas (éditeurs) ou donne ailleurs (tags) : le filtre n'apparaît pas.
pub(super) async fn none() -> Json<Value> {
    Json(json!([]))
}

/// Shiori n'a pas de listes de lecture.
pub(super) async fn read_lists() -> Json<Value> {
    Json(whole(Vec::new()))
}

#[derive(Deserialize)]
pub(super) struct ListQuery {
    /// À partir de 0.
    #[serde(default)]
    page: usize,
    /// `champ,asc` ou `champ,desc`.
    sort: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Search {
    #[serde(default)]
    condition: Condition,
    full_text_search: Option<String>,
}

/// Un filtre de Mihon : un seul champ rempli par condition. Un champ inconnu est ignoré, pour
/// qu'une nouveauté de l'extension ne vide pas toute la liste.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Condition {
    all_of: Option<Vec<Condition>>,
    any_of: Option<Vec<Condition>>,
    library_id: Option<Is<String>>,
    collection_id: Option<Is<String>>,
    read_status: Option<Is<String>>,
    series_status: Option<Is<String>>,
    genre: Option<Is<String>>,
    author: Option<Is<Named>>,
}

#[derive(Deserialize)]
struct Is<T> {
    value: T,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

impl Condition {
    fn accepts(&self, s: &SeriesSummary, collections: &[Collection]) -> bool {
        let is = |wanted: &Option<Is<String>>, test: &dyn Fn(&str) -> bool| {
            wanted.as_ref().is_none_or(|w| test(&w.value))
        };
        let read = match s.reading_status {
            ReadingStatus::Unread => "UNREAD",
            ReadingStatus::InProgress => "IN_PROGRESS",
            ReadingStatus::Read => "READ",
        };
        self.all_of
            .iter()
            .flatten()
            .all(|c| c.accepts(s, collections))
            && self
                .any_of
                .as_ref()
                .is_none_or(|any| any.iter().any(|c| c.accepts(s, collections)))
            && is(&self.library_id, &|id| id == s.library_id.to_string())
            && is(&self.collection_id, &|id| {
                let mut all = collections.iter();
                all.any(|c| c.id.to_string() == id && c.series_ids.contains(&s.id))
            })
            && is(&self.read_status, &|status| status == read)
            && is(&self.series_status, &|status| {
                status == publication(s.publication_status)
            })
            && is(&self.genre, &|genre| s.tags.iter().any(|t| t == genre))
            && self
                .author
                .as_ref()
                .is_none_or(|a| s.authors.contains(&a.value.name))
    }
}

fn publication(status: Option<PublicationStatus>) -> &'static str {
    match status {
        Some(PublicationStatus::Ongoing) => "ONGOING",
        Some(PublicationStatus::Completed) => "ENDED",
        Some(PublicationStatus::Hiatus) => "HIATUS",
        Some(PublicationStatus::Cancelled) => "ABANDONED",
        None => "",
    }
}

/// Liste, recherche et filtres de Mihon.
pub(super) async fn series_list(
    State(app): State<Arc<App>>,
    Me(me): Me,
    query: Result<Query<ListQuery>, QueryRejection>,
    body: Result<Json<Search>, JsonRejection>,
) -> ApiResult<Value> {
    let Query(query) = query.map_err(invalid_query)?;
    let Json(search) = body.map_err(invalid_body)?;
    let collections = app.db.collections(&me).await?;
    let mut list = app.db.all_series(&me).await?;
    list.retain(|s| search.condition.accepts(s, &collections));
    if let Some(text) = &search.full_text_search {
        // Les `\` qui protègent la syntaxe de recherche de Komga partent avec la ponctuation.
        let wanted = normalize(text);
        list.retain(|s| found(s, &wanted));
    }
    sort(&mut list, query.sort.as_deref().unwrap_or_default(), hour());
    let total = list.len();
    let content = list
        .iter()
        .skip(query.page.saturating_mul(PER_PAGE))
        .take(PER_PAGE)
        .map(summary)
        .collect();
    Ok(Json(page(content, query.page, PER_PAGE, total)))
}

/// Heures depuis 1970 : le mélange de « Random » tient le temps de faire défiler ses pages.
fn hour() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |d| d.as_secs() / 3600)
}

/// Trie une liste déjà dans l'ordre des titres.
fn sort(list: &mut [SeriesSummary], wanted: &str, seed: u64) {
    let (field, direction) = wanted.split_once(',').unwrap_or((wanted, "asc"));
    match field {
        "createdDate" => list.sort_by(|a, b| a.created_at.cmp(&b.created_at)),
        "lastModifiedDate" => list.sort_by(|a, b| updated(a).cmp(updated(b))),
        "random" => list.sort_by_cached_key(|s| {
            let mut hasher = DefaultHasher::new();
            (seed, s.id).hash(&mut hasher);
            hasher.finish()
        }),
        _ => {}
    }
    if direction == "desc" {
        list.reverse();
    }
}

/// Arrivée du dernier tome ajouté, sinon de la série.
fn updated(s: &SeriesSummary) -> &str {
    s.last_added_at.as_deref().unwrap_or(&s.created_at)
}

/// Page de résultats de Komga.
fn page(content: Vec<Value>, number: usize, size: usize, total: usize) -> Value {
    let pages = total.div_ceil(size.max(1));
    json!({
        "empty": content.is_empty(),
        "first": number == 0,
        "last": number + 1 >= pages,
        "number": number,
        "numberOfElements": content.len(),
        "size": size,
        "totalElements": total,
        "totalPages": pages,
        "content": content,
    })
}

/// Tout en une page (`unpaged=true`).
fn whole(content: Vec<Value>) -> Value {
    let total = content.len();
    page(content, 0, total, total)
}

/// Une série, avec les champs que l'extension exige même quand elle ne s'en sert pas.
fn series_json(id: i64, library: i64, name: &str, dates: (&str, &str), books: usize) -> Value {
    let (created, updated) = dates;
    json!({
        "id": id.to_string(),
        "libraryId": library.to_string(),
        "name": name,
        "created": created,
        "lastModified": updated,
        "fileLastModified": updated,
        "booksCount": books,
        "metadata": {
            "status": "",
            "created": created,
            "lastModified": updated,
            "title": name,
            "titleSort": name,
            "summary": "",
            "readingDirection": "",
            "publisher": "",
            "ageRating": null,
            "language": "",
            "genres": [],
            "tags": [],
            "totalBookCount": null,
            "summaryLock": false,
            "readingDirectionLock": false,
            "publisherLock": false,
            "ageRatingLock": false,
            "languageLock": false,
            "genresLock": false,
            "tagsLock": false,
        },
        "booksMetadata": {
            "authors": [],
            "tags": [],
            "releaseDate": null,
            "summary": "",
            "summaryNumber": "",
            "created": created,
            "lastModified": updated,
        },
    })
}

fn summary(s: &SeriesSummary) -> Value {
    let dates = (s.created_at.as_str(), updated(s));
    let mut out = series_json(s.id, s.library_id, &s.name, dates, s.volume_count);
    out["metadata"]["status"] = publication(s.publication_status).into();
    out["metadata"]["genres"] = json!(s.tags);
    out
}

/// Fiche d'une série : résumé, auteurs, état, et le compte de ses tomes lus.
pub(super) async fn series(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let s = series_or_404(&app, &me, int_id(&id)?).await?;
    let books = readable(&s);
    let meta = &s.metadata;
    let mut authors = Vec::new();
    for a in &meta.authors {
        // Rôle inconnu : auteur.
        if a.story || !a.art {
            authors.push(json!({ "name": a.name, "role": "writer" }));
        }
        if a.art {
            authors.push(json!({ "name": a.name, "role": "penciller" }));
        }
    }
    let dates = ("", "");
    let mut out = series_json(s.id, s.library_id, &s.name, dates, books.len());
    out["metadata"]["status"] = publication(s.publication_status).into();
    out["metadata"]["summary"] = json!(meta.summary.as_deref().unwrap_or_default());
    out["metadata"]["genres"] = json!(meta.genres);
    out["metadata"]["tags"] = json!(meta.tags);
    out["metadata"]["totalBookCount"] = json!(meta.volume_count);
    out["booksMetadata"]["authors"] = json!(authors);
    for (name, count) in counts(&books) {
        out[name] = count.into();
    }
    Ok(Json(out))
}

/// Tomes montrés à Mihon, avec leur numéro chez lui. Un tome sans page (fichier illisible) n'y
/// est pas : il ne pourrait être ni ouvert ni lu.
fn readable(s: &SeriesDetail) -> Vec<(&SeriesVolume, f32)> {
    let volumes: Vec<_> = s.volumes.iter().filter(|v| v.page_count > 0).collect();
    let numbers = numbers(&volumes);
    volumes.into_iter().zip(numbers).collect()
}

/// Numéro de chaque tome pour Mihon, qui n'envoie que le plus grand numéro lu : ils doivent être
/// distincts, croissants et non nuls. Sinon (tomes et chapitres mêlés, hors-série sans numéro,
/// tome 0), la position dans la série.
fn numbers(volumes: &[&SeriesVolume]) -> Vec<f32> {
    let own: Option<Vec<f32>> = volumes.iter().map(|v| v.number.map(|n| n as f32)).collect();
    own.filter(|n| n.first().is_some_and(|n| *n > 0.0) && n.is_sorted_by(|a, b| a < b))
        .unwrap_or_else(|| (1..=volumes.len()).map(|i| i as f32).collect())
}

fn finished(v: &SeriesVolume) -> bool {
    v.progress.as_ref().is_some_and(|p| p.finished)
}

fn counts(books: &[(&SeriesVolume, f32)]) -> [(&'static str, usize); 4] {
    let count =
        |test: &dyn Fn(&SeriesVolume) -> bool| books.iter().filter(|(v, _)| test(v)).count();
    [
        ("booksCount", books.len()),
        ("booksReadCount", count(&finished)),
        ("booksUnreadCount", count(&|v| v.progress.is_none())),
        (
            "booksInProgressCount",
            count(&|v| v.progress.is_some() && !finished(v)),
        ),
    ]
}

/// Tomes d'une série : les « chapitres » de Mihon.
pub(super) async fn books(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let s = series_or_404(&app, &me, int_id(&id)?).await?;
    let books = readable(&s);
    let books = books.iter().map(|(v, n)| book(&s, v, *n, me.language));
    Ok(Json(whole(books.collect())))
}

fn book(s: &SeriesDetail, v: &SeriesVolume, number: f32, language: Language) -> Value {
    json!({
        "id": v.volume_id,
        "seriesId": s.id.to_string(),
        "seriesTitle": s.name,
        "name": v.file_name,
        "number": number,
        "created": v.added_at,
        "lastModified": v.added_at,
        "fileLastModified": v.added_at.as_deref().unwrap_or_default(),
        "sizeBytes": v.size,
        "size": size(v.size, language),
        "media": {
            "status": "READY",
            "mediaType": media_type(&v.format),
            "pagesCount": v.page_count,
        },
        "metadata": {
            "title": v.title.clone().unwrap_or_else(|| volume_label(v, language)),
            "summary": "",
            // Affiché devant le titre : le vrai numéro, même quand le tri suit la position.
            "number": v.number.unwrap_or(f64::from(number)).to_string(),
            "numberSort": number,
            "releaseDate": null,
            "authors": [],
            "tags": [],
            "titleLock": false,
            "summaryLock": false,
            "numberLock": false,
            "numberSortLock": false,
            "releaseDateLock": false,
            "authorsLock": false,
            "tagsLock": false,
        },
    })
}

fn size(bytes: i64, language: Language) -> String {
    let mib = format!("{:.1}", bytes as f64 / 1_048_576.0);
    match language {
        Language::Fr => format!("{} Mio", mib.replace('.', ",")),
        Language::En => format!("{mib} MiB"),
    }
}

/// Pages d'un tome, numérotées à partir de 1 (Q92).
pub(super) async fn pages(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let pages = app
        .db
        .pages_of(&me, &volume_id(&id)?)
        .await?
        .ok_or_else(|| ApiError::not_found("tome"))?;
    let pages = pages.iter().map(|p| {
        let media_type = match p.media_type.as_deref() {
            // Servi en JPEG par [`page_file`]. Une page illisible répondra par son erreur.
            Some("image/bmp") | None => "image/jpeg",
            Some(media_type) => media_type,
        };
        json!({ "number": p.ordinal + 1, "fileName": p.id, "mediaType": media_type })
    });
    Ok(Json(pages.collect()))
}

/// Image d'une page : l'originale, et les mêmes erreurs que dans le lecteur.
pub(super) async fn page_file(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path((id, number)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let (volume, number) = (volume_id(&id)?, int_id(&number)?);
    let page = app.db.page_at(&volume, number.saturating_sub(1)).await?;
    let page = page.ok_or_else(|| ApiError::not_found("page"))?;
    // Un BMP n'est pas montré partout : réencodé à sa taille.
    let query = match page.media_type.as_deref() {
        Some("image/bmp") => jpeg("2048"),
        _ => ImageQuery::default(),
    };
    let image = page_image(State(app), Me(me), Path(page.id), Ok(Query(query)), headers);
    Ok(revalidated(image.await?))
}

/// Couverture d'une série : celle choisie, sinon celle de son premier tome.
pub(super) async fn thumbnail(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let s = series_or_404(&app, &me, int_id(&id)?).await?;
    let query = Ok(Query(jpeg("480")));
    let first = s.volumes.into_iter().next().and_then(|v| v.cover_page_id);
    let image = match (
        s.metadata.cover_image_id,
        s.metadata.cover_page_id.or(first),
    ) {
        (Some(id), _) => cover(State(app), Me(me), Path(id), query, headers).await?,
        (None, Some(id)) => page_image(State(app), Me(me), Path(id), query, headers).await?,
        (None, None) => return Err(ApiError::not_found("couverture")),
    };
    Ok(revalidated(image))
}

fn jpeg(width: &str) -> ImageQuery {
    ImageQuery {
        w: Some(width.into()),
        f: Some("jpeg".into()),
    }
}

/// Ces adresses ne portent pas l'identité de l'image (principe 2) : l'ETag est revérifié.
fn revalidated(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-cache"),
    );
    response
}

/// Où en est la série : compteurs, et numéro du dernier tome lu sans trou depuis le début.
pub(super) async fn progress(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let s = series_or_404(&app, &me, int_id(&id)?).await?;
    let books = readable(&s);
    let read = books.iter().take_while(|(v, _)| finished(v)).last();
    let mut out = json!({
        // En 64 bits depuis 32, comme Mihon lit ses numéros de chapitre : il les compare.
        "lastReadContinuousNumberSort": read.map_or(0.0, |(_, n)| f64::from(*n)),
        "maxNumberSort": books.last().map_or(0.0, |(_, n)| *n),
    });
    for (name, count) in counts(&books) {
        out[name] = count.into();
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LastRead {
    last_book_number_sort_read: f64,
}

/// Mihon n'envoie que le plus grand numéro lu : ce tome et les précédents sont lus (Q91). Rien ne
/// redevient non lu, et un tome déjà lu garde sa date et sa page (relecture en cours).
pub(super) async fn save_progress(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path(id): Path<String>,
    body: Result<Json<LastRead>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(LastRead {
        last_book_number_sort_read: last,
    }) = body.map_err(invalid_body)?;
    let id = int_id(&id)?;
    let s = series_or_404(&app, &me, id).await?;
    let books = readable(&s);
    let read: Vec<&str> = books
        .iter()
        .filter(|(v, n)| *n <= last as f32 && !finished(v))
        .map(|(v, _)| v.volume_id.as_str())
        .collect();
    if !read.is_empty() {
        app.db.mark_volumes_read(&me, id, &read).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}
