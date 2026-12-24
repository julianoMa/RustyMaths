//! Couleurs et éléments communs à tous les écrans.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use rustymaths::input::Input;
use rustymaths::layout::{self, Canvas, Look};
use rustymaths::pretty::{self, pieces, Piece, Style, LARGE, SMALL};

use crate::eadk::{self, draw_text, fill_rect, SCREEN_HEIGHT, SCREEN_WIDTH};

/// Teintes en thème clair et en thème sombre.
#[derive(Clone, Copy)]
pub struct Color {
    light: eadk::Color,
    dark: eadk::Color,
    role: Role,
}

/// D'où viennent les teintes.
#[derive(Clone, Copy)]
enum Role {
    /// D'elles-mêmes.
    Fixed,
    /// De la couleur choisie dans les paramètres : voir `Palette`.
    Accent,
    Selected,
    Bar,
    BarAccent,
    Tangent,
}

type Rgb = (u16, u16, u16);

impl Color {
    pub const fn new(light: Rgb, dark: Rgb) -> Self {
        Self {
            light: eadk::Color::rgb(light.0, light.1, light.2),
            dark: eadk::Color::rgb(dark.0, dark.1, dark.2),
            role: Role::Fixed,
        }
    }

    const fn chosen(role: Role) -> Self {
        Self { role, ..Self::new((0, 0, 0), (0, 0, 0)) }
    }

    fn get(self) -> eadk::Color {
        let color = match self.role {
            Role::Fixed => self,
            Role::Accent => palette().accent,
            Role::Selected => palette().selected,
            Role::Bar => palette().bar,
            Role::BarAccent => palette().bar_accent,
            // Toujours distincte du curseur de la courbe.
            Role::Tangent if core::ptr::eq(palette(), &PALETTES[GREEN]) => ORANGE,
            Role::Tangent => PALETTES[GREEN].accent,
        };
        if is_dark() {
            color.dark
        } else {
            color.light
        }
    }
}

/// Une couleur au choix pour l'application.
pub struct Palette {
    pub name: &'static str,
    pub accent: Color,
    /// Fond de l'élément choisi.
    selected: Color,
    /// Bandeau du titre, et le nom de l'écran dessus.
    bar: Color,
    bar_accent: Color,
}

const ORANGE: Color = Color::new((176, 58, 16), (255, 150, 95));
const GREEN: usize = 4;

/// La première est celle d'origine. L'ordre compte : c'est le numéro qui est sauvegardé.
pub static PALETTES: [Palette; 5] = [
    Palette {
        name: "orange",
        accent: ORANGE,
        selected: Color::new((255, 225, 205), (88, 52, 32)),
        bar: Color::new((27, 34, 56), (44, 52, 82)),
        bar_accent: Color::new((255, 178, 130), (255, 178, 130)),
    },
    Palette {
        name: "rose",
        accent: Color::new((184, 24, 92), (255, 140, 180)),
        selected: Color::new((253, 220, 234), (86, 36, 58)),
        bar: Color::new((62, 20, 44), (80, 34, 60)),
        bar_accent: Color::new((255, 176, 206), (255, 176, 206)),
    },
    Palette {
        name: "violet",
        accent: Color::new((112, 48, 190), (196, 160, 255)),
        selected: Color::new((234, 222, 252), (62, 44, 98)),
        bar: Color::new((42, 28, 78), (58, 44, 98)),
        bar_accent: Color::new((212, 190, 255), (212, 190, 255)),
    },
    Palette {
        name: "bleu",
        accent: Color::new((0, 94, 150), (110, 196, 255)),
        selected: Color::new((210, 232, 248), (24, 58, 88)),
        bar: Color::new((14, 44, 72), (28, 62, 94)),
        bar_accent: Color::new((160, 214, 250), (160, 214, 250)),
    },
    Palette {
        name: "vert",
        accent: Color::new((20, 106, 58), (112, 214, 152)),
        selected: Color::new((212, 240, 220), (28, 70, 46)),
        bar: Color::new((14, 52, 36), (28, 70, 52)),
        bar_accent: Color::new((160, 232, 188), (160, 232, 188)),
    },
];

static DARK: AtomicBool = AtomicBool::new(false);
static CHOSEN: AtomicU8 = AtomicU8::new(0);

fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

pub fn palette() -> &'static Palette {
    PALETTES.get(CHOSEN.load(Ordering::Relaxed) as usize).unwrap_or(&PALETTES[0])
}

/// Change de thème et de couleur ; il faut ensuite redessiner l'écran.
pub fn set_colors(dark: bool, color: u8) {
    DARK.store(dark, Ordering::Relaxed);
    CHOSEN.store(color, Ordering::Relaxed);
}

pub const BACKGROUND: Color = Color::new((255, 255, 255), (20, 22, 30));
pub const PANEL: Color = Color::new((243, 244, 248), (34, 38, 50));
pub const LINE: Color = Color::new((205, 209, 220), (70, 76, 96));
pub const TEXT: Color = Color::new((20, 22, 30), (236, 238, 244));
pub const MUTED: Color = Color::new((92, 98, 115), (160, 167, 186));
/// Élément choisi.
pub const SELECTED: Color = Color::chosen(Role::Selected);
pub const ACCENT: Color = Color::chosen(Role::Accent);
/// Ce qui monte ou est positif, puis ce qui descend ou est négatif. Ces couleurs ont un
/// sens : elles ne changent pas avec celle de l'application.
pub const UP: Color = Color::new((20, 92, 190), (120, 176, 255));
pub const UP_TINT: Color = Color::new((226, 238, 253), (28, 44, 76));
pub const DOWN: Color = ORANGE;
pub const DOWN_TINT: Color = Color::new((253, 232, 222), (70, 40, 30));
pub const TANGENT: Color = Color::chosen(Role::Tangent);
const BAR: Color = Color::chosen(Role::Bar);
const BAR_TEXT: Color = Color::new((255, 255, 255), (255, 255, 255));
const BAR_ACCENT: Color = Color::chosen(Role::BarAccent);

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
            'À' => ('A', '\u{300}'),
            'ù' => ('u', '\u{300}'),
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

/// Dessine une formule dans deux couleurs.
struct Ink {
    fg: Color,
    bg: Color,
}

impl Canvas for Ink {
    fn text(&mut self, s: &str, x: i32, y: i32, large: bool) {
        text(s, x, y, large, self.fg, self.bg);
    }

    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32) {
        rect(x, y, width, height, self.fg);
    }
}

/// Expression centrée sur la ligne `axis` ; renvoie l'abscisse de la fin.
pub fn math_at(expr: &[u8], look: Look, x: i32, axis: i32, fg: Color, bg: Color) -> i32 {
    x + layout::draw(expr, look, x, axis, &mut Ink { fg, bg }).width
}

/// Expression mise en forme, sur une ligne ; renvoie l'abscisse de la fin.
pub fn math(expr: &[u8], x: i32, y: i32, large: bool, fg: Color, bg: Color) -> i32 {
    let look = Look::new(large, true);
    math_at(expr, look, x, y + look.axis(), fg, bg)
}

/// Présentations d'une formule, de la plus lisible à la plus compacte.
const LOOKS: [Look; 4] = [
    Look::new(true, false),
    Look::new(false, false),
    Look::new(true, true),
    Look::new(false, true),
];

/// `label` puis l'expression, au milieu de la hauteur de `top` à `bottom`, aussi grand
/// que possible. Faux, sans rien dessiner, si elle ne tient pas.
pub fn fit(
    label: &str,
    expr: &[u8],
    x: i32,
    (top, right, bottom): (i32, i32, i32),
    bg: Color,
) -> bool {
    let count = pretty::length(label);
    for look in LOOKS {
        let size = layout::measure(expr, look);
        let start = x + count * if look.large { LARGE } else { SMALL };
        if start + size.width > right || size.height() > bottom - top {
            continue;
        }
        let axis = top + (bottom - top - size.height()) / 2 + size.up;
        text(label, x, axis - look.axis(), look.large, TEXT, bg);
        math_at(expr, look, start, axis, TEXT, bg);
        return true;
    }
    false
}

/// `label` puis l'expression entre `top` et `bottom`, coupée si elle est trop longue.
pub fn formula(label: &str, expr: &[u8], top: i32, bottom: i32, right: i32) {
    if fit(label, expr, 8, (top, right, bottom), BACKGROUND) {
        // Le fond des caractères a pu déborder sur le titre.
        rect(0, TOP - 2, WIDTH, 2, BAR);
        return;
    }
    let y = (top + bottom) / 2 - SMALL;
    let mut x = small(label, 8, y, TEXT, BACKGROUND);
    for p in pieces(expr, Style::Read) {
        let end = x + p.width(false);
        if end + 2 * SMALL > right {
            small("..", x, y, MUTED, BACKGROUND);
            return;
        }
        piece(&p, x, y, false, TEXT, BACKGROUND);
        x = end;
    }
}

/// Expression en petite police, avec retours à la ligne, à partir de `y`. Renvoie
/// l'ordonnée de la fin, même sans dessiner.
pub fn flow(expr: &[u8], x: i32, y: i32, right: i32, fg: Color, bg: Color, draw: bool) -> i32 {
    lines(expr, LOOKS[1], (x, y, right, HEIGHT), fg, bg, draw)
}

/// Réponse sur plusieurs lignes, aussi grande que possible.
pub fn paragraph(expr: &[u8], y: i32, bottom: i32, bg: Color) {
    let area = (16, y, WIDTH - 16, bottom);
    let fits = |look: &Look| lines(expr, *look, area, TEXT, bg, false) <= bottom;
    let look = LOOKS.into_iter().find(fits).unwrap_or(LOOKS[3]);
    lines(expr, look, area, TEXT, bg, true);
}

/// Écrit `expr` dans un rectangle (gauche, haut, droite, bas) en allant à la ligne entre
/// deux termes. Les lignes qui dépassent en bas ne sont pas dessinées.
fn lines(
    expr: &[u8],
    look: Look,
    (left, mut y, right, bottom): (i32, i32, i32, i32),
    fg: Color,
    bg: Color,
    draw: bool,
) -> i32 {
    const GAP: i32 = 4;
    let mut start = 0;
    while start < expr.len() {
        let mut end = layout::next_break(expr, start);
        let mut size = layout::measure(&expr[start..end], look);
        if size.width > right - left {
            y = wrap(&expr[start..end], look.large, (left, y, right, bottom), fg, bg, draw) + GAP;
            start = end;
            continue;
        }
        while end < expr.len() {
            let next = layout::next_break(expr, end);
            let longer = layout::measure(&expr[start..next], look);
            if longer.width > right - left {
                break;
            }
            (end, size) = (next, longer);
        }
        if draw && y + size.height() <= bottom {
            math_at(&expr[start..end], look, left, y + size.up, fg, bg);
        }
        y += size.height() + GAP;
        start = end;
    }
    y - GAP
}

/// Un terme plus long que la ligne : coupé n'importe où, sauf entre un exposant et sa base.
fn wrap(
    expr: &[u8],
    large: bool,
    (left, top, right, bottom): (i32, i32, i32, i32),
    fg: Color,
    bg: Color,
    draw: bool,
) -> i32 {
    let line = if large { 22 } else { 18 };
    let (mut x, mut y) = (left, top);
    for p in pieces(expr, Style::Read) {
        let width = p.width(large);
        if x + width > right {
            (x, y) = (left, y + line);
        }
        if draw && y + line <= bottom {
            // Un exposant dépasse de deux pixels au-dessus de la ligne.
            piece(&p, x, y + 2, large, fg, bg);
        }
        x += width;
    }
    y + line
}

const FIELD: i32 = 36;

/// Dessine ce qui tient entre deux abscisses, comme par une fenêtre.
struct Window {
    ink: Ink,
    left: i32,
    right: i32,
}

impl Canvas for Window {
    fn text(&mut self, s: &str, x: i32, y: i32, large: bool) {
        let step = if large { LARGE } else { SMALL };
        let mut x = x;
        for (i, c) in s.char_indices() {
            if x >= self.left && x + step <= self.right {
                self.ink.text(&s[i..i + c.len_utf8()], x, y, large);
            }
            x += step;
        }
    }

    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32) {
        let (left, right) = (x.max(self.left), (x + width).min(self.right));
        self.ink.rect(left, y, right - left, height);
    }
}

/// Champ de saisie, écrit comme sur papier au fil de la frappe. Une expression trop longue
/// défile avec le curseur, dont l'abscisse est renvoyée.
pub fn field<const N: usize>(input: &Input<N>, y: i32, focused: bool) -> i32 {
    const LEFT: i32 = 16;
    const RIGHT: i32 = WIDTH - 16;
    /// Hauteur sans le cadre, et place habituelle de l'axe : il ne bouge pas quand on
    /// ajoute un exposant ou une fraction.
    const INSIDE: i32 = FIELD - 2;
    const AXIS: i32 = 17;
    let expr = input.as_bytes();

    // La plus grande écriture qui tient, sinon la plus petite, qui défile.
    let tall = |look: Look| layout::measure(expr, look).height() > INSIDE;
    let wide = |look: Look| layout::measure(expr, look).width > RIGHT - LEFT;
    let looks = LOOKS.map(|look| Look { edit: true, ..look });
    let smallest = if tall(looks[1]) { looks[3] } else { looks[1] };
    let look = looks.into_iter().find(|&l| !tall(l) && !wide(l)).unwrap_or(smallest);
    let size = layout::measure(expr, look);
    let caret = layout::locate(expr, look, input.cursor());
    let shift = (caret.x - (RIGHT - LEFT)).max(0);

    rect(8, y, WIDTH - 16, FIELD, BACKGROUND);
    // Une fois saisie, la formule perd les parenthèses inutiles.
    let done = !focused && fit("", expr, LEFT, (y + 1, RIGHT, y + FIELD - 1), BACKGROUND);
    let steady = size.up <= AXIS && size.down <= INSIDE - AXIS;
    let axis = y + 1 + if steady { AXIS } else { (INSIDE - size.height()) / 2 + size.up };
    if !done {
        let ink = Ink { fg: TEXT, bg: BACKGROUND };
        let mut window = Window { ink, left: LEFT, right: RIGHT };
        layout::draw(expr, look, LEFT - shift, axis, &mut window);
    }
    // Après la formule, dont le fond peut déborder.
    frame(8, y, WIDTH - 16, FIELD, if focused { ACCENT } else { LINE });
    let at = LEFT + caret.x - shift;
    if focused {
        let (top, bottom) = (axis + caret.top, axis + caret.top + caret.height);
        let (top, bottom) = (top.max(y + 2), bottom.min(y + FIELD - 2));
        rect(at, top, 2, bottom - top, ACCENT);
    }
    at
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
