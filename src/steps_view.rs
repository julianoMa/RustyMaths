//! Écran des étapes de calcul.
use rustymaths::label::push_int;
use rustymaths::layout::{measure, Look as Font};
use rustymaths::pretty::{length, SMALL};
use rustymaths::study::{Look, Workspace};
use rustymaths::text::Text;

use crate::ui::{self, rect, small, ACCENT, BACKGROUND, BOTTOM, MUTED, PANEL, TEXT, TOP, WIDTH};

const LEFT: i32 = 14;
const RIGHT: i32 = WIDTH - 8;
/// Hauteur d'une ligne de phrase.
const LINE: i32 = 17;
const FONT: Font = Font::new(false, false);

/// Écrit une phrase en allant à la ligne entre les mots. Renvoie la fin et la
/// dernière ligne.
fn sentence(text: &str, mut y: i32, fg: ui::Color, bg: ui::Color, draw: bool) -> (i32, i32) {
    let mut x = LEFT;
    for word in text.split(' ') {
        let width = length(word) * SMALL;
        if x > LEFT && x + width > RIGHT {
            (x, y) = (LEFT, y + LINE);
        }
        if draw {
            small(word, x, y, fg, bg);
        }
        x += width + SMALL;
    }
    (x, y)
}

/// Dessine une ligne des étapes en `y`, et renvoie sa hauteur, même sans dessiner.
fn line(look: Look, label: &str, formula: &[u8], y: i32, draw: bool) -> i32 {
    let (margin, padding) = match look {
        Look::Title | Look::Result => (4, 3),
        _ => (0, 1),
    };
    let (label_color, color, bg) = match look {
        Look::Title => (ACCENT, TEXT, PANEL),
        Look::Rule => (MUTED, ui::UP, BACKGROUND),
        Look::Plain => (MUTED, TEXT, BACKGROUND),
        Look::Result => (ui::UP, TEXT, ui::UP_TINT),
    };
    let lay = |draw: bool| {
        let top = y + margin + padding;
        let size = measure(formula, FONT);
        if label.is_empty() {
            return ui::flow(formula, LEFT, top, RIGHT, color, bg, draw).max(top + 13);
        }
        let (end, last) = sentence(label, top, label_color, bg, false);
        // La formule à côté de la phrase si elle tient, dessous sinon.
        if last == top && end + size.width <= RIGHT {
            let axis = top + size.up.max(FONT.axis());
            if draw {
                sentence(label, axis - FONT.axis(), label_color, bg, true);
                ui::math_at(formula, FONT, end, axis, color, bg);
            }
            return axis + size.down.max(7);
        }
        if draw {
            sentence(label, top, label_color, bg, true);
        }
        ui::flow(formula, LEFT, last + LINE, RIGHT, color, bg, draw).max(last + LINE)
    };
    let end = lay(false) + padding;
    if draw {
        if margin > 0 {
            rect(8, y + margin, WIDTH - 16, end - y - margin, bg);
        }
        lay(true);
        if margin > 0 {
            rect(8, y + margin, 3, end - y - margin, label_color);
        }
    }
    end + margin / 2 - y
}

/// Parcourt les lignes de `top` à `end` ; `None` s'il en reste sous l'écran, sinon
/// l'ordonnée de la fin.
fn walk(work: &Workspace, top: usize, end: usize, draw: bool) -> Option<i32> {
    let mut y = TOP + 3;
    for (i, (look, label, formula)) in work.steps.lines().enumerate().take(end).skip(top) {
        let height = line(look, label, formula, y, false);
        // Une ligne trop haute pour l'écran est coupée, faute de mieux.
        if y + height > BOTTOM && i > top {
            return None;
        }
        if draw {
            line(look, label, formula, y, true);
        }
        y += height;
    }
    Some(y)
}

/// Reste-t-il des lignes plus bas, avant `end` ?
pub fn overflows(work: &Workspace, top: usize, end: usize) -> bool {
    walk(work, top, end, false).is_none()
}

/// Première ligne à montrer pour voir jusqu'à `end`, sans cacher la ligne `new`.
pub fn follow(work: &Workspace, top: usize, new: usize, end: usize) -> usize {
    (top..new).find(|&top| !overflows(work, top, end)).unwrap_or(new.max(top))
}

/// Toutes les lignes ; `middle` et `right` rappellent les autres touches.
pub fn draw(work: &Workspace, top: usize, middle: &str, right: &str) {
    let more = walk(work, top, work.steps.len(), true).is_none();
    draw_help(top, more, middle, right);
}

/// Seulement les `count` premières étapes : les autres sont à découvrir.
pub fn draw_first(work: &Workspace, top: usize, count: usize) {
    let total = work.steps.count();
    if count >= total {
        draw(work, top, "", "Retour : réponse");
        return;
    }
    let bottom = walk(work, top, work.steps.lines_of(count), true);
    if let Some(y) = bottom.filter(|y| y + 22 <= BOTTOM) {
        small("Cherche la suite, puis appuie sur EXE.", LEFT, y + 6, MUTED, BACKGROUND);
    }
    let mut next = Text::<32>::new();
    next.push("EXE : étape ".as_bytes());
    push_int(count as i64 + 1, &mut next);
    next.push(b"/");
    push_int(total as i64, &mut next);
    draw_help(top, bottom.is_none(), next.as_str(), "OK : tout");
}

fn draw_help(top: usize, more: bool, middle: &str, right: &str) {
    let scroll = match (top > 0, more) {
        (_, true) => "Bas : suite",
        (true, false) => "Haut : début",
        _ => "",
    };
    ui::help(scroll, middle, right);
}
