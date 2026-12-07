//! Job de scan : une passe à la fois, cible confinée à la bibliothèque, compteurs, journal,
//! annulation et arrêt propre.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use shiori::job::{ScanRequest, Scanner, StartError};
use shiori_db::{Db, Library, LibraryKind};
use shiori_testkit::{STORED, fixtures, page_color, png, write_zip};
use sqlx::Row;

struct Fixture {
    dir: tempfile::TempDir,
    db: Arc<Db>,
    library: Library,
}

impl Fixture {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Db::open(&dir.path().join("t.db")).await.unwrap());
        let root = dir.path().join("manga");
        std::fs::create_dir_all(root.join("Série A")).unwrap();
        fixtures::unpadded(&root.join("Série A"));
        fixtures::manga(&root.join("Série A"));
        fixtures::bad_crc(&root);
        let library = db
            .create_library("Manga", &root, LibraryKind::Manga)
            .await
            .unwrap();
        Self { dir, db, library }
    }

    fn root(&self) -> PathBuf {
        PathBuf::from(&self.library.root)
    }

    fn request(&self, path: Option<PathBuf>) -> ScanRequest {
        ScanRequest {
            library_id: self.library.id,
            path,
            deep: false,
            trigger: Default::default(),
            rehash: false,
        }
    }

    /// Lance une passe, attend sa fin, renvoie sa ligne `scan_runs`.
    async fn pass(&self, scanner: &Scanner, request: ScanRequest) -> sqlx::sqlite::SqliteRow {
        let run = scanner.start(self.db.clone(), request).await.unwrap();
        scanner.wait().await;
        self.run(run).await
    }

    async fn run(&self, run: i64) -> sqlx::sqlite::SqliteRow {
        sqlx::query("SELECT * FROM scan_runs WHERE id = ?")
            .bind(run)
            .fetch_one(self.db.pool())
            .await
            .unwrap()
    }

    /// Un lecteur quelconque : les noms des séries ne dépendent pas du compte.
    async fn viewer(&self) -> shiori_db::Viewer {
        let user = match self.db.user_by_name("lecteur").await.unwrap() {
            Some(user) => user,
            None => self
                .db
                .create_user("lecteur", "mot de passe", shiori_db::Role::Reader)
                .await
                .unwrap(),
        };
        self.db.viewer(user.id).await.unwrap()
    }

    async fn series(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .db
            .series_of(&self.viewer().await, self.library.id)
            .await
            .unwrap()
            .unwrap()
            .into_iter()
            .map(|s| format!("{} ({})", s.name, s.volume_count))
            .collect();
        names.sort();
        names
    }
}

fn counts(row: &sqlx::sqlite::SqliteRow) -> [i64; 6] {
    [
        "files_total",
        "files_ok",
        "files_warning",
        "files_error",
        "files_unchanged",
        "files_removed",
    ]
    .map(|c| row.get::<Option<i64>, _>(c).unwrap_or(-1))
}

/// Une archive par fichier `n` : assez de travail pour qu'une passe dure un peu.
fn many(dir: &Path, n: usize) {
    for i in 0..n {
        let page = png(32, 2400, page_color(i));
        let files: Vec<(String, Vec<u8>)> = (0..30)
            .map(|p| (format!("{p:02}.png"), page.clone()))
            .collect();
        let files: Vec<_> = files
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice(), STORED))
            .collect();
        write_zip(dir, &format!("Tome {i:02}.cbz"), &files);
    }
}

#[tokio::test]
async fn library_pass_scans_attaches_and_counts() {
    let f = Fixture::new().await;
    let scanner = Scanner::new(2, 30);
    let row = f.pass(&scanner, f.request(None)).await;
    assert_eq!(row.get::<String, _>("status"), "completed");
    assert_eq!(row.get::<String, _>("origin"), "api");
    assert_eq!(row.get::<i64, _>("library_id"), f.library.id);
    // 3 fichiers : manga et unpadded (désordre : information) ok, bad-crc erreur.
    assert_eq!(counts(&row), [3, 2, 0, 1, 0, 0]);
    assert_eq!(f.series().await, ["Série A (2)", "bad-crc (1)"]);
    let logs: i64 = sqlx::query("SELECT COUNT(*) AS n FROM scan_run_logs WHERE scan_run_id = ?")
        .bind(row.get::<i64, _>("id"))
        .fetch_one(f.db.pool())
        .await
        .unwrap()
        .get("n");
    assert!(logs >= 3);
    assert!(
        scanner.progress().await.is_none(),
        "rien ne tourne après la fin"
    );

    // Deuxième passe : tout est inchangé ; un fichier supprimé est retiré.
    std::fs::remove_file(f.root().join("bad-crc.cbz")).unwrap();
    let row = f.pass(&scanner, f.request(None)).await;
    assert_eq!(counts(&row), [2, 2, 0, 0, 2, 1]);
    assert_eq!(f.series().await, ["Série A (2)"]);
}

#[tokio::test]
async fn folder_and_file_targets() {
    let f = Fixture::new().await;
    let scanner = Scanner::new(1, 30);
    let folder = f.root().join("Série A");
    let row = f.pass(&scanner, f.request(Some(folder.clone()))).await;
    assert_eq!(counts(&row)[0], 2);
    assert_eq!(row.get::<String, _>("root"), folder.display().to_string());

    let file = f.root().join("bad-crc.cbz");
    let row = f.pass(&scanner, f.request(Some(file))).await;
    assert_eq!(counts(&row), [1, 0, 0, 1, 0, 0]);
    assert_eq!(f.series().await, ["Série A (2)", "bad-crc (1)"]);
}

#[tokio::test]
async fn targets_outside_the_library_are_refused() {
    let f = Fixture::new().await;
    let scanner = Scanner::new(1, 30);
    let outside = f.dir.path().to_path_buf();
    let sneaky = f.root().join("..").join("manga");
    let cases = [
        (f.request(Some(outside)), "OutsideLibrary"),
        (f.request(Some(sneaky)), "OutsideLibrary"),
        (f.request(Some(f.root().join("absent"))), "NotFound"),
        (
            ScanRequest {
                library_id: 999,
                ..f.request(None)
            },
            "UnknownLibrary",
        ),
    ];
    for (request, expected) in cases {
        let err = scanner.start(f.db.clone(), request).await.unwrap_err();
        assert!(format!("{err:?}").starts_with(expected), "{err:?}");
        assert!(!err.to_string().is_empty());
    }
    #[cfg(unix)]
    {
        let link = f.root().join("lien");
        std::os::unix::fs::symlink(f.dir.path(), &link).unwrap();
        let err = scanner
            .start(f.db.clone(), f.request(Some(link)))
            .await
            .unwrap_err();
        assert!(matches!(err, StartError::OutsideLibrary(_)), "{err:?}");
    }
}

#[tokio::test]
async fn one_pass_at_a_time_and_cancellation() {
    let f = Fixture::new().await;
    many(&f.root(), 12);
    let scanner = Scanner::new(1, 30);
    // Garde de la restauration : aucune passe ne démarre tant qu'elle vit.
    let idle = scanner.idle().await.expect("rien ne tourne");
    let blocked = scanner.start(f.db.clone(), f.request(None));
    let waited = tokio::time::timeout(std::time::Duration::from_millis(200), blocked).await;
    assert!(waited.is_err(), "la passe a démarré malgré la garde");
    drop(idle);
    let run = scanner.start(f.db.clone(), f.request(None)).await.unwrap();
    assert!(scanner.idle().await.is_none(), "une passe tourne");
    let again = scanner.start(f.db.clone(), f.request(None)).await;
    assert!(matches!(again, Err(StartError::AlreadyRunning)));
    let progress = scanner.progress().await.unwrap();
    assert_eq!((progress.run, progress.library_id), (run, f.library.id));

    assert!(scanner.cancel().await);
    scanner.wait().await;
    let row = f.run(run).await;
    assert_eq!(row.get::<String, _>("status"), "cancelled");
    let [total, ok, warning, error, ..] = counts(&row);
    assert_eq!(total, 15);
    assert!(ok + warning + error < total, "{:?}", counts(&row));
    assert!(!scanner.cancel().await, "plus rien à annuler");
    // Une nouvelle passe peut démarrer.
    assert_eq!(
        f.pass(&scanner, f.request(None))
            .await
            .get::<String, _>("status"),
        "completed"
    );
}

/// Arrêt du serveur pendant un scan : la passe est annulée et close, jamais `running`.
#[tokio::test]
async fn shutdown_closes_the_running_pass() {
    let f = Fixture::new().await;
    many(&f.root(), 12);
    let scanner = Scanner::new(1, 30);
    let run = scanner.start(f.db.clone(), f.request(None)).await.unwrap();
    scanner.shutdown().await;
    assert_eq!(f.run(run).await.get::<String, _>("status"), "cancelled");
    scanner.shutdown().await; // rien à faire, sans erreur
    // Plus rien ne démarre après l'arrêt (la surveillance des dossiers essaierait).
    let refused = scanner.start(f.db.clone(), f.request(None)).await;
    assert!(
        matches!(refused, Err(StartError::ShuttingDown)),
        "{refused:?}"
    );
}

/// Erreur de base en cours de passe : la passe finit `failed` avec son erreur.
#[tokio::test]
async fn database_failure_marks_the_pass_failed() {
    let f = Fixture::new().await;
    sqlx::query("DROP TABLE series")
        .execute(f.db.pool())
        .await
        .unwrap();
    let scanner = Scanner::new(1, 30);
    let row = f.pass(&scanner, f.request(None)).await;
    assert_eq!(row.get::<String, _>("status"), "failed");
    assert!(
        row.get::<String, _>("error").contains("series"),
        "{}",
        row.get::<String, _>("error")
    );
}

/// Racine démontée (absente) ou vidée : la passe échoue et ne retire rien, séries comprises.
#[tokio::test]
async fn a_missing_or_emptied_root_removes_nothing() {
    let f = Fixture::new().await;
    let scanner = Scanner::new(1, 30);
    f.pass(&scanner, f.request(None)).await;
    let before = f.series().await;
    let parked = f.dir.path().join("parked");
    std::fs::rename(f.root(), &parked).unwrap();

    let row = f.pass(&scanner, f.request(None)).await;
    assert_eq!(row.get::<String, _>("status"), "failed");
    assert!(row.get::<String, _>("error").contains("illisible"));
    assert_eq!(f.series().await, before);

    std::fs::create_dir(f.root()).unwrap(); // point de montage vide
    let row = f.pass(&scanner, f.request(None)).await;
    assert_eq!(row.get::<String, _>("status"), "failed");
    assert!(row.get::<String, _>("error").contains("aucun fichier"));
    assert_eq!(f.series().await, before);

    // Retour des fichiers : tout redevient normal.
    std::fs::remove_dir(f.root()).unwrap();
    std::fs::rename(&parked, f.root()).unwrap();
    let row = f.pass(&scanner, f.request(None)).await;
    assert_eq!(row.get::<String, _>("status"), "completed");
    assert_eq!(f.series().await, before);
}

/// Sous-dossier illisible (`lost+found`) : ses tomes sont gardés, le reste suit le scan, la
/// passe se termine avec un avertissement au journal.
#[cfg(unix)]
#[tokio::test]
async fn an_unreadable_folder_keeps_its_volumes() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new().await;
    let scanner = Scanner::new(1, 30);
    f.pass(&scanner, f.request(None)).await;
    let before = f.series().await;
    let locked = f.root().join("Série A");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&locked).is_ok() {
        return; // root lit tout : rien à vérifier
    }
    let row = f.pass(&scanner, f.request(None)).await;
    assert_eq!(row.get::<String, _>("status"), "completed");
    assert_eq!(counts(&row)[0], 1, "bad-crc reste scanné");
    assert_eq!(f.series().await, before, "les tomes illisibles sont gardés");
    let warning: String = sqlx::query(
        "SELECT message FROM scan_run_logs WHERE scan_run_id = ? AND level = 'warning'",
    )
    .bind(row.get::<i64, _>("id"))
    .fetch_one(f.db.pool())
    .await
    .unwrap()
    .get("message");
    assert!(warning.contains("Série A"), "{warning}");

    // Plus rien de lisible que ce dossier : la racine paraît vide, rien n'est retiré.
    std::fs::remove_file(f.root().join("bad-crc.cbz")).unwrap();
    let row = f.pass(&scanner, f.request(None)).await;
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(row.get::<String, _>("status"), "failed");
    assert_eq!(f.series().await, before);
}

/// Fichier déjà connu devenu illisible (coupure du NAS, droits) : sa série et ce qui s'y
/// rattache sont gardés ; le fichier reste signalé et sera repris au prochain scan réussi.
#[cfg(unix)]
#[tokio::test]
async fn an_unreadable_known_file_keeps_its_series() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new().await;
    let scanner = Scanner::new(1, 30);
    f.pass(&scanner, f.request(None)).await;
    let before = f.series().await;
    let file = f.root().join("bad-crc.cbz");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::File::open(&file).is_ok() {
        return; // root lit tout : rien à vérifier
    }
    let rehash = ScanRequest {
        rehash: true,
        ..f.request(None)
    };
    let row = f.pass(&scanner, rehash).await;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(row.get::<String, _>("status"), "completed");
    assert_eq!(
        f.series().await,
        before,
        "la série d'un seul tome est gardée"
    );
    // Lisible à nouveau : tout redevient normal.
    f.pass(&scanner, f.request(None)).await;
    assert_eq!(f.series().await, before);
}
