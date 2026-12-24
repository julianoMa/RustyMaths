//! Couleurs et éléments communs à tous les écrans.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, Ordering};

use rustymaths::input::Input;
use rustymaths::pretty::{self, pieces, Piece, Style, LARGE, SMALL};

use crate::eadk::{self, draw_text, fill_rect, SCREEN_HEIGHT, SCREEN_WIDTH};

/// Teintes en thème clair et en thème sombre.
#[derive(Clone, Copy)]
pub struct Color {
    light: eadk::Color,
    dark: eadk::Color,
}

type Rgb = (u16, u16, u16);

impl Color {
    pub const fn new(light: Rgb, dark: Rgb) -> Self {
        Self {
            light: eadk::Color::rgb(light.0, light.1, light.2),
            dark: eadk::Color::rgb(dark.0, dark.1, dark.2),
        }
    }

    fn get(self) -> eadk::Color {
        if is_dark() {
            self.dark
        } else {
            self.light
        }
    }
}

static DARK: AtomicBool = AtomicBool::new(false);

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

/// Change de thème ; il faut ensuite redessiner l'écran.
pub fn toggle_theme() {
    DARK.store(!is_dark(), Ordering::Relaxed);
}

pub const BACKGROUND: Color = Color::new((255, 255, 255), (20, 22, 30));
pub const PANEL: Color = Color::new((243, 244, 248), (34, 38, 50));
pub const LINE: Color = Color::new((205, 209, 220), (70, 76, 96));
pub const TEXT: Color = Color::new((20, 22, 30), (236, 238, 244));
pub const MUTED: Color = Color::new((92, 98, 115), (160, 167, 186));
/// Élément choisi.
pub const SELECTED: Color = Color::new((255, 225, 205), (88, 52, 32));
pub const ACCENT: Color = Color::new((176, 58, 16), (255, 150, 95));
/// Ce qui monte ou est positif, puis ce qui descend ou est négatif.
pub const UP: Color = Color::new((20, 92, 190), (120, 176, 255));
pub const UP_TINT: Color = Color::new((226, 238, 253), (28, 44, 76));
pub const DOWN: Color = ACCENT;
pub const DOWN_TINT: Color = Color::new((253, 232, 222), (70, 40, 30));
const BAR: Color = Color::new((27, 34, 56), (44, 52, 82));
const BAR_TEXT: Color = Color::new((255, 255, 255), (255, 255, 255));
const BAR_ACCENT: Color = Color::new((255, 178, 130), (255, 178, 130));

pub const WIDTH: i32 = SCREEN_WIDTH as i32;
pub const HEIGHT: i32 = SCREEN_HEIGHT as i32;
/// Zone libre entre le titre et l'aide.
pub const TOP: i32 = 20;
pub const BOTTOM: i32 = 222;

pub fn rect(x: i32, y: i32, width: i32, height: i32, color: Color) {
    let (left, top) = (x.max(0), y.max(0));
    let (right, bottom) = ((x + width).min(WIDTH), (y + height).min(HEIGHT));
    if left < right && top < bottom {
        let size = ((right - left) as u16, (bottom - top) as u16);
        fill_rect(left as u16, top as u16, size.0, size.1, color.get());
    }
}

pub fn frame(x: i32, y: i32, width: i32, height: i32, border: Color) {
    rect(x, y, width, 1, border);
    rect(x, y + height - 1, width, 1, border);
    rect(x, y, 1, height, border);
    rect(x + width - 1, y, 1, height, border);
}

pub fn clear() {
    rect(0, TOP, WIDTH, BOTTOM - TOP, BACKGROUND);
}

/// Écrit `text` et renvoie l'abscisse de la fin. Rien ne dépasse de l'écran.
pub fn text(text: &str, x: i32, y: i32, large: bool, fg: Color, bg: Color) -> i32 {
    let step = if large { LARGE } else { SMALL };
    let mut end = x;
    // Au plus 45 caractères de 3 octets, et le zéro final.
    let mut buffer = [0u8; 137];
    let mut len = 0;
    for c in text.chars() {
        if end + step > WIDTH || len + 4 > buffer.len() {
            break;
        }
        // La police n'a pas de lettres accentuées, mais des accents à combiner.
        let (base, accent) = match c {
            'à' => ('a', '\u{300}'),
            'è' => ('e', '\u{300}'),
            'é' => ('e', '\u{301}'),
            'É' => ('E', '\u{301}'),
            _ => (c, '\0'),
        };
        len += base.encode_utf8(&mut buffer[len..]).len();
        if accent != '\0' {
            len += accent.encode_utf8(&mut buffer[len..]).len();
        }
        end += step;
    }
    if x >= 0 && y >= 0 && len > 0 {
        if let Ok(line) = CStr::from_bytes_until_nul(&buffer) {
            draw_text(line, x as u16, y as u16, large, fg.get(), bg.get());
        }
    }
    end
}

pub fn small(s: &str, x: i32, y: i32, fg: Color, bg: Color) -> i32 {
    text(s, x, y, false, fg, bg)
}

pub fn small_width(s: &str) -> i32 {
    pretty::length(s) * SMALL
}

pub fn small_right(s: &str, right: i32, y: i32, fg: Color, bg: Color) {
    small(s, right - small_width(s), y, fg, bg);
}

fn piece(p: &Piece, x: i32, y: i32, large: bool, fg: Color, bg: Color) {
    text(p.text, x, if p.raised { y - 4 } else { y }, large && !p.raised, fg, bg);
}

/// Expression mise en forme, sur une ligne ; renvoie l'abscisse de la fin.
pub fn math(expr: &[u8], mut x: i32, y: i32, large: bool, fg: Color, bg: Color) -> i32 {
    for p in pieces(expr, Style::Read) {
        piece(&p, x, y, large, fg, bg);
        x += p.width(large);
    }
    x
}

/// `label` puis l'expression sur une ligne, en grand si elle tient, coupée sinon.
pub fn formula(label: &str, expr: &[u8], y: i32, right: i32) {
    let count = pretty::length(label);
    let large = 8 + count * LARGE + pretty::width(expr, true) <= right;
    let y = if large { y } else { y + 2 };
    let mut x = text(label, 8, y, large, TEXT, BACKGROUND);
    for p in pieces(expr, Style::Read) {
        let end = x + p.width(large);
        if end + 2 * SMALL > right && end + pretty::width(&expr[p.at..], large) > right {
            small("..", x, y, MUTED, BACKGROUND);
            return;
        }
        piece(&p, x, y, large, TEXT, BACKGROUND);
        x = end;
    }
}

/// Expression sur plusieurs lignes, sans couper un exposant de sa base.
pub fn paragraph(expr: &[u8], y: i32, bottom: i32, bg: Color) {
    const LEFT: i32 = 16;
    const RIGHT: i32 = WIDTH - 16;
    let lay = |large: bool, draw: bool| {
        let line = if large { 24 } else { 19 };
        let (mut x, mut y) = (LEFT, y);
        for p in pieces(expr, Style::Read) {
            let width = p.width(large);
            if x + width > RIGHT {
                (x, y) = (LEFT, y + line);
            }
            if draw && y + line <= bottom {
                piece(&p, x, y, large, TEXT, bg);
            }
            x += width;
        }
        y + line
    };
    let large = lay(true, false) <= bottom;
    lay(large, true);
}

/// Champ de saisie. Une expression trop longue défile avec le curseur.
pub fn field<const N: usize>(input: &Input<N>, y: i32, focused: bool) {
    const LEFT: i32 = 16;
    const RIGHT: i32 = WIDTH - 16;
    let expr = input.as_bytes();

    let mut all = pieces(expr, Style::Edit);
    let (mut end, mut cursor, mut raised) = (0, None, false);
    for p in all.by_ref() {
        if cursor.is_none() && p.at >= input.cursor() {
            (cursor, raised) = (Some(end), p.raised);
        }
        end += p.width(true);
    }
    let cursor = cursor.unwrap_or_else(|| {
        raised = all.is_raised();
        end
    });
    let shift = (cursor - (RIGHT - LEFT)).max(0);

    rect(9, y + 1, WIDTH - 18, 32, BACKGROUND);
    frame(8, y, WIDTH - 16, 34, if focused { ACCENT } else { LINE });
    let mut x = LEFT - shift;
    for p in pieces(expr, Style::Edit) {
        let width = p.width(true);
        if x >= LEFT && x + width <= RIGHT {
            piece(&p, x, y + 9, true, TEXT, BACKGROUND);
        }
        x += width;
    }
    if focused {
        let (top, height) = if raised { (y + 5, 14) } else { (y + 8, 19) };
        rect(LEFT + cursor - shift, top, 2, height, ACCENT);
    }
}

pub fn title(page: &str) {
    rect(0, 0, WIDTH, TOP, BAR);
    small("RustyMaths", 8, 3, BAR_TEXT, BAR);
    small_right(page, WIDTH - 8, 3, BAR_ACCENT, BAR);
}

/// Rappel des touches, en bas de l'écran.
pub fn help(left: &str, middle: &str, right: &str) {
    rect(0, BOTTOM, WIDTH, HEIGHT - BOTTOM, PANEL);
    rect(0, BOTTOM, WIDTH, 1, LINE);
    small(left, 8, BOTTOM + 3, MUTED, PANEL);
    small(middle, (WIDTH - small_width(middle)) / 2, BOTTOM + 3, MUTED, PANEL);
    small_right(right, WIDTH - 8, BOTTOM + 3, MUTED, PANEL);
}

/// Trait de deux pixels de large.
pub fn stroke(x0: i32, y0: i32, x1: i32, y1: i32, color: Color) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let steps = dx.abs().max(dy.abs()).max(1);
    for i in 0..=steps {
        rect(x0 + dx * i / steps, y0 + dy * i / steps, 2, 2, color);
    }
}

pub fn arrow(x0: i32, y0: i32, x1: i32, y1: i32, head: i32, color: Color) {
    stroke(x0, y0, x1, y1, color);
    // Pointe : deux traits tournés de 27 degrés environ autour de la flèche.
    let (dx, dy) = ((x1 - x0) as f32, (y1 - y0) as f32);
    let length = libm::sqrtf(dx * dx + dy * dy).max(1.0);
    let (ux, uy) = (dx / length, dy / length);
    for side in [0.5f32, -0.5] {
        for i in 0..head {
            let t = i as f32;
            let x = x1 as f32 - t * (ux - side * uy);
            let y = y1 as f32 - t * (uy + side * ux);
            rect(x as i32, y as i32, 2, 2, color);
        }
    }
}

/// Disque de rayon 4, plein ou évidé, sans déborder des colonnes `from` à `to`.
pub fn dot(x: i32, y: i32, fill: Color, border: Color, (from, to): (i32, i32)) {
    let row = |dy: i32, half: i32, color: Color| {
        let (left, right) = ((x - half).max(from), (x + half + 1).min(to));
        rect(left, y + dy, right - left, 1, color);
    };
    for (dy, half) in [(-4, 1), (-3, 3), (-2, 3), (-1, 4), (0, 4), (1, 4), (2, 3), (3, 3), (4, 1)] {
        row(dy, half, border);
    }
    for (dy, half) in [(-2, 1), (-1, 2), (0, 2), (1, 2), (2, 1)] {
        row(dy, half, fill);
    }
}
