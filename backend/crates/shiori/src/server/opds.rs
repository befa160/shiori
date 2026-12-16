//! Catalogue OPDS 1.2 (`/api/opds`, 1.6a) : parcourir, chercher et télécharger les tomes depuis
//! une autre application (KOReader, Panels). Lecture seule, avec un jeton d'API présenté en
//! `Basic` (voir `auth::require_session`).

use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use shiori_core::{NameKind, Status, VolumeId, koreader};
use shiori_db::{Language, SeriesSummary, SeriesVolume};
use shiori_meta::normalize;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use super::auth::Me;
use super::images::ready;
use super::series::series_or_404;
use super::{ApiError, App, int_id, invalid_query, volume_id};

const NAVIGATION: &str = "application/atom+xml;profile=opds-catalog;kind=navigation";
const ACQUISITION: &str = "application/atom+xml;profile=opds-catalog;kind=acquisition";
const SEARCH: &str = "application/opensearchdescription+xml";
/// Préfixe des types des archives de BD : jamais recompressées (voir `server::router`).
pub(super) const COMIC: &str = "application/vnd.comicbook";
pub(super) const PER_PAGE: usize = 50;
/// `atom:updated` est obligatoire : date donnée quand aucune n'est connue.
const UNDATED: &str = "1970-01-01T00:00:00Z";

#[derive(Serialize)]
struct Feed {
    #[serde(rename = "@xmlns")]
    xmlns: &'static str,
    id: String,
    title: String,
    updated: String,
    author: Person,
    link: Vec<Link>,
    entry: Vec<Entry>,
}

#[derive(Serialize)]
struct Person {
    name: String,
}

#[derive(Serialize)]
struct Link {
    #[serde(rename = "@rel")]
    rel: &'static str,
    #[serde(rename = "@type")]
    media_type: &'static str,
    #[serde(rename = "@href")]
    href: String,
}

#[derive(Serialize)]
struct Content {
    #[serde(rename = "@type")]
    kind: &'static str,
    #[serde(rename = "$text")]
    text: String,
}

#[derive(Serialize)]
struct Entry {
    title: String,
    id: String,
    updated: String,
    author: Vec<Person>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<Content>,
    link: Vec<Link>,
}

fn link(rel: &'static str, media_type: &'static str, href: impl Into<String>) -> Link {
    Link {
        rel,
        media_type,
        href: href.into(),
    }
}

fn text(text: String) -> Option<Content> {
    Some(Content { kind: "text", text })
}

/// Le texte français ou anglais, selon la langue du compte.
fn tr(language: Language, fr: &'static str, en: &'static str) -> &'static str {
    match language {
        Language::Fr => fr,
        Language::En => en,
    }
}

#[derive(Deserialize)]
pub(super) struct PageQuery {
    page: Option<usize>,
}

/// Garde la page demandée (à partir de 1) ; `true` s'il en reste après elle.
fn paginate<T>(items: &mut Vec<T>, page: Option<usize>) -> bool {
    let start = page.unwrap_or(1).saturating_sub(1).saturating_mul(PER_PAGE);
    let more = items.len() > start.saturating_add(PER_PAGE);
    *items = items.drain(..).skip(start).take(PER_PAGE).collect();
    more
}

/// L'adresse demandée, à la page suivante ; ses autres paramètres restent tels quels.
fn next_page(uri: &Uri, page: Option<usize>) -> String {
    let mut query: Vec<String> = uri
        .query()
        .unwrap_or_default()
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("page="))
        .map(str::to_owned)
        .collect();
    query.push(format!("page={}", page.unwrap_or(1).max(1) + 1));
    format!("{}?{}", uri.path(), query.join("&"))
}

/// Flux Atom ; `next` : l'adresse de la page suivante, s'il y en a une.
fn feed(
    kind: &'static str,
    uri: &Uri,
    title: String,
    entry: Vec<Entry>,
    next: Option<String>,
) -> Result<Response, ApiError> {
    let mut links = vec![
        link("self", kind, uri.to_string()),
        link("start", NAVIGATION, "/api/opds"),
        link("search", SEARCH, "/api/opds/search.xml"),
    ];
    links.extend(next.map(|href| link("next", kind, href)));
    let feed = Feed {
        xmlns: "http://www.w3.org/2005/Atom",
        id: format!("urn:shiori:{uri}"),
        title,
        updated: entry
            .iter()
            .map(|e| e.updated.as_str())
            .max()
            .unwrap_or(UNDATED)
            .to_owned(),
        author: Person {
            name: "Shiori".into(),
        },
        link: links,
        entry,
    };
    let mut xml = quick_xml::se::to_string_with_root("feed", &feed)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", e.to_string()))?;
    // Interdits en XML 1.0, même échappés : un seul nom de fichier rendrait tout le flux illisible.
    xml.retain(|c| !matches!(c, '\0'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f' | '\u{fffe}' | '\u{ffff}'));
    let headers = [
        (header::CONTENT_TYPE, kind),
        (header::CACHE_CONTROL, "no-store"),
    ];
    let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>{xml}");
    Ok((headers, xml).into_response())
}

fn folder(title: String, id: &str, kind: &'static str, href: String) -> Entry {
    Entry {
        title,
        id: format!("urn:shiori:{id}"),
        updated: UNDATED.into(),
        author: Vec::new(),
        content: None,
        link: vec![link("subsection", kind, href)],
    }
}

/// Racine : lectures en cours, nouveautés, « À lire », toutes les séries, puis chaque
/// bibliothèque et chaque collection que le compte voit.
pub(super) async fn root(
    State(app): State<Arc<App>>,
    Me(me): Me,
    uri: Uri,
) -> Result<Response, ApiError> {
    let t = |fr, en| tr(me.language, fr, en).to_owned();
    let mut entries = vec![
        folder(
            t("Continuer la lecture", "Continue reading"),
            "continue",
            ACQUISITION,
            "/api/opds/continue".into(),
        ),
        folder(
            t("Nouveautés", "New volumes"),
            "new",
            ACQUISITION,
            "/api/opds/new".into(),
        ),
        folder(
            t("À lire", "To read"),
            "to-read",
            NAVIGATION,
            "/api/opds/series?to_read=true".into(),
        ),
        folder(
            t("Toutes les séries", "All series"),
            "series",
            NAVIGATION,
            "/api/opds/series".into(),
        ),
    ];
    for library in app.db.library_summaries(&me).await? {
        let title = format!("{} {}", t("Bibliothèque :", "Library:"), library.name);
        let href = format!("/api/opds/series?library={}", library.id);
        let id = format!("library:{}", library.id);
        entries.push(folder(title, &id, NAVIGATION, href));
    }
    for collection in app.db.collections(&me).await? {
        let title = format!("{} {}", t("Collection :", "Collection:"), collection.name);
        let href = format!("/api/opds/series?collection={}", collection.id);
        let id = format!("collection:{}", collection.id);
        entries.push(folder(title, &id, NAVIGATION, href));
    }
    feed(NAVIGATION, &uri, "Shiori".into(), entries, None)
}

/// Description OpenSearch : la recherche porte sur les séries.
pub(super) async fn search() -> Response {
    let xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8"?>"#,
        r#"<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/">"#,
        "<ShortName>Shiori</ShortName><Description>Shiori</Description>",
        r#"<Url type="application/atom+xml;profile=opds-catalog;kind=navigation" "#,
        r#"template="/api/opds/series?q={searchTerms}"/>"#,
        "</OpenSearchDescription>"
    );
    ([(header::CONTENT_TYPE, SEARCH)], xml).into_response()
}

#[derive(Deserialize)]
pub(super) struct SeriesQuery {
    library: Option<i64>,
    collection: Option<i64>,
    #[serde(default)]
    to_read: bool,
    /// Cherché dans les titres et les auteurs, sans casse, accents ni ponctuation.
    q: Option<String>,
    page: Option<usize>,
}

/// Séries, réduites à une bibliothèque, une collection, « À lire » ou une recherche.
pub(super) async fn series_list(
    State(app): State<Arc<App>>,
    Me(me): Me,
    query: Result<Query<SeriesQuery>, QueryRejection>,
    uri: Uri,
) -> Result<Response, ApiError> {
    let Query(query) = query.map_err(invalid_query)?;
    let mut title = tr(me.language, "Séries", "Series").to_owned();
    let mut list = match query.library {
        None => app.db.all_series(&me).await?,
        Some(id) => {
            let missing = || ApiError::not_found("bibliothèque");
            let mut libraries = app.db.library_summaries(&me).await?.into_iter();
            title = libraries.find(|l| l.id == id).ok_or_else(missing)?.name;
            app.db.series_of(&me, id).await?.ok_or_else(missing)?
        }
    };
    if let Some(id) = query.collection {
        let mut collections = app.db.collections(&me).await?.into_iter();
        let collection = collections
            .find(|c| c.id == id)
            .ok_or_else(|| ApiError::not_found("collection"))?;
        list.retain(|s| collection.series_ids.contains(&s.id));
        title = collection.name;
    }
    if query.to_read {
        list.retain(|s| s.to_read_at.is_some());
        list.sort_by(|a, b| b.to_read_at.cmp(&a.to_read_at));
        title = tr(me.language, "À lire", "To read").to_owned();
    }
    if let Some(q) = &query.q {
        let wanted = normalize(q);
        list.retain(|s| found(s, &wanted));
        title = q.clone();
    }
    let more = paginate(&mut list, query.page);
    let entries = list.iter().map(|s| series_entry(s, me.language)).collect();
    let next = more.then(|| next_page(&uri, query.page));
    feed(NAVIGATION, &uri, title, entries, next)
}

/// La série a-t-elle `wanted` (déjà normalisé) dans un titre ou un auteur ? Rien d'autre que de la
/// ponctuation : aucun résultat, plutôt que toutes les séries.
pub(super) fn found(s: &SeriesSummary, wanted: &str) -> bool {
    let has = |name: &String| normalize(name).contains(wanted);
    !wanted.is_empty() && (has(&s.name) || s.alt_titles.iter().chain(&s.authors).any(has))
}

fn people(names: impl IntoIterator<Item = String>) -> Vec<Person> {
    names.into_iter().map(|name| Person { name }).collect()
}

/// Couverture et vignette, en JPEG (OPDS n'admet ni AVIF ni WebP).
// shortcut: une page moins large que demandé est servie telle quelle, donc parfois en WebP ou AVIF ; la convertir si une application ne montre pas ces couvertures.
fn covers(path: &str) -> [Link; 2] {
    let href = |width: u32| format!("/api/opds/{path}?w={width}&f=jpeg");
    [
        link("http://opds-spec.org/image", "image/jpeg", href(800)),
        link(
            "http://opds-spec.org/image/thumbnail",
            "image/jpeg",
            href(320),
        ),
    ]
}

fn series_entry(s: &SeriesSummary, language: Language) -> Entry {
    let mut links = vec![link(
        "subsection",
        ACQUISITION,
        format!("/api/opds/series/{}", s.id),
    )];
    match (&s.cover_image_id, &s.cover_page_id) {
        (Some(id), _) => links.extend(covers(&format!("covers/{id}"))),
        (None, Some(id)) => links.extend(covers(&format!("pages/{id}/image"))),
        (None, None) => {}
    }
    let (volumes, read) = (s.volume_count, s.read_count);
    Entry {
        title: s.name.clone(),
        id: format!("urn:shiori:series:{}", s.id),
        updated: s.created_at.clone(),
        author: people(s.authors.clone()),
        content: text(match language {
            Language::Fr => format!("Tomes : {volumes}, lus : {read}"),
            Language::En => format!("Volumes: {volumes}, read: {read}"),
        }),
        link: links,
    }
}

/// Tomes d'une série, dans son ordre.
pub(super) async fn series(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path(id): Path<String>,
    query: Result<Query<PageQuery>, QueryRejection>,
    uri: Uri,
) -> Result<Response, ApiError> {
    let Query(PageQuery { page }) = query.map_err(invalid_query)?;
    let mut detail = series_or_404(&app, &me, int_id(&id)?).await?;
    let more = paginate(&mut detail.volumes, page);
    let authors: Vec<String> = detail
        .metadata
        .authors
        .into_iter()
        .map(|a| a.name)
        .collect();
    let entries = detail
        .volumes
        .iter()
        .map(|v| volume_entry(v, &detail.name, &authors, me.language))
        .collect();
    let next = more.then(|| next_page(&uri, page));
    feed(ACQUISITION, &uri, detail.name.clone(), entries, next)
}

/// « Continuer la lecture » : la suite de chaque série commencée, la plus récente d'abord.
pub(super) async fn continue_reading(
    State(app): State<Arc<App>>,
    Me(me): Me,
    uri: Uri,
) -> Result<Response, ApiError> {
    let items = app.db.continue_reading(&me, PER_PAGE).await?;
    let entries = items
        .iter()
        .map(|i| volume_entry(&i.volume, &i.series_name, &[], me.language))
        .collect();
    let title = tr(me.language, "Continuer la lecture", "Continue reading");
    feed(ACQUISITION, &uri, title.into(), entries, None)
}

/// Nouveautés des séries suivies.
pub(super) async fn new_volumes(
    State(app): State<Arc<App>>,
    Me(me): Me,
    query: Result<Query<PageQuery>, QueryRejection>,
    uri: Uri,
) -> Result<Response, ApiError> {
    let Query(PageQuery { page }) = query.map_err(invalid_query)?;
    let mut items = app.db.new_volumes(&me).await?;
    let more = paginate(&mut items, page);
    let entries = items
        .iter()
        .map(|i| volume_entry(&i.volume, &i.series_name, &[], me.language))
        .collect();
    let next = more.then(|| next_page(&uri, page));
    let title = tr(me.language, "Nouveautés", "New volumes");
    feed(ACQUISITION, &uri, title.into(), entries, next)
}

/// Nom d'un tome dans sa série, comme dans l'interface (`web/src/browse/labels.ts`).
pub(super) fn volume_label(v: &SeriesVolume, language: Language) -> String {
    let t = |fr, en| tr(language, fr, en);
    let Some(number) = v.number else {
        return match v.kind {
            NameKind::Special => t("Spécial", "Special").into(),
            _ => v.file_name.clone(),
        };
    };
    let shown = |n: f64| match language {
        Language::Fr => n.to_string().replace('.', ","),
        Language::En => n.to_string(),
    };
    let range = match v.number_end {
        Some(end) => format!("{}–{}", shown(number), shown(end)),
        None => shown(number),
    };
    let name = match (v.kind, v.number_end.is_some()) {
        (NameKind::Volume, false) => t("Tome", "Volume"),
        (NameKind::Volume, true) => t("Tomes", "Volumes"),
        (NameKind::Chapter, false) => t("Chapitre", "Chapter"),
        (NameKind::Chapter, true) => t("Chapitres", "Chapters"),
        (NameKind::Special, _) => t("Spécial", "Special"),
        (NameKind::Unknown, _) => t("N°", "No."),
    };
    format!("{name} {range}")
}

/// Le nom de la série est dans le titre : KOReader en tire le nom du fichier téléchargé.
fn volume_entry(v: &SeriesVolume, series: &str, authors: &[String], language: Language) -> Entry {
    let t = |fr, en| tr(language, fr, en);
    let mut about = vec![format!("{} pages", v.page_count)];
    match &v.progress {
        Some(p) if p.finished => about.push(t("lu", "read").into()),
        Some(p) => about.push(format!(
            "{} {}",
            t("lu jusqu'à la page", "read up to page"),
            p.ordinal + 1
        )),
        None => {}
    }
    if v.status == Status::Error {
        about.push(
            t(
                "fichier en erreur, voir Shiori",
                "file with errors, see Shiori",
            )
            .into(),
        );
    }
    let mut links = vec![link(
        "http://opds-spec.org/acquisition",
        media_type(&v.format),
        format!("/api/opds/volumes/{}/file", v.volume_id),
    )];
    if let Some(id) = &v.cover_page_id {
        links.extend(covers(&format!("pages/{id}/image")));
    }
    Entry {
        title: format!("{series} - {}", volume_label(v, language)),
        id: format!("urn:shiori:volume:{}", v.volume_id),
        updated: v.added_at.clone().unwrap_or_else(|| UNDATED.into()),
        author: people(authors.iter().cloned()),
        content: text(about.join(", ")),
        link: links,
    }
}

pub(super) fn media_type(format: &str) -> &'static str {
    match format {
        "cbr" => "application/vnd.comicbook-rar",
        "pdf" => "application/pdf",
        _ => "application/vnd.comicbook+zip",
    }
}

/// Fichier d'origine d'un tome, en flux, avec reprise (`Range`).
pub(super) async fn file(
    State(app): State<Arc<App>>,
    Me(me): Me,
    Path(id): Path<String>,
    request: Request,
) -> Result<Response, ApiError> {
    let id = volume_id(&id)?;
    let volume = app
        .db
        .volume_detail(&me, &id)
        .await?
        .ok_or_else(|| ApiError::not_found("tome"))?;
    let (path, _) = ready(&app.db.volume_file(&id).await?)?;
    // Pour reconnaître le tome quand KOReader enverra sa position ; un échec ne prive pas du fichier.
    if let Err(e) = remember(&app, &id, path.clone()).await {
        tracing::warn!(volume = %id, "empreinte KOReader non enregistrée : {e}");
    }
    let mut response = ServeFile::new(path)
        .oneshot(request)
        .await
        .unwrap_or_else(|never| match never {})
        .map(Body::new);
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(media_type(&volume.format)),
    );
    // Nom pris parmi les emplacements que le compte voit.
    let name = volume
        .locations
        .first()
        .and_then(|l| l.path.rsplit('/').next())
        .unwrap_or("tome");
    if let Ok(value) = HeaderValue::from_str(&disposition(name)) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

async fn remember(app: &App, id: &VolumeId, path: PathBuf) -> anyhow::Result<()> {
    let fingerprint =
        tokio::task::spawn_blocking(move || koreader::fingerprint(&mut File::open(path)?))
            .await??;
    Ok(app.db.remember_koreader(&fingerprint, id).await?)
}

/// `Content-Disposition` avec le vrai nom (RFC 6266), et un nom ASCII pour les vieux clients.
fn disposition(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| match c {
            '"' | '\\' | '%' => '_',
            c if c == ' ' || c.is_ascii_graphic() => c,
            _ => '_',
        })
        .collect();
    let mut encoded = String::new();
    for byte in name.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(char::from(byte))
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
mod tests;
