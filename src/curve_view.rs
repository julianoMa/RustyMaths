//! Courbe de la fonction étudiée, en plein écran ou sous un tableau de signe.
use rustymaths::study::{Column, Kind, Mark, Table, Tangent, Trace, Value, Workspace, Zone};
use rustymaths::text::Text;
use rustymaths::{label, pretty};

use crate::table_view;
use crate::ui::{self, rect, small, Color, BACKGROUND, LINE, MUTED, PANEL, TEXT, WIDTH};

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
            let jumps =
                |y0: f32| (y0 > self.high && y < self.low) || (y0 < self.low && y > self.high);
            let broken = |p: &(f64, f32)| {
                // Hors de l'intervalle étudié, les asymptotes ne sont pas connues.
                is_broken(table, p.0, at) || (is_outside(table, at) && jumps(p.1))
            };
            let (before, start) = previous.filter(|p| !broken(p)).unwrap_or((at, y));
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

fn is_outside(table: &Table, x: f64) -> bool {
    let [first, .., last] = table.columns() else { return false };
    x < first.at || x > last.at
}

/// Bleu quand f monte ou est positive, rouille sinon, gris hors de l'étude.
fn color(table: &Table, x: f64) -> Color {
    if is_outside(table, x) {
        return MUTED;
    }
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

/// Lignes de la grille entre `low` et `high` : leur rang depuis zéro, et leur valeur.
fn grid(low: f64, high: f64, mut line: impl FnMut(i64, f64)) {
    let step = grid_step(high - low);
    let first = libm::ceil(low / step);
    for i in 0..12 {
        let rank = first + i as f64;
        if rank * step > high {
            break;
        }
        line(rank as i64, rank * step);
    }
}

/// Hauteur d'un nombre écrit sur un axe.
const DIGIT: i32 = 14;

/// Nombres écrits le long des axes, ou au bord du cadre quand un axe n'est pas visible.
struct Numbers {
    items: [(Text<16>, i32, i32); 25],
    len: usize,
}

impl Numbers {
    fn new(view: &View, samples: &Samples) -> Self {
        let mut numbers = Self { items: [(Text::new(), 0, 0); 25], len: 0 };
        let width = |text: &Text<16>| pretty::width(text.as_bytes(), false);
        // Largeur du plus long nombre, et un rang sur combien est écrit pour qu'ils ne se
        // touchent pas.
        let spacing = |low: f64, high: f64, pixels: i32, height: Option<i32>| {
            let step = grid_step(high - low);
            let mut widest = 0;
            grid(low, high, |_, value| {
                widest = widest.max(width(&label::graduation(value, step)));
            });
            let gap = (step / (high - low) * pixels as f64) as i32;
            let size = height.unwrap_or(widest + 8);
            let every = [1, 2, 5].into_iter().find(|n| n * gap >= size).unwrap_or(10);
            (step, widest, every as i64)
        };

        // Les ordonnées, à gauche de l'axe s'il y a la place.
        let (low, high) = (samples.low as f64, samples.high as f64);
        let (step, widest, every) = spacing(low, high, AREA.bottom - AREA.top, Some(DIGIT + 4));
        let axis = view.px(0.0).clamp(0, WIDTH - 1);
        let beside = |width: i32| if axis > widest + 4 { axis - 2 - width } else { axis + 4 };
        let line = samples.y(0.0);
        let row = if line + 2 + DIGIT <= AREA.bottom { line + 2 } else { line - DIGIT };
        grid(low, high, |rank, value| {
            let y = samples.y(value as f32) - DIGIT / 2;
            let inside = y >= AREA.top && y + DIGIT <= AREA.bottom;
            if rank % every == 0 && inside && (y - row).abs() >= DIGIT {
                let text = label::graduation(value, step);
                numbers.push(text, beside(width(&text)), y);
            }
        });

        // Les abscisses, sous l'axe. Le zéro commun aux deux axes est dans leur angle.
        let (low, high) = (view.low, view.x_at(WIDTH - 1));
        let (step, _, every) = spacing(low, high, WIDTH, None);
        let corner = beside(pretty::SMALL);
        let has_zero = low <= 0.0 && high >= 0.0;
        if has_zero {
            numbers.push(label::graduation(0.0, step), corner, row);
        }
        grid(low, high, |rank, value| {
            let text = label::graduation(value, step);
            let width = width(&text);
            let x = view.px(value) - width / 2;
            let clear = !has_zero || x > corner + pretty::SMALL + 3 || x + width + 3 < corner;
            if rank != 0 && rank % every == 0 && x > 0 && x + width < WIDTH && clear {
                numbers.push(text, x, row);
            }
        });
        numbers
    }

    fn push(&mut self, text: Text<16>, x: i32, y: i32) {
        if let Some(item) = self.items.get_mut(self.len) {
            *item = (text, x, y);
            self.len += 1;
        }
    }

    /// Les nombres qui touchent la bande, avec leur abscisse, leur largeur et leur ordonnée.
    fn within(&self, (from, to): Strip) -> impl Iterator<Item = (&[u8], i32, i32, i32)> {
        self.items[..self.len]
            .iter()
            .map(|(text, x, y)| (text.as_bytes(), *x, pretty::width(text.as_bytes(), false), *y))
            .filter(move |&(_, x, width, _)| x < to && x + width > from)
    }

    /// Un nombre ne se dessine qu'en entier : élargit la bande à ceux qu'elle touche.
    fn widen(&self, mut strip: Strip) -> Strip {
        loop {
            let (from, to) = self
                .within(strip)
                .fold(strip, |(from, to), (_, x, width, _)| (from.min(x), to.max(x + width)));
            if (from, to) == strip {
                return strip;
            }
            strip = (from, to);
        }
    }
}

const AREA: Area = Area { left: 0, right: WIDTH, top: 46, bottom: 170 };

/// Distance au bord à partir de laquelle le curseur libre fait défiler la courbe, et
/// distance où il se retrouve ensuite.
const EDGE: i32 = 12;
const LANDING: i32 = 100;

/// Partie de la courbe affichée. Le cadrage vertical est celui de la courbe calculée.
#[derive(Clone, Copy)]
pub struct View {
    /// Abscisse du bord gauche, et largeur d'un pixel.
    low: f64,
    scale: f64,
    zoom: i8,
    /// Change avec le cadrage, pour savoir s'il faut tout redessiner.
    revision: u8,
    /// Le cadrage n'est plus celui du départ.
    pub moved: bool,
    /// Abscisse du curseur libre. Sans lui, on passe d'une colonne du tableau à l'autre.
    pub free: Option<f64>,
    /// Tangente à dessiner avec la courbe.
    pub tangent: Option<Tangent>,
}

impl View {
    pub const EMPTY: Self = Self {
        low: 0.0,
        scale: 1.0,
        zoom: 0,
        revision: 0,
        moved: false,
        free: None,
        tangent: None,
    };

    pub fn new(table: &Table) -> Self {
        let (low, high) = window(table);
        Self { low, scale: (high - low) / (WIDTH - 1) as f64, ..Self::EMPTY }
    }

    /// Cadre la courbe autour du point de contact, et y place le curseur libre.
    pub fn around(work: &mut Workspace, line: Tangent) -> Self {
        let (low, high) = window(work.table());
        let half = ((high - low) / 4.0).clamp(1.5, 4.0);
        let scale = 2.0 * half / (WIDTH - 1) as f64;
        let low = line.at - half;
        let view = Self { low, scale, free: Some(line.at), tangent: Some(line), ..Self::EMPTY };
        view.sample(work, 0, WIDTH);
        // La hauteur est celle de la moitié du milieu, sans ses valeurs extrêmes.
        let mut count = 0;
        for px in WIDTH / 4..WIDTH * 3 / 4 {
            let y = work.traces[FULL].values[px as usize];
            if y.is_finite() {
                work.sorted[count] = y;
                count += 1;
            }
        }
        sort(&mut work.sorted[..count]);
        let point = line.value as f32;
        let (mut low, mut high) = (point, point);
        if count > 0 {
            low = low.min(work.sorted[count / 10]);
            high = high.max(work.sorted[count - 1 - count / 10]);
        }
        for x in [line.at - half / 3.0, line.at + half / 3.0] {
            if let Some(y) = line.y(x) {
                (low, high) = (low.min(y as f32), high.max(y as f32));
            }
        }
        let span = high - low;
        if low > 0.0 && low < span {
            low = 0.0;
        }
        if high < 0.0 && -high < span {
            high = 0.0;
        }
        let margin = span * 0.15;
        let margin = if margin > point.abs() * 1e-5 { margin } else { 1.0 };
        let trace = &mut work.traces[FULL];
        (trace.low, trace.high) = (low - margin, high + margin);
        trace.first = Some(0);
        view
    }

    fn x_at(&self, px: i32) -> f64 {
        self.low + px as f64 * self.scale
    }

    fn px(&self, x: f64) -> i32 {
        libm::round((x - self.low) / self.scale) as i32
    }

    /// Abscisse du pixel `px`, arrondie aux chiffres qui comptent à cette échelle.
    fn neat(&self, px: i32) -> f64 {
        let digits = libm::floor(libm::log10(self.scale / 2.0));
        let unit = libm::pow(10.0, libm::fabs(digits));
        let x = self.x_at(px);
        if digits < 0.0 {
            libm::round(x * unit) / unit
        } else {
            libm::round(x / unit) * unit
        }
    }

    /// Abscisse mise en avant : le curseur libre ou la colonne choisie.
    fn focus(&self, table: &Table, selected: usize) -> Option<f64> {
        self.free.or(Some(table.columns()[selected].at).filter(|x| x.is_finite()))
    }

    fn reframed(&mut self) {
        self.moved = true;
        self.revision = self.revision.wrapping_add(1);
    }

    /// Revient au cadrage de départ, en gardant le curseur libre s'il reste visible.
    pub fn reset(&mut self, work: &mut Workspace) {
        if !self.moved {
            return;
        }
        let start = match self.tangent {
            Some(line) => Self::around(work, line),
            None => {
                // La courbe sera recalculée au prochain dessin.
                work.traces[FULL].first = None;
                Self::new(work.table())
            }
        };
        let free = self.free.map(|x| start.neat(start.px(x).clamp(0, WIDTH - 1)));
        *self = Self { free, revision: self.revision.wrapping_add(1), ..start };
    }

    /// Passe du curseur libre aux points du tableau, ou l'inverse.
    pub fn toggle_free(&mut self, work: &mut Workspace, selected: usize) {
        if self.free.take().is_none() {
            let at = work.table().columns()[selected].at;
            let px = if at.is_finite() { self.px(at) } else { WIDTH / 2 };
            self.free = Some(self.neat(px.clamp(0, WIDTH - 1)));
        } else {
            self.show_column(work, selected);
        }
    }

    /// Déplace le curseur libre de `step` pixels.
    pub fn slide(&mut self, work: &mut Workspace, step: i32) {
        if let Some(x) = self.free {
            let x = self.neat(self.px(x) + step);
            self.free = Some(x);
            self.follow(work, x, EDGE);
        }
    }

    /// Fait défiler la courbe si la colonne choisie n'est plus à l'écran.
    pub fn show_column(&mut self, work: &mut Workspace, selected: usize) {
        let at = work.table().columns()[selected].at;
        if at.is_finite() {
            self.follow(work, at, 0);
        }
    }

    fn follow(&mut self, work: &mut Workspace, x: f64, edge: i32) {
        let px = self.px(x);
        let target = if px < edge {
            LANDING
        } else if px >= WIDTH - edge {
            WIDTH - LANDING
        } else {
            return;
        };
        let shift = px.saturating_sub(target);
        self.low += shift as f64 * self.scale;
        self.reframed();
        // Le reste de la courbe est déjà calculé.
        if shift.abs() < WIDTH {
            let values = &mut work.traces[FULL].values;
            let kept = shift.unsigned_abs() as usize;
            if shift > 0 {
                values.copy_within(kept.., 0);
                self.sample(work, WIDTH - shift, WIDTH);
            } else {
                values.copy_within(..WIDTH as usize - kept, kept);
                self.sample(work, 0, -shift);
            }
        } else {
            self.sample(work, 0, WIDTH);
        }
        // Le point doit aussi être visible en hauteur.
        if let Some(y) = work.value_at(x) {
            let trace = &mut work.traces[FULL];
            let y = y as f32;
            if !(trace.low..=trace.high).contains(&y) {
                let half = (trace.high - trace.low) / 2.0;
                (trace.low, trace.high) = (y - half, y + half);
            }
        }
    }

    /// Monte ou descend d'un quart d'écran.
    pub fn pan(&mut self, work: &mut Workspace, up: bool) {
        let trace = &mut work.traces[FULL];
        let step = (trace.high - trace.low) / if up { 4.0 } else { -4.0 };
        trace.low += step;
        trace.high += step;
        self.reframed();
    }

    /// Grossit ou réduit deux fois, autour du point mis en avant.
    pub fn zoom(&mut self, work: &mut Workspace, selected: usize, closer: bool) {
        let factor = if closer { 0.5 } else { 2.0 };
        let zoom = self.zoom + if closer { 1 } else { -1 };
        let center = self
            .focus(work.table(), selected)
            .filter(|&x| (0..WIDTH).contains(&self.px(x)))
            .unwrap_or(self.x_at(WIDTH / 2));
        let y = work.value_at(center).map(|y| y as f32);
        let trace = &mut work.traces[FULL];
        let (low, high) = (trace.low, trace.high);
        let y = y.filter(|y| (low..=high).contains(y)).unwrap_or((low + high) / 2.0);
        let (low, high) = (y + (low - y) * factor as f32, y + (high - y) * factor as f32);
        // Au-delà, les ordonnées, en simple précision, feraient des escaliers.
        let precise = high - low > 2e-5 * low.abs().max(high.abs());
        if !(-12..=12).contains(&zoom) || (closer && !precise) {
            return;
        }
        (trace.low, trace.high) = (low, high);
        self.zoom = zoom;
        self.low = center + (self.low - center) * factor;
        self.scale *= factor;
        self.reframed();
        self.sample(work, 0, WIDTH);
    }

    /// Calcule les points des colonnes de pixels `from` à `to` (exclue).
    fn sample(&self, work: &mut Workspace, from: i32, to: i32) {
        for px in from..to {
            let y = work.value_at(self.x_at(px));
            work.traces[FULL].values[px as usize] = y.map_or(f32::NAN, |y| y as f32);
        }
    }
}

/// Courbe entière, avec la colonne `selected` du tableau ou le curseur mis en avant.
pub fn draw(work: &mut Workspace, expr: &[u8], selected: usize, view: &View) {
    rect(0, ui::TOP, WIDTH, AREA.top - ui::TOP, BACKGROUND);
    table_view::draw_function(work.table(), expr, WIDTH - 8);
    plot(work, selected, view, (0, WIDTH));
    rect(0, AREA.bottom, WIDTH, 1, LINE);
    draw_detail(work, selected, view);
}

/// Met à jour une courbe déjà dessinée avec `previous`. Si le cadrage n'a pas bougé,
/// seuls les alentours de l'ancien et du nouveau point changent.
pub fn update(work: &mut Workspace, previous: (usize, View), selected: usize, view: &View) {
    if previous.1.revision != view.revision {
        plot(work, selected, view, (0, WIDTH));
    } else {
        let old = previous.1.focus(work.table(), previous.0);
        let new = view.focus(work.table(), selected);
        for x in [old, new].into_iter().flatten() {
            let x = view.px(x).clamp(-9, WIDTH + 9);
            // Un point fait 9 pixels de large.
            plot(work, selected, view, ((x - 4).max(0), (x + 5).min(WIDTH)));
        }
    }
    draw_detail(work, selected, view);
}

fn draw_detail(work: &mut Workspace, selected: usize, view: &View) {
    let Some(x) = view.free else {
        table_view::draw_detail(work.table(), selected, true);
        return;
    };
    const TOP: i32 = AREA.bottom + 1;
    let y = work.value_at(x);
    let Trace { low, high, .. } = work.traces[FULL];
    let height = (high - low) as f64;

    rect(0, TOP, WIDTH, ui::BOTTOM - TOP, BACKGROUND);
    rect(4, TOP, WIDTH - 8, 50, PANEL);
    small("Curseur libre", 10, TOP + 2, ui::ACCENT, PANEL);
    let pixel = height / (AREA.bottom - AREA.top) as f64;
    // Un zéro à l'arrondi près.
    let value =
        |y: f64| label::reading(if libm::fabs(y) < 1e-12 * height { 0.0 } else { y }, pixel);
    let end = small("x = ", 10, TOP + 18, TEXT, PANEL);
    ui::math(label::rounded(x).as_bytes(), end, TOP + 18, false, TEXT, PANEL);
    if let Some(y) = view.tangent.and_then(|line| line.y(x)) {
        let end = small("T(x) ≈ ", 165, TOP + 34, ui::TANGENT, PANEL);
        ui::math(value(y).as_bytes(), end, TOP + 34, false, ui::TANGENT, PANEL);
    }
    match y {
        Some(y) => {
            let end = small(
                table_view::named(work.table(), "f(x) ≈ ").as_str(),
                10,
                TOP + 34,
                TEXT,
                PANEL,
            );
            ui::math(value(y).as_bytes(), end, TOP + 34, false, TEXT, PANEL);
        }
        None => {
            small(
                table_view::named(work.table(), "f n'est pas définie ici").as_str(),
                10,
                TOP + 34,
                TEXT,
                PANEL,
            );
        }
    }
}

/// Dessine la tangente dans une bande de la courbe.
fn draw_line(line: Tangent, samples: &Samples, view: &View, (from, to): Strip) {
    if line.slope.is_none() {
        let x = view.px(line.at);
        let (left, right) = (x.max(from), (x + 2).min(to));
        rect(left, AREA.top, right - left, AREA.bottom - AREA.top, ui::TANGENT);
        return;
    }
    let y_at = |px: i32| line.y(view.x_at(px)).unwrap_or(0.0) as f32;
    // Le trait de la colonne précédente déborde d'un pixel.
    for x in from - 1..to {
        let (a, b) = (y_at(x - 1), y_at(x));
        if (a > samples.high && b > samples.high) || (a < samples.low && b < samples.low) {
            continue;
        }
        let (a, b) = (samples.y(a), samples.y(b));
        let (left, right) = (x.max(from), (x + 2).min(to));
        rect(left, a.min(b), right - left, (a - b).abs() + 2, ui::TANGENT);
    }
}

/// Dessine une bande de la courbe, fond compris.
fn plot(work: &mut Workspace, selected: usize, view: &View, strip: Strip) {
    if strip.0 >= strip.1 {
        return;
    }
    let (low, high) = (view.low, view.x_at(WIDTH - 1));
    let x_at = |px: i32| Some(view.x_at(px));

    let samples = Samples::new(work, FULL, AREA, 0, x_at);
    let numbers = Numbers::new(view, &samples);
    let strip = numbers.widen(strip);
    let (from, to) = strip;
    let height = AREA.bottom - AREA.top;
    let vertical = |x: f64, y: i32, height: i32, color: Color| {
        let x = view.px(x);
        if (from..to).contains(&x) {
            rect(x, y, 1, height, color);
        }
    };

    rect(from, AREA.top, to - from, height, BACKGROUND);
    grid(low, high, |_, x| vertical(x, AREA.top, height, GRID));
    grid(samples.low as f64, samples.high as f64, |_, y| {
        rect(from, samples.y(y as f32), to - from, 1, GRID);
    });
    vertical(0.0, AREA.top, height, MUTED);
    if samples.shows(0.0) {
        rect(from, samples.y(0.0), to - from, 1, MUTED);
    }
    for (text, x, _, y) in numbers.within(strip) {
        ui::math(text, x, y, false, MUTED, BACKGROUND);
    }

    // Asymptotes verticales, puis repère du point mis en avant.
    let focus = view.focus(work.table(), selected);
    let dashes = |x: f64, color: Color| {
        for y in (AREA.top..AREA.bottom).step_by(5) {
            vertical(x, y, 2, color);
        }
    };
    for c in work.table().columns() {
        if c.at.is_finite() && c.mark == Mark::Undefined && matches!(c.value, Value::None) {
            dashes(c.at, MUTED);
        }
    }
    if let Some(x) = focus {
        dashes(x, ui::ACCENT);
    }
    if let Some(line) = view.tangent {
        draw_line(line, &samples, view, strip);
    }
    samples.draw(work, strip, x_at);

    let dot = |x: f64, y: f32, fill: Color, border: Color| {
        let (x, y) = (view.px(x), samples.y(y));
        // Un point trop près du bord dépasserait du cadre.
        let inside = (AREA.top + 4..AREA.bottom - 4).contains(&y);
        if inside && x + 4 >= from && x - 4 < to {
            ui::dot(x, y, fill, border, strip);
        }
    };
    for i in 0..work.table().columns().len() {
        let c = work.table().columns()[i];
        // Sans calculer f pour les points hors de la bande.
        let near = c.at.is_finite() && (from - 4..to + 4).contains(&view.px(c.at));
        if c.mark == Mark::Plain || !near || (i == selected && view.free.is_none()) {
            continue;
        }
        if let Some((x, y)) = marked_point(work, i) {
            dot(x, y, BACKGROUND, TEXT);
        }
    }
    if let Some(x) = focus {
        if let Some(y) = work.value_at(x) {
            dot(x, y as f32, ui::ACCENT, ui::ACCENT);
        }
    }
}
