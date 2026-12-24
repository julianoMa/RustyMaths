//! Courbe de la fonction étudiée, en plein écran ou sous un tableau de signe.
use rustymaths::study::{Column, Kind, Mark, Table, Trace, Value, Workspace, Zone};

use crate::table_view;
use crate::ui::{self, rect, Color, BACKGROUND, LINE, MUTED, TEXT, WIDTH};

const GRID: Color = Color::new((228, 230, 238), (42, 46, 60));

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

/// Cadrage d'une courbe, dont les points sont dans `Workspace::traces`.
pub struct Samples {
    area: Area,
    trace: usize,
    low: f32,
    high: f32,
}

/// Colonnes de pixels à dessiner ; la seconde est exclue.
pub type Strip = (i32, i32);

/// Rangs dans `Workspace::traces`.
const FULL: usize = 0;
pub const SKETCH: usize = 1;

impl Samples {
    /// `x_at` donne l'abscisse d'un pixel, si la courbe y passe. La courbe n'est
    /// calculée que si elle ne l'a pas déjà été avec la même colonne `first`.
    pub fn new(
        work: &mut Workspace,
        trace: usize,
        area: Area,
        first: usize,
        x_at: impl Fn(i32) -> Option<f64>,
    ) -> Self {
        if work.traces[trace].first != Some(first) {
            compute(work, trace, area, x_at);
            work.traces[trace].first = Some(first);
        }
        let Trace { low, high, .. } = work.traces[trace];
        Self { area, trace, low, high }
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

    /// Trace la courbe entre les colonnes de pixels `from` et `to` (exclue).
    pub fn draw(&self, work: &Workspace, (from, to): Strip, x_at: impl Fn(i32) -> Option<f64>) {
        let table = work.table();
        let values = &work.traces[self.trace].values;
        let mut previous: Option<(f64, f32)> = None;
        // Le trait de la colonne précédente déborde d'un pixel, et part lui-même du
        // point d'avant.
        for x in (from - 2).max(self.area.left)..to.min(self.area.right) {
            let y = values[x as usize];
            let Some(at) = x_at(x).filter(|_| y.is_finite()) else {
                previous = None;
                continue;
            };
            // Pas de trait à travers une asymptote.
            let (before, start) =
                previous.filter(|p| !is_broken(table, p.0, at)).unwrap_or((at, y));
            previous = Some((at, y));
            let hidden = (start > self.high && y > self.high) || (start < self.low && y < self.low);
            if hidden || (start == y && !self.shows(y)) {
                continue;
            }
            let (a, b) = (self.y(start), self.y(y));
            let color = color(table, (before + at) / 2.0);
            let (left, right) = (x.max(from), (x + 2).min(self.area.right).min(to));
            rect(left, a.min(b), right - left, (a - b).abs() + 2, color);
        }
    }
}

/// Calcule une courbe et son cadrage.
fn compute(work: &mut Workspace, trace: usize, area: Area, x_at: impl Fn(i32) -> Option<f64>) {
    work.traces[trace].values.fill(f32::NAN);
    for x in area.left..area.right {
        let y = x_at(x).and_then(|x| work.value_at(x));
        work.traces[trace].values[x as usize] = y.map_or(f32::NAN, |y| y as f32);
    }

    // Le cadrage ignore les valeurs extrêmes, près d'une asymptote par
    // exemple, mais garde les points du tableau.
    let mut count = 0;
    for &y in work.traces[trace].values.iter().filter(|y| y.is_finite()) {
        work.sorted[count] = y;
        count += 1;
    }
    let sorted = &mut work.sorted[..count];
    let (mut low, mut high) = (0.0, 0.0);
    if count > 0 {
        sort(sorted);
        low = sorted[count / 10];
        high = sorted[count - 1 - count / 10];
    }
    if let Some((bottom, top)) = inner_range(work.table(), area, &work.traces[trace].values, &x_at)
    {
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
    work.traces[trace].low = low - margin;
    work.traces[trace].high = high + margin;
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

const AREA: Area = Area { left: 0, right: WIDTH, top: 46, bottom: 170 };

/// Courbe entière, avec la colonne `selected` du tableau mise en avant.
pub fn draw(work: &mut Workspace, expr: &[u8], selected: usize) {
    rect(0, ui::TOP, WIDTH, AREA.top - ui::TOP, BACKGROUND);
    ui::formula("f(x)=", expr, ui::TOP, AREA.top, WIDTH - 8);
    plot(work, selected, (0, WIDTH));
    rect(0, AREA.bottom, WIDTH, 1, LINE);
    table_view::draw_detail(work.table(), selected);
}

/// Passe de la colonne `previous` à `selected` sur une courbe déjà dessinée : seuls
/// leurs alentours changent.
pub fn select(work: &mut Workspace, previous: usize, selected: usize) {
    if previous == selected {
        return;
    }
    let (low, high) = window(work.table());
    for i in [previous, selected] {
        let at = work.table().columns()[i].at;
        if at.is_finite() {
            let x = to_px(at, low, high);
            // Un point fait 9 pixels de large.
            plot(work, selected, ((x - 4).max(0), (x + 5).min(WIDTH)));
        }
    }
    table_view::draw_detail(work.table(), selected);
}

fn to_px(x: f64, low: f64, high: f64) -> i32 {
    ((x - low) / ((high - low) / (WIDTH - 1) as f64)) as i32
}

/// Dessine une bande de la courbe, fond compris.
fn plot(work: &mut Workspace, selected: usize, strip: Strip) {
    let (from, to) = strip;
    let (low, high) = window(work.table());
    let scale = (high - low) / (WIDTH - 1) as f64;
    let x_at = |px: i32| Some(low + px as f64 * scale);
    let to_px = |x: f64| to_px(x, low, high);

    let samples = Samples::new(work, FULL, AREA, 0, x_at);
    let height = AREA.bottom - AREA.top;
    let vertical = |x: i32, y: i32, height: i32, color: Color| {
        if (from..to).contains(&x) {
            rect(x, y, 1, height, color);
        }
    };

    rect(from, AREA.top, to - from, height, BACKGROUND);
    grid(low, high, |x| vertical(to_px(x), AREA.top, height, GRID));
    grid(samples.low as f64, samples.high as f64, |y| {
        rect(from, samples.y(y as f32), to - from, 1, GRID);
    });
    if (low..=high).contains(&0.0) {
        vertical(to_px(0.0), AREA.top, height, MUTED);
    }
    if samples.shows(0.0) {
        rect(from, samples.y(0.0), to - from, 1, MUTED);
    }

    // Asymptotes verticales, et repère de la colonne choisie.
    for (i, c) in work.table().columns().iter().enumerate() {
        let undefined = c.mark == Mark::Undefined && matches!(c.value, Value::None);
        if c.at.is_finite() && (undefined || i == selected) {
            let color = if i == selected { ui::ACCENT } else { MUTED };
            for y in (AREA.top..AREA.bottom).step_by(5) {
                vertical(to_px(c.at).min(WIDTH - 1), y, 2, color);
            }
        }
    }
    samples.draw(work, strip, x_at);

    for i in 0..work.table().columns().len() {
        let c = work.table().columns()[i];
        if c.mark == Mark::Plain || c.at.is_infinite() || i == selected {
            continue;
        }
        let x = to_px(c.at);
        if x + 4 < from || x - 4 >= to {
            continue;
        }
        if let Some((_, y)) = marked_point(work, i) {
            ui::dot(x, samples.y(y), BACKGROUND, TEXT, strip);
        }
    }
    if let Some((x, y)) = marked_point(work, selected) {
        ui::dot(to_px(x), samples.y(y), ui::ACCENT, ui::ACCENT, strip);
    }
}
