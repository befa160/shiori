//! Catalogue OPDS (1.6a) : connexion par jeton, flux, recherche, couvertures, téléchargement.
//! Position de lecture avec KOReader (1.6b) : du téléchargement d'un tome à sa page.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use http_body_util::BodyExt;
use quick_xml::events::Event;
use serde_json::{Value, json};
use shiori::cache::Images;
use shiori::server::App;
use shiori_core::ScanOptions;
use shiori_db::{Db, Library, LibraryKind, Role, UserChange};
use shiori_testkit::{STORED, fixtures, jpeg, page_color, write_zip};
use tower::ServiceExt;

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    db: Arc<Db>,
    app: Router,
    library: Library,
    user: i64,
    token: String,
}

/// Une bibliothèque vide, un lecteur qui la voit, et un jeton à lui.
async fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("manga");
    std::fs::create_dir_all(&root).unwrap();
    let db = Arc::new(Db::open(&dir.path().join("t.db")).await.unwrap());
    let images = Images::open(dir.path().join("cache"), u64::MAX).unwrap();
    let app = common::router(Arc::new(App::new(db.clone(), images))).await;
    let library = db
        .create_library("Manga & Co", &root, LibraryKind::Manga)
        .await
        .unwrap();
    let user = db
        .create_user("bob", "mot de passe", Role::Reader)
        .await
        .unwrap()
        .id;
    db.set_password("bob", "mot de passe", false, None)
        .await
        .unwrap();
    db.share_library(library.id).await.unwrap();
    let token = db.create_token(user, "KOReader", None).await.unwrap().token;
    Fixture {
        _dir: dir,
        root,
        db,
        app,
        library,
        user,
        token,
    }
}

impl Fixture {
    /// Un tome d'une page, propre à ce chemin ; renvoie son ID.
    async fn tome(&self, path: &str, color: usize) -> String {
        let path = self.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let page = jpeg(600, 900, page_color(color));
        let name = path.file_name().unwrap().to_str().unwrap();
        write_zip(
            path.parent().unwrap(),
            name,
            &[(&format!("{color}.jpg"), &page, STORED)],
        );
        self.scan(&path).await
    }

    async fn scan(&self, path: &Path) -> String {
        let run = self.db.start_run("/", "{}").await.unwrap();
        let scanned = self
            .db
            .scan(run, path, ScanOptions::default(), false)
            .await
            .unwrap();
        self.db.attach(&self.library, path).await.unwrap();
        self.db.refresh_series(&self.library).await.unwrap();
        scanned.report.volume_id.unwrap().to_string()
    }

    async fn send(&self, uri: &str, headers: &[(&str, &str)]) -> (StatusCode, HeaderMap, Vec<u8>) {
        self.request("GET", uri, headers, Body::empty()).await
    }

    async fn request(
        &self,
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: Body,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut request = Request::builder().method(method).uri(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(body).unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes().to_vec();
        (parts.status, parts.headers, bytes)
    }

    fn basic(&self) -> String {
        basic("koreader", &self.token)
    }

    async fn get(&self, uri: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
        self.send(uri, &[("authorization", &self.basic())]).await
    }

    async fn feed(&self, uri: &str) -> Feed {
        let (status, headers, body) = self.get(uri).await;
        let body = String::from_utf8(body).unwrap();
        assert_eq!(status, StatusCode::OK, "{uri} {body}");
        let kind = headers["content-type"].to_str().unwrap();
        assert!(kind.starts_with("application/atom+xml;profile=opds-catalog"));
        Feed::read(&body)
    }

    async fn status(&self, uri: &str) -> StatusCode {
        self.get(uri).await.0
    }
}

fn basic(name: &str, password: &str) -> String {
    format!(
        "Basic {}",
        BASE64_STANDARD.encode(format!("{name}:{password}"))
    )
}

/// Ce qu'une application tire d'un flux : titres des entrées et liens (rel, adresse), tels
/// qu'un vrai lecteur XML les voit.
#[derive(Debug, Default)]
struct Feed {
    titles: Vec<String>,
    links: Vec<(String, String)>,
}

impl Feed {
    fn read(xml: &str) -> Self {
        let mut reader = quick_xml::Reader::from_str(xml);
        let (mut feed, mut in_title) = (Self::default(), false);
        loop {
            match reader.read_event().unwrap() {
                Event::Start(e) if e.name().as_ref() == "title" => {
                    in_title = true;
                    feed.titles.push(String::new());
                }
                Event::End(e) if e.name().as_ref() == "title" => in_title = false,
                Event::Text(t) if in_title => {
                    feed.titles.last_mut().unwrap().push_str(&t);
                }
                Event::GeneralRef(r) if in_title => {
                    let c = quick_xml::escape::resolve_predefined_entity(&r).unwrap();
                    feed.titles.last_mut().unwrap().push_str(c);
                }
                Event::Empty(e) if e.name().as_ref() == "link" => {
                    let get = |name: &str| {
                        let value = e.try_get_attribute(name).unwrap().unwrap().value;
                        quick_xml::escape::unescape(&value).unwrap().into_owned()
                    };
                    feed.links.push((get("rel"), get("href")));
                }
                Event::Eof => return feed,
                _ => {}
            }
        }
    }

    /// Titres des entrées, sans celui du flux.
    fn entries(&self) -> &[String] {
        &self.titles[1..]
    }

    fn hrefs(&self, rel: &str) -> Vec<&str> {
        self.links
            .iter()
            .filter(|(r, _)| r == rel)
            .map(|(_, href)| href.as_str())
            .collect()
    }
}

const FILE: &str = "http://opds-spec.org/acquisition";

#[tokio::test]
async fn only_an_api_token_opens_the_catalog() {
    let f = fixture().await;
    assert_eq!(f.status("/api/opds").await, StatusCode::OK);
    assert_eq!(f.status("/api/opds/").await, StatusCode::OK);
    let bearer = format!("Bearer {}", f.token);
    let (status, ..) = f.send("/api/opds", &[("authorization", &bearer)]).await;
    assert_eq!(status, StatusCode::OK);

    // Le cookie d'une session (celui de l'administrateur, posé par `common`) ne suffit pas, ni le
    // mot de passe du compte, ni une session présentée en `Basic`.
    let session = f.db.create_session(f.user, "tests").await.unwrap().token;
    let refused = [
        vec![],
        vec![("authorization", basic("bob", "mot de passe"))],
        vec![("authorization", basic("bob", &session))],
        vec![("authorization", format!("Bearer {session}"))],
        vec![("authorization", basic("bob", "shiori_t_inconnu"))],
        vec![("authorization", "Basic pas du base64".into())],
        vec![("authorization", "Basic".into())],
        vec![(
            "authorization",
            format!("Basic {}", BASE64_STANDARD.encode("sans deux-points")),
        )],
        vec![(
            "authorization",
            format!("Basic {}", BASE64_STANDARD.encode([0xff, b':'])),
        )],
    ];
    for headers in &refused {
        let headers: Vec<_> = headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let (status, answer, _) = f.send("/api/opds", &headers).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{headers:?}");
        let challenge = answer["www-authenticate"].to_str().unwrap();
        assert!(challenge.starts_with("Basic "));
    }

    // Ailleurs, `Basic` n'ouvre rien et le navigateur n'affiche pas sa fenêtre de connexion.
    for uri in ["/api/series", "/api/opdsx"] {
        let headers = [("authorization", f.basic()), ("cookie", "a=1".into())];
        let headers: Vec<_> = headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let (status, answer, _) = f.send(uri, &headers).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
        assert!(!answer.contains_key("www-authenticate"), "{uri}");
    }
}

#[tokio::test]
async fn the_catalog_leads_from_the_root_to_the_original_file() {
    let f = fixture().await;
    let path = f.root.join("Été & Co");
    std::fs::create_dir_all(&path).unwrap();
    let path = fixtures::manga(&path);
    let volume = f.scan(&path).await;
    let source = std::fs::read(&path).unwrap();

    let root = f.feed("/api/opds").await;
    assert_eq!(root.entries()[4], "Bibliothèque : Manga & Co");
    let library = root.hrefs("subsection")[4].to_owned();
    let list = f.feed(&library).await;
    assert_eq!(list.titles, ["Manga & Co", "Été & Co"]);
    let covers = list.hrefs("http://opds-spec.org/image/thumbnail");
    let (status, headers, _) = f.get(covers[0]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "image/jpeg");

    let series = f.feed(list.hrefs("subsection")[0]).await;
    assert!(series.entries()[0].starts_with("Été & Co - "));
    let file = series.hrefs(FILE)[0].to_owned();
    assert_eq!(file, format!("/api/opds/volumes/{volume}/file"));
    // Octet pour octet, jamais recompressé (sinon : pas de taille, pas de reprise).
    let basic = f.basic();
    let auth = ("authorization", basic.as_str());
    let (status, headers, body) = f
        .send(&file, &[auth, ("accept-encoding", "gzip, br")])
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "application/vnd.comicbook+zip");
    assert!(!headers.contains_key("content-encoding"));
    assert_eq!(headers["content-length"], source.len().to_string());
    let name = headers["content-disposition"].to_str().unwrap();
    assert!(name.starts_with("attachment; filename="), "{name}");
    assert_eq!(body, source);
    let (status, _, rest) = f.send(&file, &[auth, ("range", "bytes=100-")]).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(rest, source[100..]);

    // Modifié depuis le scan, puis disparu : une erreur, jamais un autre contenu.
    std::fs::write(&path, b"autre chose").unwrap();
    assert_eq!(f.status(&file).await, StatusCode::CONFLICT);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(f.status(&file).await, StatusCode::GONE);
}

#[tokio::test]
async fn the_account_sees_its_libraries_only() {
    let f = fixture().await;
    let volume = f.tome("Série/Tome 1.cbz", 1).await;
    let id = f.library.id;
    let series = f.feed("/api/opds/series").await.hrefs("subsection")[0].to_owned();
    let collection = f.db.create_collection("Choix").await.unwrap();
    let number: i64 = series.rsplit('/').next().unwrap().parse().unwrap();
    f.db.add_to_collection(collection, number).await.unwrap();
    let uris = [
        format!("/api/opds/series?library={id}"),
        format!("/api/opds/series?collection={collection}"),
        series,
        format!("/api/opds/volumes/{volume}/file"),
    ];
    for uri in &uris {
        assert_eq!(f.status(uri).await, StatusCode::OK, "{uri}");
    }
    assert_eq!(f.feed("/api/opds").await.entries().len(), 6);
    let closed = UserChange {
        libraries: Some(vec![]),
        ..Default::default()
    };
    f.db.update_user(f.user, closed).await.unwrap();
    for uri in &uris {
        assert_eq!(f.status(uri).await, StatusCode::NOT_FOUND, "{uri}");
    }
    assert_eq!(f.feed("/api/opds").await.entries().len(), 4);
    assert!(f.feed("/api/opds/series").await.entries().is_empty());
    for bad in [
        "/api/opds/series?library=x",
        "/api/opds/series/1?page=x",
        "/api/opds/new?page=-1",
        "/api/opds/series/x",
    ] {
        assert_eq!(f.status(bad).await, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[tokio::test]
async fn reading_lists_follow_the_account() {
    let f = fixture().await;
    let first = f.tome("Alpha/Tome 1.cbz", 1).await;
    f.tome("Beta/Tome 1.cbz", 2).await;
    let me = f.db.viewer(f.user).await.unwrap();
    let all = f.db.all_series(&me).await.unwrap();
    let (alpha, beta) = (all[0].id, all[1].id);
    for empty in [
        "/api/opds/continue",
        "/api/opds/new",
        "/api/opds/series?to_read=true",
    ] {
        assert!(f.feed(empty).await.entries().is_empty(), "{empty}");
    }

    f.db.add_to_read(&me, alpha).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    f.db.add_to_read(&me, beta).await.unwrap();
    let list = f.feed("/api/opds/series?to_read=true").await;
    assert_eq!(
        list.titles,
        ["À lire", "Beta", "Alpha"],
        "la dernière ajoutée d'abord"
    );

    f.db.follow(&me, alpha).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    f.tome("Alpha/Tome 2.cbz", 3).await;
    let new = f.feed("/api/opds/new").await;
    assert_eq!(new.entries(), ["Alpha - Tome 2"]);

    // Tome 1 fini (une seule page) : la suite est le tome 2, et le tome 1 est dit lu.
    let volume = first.parse().unwrap();
    let page = f.db.pages_of(&me, &volume).await.unwrap().unwrap()[0]
        .id
        .parse()
        .unwrap();
    f.db.save_progress(&me, &volume, &page).await.unwrap();
    assert_eq!(
        f.feed("/api/opds/continue").await.entries(),
        ["Alpha - Tome 2"]
    );
    let (_, _, xml) = f.get(&format!("/api/opds/series/{alpha}")).await;
    let xml = String::from_utf8(xml).unwrap();
    assert!(xml.contains("1 pages, lu<"), "{xml}");
}

#[tokio::test]
async fn search_ignores_case_and_accents_and_long_lists_have_pages() {
    let f = fixture().await;
    for i in 0..51 {
        f.tome(&format!("Série {i:02}/Tome 1.cbz"), i).await;
    }
    f.tome("L'Été/Tome 1.cbz", 60).await;
    let (_, _, description) = f.get("/api/opds/search.xml").await;
    assert!(
        String::from_utf8(description)
            .unwrap()
            .contains("series?q={searchTerms}")
    );
    assert_eq!(f.feed("/api/opds/series?q=ETE").await.entries(), ["L'Été"]);
    assert!(
        f.feed("/api/opds/series?q=introuvable")
            .await
            .entries()
            .is_empty()
    );
    assert!(
        f.feed("/api/opds/series?q=%21%21")
            .await
            .entries()
            .is_empty()
    );

    let first = f.feed("/api/opds/series?q=s%C3%A9rie").await;
    assert_eq!(first.entries().len(), 50);
    let next = first.hrefs("next")[0].to_owned();
    let last = f.feed(&next).await;
    assert_eq!(last.entries(), ["Série 50"]);
    assert!(last.hrefs("next").is_empty());
}

/// Requête de KOReader : jeton en nom d'utilisateur, mot de passe haché (ignoré).
async fn koreader(f: &Fixture, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
    let headers = [
        ("x-auth-user", f.token.as_str()),
        ("x-auth-key", "098f6bcd4621d373cade4e832627b4f6"),
        ("accept", "application/vnd.koreader.v1+json"),
    ];
    let body = match body {
        Value::Null => Body::empty(),
        body => Body::from(body.to_string()),
    };
    let uri = format!("/api/koreader{path}");
    let (status, _, answer) = f.request(method, &uri, &headers, body).await;
    (status, serde_json::from_slice(&answer).unwrap())
}

async fn push(f: &Fixture, document: &str, progress: &str) {
    let body = json!({ "document": document, "progress": progress, "percentage": 0.5,
        "device": "Tab A9", "device_id": "ABC", "metadata": { "title": "ignoré" } });
    let (status, answer) = koreader(f, "PUT", "/syncs/progress", body).await;
    assert_eq!(
        (status, &answer["document"]),
        (StatusCode::OK, &json!(document))
    );
}

async fn pull(f: &Fixture, document: &str) -> Value {
    let path = format!("/syncs/progress/{document}");
    let (status, answer) = koreader(f, "GET", &path, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    answer
}

#[tokio::test]
async fn koreader_only_signs_in_with_an_api_token() {
    let f = fixture().await;
    let (status, answer) = koreader(&f, "GET", "/users/auth", Value::Null).await;
    assert_eq!(
        (status, &answer["authorized"]),
        (StatusCode::OK, &json!("OK"))
    );
    let session = f.db.create_session(f.user, "tests").await.unwrap().token;
    let bearer = format!("Bearer {}", f.token);
    for headers in [
        vec![],
        vec![("x-auth-user", "bob")],
        vec![("x-auth-user", session.as_str())],
        vec![("x-auth-user", "shiori_t_inconnu")],
        vec![("authorization", bearer.as_str())],
    ] {
        let (status, ..) = f.send("/api/koreader/users/auth", &headers).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{headers:?}");
    }
    // Ce nom d'utilisateur n'ouvre rien d'autre.
    let headers = [("x-auth-user", f.token.as_str()), ("cookie", "a=1")];
    let (status, ..) = f.send("/api/series", &headers).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_position_travels_both_ways_with_koreader() {
    let f = fixture().await;
    // `ch 2/` passe avant `ch/` pour KOReader, après pour nous ; il ne montre pas l'AVIF.
    let folder = f.root.join("Série");
    std::fs::create_dir_all(&folder).unwrap();
    let images: Vec<_> = (0..3).map(|i| jpeg(60, 90, page_color(i))).collect();
    let entries = [
        ("ch/1.jpg", images[0].as_slice(), STORED),
        ("ch 2/1.jpg", &images[1], STORED),
        ("ch/2.jpg", &images[2], STORED),
        ("ch/3.avif", b"avif", STORED),
    ];
    let path = write_zip(&folder, "Tome 1.cbz", &entries);
    let id = f.scan(&path).await;
    let volume = id.parse().unwrap();
    let me = f.db.viewer(f.user).await.unwrap();
    let pages = f.db.pages_of(&me, &volume).await.unwrap().unwrap();
    assert_eq!(pages.len(), 4, "ch/1, ch/2, ch/3.avif, ch 2/1");
    let mut file = std::fs::File::open(&path).unwrap();
    let document = shiori_core::koreader::fingerprint(&mut file).unwrap();

    // Pas encore téléchargé par le catalogue : accepté, mais rien n'est enregistré.
    push(&f, &document, "2").await;
    assert_eq!(pull(&f, &document).await, json!({}));
    assert_eq!(f.db.progress(&me, &volume).await.unwrap(), None);

    let uri = format!("/api/opds/volumes/{id}/file");
    assert_eq!(f.status(&uri).await, StatusCode::OK);
    assert_eq!(pull(&f, &document).await, json!({}), "jamais ouvert");

    // Sa page 2 est ch/1.jpg, notre première.
    push(&f, &document, "2").await;
    let progress = f.db.progress(&me, &volume).await.unwrap().unwrap();
    assert_eq!(progress.page_id, pages[0].id);
    let answer = pull(&f, &document).await;
    assert_eq!(answer["progress"], json!(2));
    assert_eq!(answer["percentage"], json!(2.0 / 3.0));
    assert_eq!(answer["device"], json!("Tab A9"));
    assert_eq!(answer["device_id"], json!("ABC"));
    assert!(answer["timestamp"].as_i64().unwrap() > 1_700_000_000);

    // Lu ensuite dans Shiori : la position n'est plus celle de l'appareil.
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let page = pages[1].id.parse().unwrap();
    f.db.save_progress(&me, &volume, &page).await.unwrap();
    let answer = pull(&f, &document).await;
    assert_eq!(answer["progress"], json!(3));
    assert_eq!(answer["device"], json!("Shiori"));
    let avif = pages[2].id.parse().unwrap();
    f.db.save_progress(&me, &volume, &avif).await.unwrap();
    assert_eq!(pull(&f, &document).await, json!({}), "absente de KOReader");

    // Trop loin : sa dernière page. Un chemin dans un livre : rien ne change.
    push(&f, &document, "99").await;
    push(&f, &document, "/body/p[3]").await;
    let progress = f.db.progress(&me, &volume).await.unwrap().unwrap();
    assert_eq!(progress.page_id, pages[1].id);

    let (status, answer) = koreader(&f, "PUT", "/syncs/progress", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["code"], json!("invalid_body"));

    // Bibliothèque retirée au compte : le document redevient inconnu.
    let change = UserChange {
        libraries: Some(vec![]),
        ..UserChange::default()
    };
    f.db.update_user(f.user, change).await.unwrap();
    assert_eq!(pull(&f, &document).await, json!({}));
}
