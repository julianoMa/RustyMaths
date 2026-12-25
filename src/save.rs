//! Ce qui est gardé après la fermeture : les réglages, la dernière astuce et l'historique.
//!
//! La calculatrice range ses scripts Python dans une zone de sa mémoire vive, en
//! enregistrements : taille sur deux octets, nom suivi d'un zéro, contenu. Une taille
//! nulle marque la fin. On y ajoute le nôtre, de taille fixe, une seule fois ; ensuite on
//! ne change que son contenu, sans jamais déplacer ni effacer ceux des autres.
use crate::history::{History, CAPACITY};

const NAME: &[u8] = b"rustymaths.sav\0";
const EXPR: usize = 64;
/// Version, thème (un bit) et astuce (les sept autres), nombre de fonctions (trois bits),
/// couleur (les trois suivants) et étapes (un bit), puis pour chaque fonction sa longueur et son texte. Les
/// premières versions laissaient à zéro les bits de la couleur et des étapes : leurs
/// fichiers se lisent toujours.
pub const SIZE: usize = 4 + CAPACITY * EXPR;
const VERSION: [u8; 2] = *b"R1";
const RECORD: usize = 2 + NAME.len() + SIZE;

/// Les réglages, et l'astuce du dernier lancement.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Settings {
    pub dark: bool,
    pub tip: u8,
    /// Numéro de la couleur de l'application, de 0 à 7.
    pub color: u8,
    /// Montrer d'un coup toutes les étapes d'une réponse, et non une par une.
    pub all_steps: bool,
}

fn size_at(records: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes([*records.get(at)?, *records.get(at + 1)?]) as usize)
}

/// Le contenu de notre enregistrement, créé s'il n'existe pas encore. `None` s'il n'y a
/// plus de place, ou au moindre doute sur ce que contient `records`.
pub fn find(records: &mut [u8]) -> Option<&mut [u8; SIZE]> {
    let mut at = 0;
    loop {
        let size = size_at(records, at)?;
        if size == 0 {
            break;
        }
        let record = records.get(at..at + size)?;
        // Un nom d'au moins un caractère, puis son zéro.
        if size < 4 || !record[2..].contains(&0) {
            return None;
        }
        if record[2..].starts_with(NAME) {
            // Une autre taille : une autre version de l'application, qu'on laisse.
            return match size {
                RECORD => records[at..at + size].last_chunk_mut(),
                _ => None,
            };
        }
        at += size;
    }
    // Il faut aussi la place des deux zéros de la fin.
    let free = records.get_mut(at..at + RECORD + 2)?;
    free[2..].fill(0);
    free[2..2 + NAME.len()].copy_from_slice(NAME);
    // La taille en dernier : jusque-là, l'enregistrement n'existe pas.
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    free[..2].copy_from_slice(&(RECORD as u16).to_le_bytes());
    free[..RECORD].last_chunk_mut()
}

pub fn write(data: &mut [u8; SIZE], settings: &Settings, history: &History) {
    let items = history.items();
    data[..2].copy_from_slice(&VERSION);
    data[2] = settings.tip << 1 | settings.dark as u8;
    data[3] = (settings.all_steps as u8) << 6 | (settings.color & 7) << 3 | items.len() as u8;
    for (slot, item) in data[4..].chunks_exact_mut(EXPR).zip(items) {
        let text = item.as_bytes();
        slot[0] = text.len() as u8;
        slot[1..=text.len()].copy_from_slice(text);
    }
}

/// Reprend l'historique et renvoie les réglages. Des données abîmées sont ignorées.
pub fn read(data: &[u8; SIZE], history: &mut History) -> Option<Settings> {
    if data[..2] != VERSION {
        return None;
    }
    let count = ((data[3] & 7) as usize).min(CAPACITY);
    // Du plus ancien au plus récent.
    for slot in data[4..].chunks_exact(EXPR).take(count).rev() {
        let text = slot.get(1..=slot[0] as usize).unwrap_or(&[]);
        if text.iter().all(|c| c.is_ascii_graphic()) {
            history.push(text);
        }
    }
    Some(Settings {
        dark: data[2] & 1 == 1,
        tip: data[2] >> 1,
        color: data[3] >> 3 & 7,
        all_steps: data[3] >> 6 & 1 == 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;
    use std::vec::Vec;

    fn record(name: &str, content: &[u8]) -> Vec<u8> {
        let size = (2 + name.len() + 1 + content.len()) as u16;
        [&size.to_le_bytes(), name.as_bytes(), b"\0", content].concat()
    }

    fn texts(history: &History) -> Vec<&str> {
        history.items().iter().map(|t| t.as_str()).collect()
    }

    #[test]
    fn relecture() {
        let mut history = History::new();
        let long = "x+".repeat(31) + "x";
        for expr in ["1", "2", "3", "4", "x^2", "sin(x)", "ln(x)", &long] {
            history.push(expr.as_bytes());
        }
        let mut data = [0; SIZE];
        let mut empty = History::new();
        assert!(read(&data, &mut empty).is_none() && empty.items().is_empty());
        let settings = Settings { dark: true, tip: 5, color: 4, all_steps: true };
        write(&mut data, &settings, &history);
        let mut found = History::new();
        assert_eq!(read(&data, &mut found), Some(settings));
        assert_eq!(texts(&found), texts(&history));
        // Des données quelconques ne font rien planter.
        for i in 2..SIZE {
            let mut data = data;
            data[i] = 255;
            read(&data, &mut History::new());
        }
    }

    /// Un fichier écrit avant le choix de la couleur.
    #[test]
    fn ancienne_version() {
        let mut data = [0; SIZE];
        data[..4].copy_from_slice(&[b'R', b'1', 5 << 1 | 1, 7]);
        for (slot, digit) in data[4..].chunks_exact_mut(EXPR).zip(b'1'..) {
            slot[..2].copy_from_slice(&[1, digit]);
        }
        let mut found = History::new();
        let settings = Settings { dark: true, tip: 5, ..Settings::default() };
        assert_eq!(read(&data, &mut found), Some(settings));
        assert_eq!(texts(&found), ["1", "2", "3", "4", "5", "6", "7"]);
    }

    #[test]
    fn enregistrements() {
        let scripts = [record("a.py", b"\x01print(1)\0"), record("b.py", b"\0x=2\0")].concat();
        let mut records = scripts.clone();
        records.resize(2000, 0);
        find(&mut records).unwrap()[7] = 42;
        // Retrouvé au même endroit, sans toucher au reste.
        assert_eq!(find(&mut records).unwrap()[7], 42);
        assert_eq!(records[..scripts.len()], scripts);
        let end = scripts.len() + RECORD;
        assert!(records[end..].iter().all(|&b| b == 0));
        // Un script ajouté ensuite, puis le nôtre déplacé par la calculatrice.
        let ours = records[scripts.len()..end].to_vec();
        let mut moved = [record("c.py", b"\0"), ours, record("d.py", b"\0y\0")].concat();
        moved.extend([0; 2]);
        let before = moved.clone();
        assert_eq!(find(&mut moved).unwrap()[7], 42);
        assert_eq!(moved, before);
    }

    #[test]
    fn sans_place_ou_abime() {
        let full = record("a.py", &vec![7; 900]);
        for extra in [0, 2, RECORD, RECORD + 1] {
            let mut records = full.clone();
            records.resize(full.len() + extra, 0);
            let before = records.clone();
            assert!(find(&mut records).is_none());
            assert_eq!(records, before);
        }
        let mut records = full.clone();
        records.resize(full.len() + RECORD + 2, 0);
        assert!(find(&mut records).is_some());
        // Une taille qui sort de la zone, trop petite, ou un nom sans fin.
        for bad in [vec![255, 255, 65, 0], vec![3, 0, 0], vec![5, 0, 65, 65, 65], vec![1]] {
            let mut records = bad.clone();
            if bad.len() > 1 {
                records.resize(1000, 0);
            }
            let before = records.clone();
            assert!(find(&mut records).is_none(), "{bad:?}");
            assert_eq!(records, before);
        }
        let mut other = record("rustymaths.sav", b"autre version");
        other.resize(1000, 0);
        assert!(find(&mut other).is_none());
    }
}
