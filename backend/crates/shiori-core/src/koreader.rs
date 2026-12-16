//! Ce que KOReader voit d'un fichier : son empreinte (MD5 de 12 extraits) et le numéro de ses
//! pages, différents des nôtres. Écrit d'après le comportement de KOReader et de MuPDF, sans
//! reprendre leur code.

use std::cmp::Ordering;
use std::io::{self, Read, Seek, SeekFrom};

use md5::{Digest, Md5};

/// Extensions que le MuPDF de KOReader compte comme des pages dans une archive (pas l'AVIF).
const EXTENSIONS: [&str; 22] = [
    "bmp", "gif", "hdp", "j2k", "jb2", "jbig2", "jp2", "jpeg", "jpg", "jpx", "jxr", "pam", "pbm",
    "pgm", "pkm", "png", "pnm", "ppm", "tif", "tiff", "wdp", "webp",
];

/// Empreinte d'un document : 1 Kio au début, puis à 1 Kio, 4 Kio, 16 Kio… jusqu'à 1 Gio ou à la
/// fin du fichier. (KOReader calcule le premier décalage par `1024 << -2`, qui vaut 0 en LuaJIT.)
pub fn fingerprint(file: &mut (impl Read + Seek)) -> io::Result<String> {
    let mut md5 = Md5::new();
    for offset in std::iter::once(0).chain((0..=10).map(|i| 1024u64 << (2 * i))) {
        file.seek(SeekFrom::Start(offset))?;
        let mut sample = Vec::with_capacity(1024);
        if file.by_ref().take(1024).read_to_end(&mut sample)? == 0 {
            break;
        }
        md5.update(&sample);
    }
    Ok(md5.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Positions, dans `names`, des pages que KOReader montre, dans son ordre à lui. Un PDF n'a pas
/// de noms de fichiers : ses pages sont déjà dans le bon ordre.
// shortcut: une image écartée au scan (`__MACOSX/._1.jpg`) est une page de plus pour KOReader ; triée presque toujours après les vraies pages, elle ne décale rien. Garder les entrées écartées en base si un cas réel décale.
pub fn page_order(format: &str, names: &[String]) -> Vec<usize> {
    if format == "pdf" {
        return (0..names.len()).collect();
    }
    // Dans un RAR, KOReader lit `/` là où le fichier écrit `\`.
    let names: Vec<String> = names
        .iter()
        .map(|n| match format {
            "cbr" => n.replace('\\', "/"),
            _ => n.clone(),
        })
        .collect();
    let mut order: Vec<usize> = (0..names.len())
        .filter(|&i| {
            names[i]
                .rsplit_once('.')
                .is_some_and(|(_, e)| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
        })
        .collect();
    order.sort_by(|&a, &b| compare(names[a].as_bytes(), names[b].as_bytes()));
    order
}

/// Ordre de MuPDF : octet par octet sans tenir compte de la casse, une suite de chiffres valant
/// un nombre. Le séparateur de dossiers est un caractère comme un autre, d'où l'écart avec
/// [`crate::compare_entry_names`] (`ch 1/` avant `ch/`, l'espace précédant `/`).
fn compare(mut a: &[u8], mut b: &[u8]) -> Ordering {
    let digit = |s: &[u8]| s.first().is_some_and(u8::is_ascii_digit);
    while !(a.is_empty() && b.is_empty()) {
        let (x, y) = match digit(a) && digit(b) {
            true => (number(&mut a), number(&mut b)),
            false => (letter(&mut a), letter(&mut b)),
        };
        if x != y {
            return x.cmp(&y);
        }
    }
    Ordering::Equal
}

/// Nombre en tête, sur 32 bits comme dans MuPDF (un horodatage trop long y déborde).
fn number(s: &mut &[u8]) -> i32 {
    let mut n = 0i32;
    while let Some((c, rest)) = s.split_first()
        && c.is_ascii_digit()
    {
        n = n.wrapping_mul(10).wrapping_add(i32::from(c - b'0'));
        *s = rest;
    }
    n
}

/// Octet en tête, en majuscule ; 0 au bout du nom.
fn letter(s: &mut &[u8]) -> i32 {
    let Some((c, rest)) = s.split_first() else {
        return 0;
    };
    *s = rest;
    i32::from(c.to_ascii_uppercase())
}

#[cfg(test)]
mod tests;
