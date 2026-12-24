//! Écran de lancement : le crabe de l'icône et une barre qui se remplit.
use rustymaths::pretty::LARGE;

use crate::ui::{self, frame, rect, Color, ACCENT, BACKGROUND, HEIGHT, LINE, PANEL, TEXT, WIDTH};

/// Durée de l'écran, en tours de boucle de 50 ms.
pub const STEPS: i32 = 14;
/// La barre met ce temps pour ses deux premiers tiers, puis finit d'un coup.
const SLOW_STEPS: i32 = 12;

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
const LOGO_TOP: i32 = 42;

const NAME: &str = "RustyMaths";
const NAME_TOP: i32 = 150;

/// Barre, cadre compris.
const BAR_WIDTH: i32 = 148;
const BAR_HEIGHT: i32 = 10;
const BAR_LEFT: i32 = (WIDTH - BAR_WIDTH) / 2;
const BAR_TOP: i32 = 182;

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

/// Dessine la barre à l'étape `step`, sur `STEPS`, et le reste seulement si `all`.
pub fn draw(step: i32, all: bool) {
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
