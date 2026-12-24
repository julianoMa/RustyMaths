//! Dessin d'un tableau de signe ou de variation, avec le détail d'une colonne.
use rustymaths::layout::{self, Look};
use rustymaths::pretty;
use rustymaths::study::{Column, Kind, Mark, Table, Value, Workspace, Zone, MAX_COLUMNS};
use rustymaths::text::Text;

use crate::curve_view::{self, Area, Samples, SKETCH};
use crate::ui::{
    self, rect, small, Color, BACKGROUND, LINE as BORDER, MUTED, PANEL, SELECTED, TEXT, WIDTH,
};

const HATCH: Color = Color::new((198, 198, 198), (74, 78, 92));

/// Dimensions d'un caractère en petite police.
const CHAR: i32 = pretty::SMALL;
const LINE: i32 = 14;

/// Lignes du tableau, de haut en bas.
const TOP: i32 = 46;
/// Assez haute pour une fraction.
const X_ROW: i32 = 28;
const SIGN_ROW: i32 = 20;
/// Flèches, ou tracé sous un tableau de signe.
const VALUE_ROW: i32 = 72;
const SIGN_TOP: i32 = TOP + X_ROW;
const VALUE_TOP: i32 = SIGN_TOP + SIGN_ROW;
const TABLE_BOTTOM: i32 = VALUE_TOP + VALUE_ROW;
/// Largeur des noms de lignes.
const NAMES: i32 = 46;
const RIGHT: i32 = WIDTH - 5;
/// Largeur minimale d'une zone, pour le signe et la flèche.
const ZONE: i32 = 26;
const DETAIL_TOP: i32 = 171;

type Label = Text<24>;
const LOOK: Look = Look::new(false, false);

/// Les valeurs sont centrées sur leur axe, les fractions comprises.
fn label(text: &Label, x: i32, axis: i32, bg: Color) {
    ui::math_at(text.as_bytes(), LOOK, x, axis, TEXT, bg);
}

fn width(label: &Label) -> i32 {
    layout::measure(label.as_bytes(), LOOK).width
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
        Value::Number(label) if !label.exact.is_empty() && width(&label.exact) <= 8 * CHAR => {
            out.push(label.exact.as_bytes());
        }
        Value::Number(label) => {
            out.push(b"~");
            out.push(label.short.as_bytes());
        }
    }
    out
}

/// Forme exacte et arrondi, avec moins de décimales si `brief`.
fn push_long(value: &Value, brief: bool, out: &mut Text<64>) {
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
    out.push(if brief { label.brief() } else { label.long.as_bytes() });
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

/// Milieu d'une valeur dans la ligne de f.
fn value_y(table: &Table, column: usize, side: usize) -> i32 {
    let (rank, count) = level(table, column, side);
    // Une fraction ne doit pas toucher les bords.
    let has_height = |v: &Value| layout::measure(short(v).as_bytes(), LOOK).height() > LINE;
    let tall = |c: &Column| [&c.value, &c.left, &c.right].into_iter().any(has_height);
    let margin = if table.columns().iter().any(tall) { 17 } else { 12 };
    VALUE_TOP + margin + (VALUE_ROW - 2 * margin) * (count - rank) / count
}

/// Colonnes affichées et abscisse de leur axe à l'écran.
struct Layout {
    first: usize,
    last: usize,
    axes: [i32; MAX_COLUMNS],
    /// Abscisses des colonnes, ramenées dans la fenêtre du tracé.
    at: [f64; MAX_COLUMNS],
    /// L'intervalle est infini au-delà de la première ou de la dernière colonne.
    open_left: bool,
    open_right: bool,
}

impl Layout {
    fn new(table: &Table, selected: usize) -> Self {
        // Première colonne à afficher : la plus à gauche qui montre `selected`.
        let mut first = 0;
        while visible(table, first).0 < selected {
            first += 1;
        }
        let (last, used) = visible(table, first);
        let columns = table.columns();
        let (low, high) = curve_view::window(table);
        let mut at = [0.0; MAX_COLUMNS];
        for (at, column) in at.iter_mut().zip(columns) {
            *at = column.at.clamp(low, high);
        }
        let mut layout = Self {
            first,
            last,
            axes: [0; MAX_COLUMNS],
            at,
            open_left: columns[first].at.is_infinite(),
            open_right: columns[last].at.is_infinite(),
        };
        if table.kind == Kind::Sign && layout.to_scale(table) {
            return layout;
        }

        let gaps = (last - first) as i32;
        let spare = if gaps > 0 { (RIGHT - NAMES - used) / gaps } else { 0 };
        let mut edge = NAMES;
        for i in first..=last {
            let cell = Cell::new(&table.columns()[i], table.kind);
            layout.axes[i] = edge + cell.before;
            edge = layout.axes[i] + cell.after + ZONE + spare;
        }
        layout
    }

    /// Place les colonnes à l'échelle, pour que le tracé ne soit pas déformé.
    /// Faux si elles ne tiennent pas toutes ainsi.
    fn to_scale(&mut self, table: &Table) -> bool {
        let columns = table.columns();
        if self.first > 0 || self.last + 1 < columns.len() || columns.len() < 2 {
            return false;
        }
        let cell = |i: usize| Cell::new(&columns[i], table.kind);
        let (low, high) = curve_view::window(table);
        let (left, right) = (NAMES + cell(0).before, RIGHT - cell(self.last).after);
        let scale = (right - left) as f64 / (high - low);
        for i in 0..columns.len() {
            self.axes[i] = left + ((columns[i].at.clamp(low, high) - low) * scale) as i32;
            if i > 0 && self.axes[i] - self.axes[i - 1] < cell(i - 1).after + ZONE + cell(i).before
            {
                return false;
            }
        }
        true
    }

    /// Abscisse de la fonction au pixel `px` : à l'échelle entre deux colonnes.
    fn x_at(&self, px: i32) -> Option<f64> {
        let (first, last) = (self.first, self.last);
        if first == last {
            return None;
        }
        // Le tracé continue jusqu'au bord quand l'intervalle est infini.
        if (px < self.axes[first] && !self.open_left) || (px > self.axes[last] && !self.open_right)
        {
            return None;
        }
        let i = (first..last - 1).find(|&i| px < self.axes[i + 1]).unwrap_or(last - 1);
        let ratio = (px - self.axes[i]) as f64 / (self.axes[i + 1] - self.axes[i]) as f64;
        Some(self.at[i] + ratio * (self.at[i + 1] - self.at[i]))
    }
}

/// `text` tel quel, ou avec d au lieu de f pour la différence d'une inéquation.
pub fn named(table: &Table, text: &str) -> Text<32> {
    let mut out = Text::new();
    let bytes = text.as_bytes();
    for (i, &c) in bytes.iter().enumerate() {
        let alone = (i == 0 || bytes[i - 1] == b' ')
            && matches!(bytes.get(i + 1), None | Some(b'(' | b' ' | b'\''));
        out.push(&[if table.difference && c == b'f' && alone { b'd' } else { c }]);
    }
    out
}

/// Expression, tableau et détail de la colonne `selected`.
pub fn draw(work: &mut Workspace, expr: &[u8], interval: &[u8], selected: usize) {
    let layout = Layout::new(work.table(), selected);
    let (first, last) = (layout.first, layout.last);

    ui::clear();
    draw_heading(work.table(), expr, interval, last + 1 < work.table().columns().len());
    let table = work.table();
    let columns = table.columns();
    let variation = table.kind == Kind::Variation;

    // Fonds : signes, puis colonne choisie.
    for i in first..last {
        draw_tint(table, i, layout.axes[i], layout.axes[i + 1]);
    }
    let cell = Cell::new(&columns[selected], table.kind);
    let left = (layout.axes[selected] - cell.before).max(NAMES);
    let right = (layout.axes[selected] + cell.after).min(RIGHT);
    let height = if variation { TABLE_BOTTOM - TOP } else { X_ROW };
    rect(left, TOP, right - left, height, SELECTED);

    // Cadre et noms des lignes.
    ui::frame(4, TOP, WIDTH - 8, TABLE_BOTTOM - TOP + 1, BORDER);
    rect(4, SIGN_TOP, WIDTH - 8, 1, BORDER);
    rect(4, VALUE_TOP, WIDTH - 8, 1, BORDER);
    rect(NAMES - 1, TOP, 1, TABLE_BOTTOM - TOP, BORDER);
    let [sign, value] = if variation { ["f'(x)", "f(x)"] } else { ["f(x)", "tracé"] };
    for (name, y) in [("x", TOP + 7), (sign, SIGN_TOP + 3), (value, VALUE_TOP + 29)] {
        let name = named(table, name);
        let name = name.as_str();
        small(name, 25 - ui::small_width(name) / 2, y, MUTED, BACKGROUND);
    }

    for i in first..=last {
        let cell = Cell::new(&columns[i], table.kind);
        if i > first {
            let before = Cell::new(&columns[i - 1], table.kind);
            draw_zone(table, i - 1, layout.axes[i - 1], &before, layout.axes[i], &cell);
        }
        draw_column(table, i, layout.axes[i], &cell, i == selected);
    }
    // Le fond d'une fraction a pu déborder sur le cadre.
    rect(4, TOP, WIDTH - 8, 1, BORDER);
    if first > 0 {
        small("<", NAMES - 10, TOP + 7, ui::ACCENT, BACKGROUND);
    }
    if !variation {
        draw_sketch(work, &layout, selected);
    }
    draw_detail(work.table(), selected, false);
}

/// Expression, et intervalle d'étude s'il est borné.
fn draw_heading(table: &Table, expr: &[u8], interval: &[u8], more: bool) {
    let mut right = WIDTH - 8;
    if more {
        small(">", right - CHAR, 26, ui::ACCENT, BACKGROUND);
        right -= 2 * CHAR;
    }
    let interval = if table.restricted { b"0,2pi" } else { interval };
    if !interval.is_empty() {
        let x = right - pretty::width(interval, false) - 6 * CHAR;
        let end = small("sur [", x, 26, MUTED, BACKGROUND);
        let end = ui::math(interval, end, 26, false, MUTED, BACKGROUND);
        small("]", end, 26, MUTED, BACKGROUND);
        right = x - CHAR;
    }
    draw_function(table, expr, right);
}

/// La fonction étudiée, au-dessus du tableau ou de la courbe.
pub fn draw_function(table: &Table, expr: &[u8], right: i32) {
    if table.difference {
        small("d(x) = f(x) - 2nd membre", 8, 26, TEXT, BACKGROUND);
    } else {
        ui::formula("f(x)=", expr, ui::TOP, TOP, right);
    }
}

/// Fond d'une zone : bleu ou rouille selon le signe, hachures hors du domaine.
fn draw_tint(table: &Table, i: usize, from: i32, to: i32) {
    let tint = match table.zones()[i] {
        Zone::Sign(1) => ui::UP_TINT,
        Zone::Sign(-1) => ui::DOWN_TINT,
        Zone::Sign(_) => return,
        Zone::Undefined => {
            for x in (from + 3..to - 2).step_by(4) {
                rect(x, SIGN_TOP, 2, TABLE_BOTTOM - SIGN_TOP, HATCH);
            }
            return;
        }
    };
    // Les colonnes infinies n'ont pas d'axe : le fond va jusqu'au bord.
    let columns = table.columns();
    let from = if columns[i].at.is_infinite() { NAMES } else { from };
    let to = if columns[i + 1].at.is_infinite() { RIGHT } else { to };
    let sketch = if table.kind == Kind::Sign { VALUE_ROW } else { 0 };
    rect(from, SIGN_TOP, to - from, SIGN_ROW + sketch, tint);
}

fn draw_column(table: &Table, i: usize, axis: i32, cell: &Cell, selected: bool) {
    let bg = if selected { SELECTED } else { BACKGROUND };
    label(&cell.x, axis - width(&cell.x) / 2, TOP + 14, bg);

    let double_bar = |y: i32, height: i32| {
        rect(axis - 1, y, 1, height, TEXT);
        rect(axis + 1, y, 1, height, TEXT);
    };
    match cell.column.mark {
        Mark::Plain => {}
        Mark::Zero => {
            let bg = if table.kind == Kind::Variation { bg } else { BACKGROUND };
            rect(axis - 5, SIGN_TOP + 1, 11, SIGN_ROW - 1, bg);
            small("0", axis - 3, SIGN_TOP + 3, TEXT, bg);
        }
        Mark::Undefined => double_bar(SIGN_TOP + 1, SIGN_ROW - 1),
    }

    if table.kind == Kind::Sign {
        return;
    }
    if !cell.is_split() {
        let side = if i == 0 || table.zones()[i - 1] == Zone::Undefined { 1 } else { 0 };
        label(&cell.left, axis - width(&cell.left) / 2, value_y(table, i, side), bg);
        return;
    }
    double_bar(VALUE_TOP + 1, VALUE_ROW - 1);
    if !cell.left.is_empty() {
        label(&cell.left, axis - 4 - width(&cell.left), value_y(table, i, 0), bg);
    }
    if !cell.right.is_empty() {
        label(&cell.right, axis + 5, value_y(table, i, 1), bg);
    }
}

/// Signe et flèche entre les colonnes `i` et `i + 1`.
fn draw_zone(table: &Table, i: usize, axis: i32, cell: &Cell, next_axis: i32, next: &Cell) {
    let (symbol, color, tint) = match table.zones()[i] {
        Zone::Undefined => return,
        Zone::Sign(1) => ("+", ui::UP, ui::UP_TINT),
        Zone::Sign(-1) => ("-", ui::DOWN, ui::DOWN_TINT),
        Zone::Sign(_) => ("0", TEXT, BACKGROUND),
    };
    let middle = (axis + cell.after + next_axis - next.before) / 2;
    small(symbol, middle - 3, SIGN_TOP + 3, color, tint);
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
    let from = value_y(table, i, 1);
    let to = value_y(table, i + 1, 0);
    ui::arrow(start, from, end, to, 8, color);
}

/// Allure de la courbe sous les signes, alignée sur les colonnes.
fn draw_sketch(work: &mut Workspace, layout: &Layout, selected: usize) {
    let area = Area { left: NAMES, right: RIGHT, top: VALUE_TOP + 2, bottom: TABLE_BOTTOM };
    let x_at = |px: i32| layout.x_at(px);
    let samples = Samples::new(work, SKETCH, area, layout.first, x_at);
    let axis = samples.y(0.0);
    rect(area.left, axis, area.right - area.left, 1, MUTED);
    for i in layout.first..=layout.last {
        let column = &work.table().columns()[i];
        let x = layout.axes[i];
        match column.mark {
            Mark::Plain => {}
            Mark::Zero => {
                for y in (area.top..area.bottom).step_by(4) {
                    rect(x, y, 1, 2, MUTED);
                }
            }
            Mark::Undefined => {
                rect(x - 1, area.top - 1, 1, area.bottom - area.top + 1, TEXT);
                rect(x + 1, area.top - 1, 1, area.bottom - area.top + 1, TEXT);
            }
        }
    }
    samples.draw(work, (area.left, area.right), x_at);
    for i in layout.first..=layout.last {
        if work.table().columns()[i].mark == Mark::Zero {
            let fill = if i == selected { ui::ACCENT } else { BACKGROUND };
            let border = if i == selected { ui::ACCENT } else { TEXT };
            ui::dot(layout.axes[i], axis, fill, border, (0, WIDTH));
        }
    }
}

/// Ce qu'est la colonne, en toutes lettres.
fn describe(table: &Table, i: usize) -> &'static str {
    let column = &table.columns()[i];
    let sign = |zone: Option<&Zone>| match zone {
        Some(Zone::Sign(s)) => *s,
        _ => 0,
    };
    let after = sign(table.zones().get(i));
    let before = sign(i.checked_sub(1).and_then(|i| table.zones().get(i)));
    match (&column.x, &column.value, column.mark) {
        (Value::PlusInfinity, ..) => "En +∞",
        (Value::MinusInfinity, ..) => "En -∞",
        (_, Value::None, _) => "Valeur interdite",
        (_, _, Mark::Zero) if table.kind == Kind::Sign => "Zéro de f",
        (_, _, Mark::Plain) => "Borne de l'intervalle",
        _ if table.kind == Kind::Sign => "f(x) change de signe",
        _ if before > 0 && after < 0 => "Maximum local",
        _ if before < 0 && after > 0 => "Minimum local",
        (_, _, Mark::Zero) => "Tangente horizontale",
        _ => "f n'est pas dérivable ici",
    }
}

/// Nature et valeurs de la colonne choisie, complètes ou avec moins de décimales.
pub fn draw_detail(table: &Table, selected: usize, brief: bool) {
    let column = &table.columns()[selected];
    rect(0, DETAIL_TOP, WIDTH, ui::BOTTOM - DETAIL_TOP, BACKGROUND);
    rect(4, DETAIL_TOP, WIDTH - 8, 50, PANEL);
    let end = small(
        named(table, describe(table, selected)).as_str(),
        10,
        DETAIL_TOP + 2,
        ui::ACCENT,
        PANEL,
    );
    let mut y = DETAIL_TOP + 2;
    let mut line = |name: &str, value: &Value, mut x: i32| {
        if x == 10 {
            y += 16;
        }
        let mut out = Text::<64>::new();
        push_long(value, brief, &mut out);
        // « x = 2 », « x = π ≈ 3.141593 » ou « x ≈ 1.336553 ».
        let mut parts = out.as_bytes().split(|&c| c == b'~');
        let exact = parts.next().unwrap_or(b"");
        let rounded = parts.next();
        let bare = exact.is_empty() && rounded.is_some();
        let name = named(table, if bare { name.trim_end_matches(" = ") } else { name });
        x = small(name.as_str(), x, y, TEXT, PANEL);
        x = ui::math(exact, x, y, false, TEXT, PANEL);
        if let Some(rounded) = rounded {
            x = small(" ≈ ", x, y, TEXT, PANEL);
            ui::math(rounded, x, y, false, TEXT, PANEL);
        }
    };

    let split = matches!(column.value, Value::None);
    if column.at.is_infinite() {
        if table.kind == Kind::Variation {
            let limit = if selected == 0 { &column.right } else { &column.left };
            line("lim f(x) = ", limit, 10);
        } else {
            let sign = if selected == 0 { table.zones().first() } else { table.zones().last() };
            let text = match sign {
                Some(Zone::Sign(1)) => "f(x) est positif",
                Some(Zone::Sign(-1)) => "f(x) est négatif",
                _ => "f(x) est nul",
            };
            line(text, &Value::None, 10);
        }
    } else if split && table.kind == Kind::Variation {
        // Avec deux limites, x prend la place libre de la première ligne.
        line("x = ", &column.x, end + 2 * CHAR);
        for (name, limit) in [("lim gauche = ", &column.left), ("lim droite = ", &column.right)] {
            if !matches!(limit, Value::None) {
                line(name, limit, 10);
            }
        }
    } else {
        line("x = ", &column.x, 10);
        if !split {
            let zero = table.kind == Kind::Sign && column.mark == Mark::Zero;
            line(
                if zero { "f(x) = 0" } else { "f(x) = " },
                if zero { &Value::None } else { &column.value },
                10,
            );
        }
    }
}
