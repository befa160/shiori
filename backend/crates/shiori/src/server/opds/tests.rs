use super::*;

fn volume(kind: NameKind, number: Option<f64>, number_end: Option<f64>) -> SeriesVolume {
    SeriesVolume {
        volume_id: "v".into(),
        kind,
        number,
        number_end,
        status: Status::Ok,
        page_count: 10,
        cover_page_id: None,
        file_name: "a.cbz".into(),
        format: "cbz".into(),
        size: 0,
        added_at: None,
        progress: None,
        title: None,
    }
}

#[test]
fn volumes_are_named_like_in_the_interface() {
    use NameKind::{Chapter, Special, Unknown, Volume};
    for (kind, number, end, fr, en) in [
        (Volume, Some(3.0), None, "Tome 3", "Volume 3"),
        (Volume, Some(1.0), Some(3.0), "Tomes 1–3", "Volumes 1–3"),
        (Chapter, Some(10.5), None, "Chapitre 10,5", "Chapter 10.5"),
        (
            Chapter,
            Some(1.0),
            Some(2.0),
            "Chapitres 1–2",
            "Chapters 1–2",
        ),
        (Special, Some(2.0), None, "Spécial 2", "Special 2"),
        (Special, None, None, "Spécial", "Special"),
        (Unknown, Some(4.0), None, "N° 4", "No. 4"),
        (Unknown, None, None, "a.cbz", "a.cbz"),
    ] {
        let v = volume(kind, number, end);
        assert_eq!(volume_label(&v, Language::Fr), fr);
        assert_eq!(volume_label(&v, Language::En), en);
    }
}

#[test]
fn a_damaged_volume_says_so() {
    let mut v = volume(NameKind::Volume, Some(1.0), None);
    v.status = Status::Error;
    let entry = volume_entry(&v, "Série", &[], Language::Fr);
    let about = entry.content.unwrap().text;
    assert_eq!(about, "10 pages, fichier en erreur, voir Shiori");
    assert_eq!(entry.updated, UNDATED);
    assert_eq!(entry.link.len(), 1, "pas de couverture connue");
}

#[test]
fn each_format_has_its_media_type() {
    assert_eq!(media_type("cbz"), "application/vnd.comicbook+zip");
    assert_eq!(media_type("cbr"), "application/vnd.comicbook-rar");
    assert_eq!(media_type("pdf"), "application/pdf");
    assert!(media_type("cbz").starts_with(COMIC) && media_type("cbr").starts_with(COMIC));
}

#[test]
fn pages_follow_each_other_without_losing_the_other_parameters() {
    let all: Vec<usize> = (0..PER_PAGE * 2 + 1).collect();
    let mut seen = Vec::new();
    for (page, more) in [(None, true), (Some(2), true), (Some(3), false)] {
        let mut items = all.clone();
        assert_eq!(paginate(&mut items, page), more, "{page:?}");
        seen.extend(items);
    }
    assert_eq!(seen, all);
    for page in [0, 1] {
        let mut items = all.clone();
        paginate(&mut items, Some(page));
        assert_eq!(items[0], 0);
    }
    let mut items = all;
    assert!(!paginate(&mut items, Some(usize::MAX)));
    assert!(items.is_empty());

    let uri: Uri = "/api/opds/series?page=2&q=%C3%A9t%C3%A9&library=1"
        .parse()
        .unwrap();
    assert_eq!(
        next_page(&uri, Some(2)),
        "/api/opds/series?q=%C3%A9t%C3%A9&library=1&page=3"
    );
    let uri: Uri = "/api/opds/new".parse().unwrap();
    assert_eq!(next_page(&uri, None), "/api/opds/new?page=2");
}

#[test]
fn file_names_keep_their_accents_and_cannot_break_the_header() {
    assert_eq!(
        disposition("Été \"1\" 100%.cbz"),
        "attachment; filename=\"_t_ _1_ 100_.cbz\"; filename*=UTF-8''%C3%89t%C3%A9%20%221%22%20100%25.cbz"
    );
    let injected = disposition("a\r\nX: 1.cbz");
    assert!(HeaderValue::from_str(&injected).is_ok(), "{injected}");
}

#[tokio::test]
async fn a_control_character_does_not_make_the_feed_unreadable() {
    let entry = folder(
        "A\u{1}B < C & \u{1f600}".into(),
        "x",
        NAVIGATION,
        "/a?b=1&c=2".into(),
    );
    let uri: Uri = "/api/opds".parse().unwrap();
    let response = feed(NAVIGATION, &uri, "Shiori".into(), vec![entry], None);
    let body = response.unwrap().into_body();
    let body = axum::body::to_bytes(body, usize::MAX).await.unwrap();
    let xml = std::str::from_utf8(&body).unwrap();
    assert!(
        xml.contains("<title>AB &lt; C &amp; \u{1f600}</title>"),
        "{xml}"
    );
    assert!(xml.contains("/a?b=1&amp;c=2"), "{xml}");
}
