//! Montée d'une base de la 1.0.0 jusqu'au schéma actuel, puis restauration de sa sauvegarde :
//! la promesse de compatibilité (`docs/installation`), sur toutes les tables à la fois.

use std::collections::BTreeMap;
use std::path::Path;

use shiori_db::Db;
use shiori_testkit::BASE_1_0_0;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{AssertSqlSafe, Row, SqlitePool};

/// Dernière migration livrée avec la 1.0.0.
const V1_0_0: i64 = 22;

/// Lignes de chaque table (hors table des migrations).
async fn counts(pool: &SqlitePool) -> BTreeMap<String, i64> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table'
         AND name NOT LIKE 'sqlite_%' AND name <> '_sqlx_migrations'",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut out = BTreeMap::new();
    for table in tables {
        let sql = format!("SELECT COUNT(*) FROM \"{table}\"");
        let n: i64 = sqlx::query_scalar(AssertSqlSafe(sql))
            .fetch_one(pool)
            .await
            .unwrap();
        out.insert(table, n);
    }
    out
}

async fn assert_sound(pool: &SqlitePool) {
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(integrity, "ok");
    let orphans = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(pool)
        .await
        .unwrap();
    assert!(orphans.is_empty(), "{} lignes orphelines", orphans.len());
}

/// Base telle que la 1.0.0 la laissait : ses migrations seulement, puis ses données.
async fn base_1_0_0(path: &Path) -> BTreeMap<String, i64> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .connect_with(options)
        .await
        .unwrap();
    sqlx::migrate!().run_to(V1_0_0, &pool).await.unwrap();
    sqlx::raw_sql(BASE_1_0_0).execute(&pool).await.unwrap();
    let before = counts(&pool).await;
    let empty: Vec<_> = before.iter().filter(|(_, n)| **n == 0).collect();
    assert!(empty.is_empty(), "tables sans ligne : {empty:?}");
    assert_sound(&pool).await;
    pool.close().await;
    before
}

fn files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn a_1_0_0_database_upgrades_and_its_backup_restores_without_loss() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shiori.db");
    let backups = dir.path().join("backups");
    let before = base_1_0_0(&path).await;

    let db = Db::open_backing_up(&path, Some(&backups)).await.unwrap();
    let saved = files(&backups);
    assert_eq!(saved.len(), 1, "{saved:?}");
    assert!(saved[0].starts_with("shiori-avant-"), "{saved:?}");
    assert_sound(db.pool()).await;

    // Chaque ligne d'avant est encore là, sauf la recherche sans résultat que 0032 fait refaire.
    let after = counts(db.pool()).await;
    for (table, n) in &before {
        let expected = if table == "series_sources" { n - 1 } else { *n };
        assert_eq!(after.get(table), Some(&expected), "table {table}");
    }
    // 0023 : le tome fini devient une journée de lecture.
    let day: (String, i64) =
        sqlx::query_as("SELECT day, finished FROM reading_activity WHERE user_id = 1")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(day, ("2026-11-21".to_owned(), 1));
    // Lues par le code actuel : comptes, réglages, fiche fusionnée (édition et source liée).
    let users: Vec<String> = db
        .users()
        .await
        .unwrap()
        .into_iter()
        .map(|u| u.username)
        .collect();
    assert_eq!(users, ["bruno", "Élodie"]);
    let settings = db.settings().await.unwrap();
    // L'ordre choisi reste en tête ; les sources arrivées depuis suivent.
    let order = serde_json::to_string(&settings.metadata_sources).unwrap();
    assert!(
        order.starts_with(r#"["wikipedia","anilist","mangadex","#),
        "{order}"
    );
    let merged: String = sqlx::query("SELECT merged FROM series_metadata WHERE series_id = 1")
        .fetch_one(db.pool())
        .await
        .unwrap()
        .get(0);
    for expected in ["Résumé écrit à la main.", "Drama", "Romance", "Aoi Mori"] {
        assert!(merged.contains(expected), "{expected} absent de {merged}");
    }

    // Base à jour, puis base neuve : aucune nouvelle sauvegarde.
    db.pool().close().await;
    let db = Db::open_backing_up(&path, Some(&backups)).await.unwrap();
    Db::open_backing_up(&dir.path().join("neuve.db"), Some(&backups))
        .await
        .unwrap();
    assert_eq!(files(&backups), saved);

    // La sauvegarde d'avant la montée se restaure dans une base à jour : mêmes lignes, sessions
    // fermées.
    let other = Db::open(&dir.path().join("autre.db")).await.unwrap();
    other
        .restore(&backups.join(&saved[0]), dir.path())
        .await
        .unwrap();
    assert_sound(other.pool()).await;
    let mut expected = counts(db.pool()).await;
    expected.insert("sessions".to_owned(), 0);
    assert_eq!(counts(other.pool()).await, expected);
}
