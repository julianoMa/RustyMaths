//! Courbe de la fonction étudiée, en plein écran ou sous un tableau de signe.
use rustymaths::study::{Column, Kind, Mark, Table, Value, Workspace, Zone};

use crate::eadk::Color;
use crate::table_view;
use crate::ui::{self, rect, BACKGROUND, LINE, MUTED, TEXT, WIDTH};

const GRID: Color = Color::rgb(228, 230, 238);

/// Rectangle où dessiner ; `right` et `bottom` sont exclus.
#[derive(Clone, Copy)]
pub struct Area {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

/// Abscisses montrées : l'intervalle étudié, ou les points remarquables et
/// leurs alentours quand il est infini.
pub fn window(table: &Table) -> (f64, f64) {
    let columns = table.columns();
    let mut finite = columns.iter().map(|c| c.at).filter(|x| x.is_finite());
    let Some(first) = finite.next() else { return (-5.0, 5.0) };
    let last = finite.last().unwrap_or(first);
    let margin = ((last - first) * 0.6).max(2.0);
    let infinite = |c: Option<&Column>| c.is_some_and(|c| c.at.is_infinite());
    (
        if infinite(columns.first()) { first - margin } else { first },
        if infinite(columns.last()) { last + margin } else { last },
    )
}

/// Une ordonnée par colonne de pixels, et le cadrage vertical.
pub struct Samples {
    area: Area,
    /// NaN là où la fonction n'est pas définie.
    values: [f32; WIDTH as usize],
    low: f32,
    high: f32,
}

impl Samples {
    /// `x_at` donne l'abscisse d'un pixel, si la courbe y passe.
    pub fn new(work: &mut Workspace, area: Area, x_at: impl Fn(i32) -> Option<f64>) -> Self {
        let mut values = [f32::NAN; WIDTH as usize];
        for x in area.left..area.right {
            let y = x_at(x).and_then(|x| work.value_at(x));
            values[x as usize] = y.map_or(f32::NAN, |y| y as f32);
        }

        // Le cadrage ignore les valeurs extrêmes, près d'une asymptote par
        // exemple, mais garde les points du tableau.
        let mut sorted = values;
        let mut count = 0;
        for i in 0..sorted.len() {
            if sorted[i].is_finite() {
                sorted[count] = sorted[i];
                count += 1;
            }
        }
        let sorted = &mut sorted[..count];
        let (mut low, mut high) = (0.0, 0.0);
        if count > 0 {
            sort(sorted);
            low = sorted[count / 10];
            high = sorted[count - 1 - count / 10];
        }
        if let Some((bottom, top)) = inner_range(work.table(), area, &values, &x_at) {
            // Les branches infinies ne doivent pas écraser ce qu'il y a entre
            // les points du tableau.
            let margin = (top - bottom) * 1.2;
            low = low.clamp(bottom - margin, bottom);
            high = high.clamp(top, top + margin);
        }
        for i in 0..work.table().columns().len() {
            if let Some((_, y)) = marked_point(work, i) {
                (low, high) = (low.min(y), high.max(y));
            }
        }
        // L'axe des abscisses, s'il n'est pas trop loin.
        let span = high - low;
        if work.table().kind == Kind::Sign || (low > 0.0 && low < span) {
            low = low.min(0.0);
        }
        if work.table().kind == Kind::Sign || (high < 0.0 && -high < span) {
            high = high.max(0.0);
        }
        // Une fonction constante, ou presque, n'a pas d'échelle naturelle.
        let margin = (high - low) * 0.12;
        let margin = if margin > high.abs().max(low.abs()) * 1e-5 { margin } else { 1.0 };
        Self { area, values, low: low - margin, high: high + margin }
    }

    /// Ordonnée à l'écran, limitée aux bords du cadre.
    pub fn y(&self, value: f32) -> i32 {
        let Area { top, bottom, .. } = self.area;
        let ratio = (self.high - value) / (self.high - self.low);
        top + (ratio.clamp(0.0, 1.0) * (bottom - top - 2) as f32) as i32
    }

    pub fn shows(&self, value: f32) -> bool {
        (self.low..=self.high).contains(&value)
    }

    pub fn draw(&self, table: &Table, x_at: impl Fn(i32) -> Option<f64>) {
        let mut previous: Option<(f64, f32)> = None;
        for x in self.area.left..self.area.right {
            let y = self.values[x as usize];
            let Some(at) = x_at(x).filter(|_| y.is_finite()) else {
                previous = None;
                continue;
            };
            // Pas de trait à travers une asymptote.
            let (before, from) = previous.filter(|p| !is_broken(table, p.0, at)).unwrap_or((at, y));
            previous = Some((at, y));
            let hidden = (from > self.high && y > self.high) || (from < self.low && y < self.low);
            if hidden || (from == y && !self.shows(y)) {
                continue;
            }
            let (a, b) = (self.y(from), self.y(y));
            let color = color(table, (before + at) / 2.0);
            rect(x, a.min(b), 2.min(self.area.right - x), (a - b).abs() + 2, color);
        }
    }
}

/// Tri de Shell : bien moins de code que celui de `core`, et assez rapide ici.
fn sort(values: &mut [f32]) {
    for gap in [132, 57, 23, 10, 4, 1] {
        for i in gap..values.len() {
            let (value, mut at) = (values[i], i);
            while at >= gap && values[at - gap] > value {
                values[at] = values[at - gap];
                at -= gap;
            }
            values[at] = value;
        }
    }
}

/// Point de la courbe sur la colonne `i`, si f y est définie.
fn marked_point(work: &mut Workspace, i: usize) -> Option<(f64, f32)> {
    let column = work.table().columns()[i];
    if column.at.is_infinite() || matches!(column.value, Value::None) {
        return None;
    }
    work.value_at(column.at).map(|y| (column.at, y as f32))
}

/// Valeurs extrêmes entre le premier et le dernier point du tableau, si la
/// fonction y est définie partout.
fn inner_range(
    table: &Table,
    area: Area,
    values: &[f32],
    x_at: impl Fn(i32) -> Option<f64>,
) -> Option<(f32, f32)> {
    let finite = || table.columns().iter().filter(|c| c.at.is_finite());
    if finite().any(|c| matches!(c.value, Value::None)) {
        return None;
    }
    let inside = finite().next()?.at..=finite().last()?.at;
    let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
    for px in area.left..area.right {
        let y = values[px as usize];
        if y.is_finite() && x_at(px).is_some_and(|x| inside.contains(&x)) {
            (low, high) = (low.min(y), high.max(y));
        }
    }
    (high - low > high.abs().max(low.abs()) * 1e-3).then_some((low, high))
}

fn is_broken(table: &Table, a: f64, b: f64) -> bool {
    table.columns().iter().any(|c| matches!(c.value, Value::None) && a <= c.at && c.at <= b)
}

/// Bleu quand f monte ou est positive, rouille sinon.
fn color(table: &Table, x: f64) -> Color {
    let zone = table.columns().iter().rposition(|c| c.at <= x).unwrap_or(0);
    match table.zones().get(zone) {
        Some(Zone::Sign(1)) => ui::UP,
        Some(Zone::Sign(-1)) => ui::DOWN,
        _ => TEXT,
    }
}

/// Pas de la grille : 1, 2 ou 5 fois une puissance de dix.
fn grid_step(span: f64) -> f64 {
    let raw = span / 7.0;
    let power = libm::pow(10.0, libm::floor(libm::log10(raw)));
    [1.0, 2.0, 5.0].into_iter().find(|m| m * power >= raw).unwrap_or(10.0) * power
}

/// Lignes de la grille entre `low` et `high`.
fn grid(low: f64, high: f64, mut line: impl FnMut(f64)) {
    let step = grid_step(high - low);
    let first = libm::ceil(low / step);
    for i in 0..12 {
        let value = (first + i as f64) * step;
        if value > high {
            break;
        }
        line(value);
    }
}

/// Courbe entière, avec la colonne `selected` du tableau mise en avant.
pub fn draw(work: &mut Workspace, expr: &[u8], selected: usize) {
    const AREA: Area = Area { left: 0, right: WIDTH, top: 46, bottom: 170 };
    let (low, high) = window(work.table());
    let scale = (high - low) / (WIDTH - 1) as f64;
    let x_at = |px: i32| Some(low + px as f64 * scale);
    let to_px = |x: f64| ((x - low) / scale) as i32;

    let samples = Samples::new(work, AREA, x_at);
    let height = AREA.bottom - AREA.top;

    rect(0, ui::TOP, WIDTH, AREA.bottom - ui::TOP, BACKGROUND);
    ui::formula("f(x)=", expr, 25, WIDTH - 8);
    grid(low, high, |x| rect(to_px(x), AREA.top, 1, height, GRID));
    grid(samples.low as f64, samples.high as f64, |y| {
        rect(0, samples.y(y as f32), WIDTH, 1, GRID);
    });
    if (low..=high).contains(&0.0) {
        rect(to_px(0.0), AREA.top, 1, height, MUTED);
    }
    if samples.shows(0.0) {
        rect(0, samples.y(0.0), WIDTH, 1, MUTED);
    }

    // Asymptotes verticales, et repère de la colonne choisie.
    for (i, c) in work.table().columns().iter().enumerate() {
        let undefined = c.mark == Mark::Undefined && matches!(c.value, Value::None);
        if c.at.is_finite() && (undefined || i == selected) {
            let color = if i == selected { ui::ACCENT } else { MUTED };
            for y in (AREA.top..AREA.bottom).step_by(5) {
                rect(to_px(c.at).min(WIDTH - 1), y, 1, 2, color);
            }
        }
    }
    samples.draw(work.table(), x_at);

    for i in 0..work.table().columns().len() {
        let c = work.table().columns()[i];
        if c.mark == Mark::Plain || c.at.is_infinite() || i == selected {
            continue;
        }
        if let Some((x, y)) = marked_point(work, i) {
            ui::dot(to_px(x), samples.y(y), BACKGROUND, TEXT);
        }
    }
    if let Some((x, y)) = marked_point(work, selected) {
        ui::dot(to_px(x), samples.y(y), ui::ACCENT, ui::ACCENT);
    }
    rect(0, AREA.bottom, WIDTH, 1, LINE);
    table_view::draw_detail(work.table(), selected);
}
