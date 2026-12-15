//! Grande bibliothèque pour mesurer Shiori sous charge (lot 1.5d) : `séries` dossiers de
//! `tomes` CBZ minuscules, aux noms variés (accents, nombres, titres très longs, initiales de A à
//! Z et chiffres pour l'index alphabétique). Chaque tome a une première page unique : aucun
//! fichier n'en double un autre (l'identité d'un tome est le hash du fichier).
//!
//! `cargo run --release -p shiori-testkit --example big_library -- <dossier> <séries> [tomes]`

use std::fs;
use std::path::Path;

use shiori_testkit::{STORED, png, write_zip};

const WORDS: &[&str] = &[
    "Akira", "Bleu", "Château", "Dragon", "Été", "Fleur", "Golgo", "Hôtel", "Île", "Jardin",
    "Kaiju", "Lune", "Mer", "Nuit", "Océan", "Pluie", "Quête", "Rōnin", "Soleil", "Terre",
    "Ultime", "Vent", "Wagon", "Xénon", "Yūrei", "Zéphyr", "20th", "3", "Ōoku", "the",
];

fn series_name(i: usize) -> String {
    let word = WORDS[i % WORDS.len()];
    match i % 7 {
        0 => format!("{word} {i}"),
        1 => format!(
            "{word} – l'histoire très longue d'un titre qui ne tient jamais sur deux lignes {i}"
        ),
        2 => format!("{word} no Kuni {i}"),
        3 => format!("{word} {} {i}", WORDS[(i / 7) % WORDS.len()]),
        _ => format!("{word} {i:05}"),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let usage = "usage : big_library <dossier> <séries> [tomes par série, 3]";
    let root = args.next().expect(usage);
    let series: usize = args.next().expect(usage).parse().expect(usage);
    let volumes: usize = args.next().map_or(3, |n| n.parse().expect(usage));
    let shared = png(8, 12, [40, 40, 40]);
    let mut n = 0u32;
    for i in 0..series {
        let dir = Path::new(&root).join(series_name(i));
        fs::create_dir_all(&dir).unwrap();
        for v in 1..=volumes {
            n += 1;
            let first = png(8, 12, [(n >> 16) as u8, (n >> 8) as u8, n as u8]);
            write_zip(
                &dir,
                &format!("Tome {v:02}.cbz"),
                &[("001.png", &first, STORED), ("002.png", &shared, STORED)],
            );
        }
    }
    println!("{series} séries, {n} tomes dans {root}");
}
