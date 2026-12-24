//! Vérification des réponses de l'IA par le calcul.
//!
//! Une réponse n'est déclarée juste ou fausse que si le calcul le montre ; dans
//! le doute, elle est « non vérifiée ».
use core::f64::consts::PI;

use super::{abs, Error, Limit, Point, Points, Side, Workspace};
use crate::expr::{gcd, Id, Node};
use crate::label::fraction;
use crate::num::Num;
use crate::query::Task;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Calculée sans l'IA.
    Exact,
    /// Calculée sans l'IA, avec des valeurs arrondies.
    Rounded,
    Right,
    Wrong,
    /// Les solutions données sont justes, mais il en manque.
    Missing,
    Unsure,
}

/// Abscisses quelconques, pour comparer deux fonctions.
#[rustfmt::skip]
pub(super) const SAMPLES: [f64; 24] = [
    -23.6, -12.4, -7.3, -4.1, -2.6, -1.7, -0.83, -0.37, 0.21, 0.58, 0.91, 1.3,
    2.2, 3.7, 5.9, 8.4, 11.7, 27.2, -0.11, -0.013, 0.013, 0.11, 64.3, 153.7,
];
/// Écart relatif en dessous duquel deux valeurs sont égales.
const SAME: f64 = 1e-6;
pub(super) const NONE: &[u8] = b"aucune";
/// Demi-largeurs de l'intervalle où chercher les zéros d'une fonction comme
/// `x+sin(x)`, de plus en plus petites s'il y en a trop.
const WINDOWS: [f64; 3] = [20.0, 7.0, 2.0];
/// Au-delà, les solutions `k*pi/n` sortent de l'intervalle.
const MAX_K: i32 = 60;

pub(super) fn trim(mut text: &[u8]) -> &[u8] {
    while let [b' ', rest @ ..] | [rest @ .., b' '] = text {
        text = rest;
    }
    text
}

/// Égalité de deux valeurs, si elles sont connues assez précisément.
fn same(a: Num, b: Num) -> Option<bool> {
    let difference = a.add(b.neg());
    if !difference.is_known() {
        return None;
    }
    let bigger = !b.maybe_zero() && b.magnitude() > a.magnitude();
    let larger = if a.maybe_zero() || bigger { b } else { a };
    if larger.maybe_zero() {
        return (larger.error() == 0.0 && difference.error() == 0.0).then_some(true);
    }
    let gap = difference.div(larger.abs());
    let (gap, error) = (abs(gap.value()), gap.error());
    if gap > SAME + error {
        Some(false)
    } else {
        (error <= SAME).then_some(true)
    }
}

/// Durée `p/q`, ou `p*pi/q`.
#[derive(Clone, Copy)]
pub(super) struct Period {
    pub p: i64,
    pub q: i64,
    pub pi: bool,
}

impl Period {
    /// Période de sin(slope*x).
    fn of_slope(slope: f64) -> Option<Self> {
        let find = |x: f64| fraction(x, 1e-13 * x, 1000).filter(|f| f.0 != 0 && f.0 <= 1000);
        let (pi, (p, q)) = match find(slope) {
            Some(slope) => (true, slope),
            None => (false, find(slope / PI)?),
        };
        // 2*pi/slope
        Some(Self { p: 2 * q, q: p, pi }.reduced())
    }

    fn reduced(self) -> Self {
        let g = gcd(self.p as u64, self.q as u64) as i64;
        Self { p: self.p / g, q: self.q / g, ..self }
    }

    /// Plus petite période commune.
    fn common(self, other: Self) -> Option<Self> {
        if self.pi != other.pi {
            return None;
        }
        let g = gcd(self.p as u64, other.p as u64) as i64;
        let p = (self.p / g).checked_mul(other.p)?;
        let q = gcd(self.q as u64, other.q as u64) as i64;
        Some(Self { p, q, pi: self.pi }.reduced())
    }

    /// La période divisée par `n`.
    pub fn divided(self, n: i64) -> Self {
        Self { q: self.q * n, ..self }.reduced()
    }

    pub fn value(self) -> f64 {
        self.p as f64 / self.q as f64 * if self.pi { PI } else { 1.0 }
    }
}

impl Workspace {
    /// Vérifie une réponse. La mémoire doit venir d'être initialisée.
    // À part, comme `exact` : sinon leurs piles s'ajoutent dans l'application.
    #[inline(never)]
    pub fn check(&mut self, task: Task, expr: &[u8], point: &[u8], answer: &[u8]) -> Verdict {
        let Ok(f) = self.exprs.parse(expr) else { return Verdict::Unsure };
        let answer = trim(answer);
        match task {
            Task::Derive | Task::Primitive => self.check_function(task, f, answer),
            Task::Solve => self.check_solutions(f, answer).unwrap_or(Verdict::Unsure),
            Task::Limit => self.check_limit(f, point, answer).unwrap_or(Verdict::Unsure),
        }
    }

    // --- Dérivées et primitives ---

    pub(super) fn check_function(&mut self, task: Task, f: Id, answer: &[u8]) -> Verdict {
        let Ok(answer) = self.exprs.parse_answer(answer) else { return Verdict::Unsure };
        let (found, expected) = match task {
            Task::Derive => (answer, self.exprs.derive(f)),
            _ => (self.exprs.derive(answer), f),
        };
        self.compare(f, found, expected)
    }

    /// `found` et `expected` sont-elles égales là où `f` est définie ?
    pub(super) fn compare(&mut self, f: Id, found: Id, expected: Id) -> Verdict {
        if self.exprs.is_full() {
            return Verdict::Unsure;
        }
        let mut agreed = 0;
        for x in SAMPLES {
            let x = Num::new(x, 0.0);
            // La dérivée peut avoir un sens là où f n'en a pas.
            if !self.exprs.eval(f, x).is_defined() {
                continue;
            }
            let expected = self.exprs.eval(expected, x);
            let found = self.exprs.eval(found, x);
            if !expected.is_known() {
                continue;
            }
            if !found.is_defined() {
                return Verdict::Wrong;
            }
            match same(found, expected) {
                Some(true) => agreed += 1,
                Some(false) => return Verdict::Wrong,
                None => {}
            }
        }
        if agreed >= 3 {
            Verdict::Right
        } else {
            Verdict::Unsure
        }
    }

    // --- Équations ---

    /// Points où f peut s'annuler. Pour une fonction périodique, sur une période
    /// autour de 0 ; si x est aussi hors des sinus, sur un intervalle limité.
    pub(super) fn find_zeros(&mut self, f: Id) -> Result<Points, Error> {
        let simple = self.exprs.simplify(f);
        self.check_size()?;
        // Une fonction nulle sur tout un intervalle a une infinité de solutions.
        let nulls = SAMPLES[..18].iter().filter(|&&x| {
            let y = self.exprs.eval(f, Num::new(x, 0.0));
            y.is_known() && y.maybe_zero()
        });
        if nulls.count() >= 3 {
            return Err(Error::Unsure);
        }

        let mut points = Points::new();
        if !self.exprs.is_periodic(f) {
            self.all_zeros(f, simple, f64::INFINITY, &mut points)?;
        } else if let Some(period) = self.period(f) {
            self.all_zeros(f, simple, 0.51 * period.value(), &mut points)?;
        } else {
            for width in WINDOWS {
                points = Points::new();
                match self.all_zeros(f, simple, width, &mut points) {
                    Err(Error::TooMany) if width != WINDOWS[2] => {}
                    result => {
                        result?;
                        break;
                    }
                }
            }
        }
        Ok(points)
    }

    /// Vérifie les solutions données, sans chercher s'il en manque.
    pub(super) fn check_listed(&mut self, f: Id, answer: &[u8]) -> Result<Verdict, Error> {
        let general = answer.contains(&b'k');
        if answer != NONE {
            for part in answer.split(|&c| c == b',') {
                let root = self.solution(part)?;
                for k in if general { -3..=3 } else { 0..=0 } {
                    let x = self.exprs.eval(root, Num::new(k as f64, 0.0));
                    if !x.is_defined() {
                        return Ok(Verdict::Wrong);
                    }
                    if !x.is_known() || x.error() > 1e-9 * abs(x.value()).max(1.0) {
                        return Err(Error::Unsure);
                    }
                    let y = self.exprs.eval(f, x);
                    if !y.is_defined() || y.sign() != 0 {
                        return Ok(Verdict::Wrong);
                    }
                    if !y.is_known() {
                        return Err(Error::Unsure);
                    }
                }
            }
        }
        Ok(Verdict::Right)
    }

    fn check_solutions(&mut self, f: Id, answer: &[u8]) -> Result<Verdict, Error> {
        let verdict = self.check_listed(f, answer)?;
        if verdict != Verdict::Right {
            return Ok(verdict);
        }
        let general = answer.contains(&b'k');
        let points = self.find_zeros(f)?;
        for &p in points.as_slice() {
            let y = self.exprs.eval(f, p.num());
            if !y.is_defined() || !y.maybe_zero() || self.is_listed(answer, general, p)? {
                continue;
            }
            return match self.is_isolated(f, p) {
                true if answer == NONE => Ok(Verdict::Wrong),
                true => Ok(Verdict::Missing),
                false => Err(Error::Unsure),
            };
        }
        if self.exprs.is_periodic(f) && !general {
            match self.period(f) {
                // Il peut y avoir d'autres solutions hors de l'intervalle.
                None => return Err(Error::Unsure),
                // Chaque solution se répète.
                Some(_) if answer != NONE => return Ok(Verdict::Missing),
                Some(_) => {}
            }
        }
        Ok(Verdict::Right)
    }

    /// Un zéro isolé est sûr ; sinon, ce peut être un effet d'arrondi.
    pub(super) fn is_isolated(&mut self, f: Id, p: Point) -> bool {
        [1e-4, 3.7e-5].iter().any(|h| {
            let h = h * abs(p.x).max(1.0);
            let near = [p.x - h, p.x + h].map(|x| self.exprs.eval(f, Num::new(x, 0.0)));
            near.iter().all(|y| !y.is_defined() || y.sign() != 0)
        })
    }

    /// Une solution écrite par l'IA : un nombre, ou une expression en `k`.
    pub(super) fn solution(&mut self, text: &[u8]) -> Result<Id, Error> {
        let has_x = (0..text.len()).any(|i| {
            text[i] == b'x' && !(i > 0 && text[i - 1] == b'e' && text[i..].starts_with(b"xp"))
        });
        if has_x {
            return Err(Error::Unsure);
        }
        let id = self.exprs.parse_answer(text).map_err(|_| Error::Unsure)?;
        self.check_size()?;
        Ok(id)
    }

    /// Zéros de f, et points où elle peut cesser d'être définie.
    fn all_zeros(
        &mut self,
        f: Id,
        simple: Id,
        window: f64,
        points: &mut Points,
    ) -> Result<(), Error> {
        let (lo, hi) = (Point { x: -window, err: 0.0 }, Point { x: window, err: 0.0 });
        self.breaks(f, lo, hi, points)?;
        self.breaks(simple, lo, hi, points)?;
        self.zeros(simple, lo, hi, points)?;
        self.check_size()
    }

    pub(super) fn is_listed(
        &mut self,
        answer: &[u8],
        general: bool,
        p: Point,
    ) -> Result<bool, Error> {
        if answer == NONE {
            return Ok(false);
        }
        for part in answer.split(|&c| c == b',') {
            let root = self.solution(part)?;
            for k in if general { -MAX_K..=MAX_K } else { 0..=0 } {
                let x = self.exprs.eval(root, Num::new(k as f64, 0.0));
                if x.is_known() && abs(x.value() - p.x) <= SAME * abs(p.x).max(1.0) + p.err {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Une période de f, si x n'apparaît que dans des sinus et des cosinus de
    /// fonctions affines, de pentes rationnelles ou multiples rationnels de pi.
    pub(super) fn period(&self, root: Id) -> Option<Period> {
        let mut set = [false; crate::expr::MAX_NODES];
        set[root as usize] = true;
        let mut period: Option<Period> = None;
        for id in (0..=root).rev() {
            if !set[id as usize] {
                continue;
            }
            let node = self.exprs.node(id);
            if node == Node::X {
                return None;
            }
            if let Node::Sin(u) | Node::Cos(u) = node {
                if let Some((poly, degree)) = self.exprs.polynomial(u) {
                    if degree == 1 {
                        let next = Period::of_slope(abs(poly[1]))?;
                        period = Some(period.map_or(Some(next), |p| p.common(next))?);
                    }
                    if degree <= 1 {
                        continue;
                    }
                }
            }
            for child in node.children().into_iter().flatten() {
                set[child as usize] = true;
            }
        }
        period
    }

    // --- Limites ---

    /// `None` si f n'a pas de limite.
    pub(super) fn find_limit(&mut self, f: Id, point: &[u8]) -> Result<Option<Limit>, Error> {
        let (point, sides): (_, &[Side]) = match trim(point) {
            [rest @ .., b'+'] => (rest, &[1]),
            [rest @ .., b'-'] => (rest, &[-1]),
            _ => (point, &[-1, 1]),
        };
        let p = self.bound(point)?;
        let sides = if p.x.is_infinite() { &[1] } else { sides };

        let mut expected: Option<Option<Limit>> = None;
        for &side in sides {
            if !self.is_defined_near(f, p, side) {
                continue;
            }
            let limit = match self.limit(f, p, side) {
                Limit::Unknown => self.slow_limit(f, p, side)?,
                limit => Some(limit),
            };
            expected = Some(match (expected, limit) {
                (None, limit) => limit,
                (Some(Some(a)), Some(b)) => match agree(a, b) {
                    Some(true) => Some(a),
                    Some(false) => None,
                    None => return Err(Error::Unsure),
                },
                _ => None,
            });
        }
        expected.ok_or(Error::Unsure)
    }

    fn check_limit(&mut self, f: Id, point: &[u8], answer: &[u8]) -> Result<Verdict, Error> {
        let expected = self.find_limit(f, point)?;
        let found = match answer {
            NONE => None,
            b"oo" | b"+oo" | b"inf" | b"+inf" => Some(Limit::Infinite(1)),
            b"-oo" | b"-inf" => Some(Limit::Infinite(-1)),
            _ => {
                if answer.contains(&b'k') {
                    return Err(Error::Unsure);
                }
                let id = self.solution(answer)?;
                let value = self.exprs.eval(id, Num::ZERO);
                if !value.is_known() {
                    return Err(Error::Unsure);
                }
                Some(Limit::Number(value))
            }
        };
        match (found, expected) {
            (None, None) => Ok(Verdict::Right),
            (Some(a), Some(b)) => match agree(a, b) {
                Some(true) => Ok(Verdict::Right),
                Some(false) => Ok(Verdict::Wrong),
                None => Err(Error::Unsure),
            },
            _ => Ok(Verdict::Wrong),
        }
    }

    /// Abscisse à la distance 1/t du point, ou à t de zéro si p est infini.
    pub(super) fn approach(p: Point, side: Side, t: f64) -> f64 {
        match p.x {
            f64::INFINITY => t,
            f64::NEG_INFINITY => -t,
            x => x + side as f64 / t,
        }
    }

    pub(super) fn is_defined_near(&mut self, f: Id, p: Point, side: Side) -> bool {
        [1e4, 1e5, 1e6].iter().all(|&t| {
            let x = Num::new(Self::approach(p, side, t), 0.0);
            self.exprs.eval(f, x).is_defined()
        })
    }

    /// Limite d'une fonction qui oscille, comme `sin(x)/x`, d'après ses valeurs
    /// extrêmes dans trois tranches de plus en plus proches du point. `None` si
    /// elle continue d'osciller.
    fn slow_limit(&mut self, f: Id, p: Point, side: Side) -> Result<Option<Limit>, Error> {
        let mut bands = [(0.0, 0.0); 3];
        for (band, start) in bands.iter_mut().zip([1e2, 1e4, 1e6]) {
            let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
            for i in 0..60 {
                // Pas variable, pour ne pas suivre la période de f.
                let t = i as f64;
                let x = Self::approach(p, side, start + 0.7 * t + 0.013 * t * t);
                let y = self.exprs.eval(f, Num::new(x, 0.0));
                if !y.is_known() || !y.value().is_finite() || y.error() > 1e-3 {
                    return Err(Error::Unsure);
                }
                (low, high) = (low.min(y.value()), high.max(y.value()));
            }
            *band = (low, high);
        }
        let grows = |a: f64, b: f64, c: f64| a > 1.0 && b > 5.0 * a && c > 5.0 * b;
        let [(l1, h1), (l2, h2), (l3, h3)] = bands;
        if grows(l1, l2, l3) {
            return Ok(Some(Limit::Infinite(1)));
        }
        if grows(-h1, -h2, -h3) {
            return Ok(Some(Limit::Infinite(-1)));
        }
        let [w1, w2, w3] = bands.map(|(low, high)| high - low);
        let middle = |(low, high): (f64, f64)| (low + high) / 2.0;
        if w3 < 1e-3 && w3 <= w2 / 5.0 && w2 <= w1 / 5.0 {
            return Ok(Some(Limit::Number(Num::new(middle(bands[2]), w3))));
        }
        let stable = abs(middle(bands[2]) - middle(bands[0])) <= 0.1 * w3;
        if w1 > 1e-3 && w2 >= 0.5 * w1 && w3 >= 0.5 * w1 && stable {
            return Ok(None);
        }
        Err(Error::Unsure)
    }
}

/// Deux limites sont-elles égales ? `None` dans le doute.
pub(super) fn agree(a: Limit, b: Limit) -> Option<bool> {
    match (a, b) {
        (Limit::Infinite(a), Limit::Infinite(b)) => Some(a == b),
        (Limit::Number(a), Limit::Number(b)) => {
            let (gap, error) = (abs(a.value() - b.value()), a.error() + b.error());
            let scale = abs(a.value()).max(abs(b.value())).max(1.0);
            if gap <= 1e-7 * scale + 10.0 * error {
                Some(true)
            } else {
                (gap > 1e-4 * scale + 100.0 * error).then_some(false)
            }
        }
        (Limit::Unknown, _) | (_, Limit::Unknown) => None,
        _ => Some(false),
    }
}
