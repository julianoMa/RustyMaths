//! Écran de lancement : le crabe de l'icône, une barre qui se remplit et une astuce.
use rustymaths::pretty::LARGE;

use crate::ui::{
    self, frame, rect, Color, ACCENT, BACKGROUND, HEIGHT, LINE, MUTED, PANEL, TEXT, WIDTH,
};

/// Durée de l'écran, en tours de boucle : le temps de lire l'astuce.
pub const STEPS: i32 = 90;
/// La barre avance tous les trois tours, car chaque dessin attend l'écran.
pub const DRAW_PERIOD: i32 = 3;
/// La barre met ce temps pour ses deux premiers tiers, puis finit d'un coup.
const SLOW_STEPS: i32 = 78;

/// Une par lancement. Au plus 44 caractères, sans accent circonflexe (voir `ui::text`).
static TIPS: [&str; 13] = [
    "Astuce : shift montre toutes les touches",
    "Astuce : Outils change thème et couleur",
    "Accueil : Haut rouvre tes fonctions",
    "Accueil : i ouvre les nombres complexes",
    "Accueil : EXE puis 1 à 8 ouvre une question",
    "Résultat : EXE montre les étapes",
    "Étapes : OK les montre toutes d'un coup",
    "Tableau : EXE dessine la courbe",
    "Variations : Var change l'intervalle",
    "Courbe : + et - pour zoomer",
    "Courbe : OK libère le curseur",
    "Limite : la touche Var écrit ∞",
    "Trop long ? Retour stoppe le calcul",
];

/// Le crabe de `assets/icon.png`, une lettre par couleur (voir `ink`).
#[rustfmt::skip]
static LOGO: [&[u8; 25]; 19] = [
    b".ll..l.............l..ll.",
    b"loo..ol...........lo..ool",
    b"ooo..oo...........oo..ooo",
    b"oool.oo..l..l..l..oo.looo",
    b"ooooloo.lollollol.ooloooo",
    b".ooooooloooooooooloooooo.",
    b"..oooo.ooooooooooo.oooo..",
    b"...ooolooooooooooolooo...",
    b"....ooooooooooooooooo....",
    b"...loooobnooooobnooool...",
    b"....oooonnooooonnoooo....",
    b"...loooonnooooonnooool...",
    b"..loooooooooooooooooool..",
    b"...ooooooonnnnnooooooo...",
    b"..rrooooooonnnooooooorr..",
    b".rr.rrooooooooooooorr.rr.",
    b".r.rr.rrrrrrrrrrrrr.rr.r.",
    b"rr.r..rr..r...r..rr..r.rr",
    b"...r...rr.......rr...r...",
];
/// Côté d'un pixel du logo à l'écran.
const PIXEL: i32 = 5;
const LOGO_TOP: i32 = 34;

const NAME: &str = "RustyMaths";
const NAME_TOP: i32 = 140;

/// Barre, cadre compris.
const BAR_WIDTH: i32 = 148;
const BAR_HEIGHT: i32 = 10;
const BAR_LEFT: i32 = (WIDTH - BAR_WIDTH) / 2;
const BAR_TOP: i32 = 170;
const TIP_TOP: i32 = 196;

fn ink(letter: u8) -> Option<Color> {
    let rgb = match letter {
        b'o' => (247, 102, 32),
        b'r' => (176, 58, 16),
        b'l' => (255, 150, 72),
        b'n' => (20, 16, 20),
        b'b' => (255, 255, 255),
        _ => return None,
    };
    Some(Color::new(rgb, rgb))
}

/// Une astuce au hasard, autre que `last`, celle du lancement précédent.
pub fn pick_tip(last: Option<u8>, random: u32) -> u8 {
    let count = TIPS.len() as u32;
    let tip = match last {
        Some(last) => last as u32 % count + 1 + random % (count - 1),
        None => random % count,
    };
    (tip % count) as u8
}

/// Dessine la barre à l'étape `step`, sur `STEPS`, et le reste seulement si `all`.
pub fn draw(step: i32, tip: u8, all: bool) {
    if all {
        rect(0, 0, WIDTH, HEIGHT, BACKGROUND);
        let left = (WIDTH - PIXEL * LOGO[0].len() as i32) / 2;
        for (row, y) in LOGO.iter().zip((LOGO_TOP..).step_by(PIXEL as usize)) {
            for (&letter, x) in row.iter().zip((left..).step_by(PIXEL as usize)) {
                if let Some(color) = ink(letter) {
                    rect(x, y, PIXEL, PIXEL, color);
                }
            }
        }
        let name_left = (WIDTH - LARGE * NAME.len() as i32) / 2;
        ui::text(NAME, name_left, NAME_TOP, true, TEXT, BACKGROUND);
        let tip = TIPS[tip as usize % TIPS.len()];
        ui::small(tip, (WIDTH - ui::small_width(tip)) / 2, TIP_TOP, MUTED, BACKGROUND);
        rect(BAR_LEFT, BAR_TOP, BAR_WIDTH, BAR_HEIGHT, PANEL);
        frame(BAR_LEFT, BAR_TOP, BAR_WIDTH, BAR_HEIGHT, LINE);
    }
    let full = BAR_WIDTH - 4;
    let slow = full * 2 / 3;
    let filled = if step <= SLOW_STEPS {
        slow * step / SLOW_STEPS
    } else {
        slow + (full - slow) * (step - SLOW_STEPS) / (STEPS - SLOW_STEPS)
    };
    rect(BAR_LEFT + 2, BAR_TOP + 2, filled, BAR_HEIGHT - 4, ACCENT);
}
