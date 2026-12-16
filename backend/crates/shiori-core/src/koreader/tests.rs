use std::io::Cursor;

use super::*;

fn order(format: &str, names: &[&str]) -> Vec<usize> {
    let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    page_order(format, &names)
}

fn md5(bytes: &[u8]) -> String {
    Md5::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn the_fingerprint_reads_the_same_samples_as_koreader() {
    // Le premier Kio, puis ceux qui commencent à 1, 4 et 16 Kio ; rien à 64 Kio.
    let file: Vec<u8> = (0..40_000u32).map(|i| (i / 7 % 251) as u8).collect();
    let samples = [0, 1024, 4096, 16384].map(|at| &file[at..at + 1024]);
    assert_eq!(
        fingerprint(&mut Cursor::new(&file)).unwrap(),
        md5(&samples.concat())
    );
    // Un dernier extrait incomplet compte ; un fichier vide aussi a une empreinte.
    let short = &file[..1500];
    assert_eq!(fingerprint(&mut Cursor::new(short)).unwrap(), md5(short));
    assert_eq!(
        fingerprint(&mut Cursor::new(b"")).unwrap(),
        "d41d8cd98f00b204e9800998ecf8427e"
    );
}

#[test]
fn pages_follow_the_order_of_mupdf() {
    // Nombres, casse, zéros en tête : comme chez nous.
    assert_eq!(order("cbz", &["10.jpg", "2.JPG", "001.png"]), [2, 1, 0]);
    assert_eq!(order("cbz", &["b.jpg", "A.jpg"]), [1, 0]);
    // Un nom qui en prolonge un autre passe après.
    assert_eq!(order("cbz", &["1.jpg.jpg", "1.jpg"]), [1, 0]);
    // L'espace précède `/` : l'inverse de notre ordre, dossier par dossier.
    let names = ["ch/1.jpg", "ch 2/1.jpg"];
    assert_eq!(order("cbz", &names), [1, 0]);
    assert_eq!(
        crate::compare_entry_names(names[0], b"", names[1], b""),
        Ordering::Less
    );
}

#[test]
fn only_the_files_koreader_shows_have_a_number() {
    assert_eq!(
        order("cbz", &["1.avif", "2.webp", "sans extension", "3.Jpeg"]),
        [1, 3]
    );
    assert_eq!(order("pdf", &["10", "2"]), [0, 1]);
}

#[test]
fn a_rar_separator_is_a_slash() {
    // `\` vient après les lettres, `/` avant.
    let names = ["chA\\1.jpg", "ch\\1.jpg"];
    assert_eq!(order("cbr", &names), [1, 0]);
    assert_eq!(order("cbz", &names), [0, 1]);
}

#[test]
fn a_number_too_long_overflows_like_in_mupdf() {
    // 2^32 vaut 0 sur 32 bits.
    assert_eq!(order("cbz", &["1.jpg", "4294967296.jpg"]), [1, 0]);
}
