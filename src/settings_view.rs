//! Écran des réglages, ouvert par la boîte à outils.
use rustymaths::save::Settings;

use crate::ui::{
    self, frame, rect, small, small_right, ACCENT, LINE, MUTED, PANEL, SELECTED, TEXT, WIDTH,
};

/// Nombre de réglages.
pub const ROWS: usize = 3;
const HEIGHT: i32 = 46;
const GAP: i32 = 6;

/// Nombre de choix, et celui en cours.
pub fn choice(settings: &Settings, row: usize) -> (u8, u8) {
    match row {
        0 => (2, settings.dark as u8),
        1 => (ui::PALETTES.len() as u8, settings.color),
        _ => (2, settings.all_steps as u8),
    }
}

pub fn choose(settings: &mut Settings, row: usize, choice: u8) {
    match row {
        0 => settings.dark = choice == 1,
        1 => settings.color = choice,
        _ => settings.all_steps = choice == 1,
    }
}

fn texts(settings: &Settings, row: usize) -> (&'static str, &'static str, &'static str) {
    match row {
        0 if settings.dark => ("Thème", "sombre", "Fond noir, texte blanc"),
        0 => ("Thème", "clair", "Fond blanc, texte noir"),
        1 => ("Couleur", ui::palette().name, ""),
        _ if settings.all_steps => ("Étapes", "toutes", "Toute la méthode d'un coup"),
        _ => ("Étapes", "une par une", "Pour chercher avant de voir"),
    }
}

pub fn draw(settings: &Settings, selected: usize) {
    ui::clear();
    ui::title("Paramètres");
    for row in 0..ROWS {
        let y = ui::TOP + GAP + row as i32 * (HEIGHT + GAP);
        let chosen = row == selected;
        let bg = if chosen { SELECTED } else { PANEL };
        rect(8, y, WIDTH - 16, HEIGHT, bg);
        frame(8, y, WIDTH - 16, HEIGHT, if chosen { ACCENT } else { LINE });
        if chosen {
            frame(9, y + 1, WIDTH - 18, HEIGHT - 2, ACCENT);
        }
        let (name, value, detail) = texts(settings, row);
        small(name, 18, y + 7, TEXT, bg);
        // Les flèches disent s'il reste un choix de chaque côté.
        let (count, choice) = choice(settings, row);
        let right = WIDTH - 32;
        small_right(value, right, y + 7, if chosen { ACCENT } else { TEXT }, bg);
        if chosen && choice + 1 < count {
            small(">", right + 7, y + 7, ACCENT, bg);
        }
        if chosen && choice > 0 {
            small_right("<", right - ui::small_width(value) - 7, y + 7, ACCENT, bg);
        }
        small(detail, 18, y + 25, MUTED, bg);
        if row == 1 {
            for (i, palette) in ui::PALETTES.iter().enumerate() {
                let x = 18 + 34 * i as i32;
                rect(x, y + 26, 28, 12, palette.accent);
                if i == choice as usize {
                    frame(x - 2, y + 24, 32, 16, TEXT);
                }
            }
        }
    }
    ui::help("<> : changer", "", "Retour : fermer");
}
