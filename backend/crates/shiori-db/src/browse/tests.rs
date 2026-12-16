use std::path::Path;

use shiori_core::{PageId, ScanOptions, Status};
use shiori_testkit::{STORED, fixtures, png, write_zip};

use super::*;
use crate::Library;

/// Tome de `pages` pages, de contenu propre à `seed` (donc une identité à lui).
fn volume(dir: &Path, name: &str, seed: u8, pages: usize) -> std::path::PathBuf {
    let images: Vec<(String, Vec<u8>)> = (0..pages)
        .map(|i| (format!("{i:02}.png"), png(4, 6, [seed, i as u8, 0])))
        .collect();
    let files: Vec<_> = images
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice(), STORED))
        .collect();
    write_zip(dir, name, &files)
}

struct Fixture {
    _dir: tempfile::TempDir,
    db: Db,
    library: Library,
    other: Library,
    /// Pages des tomes 1, 2 et 4 de « Série » (le tome 3 est en erreur).
    pages: HashMap<u8, Vec<PageId>>,
    volumes: HashMap<u8, String>,
}

impl Fixture {
    async fn read(&self, tome: u8, page: usize) {
        // Dates à la milliseconde : deux lectures dans la même milliseconde seraient à égalité,
        // ce qu'un vrai lecteur ne fait jamais (test instable en CI sans cette pause).
        tokio::time::sleep(std::time::Duration::from_millis(3)).await;
        let volume = self.volumes[&tome].parse().unwrap();
        self.db
            .save_progress(
                &crate::tests::viewer(&self.db).await,
                &volume,
                &self.pages[&tome][page],
            )
            .await
            .unwrap();
    }

    async fn series(&self, name: &str) -> SeriesSummary {
        self.db
            .all_series(&crate::tests::viewer(&self.db).await)
            .await
            .unwrap()
            .into_iter()
            .find(|s| s.name == name)
            .unwrap()
    }
}

/// « Série » : tomes 1, 2, 3 (sans image : en erreur) et 4, de 3 pages ; « Autre » : un tome,
/// dans une seconde bibliothèque.
async fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    let folder = root.join("Série");
    let other_root = dir.path().join("autre");
    let other_folder = other_root.join("Autre");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&other_folder).unwrap();
    let broken = fixtures::no_images(&folder);
    std::fs::rename(&broken, folder.join("Série T03.cbz")).unwrap();
    let files = [
        (1, volume(&folder, "Série T01.cbz", 1, 3)),
        (2, volume(&folder, "Série T02.cbz", 2, 3)),
        (3, folder.join("Série T03.cbz")),
        (4, volume(&folder, "Série T04.cbz", 4, 3)),
        (9, volume(&other_folder, "Autre T01.cbz", 9, 3)),
    ];
    let db = Db::open(&dir.path().join("t.db")).await.unwrap();
    let library = db
        .create_library("Lib", &root, LibraryKind::Manga)
        .await
        .unwrap();
    let other = db
        .create_library("Autre", &other_root, LibraryKind::Comics)
        .await
        .unwrap();
    let run = db.start_run("/", "{}").await.unwrap();
    let (mut pages, mut volumes) = (HashMap::new(), HashMap::new());
    for (tome, path) in &files {
        let scanned = db
            .scan(run, path, ScanOptions::default(), false)
            .await
            .unwrap();
        assert_eq!(scanned.report.status == Status::Error, *tome == 3);
        let lib = if *tome == 9 { &other } else { &library };
        assert!(db.attach(lib, path).await.unwrap());
        volumes.insert(*tome, scanned.report.volume_id.unwrap().to_string());
        pages.insert(
            *tome,
            scanned
                .report
                .pages
                .iter()
                .map(|p| p.id)
                .collect::<Vec<_>>(),
        );
    }
    db.refresh_series(&library).await.unwrap();
    db.refresh_series(&other).await.unwrap();
    Fixture {
        _dir: dir,
        db,
        library,
        other,
        pages,
        volumes,
    }
}

#[tokio::test]
async fn summaries_follow_the_reading() {
    let f = fixture().await;
    let all =
        f.db.all_series(&crate::tests::viewer(&f.db).await)
            .await
            .unwrap();
    assert_eq!(
        all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["Autre", "Série"]
    );
    assert_eq!(
        f.db.series_of(&crate::tests::viewer(&f.db).await, f.other.id)
            .await
            .unwrap()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        f.db.series_of(&crate::tests::viewer(&f.db).await, 999)
            .await
            .unwrap()
            .map(|s| s.len()),
        None
    );

    // Jamais ouverte : premier tome, date de création écrite par le scan.
    let s = f.series("Série").await;
    assert_eq!((s.library_id, s.volume_count), (f.library.id, 4));
    assert_eq!((s.read_count, s.reading_status), (0, ReadingStatus::Unread));
    assert_eq!((s.last_read_at, s.publication_status), (None, None));
    assert!(s.created_at.ends_with('Z'), "{}", s.created_at);
    assert_eq!(s.resume_volume_id.as_ref(), Some(&f.volumes[&1]));

    // Tome 1 commencé : on le reprend.
    f.read(1, 1).await;
    let s = f.series("Série").await;
    // 4 tomes : trois de 3 pages, un sans page (en erreur) ; page 2 du tome 1 atteinte.
    assert_eq!((s.pages_read, s.page_count), (2, 9));
    assert_eq!(
        (s.read_count, s.reading_status),
        (0, ReadingStatus::InProgress)
    );
    assert!(s.last_read_at.is_some());
    assert_eq!(s.resume_volume_id.as_ref(), Some(&f.volumes[&1]));

    // Tomes 1 et 2 finis : le tome 3 est en erreur, on passe au 4.
    f.read(1, 2).await;
    f.read(2, 2).await;
    let s = f.series("Série").await;
    assert_eq!(s.pages_read, 6);
    assert_eq!(
        (s.read_count, s.reading_status),
        (2, ReadingStatus::InProgress)
    );
    assert_eq!(s.resume_volume_id.as_ref(), Some(&f.volumes[&4]));
    // Le détail de la série suit la même règle.
    let detail =
        f.db.series_detail(&crate::tests::viewer(&f.db).await, s.id)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(detail.resume_volume_id, s.resume_volume_id);
    assert_eq!(
        (detail.pages_read, detail.page_count),
        (s.pages_read, s.page_count)
    );

    // Tout ce qui se lit est lu : la série est « lue », le tome en erreur (sans page, illisible)
    // ne la retient pas (décision du 2026-11-20, lot 10.3) ; il reste signalé par son statut.
    f.read(4, 2).await;
    let s = f.series("Série").await;
    assert_eq!((s.read_count, s.reading_status), (3, ReadingStatus::Read));

    // Une série entièrement lue se relit depuis le début.
    f.read(9, 2).await;
    let s = f.series("Autre").await;
    assert_eq!((s.read_count, s.reading_status), (1, ReadingStatus::Read));
    assert_eq!(s.resume_volume_id.as_ref(), Some(&f.volumes[&9]));
}

#[tokio::test]
async fn resume_falls_back_to_the_first_unread_volume() {
    let f = fixture().await;
    // Le dernier tome lu (4) est fini et n'a pas de suite ; le tome 1 n'a jamais été lu.
    f.read(4, 2).await;
    let s = f.series("Série").await;
    assert_eq!(s.resume_volume_id.as_ref(), Some(&f.volumes[&1]));
    assert!(
        f.db.continue_reading(&crate::tests::viewer(&f.db).await, 20)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn continue_reading_lists_the_next_volume_of_each_series() {
    let f = fixture().await;
    assert!(
        f.db.continue_reading(&crate::tests::viewer(&f.db).await, 20)
            .await
            .unwrap()
            .is_empty()
    );

    f.read(9, 1).await; // « Autre » : en cours
    f.read(1, 2).await; // « Série » : tome 1 fini, puis tome 2 à lire
    let items =
        f.db.continue_reading(&crate::tests::viewer(&f.db).await, 20)
            .await
            .unwrap();
    let got: Vec<_> = items
        .iter()
        .map(|i| (i.series_name.as_str(), i.volume.volume_id.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("Série", f.volumes[&2].as_str()),
            ("Autre", f.volumes[&9].as_str())
        ]
    );
    // Le tome suivant n'a pas encore de progression ; le tome en cours a la sienne.
    assert_eq!(items[0].volume.progress, None);
    assert_eq!(items[1].volume.progress.as_ref().unwrap().ordinal, 1);
    assert_eq!(items[0].library_id, f.library.id);
    assert_eq!(
        f.db.continue_reading(&crate::tests::viewer(&f.db).await, 1)
            .await
            .unwrap()
            .len(),
        1
    );

    // Tome 2 fini : le tome 3, en erreur, est sauté.
    f.read(2, 2).await;
    let items =
        f.db.continue_reading(&crate::tests::viewer(&f.db).await, 20)
            .await
            .unwrap();
    assert_eq!(items[0].volume.volume_id, f.volumes[&4]);

    // Relire le tome 1, déjà fini : c'est lui qu'on reprend, pas la suite.
    f.read(1, 1).await;
    let items =
        f.db.continue_reading(&crate::tests::viewer(&f.db).await, 20)
            .await
            .unwrap();
    assert_eq!(items[0].volume.volume_id, f.volumes[&1]);
    let s = f.series("Série").await;
    assert_eq!(s.resume_volume_id.as_ref(), Some(&f.volumes[&1]));
    assert_eq!(s.read_count, 2);

    // « Autre » fini, sans suite : elle disparaît.
    f.read(9, 2).await;
    let items =
        f.db.continue_reading(&crate::tests::viewer(&f.db).await, 20)
            .await
            .unwrap();
    assert_eq!(items.len(), 1);
}

#[tokio::test]
async fn publication_status_is_set_and_cleared() {
    let f = fixture().await;
    let id = f.series("Série").await.id;
    let status = |v: serde_json::Value| {
        serde_json::json!({ "publication_status": v })
            .as_object()
            .unwrap()
            .clone()
    };
    assert!(f.db.edit_series(id, status("hiatus".into())).await.unwrap());
    assert_eq!(
        f.series("Série").await.publication_status,
        Some(PublicationStatus::Hiatus)
    );
    let detail =
        f.db.series_detail(&crate::tests::viewer(&f.db).await, id)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(detail.publication_status, Some(PublicationStatus::Hiatus));
    assert_eq!(detail.locked, ["publication_status"]);
    assert!(
        f.db.edit_series(id, status(serde_json::Value::Null))
            .await
            .unwrap()
    );
    assert_eq!(f.series("Série").await.publication_status, None);
    assert!(
        !f.db
            .edit_series(999, status(serde_json::Value::Null))
            .await
            .unwrap()
    );
}

/// Un lecteur ne voit que les bibliothèques qui lui sont ouvertes : le reste n'existe pas pour
/// lui (listes vides, détails, pages et progression introuvables).
#[tokio::test]
async fn a_reader_sees_only_the_libraries_opened_to_him() {
    let f = fixture().await;
    let admin = crate::tests::viewer(&f.db).await;
    let bob =
        f.db.create_user("bob", "mot de passe", crate::Role::Reader)
            .await
            .unwrap();
    // Le lecteur reçoit toutes les bibliothèques à sa création : on lui retire « Lib ».
    let only_other = crate::UserChange {
        libraries: Some(vec![f.other.id]),
        ..Default::default()
    };
    f.db.update_user(bob.id, only_other).await.unwrap();
    let bob = f.db.viewer(bob.id).await.unwrap();
    assert!(!bob.admin);

    let names = |libs: Vec<LibrarySummary>| libs.into_iter().map(|l| l.name).collect::<Vec<_>>();
    assert_eq!(
        names(f.db.library_summaries(&bob).await.unwrap()),
        ["Autre"]
    );
    assert_eq!(
        names(f.db.library_summaries(&admin).await.unwrap()),
        ["Autre", "Lib"]
    );
    // Le chemin sur le serveur n'est montré qu'à l'administrateur.
    assert_eq!(f.db.library_summaries(&bob).await.unwrap()[0].root, "");
    assert!(
        !f.db.library_summaries(&admin).await.unwrap()[0]
            .root
            .is_empty()
    );
    let series: Vec<String> =
        f.db.all_series(&bob)
            .await
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect();
    assert_eq!(series, ["Autre"]);
    assert!(f.db.series_of(&bob, f.library.id).await.unwrap().is_none());
    assert!(f.db.series_of(&bob, f.other.id).await.unwrap().is_some());

    let hidden = f.series("Série").await.id;
    let tome: VolumeId = f.volumes[&1].parse().unwrap();
    let page = f.pages[&1][0];
    assert!(f.db.series_detail(&bob, hidden).await.unwrap().is_none());
    assert!(f.db.series_settings(&bob, hidden).await.unwrap().is_none());
    assert!(f.db.volume_detail(&bob, &tome).await.unwrap().is_none());
    assert!(f.db.pages_of(&bob, &tome).await.unwrap().is_none());
    assert!(f.db.page_source(&bob, &page).await.unwrap().is_none());
    assert_eq!(
        f.db.save_progress(&bob, &tome, &page).await.unwrap(),
        crate::SaveProgress::UnknownVolume
    );
    assert!(!f.db.clear_progress(&bob, &tome).await.unwrap());

    // Lu par l'administrateur : n'apparaît pas dans « Continuer la lecture » du lecteur.
    f.db.save_progress(&admin, &tome, &page).await.unwrap();
    let visible: VolumeId = f.volumes[&9].parse().unwrap();
    f.db.save_progress(&bob, &visible, &f.pages[&9][0])
        .await
        .unwrap();
    let next: Vec<String> =
        f.db.continue_reading(&bob, 10)
            .await
            .unwrap()
            .into_iter()
            .map(|c| c.series_name)
            .collect();
    assert_eq!(next, ["Autre"]);

    // Ouverte de nouveau : tout réapparaît.
    f.db.share_library(f.library.id).await.unwrap();
    assert!(f.db.series_detail(&bob, hidden).await.unwrap().is_some());
    assert!(f.db.page_source(&bob, &page).await.unwrap().is_some());
}

/// Retour d'usage (2026-11-21) : un tome commencé, puis toute la série marquée lue ; elle doit
/// quitter « Continuer la lecture ».
#[tokio::test]
async fn a_series_marked_read_leaves_continue_reading() {
    let f = fixture().await;
    let me = crate::tests::viewer(&f.db).await;
    f.read(2, 1).await;
    let id = f.series("Série").await.id;
    assert_eq!(f.db.continue_reading(&me, 20).await.unwrap().len(), 1);
    f.db.mark_series(&me, id, true).await.unwrap();
    let left: Vec<_> =
        f.db.continue_reading(&me, 20)
            .await
            .unwrap()
            .into_iter()
            .map(|c| (c.series_name, c.volume.progress))
            .collect();
    assert!(left.is_empty(), "{left:?}");
}

fn numbered(kind: NameKind, number: Option<f64>, end: Option<f64>) -> SeriesVolume {
    SeriesVolume {
        volume_id: String::new(),
        kind,
        number,
        number_end: end,
        status: Status::Ok,
        page_count: 1,
        cover_page_id: None,
        file_name: String::new(),
        format: "cbz".into(),
        size: 0,
        added_at: None,
        progress: None,
        title: None,
    }
}

#[test]
fn missing_volumes_are_the_numbers_no_file_covers() {
    use NameKind::{Chapter, Special, Unknown, Volume};
    let files = [
        numbered(Volume, Some(1.0), None),
        // « T03-05 » couvre trois numéros ; un hors-série (2.5) n'en couvre aucun.
        numbered(Volume, Some(3.0), Some(5.0)),
        numbered(Volume, Some(2.5), None),
        numbered(Unknown, Some(7.0), None),
        // Un chapitre ou un spécial ne remplace pas un tome ; un tome au-delà du compte ne gêne pas.
        numbered(Chapter, Some(6.0), None),
        numbered(Special, Some(8.0), None),
        numbered(Volume, Some(12.0), None),
        numbered(Volume, None, None),
    ];
    assert_eq!(missing_volumes(Some(9), &files), Some(vec![2, 6, 8, 9]));
    assert_eq!(missing_volumes(Some(1), &files), Some(vec![]));
    // Nombre inconnu, ou série rangée en chapitres : rien à comparer.
    assert_eq!(missing_volumes(None, &files), None);
    assert_eq!(
        missing_volumes(Some(5), &[numbered(Chapter, Some(1.0), None)]),
        None
    );
    // Une valeur absurde reste bornée.
    assert_eq!(
        missing_volumes(Some(u32::MAX), &files).unwrap().len(),
        2000 - 6
    );
}
