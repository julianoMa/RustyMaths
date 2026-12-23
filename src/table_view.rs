//! Dessin d'un tableau de signe ou de variation, avec le détail d'une colonne.
use core::ffi::CStr;

use rustymaths::study::{Column, Kind, Mark, Table, Value, Zone};
use rustymaths::text::Text;

use crate::eadk::{draw_text, fill_rect, Color, SCREEN_WIDTH};

const BLACK: Color = Color(0x0000);
const WHITE: Color = Color(0xFFFF);
const GRAY: Color = Color(0x8410);
const HATCH: Color = Color(0xC618);
const BLUE: Color = Color(0x1A33);
const SELECTED: Color = Color(0xFE8C);
const DETAIL: Color = Color(0xC7F8);

/// Dimensions d'un caractère en petite police.
const CHAR: i32 = 7;
const LINE: i32 = 14;

/// Lignes du tableau, de haut en bas.
const TOP: i32 = 44;
const X_ROW: i32 = 20;
const SIGN_ROW: i32 = 22;
const VALUE_ROW: i32 = 82;
/// Largeur des noms de lignes.
const NAMES: i32 = 46;
const RIGHT: i32 = SCREEN_WIDTH as i32 - 2;
/// Largeur minimale d'une zone, pour le signe et la flèche.
const ZONE: i32 = 26;
const DETAIL_TOP: i32 = 172;
const MAX_CHARS: usize = 44;

type Label = Text<16>;

fn rect(x: i32, y: i32, width: i32, height: i32, color: Color) {
    if width > 0 && height > 0 {
        fill_rect(x as u16, y as u16, width as u16, height as u16, color);
    }
}

fn text(text: &[u8], x: i32, y: i32, fg: Color, bg: Color) {
    let mut line = Text::<48>::new();
    line.push(&text[..text.len().min(MAX_CHARS)]);
    if let Ok(line) = CStr::from_bytes_with_nul(line.as_bytes_with_nul()) {
        draw_text(line, x as u16, y as u16, false, fg, bg);
    }
}

fn width(label: &Label) -> i32 {
    label.len() as i32 * CHAR
}

/// Valeur en quelques caractères ; `~` annonce un arrondi.
fn short(value: &Value) -> Label {
    let mut out = Label::new();
    match value {
        Value::None => {}
        Value::Unknown => {
            out.push(b"?");
        }
        Value::PlusInfinity => {
            out.push(b"+oo");
        }
        Value::MinusInfinity => {
            out.push(b"-oo");
        }
        Value::Number(label) if !label.exact.is_empty() && label.exact.len() <= 8 => {
            out.push(label.exact.as_bytes());
        }
        Value::Number(label) => {
            out.push(b"~");
            out.push(label.short.as_bytes());
        }
    }
    out
}

/// Valeur complète : forme exacte et arrondi.
fn push_long(value: &Value, out: &mut Text<64>) {
    let Value::Number(label) = value else {
        out.push(short(value).as_bytes());
        return;
    };
    if label.exact.is_empty() {
        out.push(b"~ ");
    } else {
        out.push(label.exact.as_bytes());
        if label.exact.as_bytes() == label.long.as_bytes() {
            return;
        }
        out.push(b" ~ ");
    }
    out.push(label.long.as_bytes());
}

/// Une colonne et la place qu'elle prend de part et d'autre de son axe.
struct Cell<'a> {
    column: &'a Column,
    x: Label,
    /// Valeur au point, limite à l'infini, ou limite à gauche.
    left: Label,
    right: Label,
    before: i32,
    after: i32,
}

impl<'a> Cell<'a> {
    fn new(column: &'a Column, kind: Kind) -> Self {
        let x = short(&column.x);
        let (mut left, mut right) = (Label::new(), Label::new());
        let mut half = width(&x) / 2;
        let (mut before, mut after) = (half, half);
        if kind == Kind::Variation {
            let infinite = matches!(column.x, Value::PlusInfinity | Value::MinusInfinity);
            if matches!(column.value, Value::None) && !infinite {
                (left, right) = (short(&column.left), short(&column.right));
                before = half.max(width(&left) + 5);
                after = half.max(width(&right) + 5);
            } else {
                left = short(match (infinite, &column.left) {
                    (false, _) => &column.value,
                    // Limite à l'infini, centrée comme une valeur.
                    (true, Value::None) => &column.right,
                    (true, limit) => limit,
                });
                half = half.max(width(&left) / 2);
                (before, after) = (half, half);
            }
        }
        Self { column, x, left, right, before: before + 3, after: after + 3 }
    }

    fn is_split(&self) -> bool {
        let infinite = matches!(self.column.x, Value::PlusInfinity | Value::MinusInfinity);
        matches!(self.column.value, Value::None) && !infinite
    }
}

/// Dernière colonne visible en partant de `first`, et largeur occupée.
fn visible(table: &Table, first: usize) -> (usize, i32) {
    let columns = table.columns();
    let cell = Cell::new(&columns[first], table.kind);
    let (mut last, mut used) = (first, cell.before + cell.after);
    for (i, column) in columns.iter().enumerate().skip(first + 1) {
        let cell = Cell::new(column, table.kind);
        let next = used + ZONE + cell.before + cell.after;
        if next > RIGHT - NAMES {
            break;
        }
        (last, used) = (i, next);
    }
    (last, used)
}

/// Rang de chaque extrémité de zone, pour que les flèches qui se suivent dans
/// le même sens montent ou descendent par paliers : (rang, nombre de paliers).
fn level(table: &Table, column: usize, side: usize) -> (i32, i32) {
    let zones = table.zones();
    let sign = |zone: usize| match zones.get(zone) {
        Some(Zone::Sign(s)) => *s,
        _ => 0,
    };
    let joined = |c: usize| !matches!(table.columns()[c].value, Value::None);
    // Zone voisine qui fixe la hauteur : à gauche (0) ou à droite (1).
    let zone = if side == 0 { column.wrapping_sub(1) } else { column };
    let direction = sign(zone);
    if direction == 0 {
        return (1, 2);
    }
    let (mut start, mut end) = (zone, zone + 1);
    while start > 0 && joined(start) && sign(start - 1) == direction {
        start -= 1;
    }
    while end < zones.len() && joined(end) && sign(end) == direction {
        end += 1;
    }
    let (rank, count) = ((column - start) as i32, (end - start) as i32);
    (if direction > 0 { rank } else { count - rank }, count)
}

/// Haut du texte d'une valeur dans la ligne de f.
fn value_y(table: &Table, column: usize, side: usize) -> i32 {
    let (rank, count) = level(table, column, side);
    let top = TOP + X_ROW + SIGN_ROW + 4;
    let height = VALUE_ROW - LINE - 7;
    top + height * (count - rank) / count
}

/// Titre, tableau et détail de la colonne `selected`.
pub fn draw(table: &Table, expr: &[u8], selected: usize) {
    let columns = table.columns();
    let variation = table.kind == Kind::Variation;
    let bottom = TOP + X_ROW + SIGN_ROW + if variation { VALUE_ROW } else { 0 };

    rect(0, 22, SCREEN_WIDTH as i32, 200, WHITE);
    let mut title = Text::<128>::new();
    title.push(b"f(x)=");
    title.push(expr);
    text(title.as_bytes(), 6, 26, BLACK, WHITE);

    // Première colonne à afficher : la plus à gauche qui montre `selected`.
    let mut first = 0;
    while visible(table, first).0 < selected {
        first += 1;
    }
    let (last, used) = visible(table, first);
    let gaps = (last - first) as i32;
    let spare = if gaps > 0 { (RIGHT - NAMES - used) / gaps } else { 0 };

    // Cadre et noms des lignes.
    let sign_y = TOP + X_ROW;
    let value_top = sign_y + SIGN_ROW;
    text(b"x", 20, TOP + 4, BLACK, WHITE);
    text(if variation { b"f'(x)" } else { b"f(x)" }, 6, sign_y + 5, BLACK, WHITE);
    if variation {
        text(b"f(x)", 6, value_top + 34, BLACK, WHITE);
        rect(2, value_top, RIGHT - 2, 1, BLACK);
    }
    rect(2, sign_y, RIGHT - 2, 1, BLACK);
    rect(2, TOP, RIGHT - 2, 1, BLACK);
    rect(2, bottom, RIGHT - 1, 1, BLACK);
    rect(2, TOP, 1, bottom - TOP, BLACK);
    rect(RIGHT, TOP, 1, bottom - TOP, BLACK);
    rect(NAMES - 2, TOP, 1, bottom - TOP, BLACK);

    let mut previous: Option<(i32, Cell)> = None;
    let mut axis = NAMES;
    for (i, column) in columns.iter().enumerate().take(last + 1).skip(first) {
        let cell = Cell::new(column, table.kind);
        axis += match &previous {
            None => cell.before,
            Some((_, left)) => left.after + ZONE + spare + cell.before,
        };
        if let Some((left_axis, left)) = &previous {
            draw_zone(table, i - 1, *left_axis, left, axis, &cell);
        }
        draw_column(table, i, axis, &cell, i == selected);
        previous = Some((axis, cell));
    }

    // Colonnes cachées de part et d'autre.
    if first > 0 {
        text(b"<", NAMES - 10, TOP + 4, BLUE, WHITE);
    }
    if last + 1 < columns.len() {
        text(b">", RIGHT - 8, TOP - 16, BLUE, WHITE);
    }
    draw_detail(table, selected);
}

fn draw_column(table: &Table, i: usize, axis: i32, cell: &Cell, selected: bool) {
    let sign_y = TOP + X_ROW;
    let bg = if selected { SELECTED } else { WHITE };
    let x = axis - width(&cell.x) / 2;
    rect(x - 2, TOP + 2, width(&cell.x) + 4, X_ROW - 3, bg);
    text(cell.x.as_bytes(), x, TOP + 4, BLACK, bg);

    let double_bar = |y: i32, height: i32| {
        rect(axis - 1, y, 1, height, BLACK);
        rect(axis + 1, y, 1, height, BLACK);
    };
    match cell.column.mark {
        Mark::Plain => {}
        Mark::Zero => {
            rect(axis, sign_y + 1, 1, SIGN_ROW - 1, GRAY);
            text(b"0", axis - 3, sign_y + 5, BLACK, WHITE);
        }
        Mark::Undefined => double_bar(sign_y + 1, SIGN_ROW - 1),
    }

    if table.kind == Kind::Sign {
        return;
    }
    let top = sign_y + SIGN_ROW;
    if !cell.is_split() {
        let side = if i == 0 || table.zones()[i - 1] == Zone::Undefined { 1 } else { 0 };
        let x = axis - width(&cell.left) / 2;
        text(cell.left.as_bytes(), x, value_y(table, i, side), BLACK, WHITE);
        return;
    }
    double_bar(top + 1, VALUE_ROW - 1);
    if !cell.left.is_empty() {
        let (x, y) = (axis - 4 - width(&cell.left), value_y(table, i, 0));
        text(cell.left.as_bytes(), x, y, BLACK, WHITE);
    }
    if !cell.right.is_empty() {
        text(cell.right.as_bytes(), axis + 5, value_y(table, i, 1), BLACK, WHITE);
    }
}

/// Signe et flèche entre les colonnes `i` et `i + 1`.
fn draw_zone(table: &Table, i: usize, axis: i32, cell: &Cell, next_axis: i32, next: &Cell) {
    let sign_y = TOP + X_ROW;
    let top = sign_y + SIGN_ROW;
    let sign = match table.zones()[i] {
        Zone::Sign(sign) => sign,
        Zone::Undefined => {
            let height = SIGN_ROW + if table.kind == Kind::Variation { VALUE_ROW } else { 0 };
            for x in (axis + 3..next_axis - 2).step_by(4) {
                rect(x, sign_y + 1, 2, height - 1, HATCH);
            }
            return;
        }
    };
    let symbol: &[u8] = match sign {
        1 => b"+",
        -1 => b"-",
        _ => b"0",
    };
    text(symbol, (axis + next_axis) / 2 - 3, sign_y + 5, BLACK, WHITE);
    if table.kind == Kind::Sign {
        return;
    }

    // La flèche part du bord d'une valeur et arrive au bord de la suivante.
    let start = axis
        + match cell.is_split() {
            true => width(&cell.right) + 8,
            false => width(&cell.left) / 2 + 4,
        };
    let end = next_axis
        - match next.is_split() {
            true => width(&next.left) + 8,
            false => width(&next.left) / 2 + 4,
        };
    let center = LINE / 2;
    let from = value_y(table, i, 1) + center;
    let to = value_y(table, i + 1, 0) + center;
    debug_assert!(from > top && end > start);
    draw_arrow(start, from, end, to);
}

fn draw_arrow(x0: i32, y0: i32, x1: i32, y1: i32) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let steps = dx.abs().max(dy.abs()).max(1);
    for i in 0..=steps {
        rect(x0 + dx * i / steps, y0 + dy * i / steps, 2, 2, BLUE);
    }
    // Pointe : deux traits tournés de 27 degrés environ autour de la flèche.
    let length = libm::sqrtf((dx * dx + dy * dy) as f32).max(1.0);
    let (ux, uy) = (dx as f32 / length, dy as f32 / length);
    for side in [0.5f32, -0.5] {
        for i in 0..8 {
            let t = i as f32;
            let x = x1 as f32 - t * (ux - side * uy);
            let y = y1 as f32 - t * (uy + side * ux);
            rect(x as i32, y as i32, 2, 2, BLUE);
        }
    }
}

/// Valeurs complètes de la colonne choisie.
fn draw_detail(table: &Table, selected: usize) {
    let column = &table.columns()[selected];
    rect(2, DETAIL_TOP, RIGHT - 1, 48, DETAIL);
    let mut y = DETAIL_TOP + 2;
    let mut line = |label: &[u8], value: &Value, end: &[u8]| {
        let mut out = Text::<64>::new();
        out.push(label);
        push_long(value, &mut out);
        out.push(end);
        text(out.as_bytes(), 6, y, BLACK, DETAIL);
        y += 15;
    };

    let undefined = column.mark == Mark::Undefined && matches!(column.value, Value::None);
    line(b"x = ", &column.x, if undefined { b" (non defini)" } else { b"" });
    if table.kind == Kind::Variation {
        if !matches!(column.value, Value::None) {
            line(b"f(x) = ", &column.value, b"");
            if column.mark == Mark::Undefined {
                line(b"f'(x) non defini", &Value::None, b"");
            }
        } else if matches!(column.x, Value::PlusInfinity | Value::MinusInfinity) {
            let limit = if selected == 0 { &column.right } else { &column.left };
            line(b"lim f = ", limit, b"");
        } else {
            for (label, limit) in
                [(b"lim gauche = ", &column.left), (b"lim droite = ", &column.right)]
            {
                if !matches!(limit, Value::None) {
                    line(label, limit, b"");
                }
            }
        }
    } else if column.mark == Mark::Zero {
        line(b"f(x) = 0", &Value::None, b"");
    } else if !matches!(column.value, Value::None) {
        line(b"f(x) = ", &column.value, b"");
    }
    if table.restricted && selected == 0 {
        line(b"Intervalle vide : etude sur [0 ; 2pi]", &Value::None, b"");
    }
}
