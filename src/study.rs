//! Étude d'une fonction : tableau de signe ou de variation sur un intervalle.
//!
//! Le calcul est classique, sans le modèle : on cherche tous les points où le
//! signe peut changer (zéros et bords du domaine), puis on lit le signe entre
//! deux points voisins. Les zéros des polynômes sont tous trouvés ; pour les
//! autres fonctions, la recherche se fait par balayage.
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;

use crate::expr::{Exprs, Id, Node, Poly, MAX_DEGREE};
use crate::label::{snap, Label};
use crate::num::{abs, Num};
use crate::text::Text;

mod check;
mod exact;
mod integral;
mod mistake;
mod steps;
pub use check::Verdict;
pub use mistake::Mistake;
pub use steps::{Look, Relation, Sequence, Steps, Tangent};

/// Nombre maximal de colonnes d'un tableau.
pub const MAX_COLUMNS: usize = 20;
const MAX_POINTS: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Sign,
    Variation,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    Syntax,
    Interval,
    TooLong,
    TooMany,
    Undefined,
    Periodic,
    Unsure,
    /// f n'est pas définie au point choisi.
    Outside,
    /// f n'y est pas dérivable.
    Corner,
    /// Division par zéro.
    Zero,
    /// Calcul sans résultat, comme la racine d'un négatif.
    Domain,
    /// f n'est pas définie entre les deux bornes d'une intégrale.
    Gap,
    /// Une intégrale dont les chiffres ne seraient pas sûrs.
    Imprecise,
    /// Une suite dont un terme n'existe pas.
    Broken,
}

impl Error {
    pub fn message(self) -> &'static str {
        match self {
            Error::Syntax => "Expression incorrecte",
            Error::Interval => "Intervalle incorrect",
            Error::TooLong => "Expression trop longue",
            Error::TooMany => "Trop de valeurs : réduis l'intervalle",
            Error::Undefined => "Fonction non définie sur l'intervalle",
            Error::Periodic => "Bornes finies requises avec sin, cos, tan",
            Error::Unsure => "Je n'arrive pas à étudier cette fonction",
            Error::Outside => "f n'est pas définie en ce point",
            Error::Corner => "Pas de tangente : f n'est pas dérivable",
            Error::Zero => "On ne peut pas diviser par zéro",
            Error::Domain => "√, ln, sin... : seulement sur un réel",
            Error::Gap => "f n'est pas définie sur tout l'intervalle",
            Error::Imprecise => "Trop imprécis : rapproche les bornes",
            Error::Broken => "Cette suite n'est pas définie",
        }
    }
}

/// Valeur ou limite de la fonction, prête à afficher.
#[derive(Clone, Copy, Debug)]
pub enum Value {
    /// Rien à afficher.
    None,
    /// Limite introuvable.
    Unknown,
    PlusInfinity,
    MinusInfinity,
    Number(Label),
}

/// Ce qui se passe pour la grandeur étudiée (f ou f') en un point.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// Rien de particulier : borne de l'intervalle.
    Plain,
    Zero,
    Undefined,
}

#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub x: Value,
    /// Abscisse, éventuellement infinie, pour placer la colonne sur la courbe.
    pub at: f64,
    pub mark: Mark,
    /// f(x), ou `None` si f n'y est pas définie.
    pub value: Value,
    /// Limites à gauche et à droite quand f n'est pas définie en x.
    pub left: Value,
    pub right: Value,
}

/// Entre deux colonnes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Undefined,
    /// Signe de la grandeur étudiée ; 0 si elle est constamment nulle.
    Sign(i8),
}

pub struct Table {
    pub kind: Kind,
    /// Intervalle réduit à [0; 2pi], faute de mieux, pour une fonction trigonométrique.
    pub restricted: bool,
    /// La fonction étudiée est la différence des deux membres d'une inéquation.
    pub difference: bool,
    /// f est définie en un point isolé, que le tableau ne montre pas.
    isolated: bool,
    columns: [Column; MAX_COLUMNS],
    zones: [Zone; MAX_COLUMNS],
    len: usize,
}

impl Table {
    pub fn columns(&self) -> &[Column] {
        &self.columns[..self.len]
    }

    /// `zones()[i]` est entre les colonnes i et i + 1.
    pub fn zones(&self) -> &[Zone] {
        &self.zones[..self.len.saturating_sub(1)]
    }
}

/// Limite pendant le calcul.
#[derive(Clone, Copy, Debug)]
enum Limit {
    Number(Num),
    Infinite(i8),
    Unknown,
}

/// Points d'une courbe, une ordonnée par colonne de l'écran.
pub type Curve = [f32; 320];

/// Courbe déjà calculée, pour ne pas la recalculer à chaque touche.
pub struct Trace {
    /// NaN là où la fonction n'est pas définie.
    pub values: Curve,
    /// Cadrage vertical.
    pub low: f32,
    pub high: f32,
    /// Première colonne du tableau affichée, dont dépend l'échelle ; `None` tant
    /// que rien n'est calculé.
    pub first: Option<usize>,
}

/// Mémoire de travail (environ 70 Ko) : à placer en statique, pas sur la pile.
pub struct Workspace {
    exprs: Exprs,
    limits: [Limit; crate::expr::MAX_NODES],
    table: Table,
    /// La fonction étudiée.
    root: Id,
    /// La courbe en plein écran, puis celle sous le tableau.
    pub traces: [Trace; 2],
    /// Pour trier les ordonnées, trop nombreuses pour la pile.
    pub sorted: Curve,
    /// Solutions complexes de la dernière équation du second degré, si elle n'en a pas
    /// de réelle.
    pub complex_roots: Text<120>,
    /// La dernière tangente.
    pub line: Option<Tangent>,
    /// Les étapes de la dernière réponse.
    pub steps: Steps,
}

/// Abscisse et incertitude.
#[derive(Clone, Copy, Debug)]
struct Point {
    x: f64,
    err: f64,
}

impl Point {
    fn num(self) -> Num {
        Num::new(self.x, self.err)
    }
}

/// Points triés, sans doublon.
struct Points {
    items: [Point; MAX_POINTS],
    len: usize,
}

impl Points {
    fn new() -> Self {
        Self { items: [Point { x: 0.0, err: 0.0 }; MAX_POINTS], len: 0 }
    }

    fn as_slice(&self) -> &[Point] {
        &self.items[..self.len]
    }

    fn insert(&mut self, p: Point) -> Result<(), Error> {
        for q in &mut self.items[..self.len] {
            if p.x.is_finite() && abs(q.x - p.x) <= 2.0 * (p.err + q.err) + 1e-13 * abs(p.x) {
                if p.err < q.err {
                    *q = p;
                }
                return Ok(());
            }
        }
        if self.len == MAX_POINTS {
            return Err(Error::TooMany);
        }
        let at = self.as_slice().iter().position(|q| q.x > p.x).unwrap_or(self.len);
        self.items.copy_within(at..self.len, at + 1);
        self.items[at] = p;
        self.len += 1;
        Ok(())
    }
}

/// Côté d'où l'on s'approche d'un point : 1 par la droite, -1 par la gauche.
type Side = i8;

impl Workspace {
    /// Initialise sur place : la structure est trop grosse pour la pile.
    pub fn init(slot: &mut MaybeUninit<Self>) -> &mut Self {
        const EMPTY: Column = Column {
            x: Value::None,
            at: 0.0,
            mark: Mark::Plain,
            value: Value::None,
            left: Value::None,
            right: Value::None,
        };
        let p = slot.as_mut_ptr();
        // SAFETY: chaque champ est écrit avant de rendre la référence, et
        // `MaybeUninit<Exprs>` a la même disposition que `Exprs`.
        unsafe {
            Exprs::init(&mut *addr_of_mut!((*p).exprs).cast());
            for i in 0..crate::expr::MAX_NODES {
                addr_of_mut!((*p).limits[i]).write(Limit::Unknown);
            }
            for i in 0..MAX_COLUMNS {
                addr_of_mut!((*p).table.columns[i]).write(EMPTY);
                addr_of_mut!((*p).table.zones[i]).write(Zone::Undefined);
            }
            addr_of_mut!((*p).table.kind).write(Kind::Sign);
            addr_of_mut!((*p).table.restricted).write(false);
            addr_of_mut!((*p).table.difference).write(false);
            addr_of_mut!((*p).table.isolated).write(false);
            addr_of_mut!((*p).table.len).write(0);
            addr_of_mut!((*p).root).write(0);
            for i in 0..2 {
                let trace = addr_of_mut!((*p).traces[i]);
                addr_of_mut!((*trace).values).write_bytes(0, 1);
                addr_of_mut!((*trace).low).write(0.0);
                addr_of_mut!((*trace).high).write(0.0);
                addr_of_mut!((*trace).first).write(None);
            }
            addr_of_mut!((*p).sorted).write_bytes(0, 1);
            addr_of_mut!((*p).complex_roots).write(Text::new());
            addr_of_mut!((*p).line).write(None);
            Steps::init(addr_of_mut!((*p).steps));
            &mut *p
        }
    }

    /// Arrête les prochains calculs dès que `stop` est vraie. Leur résultat ne vaut alors
    /// rien : voir `is_stopped`.
    pub fn stop_when(&mut self, stop: fn() -> bool) -> &mut Self {
        self.exprs.stop_when(stop);
        self
    }

    pub fn is_stopped(&self) -> bool {
        self.exprs.is_stopped()
    }

    pub fn table(&self) -> &Table {
        &self.table
    }

    /// Étudie `expr` sur `interval` ("a,b", ou vide pour tous les réels) et
    /// remplit le tableau. La mémoire doit venir d'être initialisée.
    #[inline(never)]
    pub fn study(&mut self, kind: Kind, expr: &[u8], interval: &[u8]) -> Result<(), Error> {
        let f = self.exprs.parse(expr).map_err(|_| Error::Syntax)?;
        self.study_node(kind, f, interval)
    }

    fn study_node(&mut self, kind: Kind, f: Id, interval: &[u8]) -> Result<(), Error> {
        let (mut lo, mut hi) = self.interval(interval)?;
        self.table.restricted = false;
        if self.exprs.is_periodic(f) && (lo.x.is_infinite() || hi.x.is_infinite()) {
            if !interval.is_empty() {
                return Err(Error::Periodic);
            }
            self.table.restricted = true;
            (lo, hi) = self.interval(b"0,2pi")?;
        }
        self.study_between(kind, f, lo, hi)
    }

    #[inline(never)]
    fn study_between(&mut self, kind: Kind, f: Id, lo: Point, hi: Point) -> Result<(), Error> {
        self.traces.iter_mut().for_each(|t| t.first = None);
        self.table.len = 0;
        self.table.kind = kind;
        self.table.isolated = false;
        self.root = f;
        let simple = self.exprs.simplify(f);
        let target = match kind {
            Kind::Sign => simple,
            Kind::Variation => self.exprs.derive(simple),
        };
        self.check_size()?;

        let mut points = Points::new();
        self.breaks(f, lo, hi, &mut points)?;
        self.breaks(target, lo, hi, &mut points)?;
        self.zeros(target, lo, hi, &mut points)?;
        self.check_size()?;
        self.fill(f, target, lo, hi, &points)
    }

    /// Valeur en `x` de la dernière fonction étudiée, si elle y est définie.
    pub fn value_at(&mut self, x: f64) -> Option<f64> {
        let y = self.exprs.eval(self.root, Num::new(x, 0.0));
        (y.is_defined() && y.value().is_finite()).then(|| y.value())
    }

    fn check_size(&self) -> Result<(), Error> {
        if self.exprs.is_full() || self.exprs.is_stopped() {
            Err(Error::TooLong)
        } else {
            Ok(())
        }
    }

    fn interval(&mut self, text: &[u8]) -> Result<(Point, Point), Error> {
        if text.is_empty() {
            let end = |x| Point { x, err: 0.0 };
            return Ok((end(f64::NEG_INFINITY), end(f64::INFINITY)));
        }
        let comma = text.iter().position(|&c| c == b',').ok_or(Error::Interval)?;
        let lo = self.bound(&text[..comma])?;
        let hi = self.bound(&text[comma + 1..])?;
        if lo.x < hi.x {
            Ok((lo, hi))
        } else {
            Err(Error::Interval)
        }
    }

    fn bound(&mut self, text: &[u8]) -> Result<Point, Error> {
        match text {
            b"oo" | b"+oo" => return Ok(Point { x: f64::INFINITY, err: 0.0 }),
            b"-oo" => return Ok(Point { x: f64::NEG_INFINITY, err: 0.0 }),
            _ => {}
        }
        let id = self.exprs.parse(text).map_err(|_| Error::Interval)?;
        if self.exprs.depends_on_x(id) {
            return Err(Error::Interval);
        }
        let value = self.exprs.eval(id, Num::ZERO);
        let x = value.value();
        if value.is_known() && x.is_finite() {
            Ok(Point { x, err: value.error() })
        } else {
            Err(Error::Interval)
        }
    }

    // --- Points remarquables ---

    /// Ajoute les points où `root` peut cesser d'être définie ou dérivable.
    fn breaks(&mut self, root: Id, lo: Point, hi: Point, out: &mut Points) -> Result<(), Error> {
        let set = self.exprs.reachable(root);
        // Dans cet ordre, les points des sous-expressions sont déjà connus.
        for id in (0..=root).filter(|&id| set.contains(id)) {
            let u = match self.exprs.node(id) {
                Node::Div(_, u) | Node::Ln(u) | Node::Sqrt(u) | Node::Abs(u) | Node::Sign(u) => u,
                Node::Pow(u, n) if !matches!(self.exprs.node(n), Node::Rat(0.., 1)) => u,
                _ => continue,
            };
            let u = self.exprs.simplify(u);
            self.zeros(u, lo, hi, out)?;
        }
        Ok(())
    }

    /// Ajoute les zéros de `root` strictement entre `lo` et `hi`. `points` doit
    /// déjà contenir ses points de rupture.
    fn zeros(&mut self, root: Id, lo: Point, hi: Point, points: &mut Points) -> Result<(), Error> {
        let mut todo = [root; 24];
        let mut len = 1;
        while len > 0 {
            len -= 1;
            let id = todo[len];
            if !self.exprs.depends_on_x(id) {
                continue;
            }
            let next = match self.exprs.node(id) {
                Node::Mul(a, b) => [Some(a), Some(b)],
                Node::Div(a, _) | Node::Sqrt(a) | Node::Abs(a) => [Some(a), None],
                Node::Pow(a, n) if !self.exprs.depends_on_x(n) => [Some(a), None],
                Node::Exp(_) | Node::Pow(..) => [None, None],
                Node::Ln(a) => {
                    let minus = self.exprs.int(-1);
                    [Some(self.exprs.add(a, minus)), None]
                }
                _ => {
                    self.leaf_zeros(id, lo, hi, points)?;
                    [None, None]
                }
            };
            for id in next.into_iter().flatten() {
                *todo.get_mut(len).ok_or(Error::TooLong)? = id;
                len += 1;
            }
        }
        Ok(())
    }

    fn leaf_zeros(&mut self, id: Id, lo: Point, hi: Point, out: &mut Points) -> Result<(), Error> {
        if let Some((poly, degree)) = self.exprs.polynomial(id) {
            let mut roots = [Point { x: 0.0, err: 0.0 }; MAX_DEGREE];
            let n = poly_roots(&poly, degree, &mut roots);
            for p in &roots[..n] {
                add_inside(*p, lo, hi, out)?;
            }
            return Ok(());
        }

        // Balayage de chaque segment sans rupture.
        let derivative = self.exprs.derive(id);
        self.check_size()?;
        let periodic = self.exprs.is_periodic(id);
        let mut bounds = Points::new();
        for &p in out.as_slice().iter().chain([&lo, &hi]) {
            bounds.insert(p)?;
        }
        for pair in bounds.as_slice().windows(2) {
            let scan = Scan::new(pair[0].x, pair[1].x, periodic);
            self.scan(id, derivative, scan, lo, hi, out)?;
        }
        Ok(())
    }

    fn scan(
        &mut self,
        id: Id,
        derivative: Id,
        scan: Scan,
        lo: Point,
        hi: Point,
        out: &mut Points,
    ) -> Result<(), Error> {
        // Les deux derniers points de signe certain.
        let mut before: Option<(f64, Num)> = None;
        let mut last: Option<(f64, Num)> = None;
        let mut doubtful = false;
        for x in scan {
            let y = self.exprs.eval(id, Num::new(x, 0.0));
            if y.sign() == 0 {
                doubtful = y.is_known();
                continue;
            }
            if let Some((x1, y1)) = last {
                let mut from = None;
                if y1.sign() != y.sign() {
                    if let Some(p) = self.bisect(id, x1, y1.sign(), x) {
                        add_inside(p, lo, hi, out)?;
                    }
                } else if doubtful {
                    from = Some(x1);
                } else if let Some((x0, y0)) = before {
                    // La courbe s'est approchée de l'axe puis éloignée.
                    let low = y1.magnitude();
                    if y0.sign() == y1.sign() && low <= y0.magnitude() && low <= y.magnitude() {
                        from = Some(x0);
                    }
                }
                if let Some(from) = from {
                    self.touch(id, derivative, from, x, y.sign(), lo, hi, out)?;
                }
            }
            before = last;
            last = Some((x, y));
            doubtful = false;
        }
        Ok(())
    }

    /// Cherche une racine double, ou deux racines proches, près de l'extremum
    /// situé entre `a` et `b`, où la fonction a le signe `sign`.
    #[allow(clippy::too_many_arguments)]
    fn touch(
        &mut self,
        id: Id,
        derivative: Id,
        a: f64,
        b: f64,
        sign: i8,
        lo: Point,
        hi: Point,
        out: &mut Points,
    ) -> Result<(), Error> {
        let slope = self.exprs.eval(derivative, Num::new(a, 0.0)).sign();
        let other = self.exprs.eval(derivative, Num::new(b, 0.0)).sign();
        if slope != -sign || other != sign {
            return Ok(());
        }
        let Some(p) = self.bisect(derivative, a, slope, b) else { return Ok(()) };
        let y = self.exprs.eval(id, p.num());
        if y.maybe_zero() {
            return add_inside(p, lo, hi, out);
        }
        if y.sign() == -sign {
            let pair = [self.bisect(id, a, sign, p.x), self.bisect(id, p.x, -sign, b)];
            for p in pair.into_iter().flatten() {
                add_inside(p, lo, hi, out)?;
            }
        }
        Ok(())
    }

    /// Changement de signe entre `a`, où le signe est `sign`, et `b`.
    fn bisect(&mut self, id: Id, a: f64, sign: i8, b: f64) -> Option<Point> {
        // [a, left] : signe de a ; [right, b] : signe de b ; doute entre les deux.
        let (mut a, mut b, mut unsure) = (a, b, None);
        while let Some(x) = between(a, b) {
            let y = self.exprs.eval(id, Num::new(x, 0.0));
            if !y.is_defined() {
                return None;
            }
            match y.sign() {
                0 => {
                    unsure = Some(x);
                    break;
                }
                s if s == sign => a = x,
                _ => b = x,
            }
        }
        if let Some(x) = unsure {
            let (mut left, mut right) = (x, x);
            for _ in 0..60 {
                if let Some(x) = between(a, left) {
                    match self.exprs.eval(id, Num::new(x, 0.0)).sign() {
                        0 => left = x,
                        _ => a = x,
                    }
                }
                if let Some(x) = between(right, b) {
                    match self.exprs.eval(id, Num::new(x, 0.0)).sign() {
                        0 => right = x,
                        _ => b = x,
                    }
                }
            }
        }
        let p = Point { x: a + (b - a) / 2.0, err: (b - a) / 2.0 + 2e-16 * abs(a) };
        // Une fraction simple dans l'intervalle est sûrement la vraie racine.
        if let Some(x) = snap(p.x, p.err) {
            if self.exprs.eval(id, x).maybe_zero() {
                return Some(Point { x: x.value(), err: x.error() });
            }
        }
        Some(p)
    }

    // --- Tableau ---

    fn fill(
        &mut self,
        f: Id,
        target: Id,
        lo: Point,
        hi: Point,
        points: &Points,
    ) -> Result<(), Error> {
        let mut len = 0;
        let mut last = Zone::Undefined;
        let inner = points.as_slice().iter().copied();
        let mut start = lo;
        // Valeur ou limite à droite de la dernière colonne écrite.
        let mut from = Limit::Unknown;
        for (i, end) in inner.chain([hi]).enumerate() {
            let zone = self.zone(f, target, start, end)?;
            let first = i == 0;
            // Un point sans événement ne mérite pas de colonne, et le tableau
            // commence et finit là où la fonction est définie.
            let mark = self.mark(f, target, start, last, zone);
            let keep = match (last, zone) {
                (Zone::Undefined, Zone::Undefined) => {
                    let alone = !first && self.exprs.eval(f, start.num()).is_known();
                    self.table.isolated |= alone;
                    false
                }
                (a, b) => first || a != b || mark != Mark::Plain,
            };
            if keep {
                let [left, right] = self.push(&mut len, f, start, mark, last, zone)?;
                self.check_arrow(last, from, left)?;
                from = right;
            }
            // Reste valable si le point suivant est sauté : la zone est la même.
            if len > 0 {
                self.table.zones[len - 1] = zone;
            }
            (last, start) = (zone, end);
        }
        if len == 0 {
            return Err(Error::Undefined);
        }
        if last != Zone::Undefined {
            let mark = self.mark(f, target, hi, last, Zone::Undefined);
            let [left, _] = self.push(&mut len, f, hi, mark, last, Zone::Undefined)?;
            self.check_arrow(last, from, left)?;
        }
        self.table.len = len;
        Ok(())
    }

    fn zone(&mut self, f: Id, target: Id, a: Point, b: Point) -> Result<Zone, Error> {
        let (mut defined, mut undefined, mut known, mut sign) = (false, false, false, 0);
        for i in 0..9 {
            let x = inside(a.x, b.x, i);
            let x = Num::new(x, 0.0);
            let y = self.exprs.eval(f, x);
            if !y.is_defined() {
                undefined = true;
                continue;
            }
            defined = true;
            let y = self.exprs.eval(target, x);
            if !y.is_defined() || y.sign() * sign < 0 {
                return Err(Error::Unsure);
            }
            known |= y.is_known();
            sign += y.sign();
        }
        match (defined, undefined) {
            (true, true) => Err(Error::Unsure),
            (true, false) if !known => Err(Error::Unsure),
            (true, false) => Ok(Zone::Sign(sign.signum())),
            _ => Ok(Zone::Undefined),
        }
    }

    fn mark(&mut self, f: Id, target: Id, p: Point, left: Zone, right: Zone) -> Mark {
        let constant = |zone| matches!(zone, Zone::Undefined | Zone::Sign(0));
        if p.x.is_infinite() {
            return Mark::Plain;
        }
        let value = self.exprs.eval(f, p.num());
        if !value.is_defined() {
            return Mark::Undefined;
        }
        if constant(left) && constant(right) {
            return Mark::Plain;
        }
        if self.table.kind == Kind::Sign {
            return if value.maybe_zero() { Mark::Zero } else { Mark::Plain };
        }
        let slope = self.exprs.eval(target, p.num());
        if slope.maybe_zero() {
            return Mark::Zero;
        }
        if slope.is_defined() {
            return Mark::Plain;
        }
        // La formule de f' n'a pas de sens ici, mais f est dérivable si f' a la
        // même limite finie des deux côtés.
        let mut limits = [None; 2];
        for (limit, (zone, side)) in limits.iter_mut().zip([(left, -1), (right, 1)]) {
            if zone != Zone::Undefined {
                let Limit::Number(y) = self.limit(target, p, side) else {
                    return Mark::Undefined;
                };
                *limit = Some(y);
            }
        }
        let slope = match limits {
            [Some(a), Some(b)] if a.add(b.neg()).maybe_zero() => a,
            [Some(a), None] | [None, Some(a)] => a,
            _ => return Mark::Undefined,
        };
        if slope.maybe_zero() {
            Mark::Zero
        } else {
            Mark::Plain
        }
    }

    /// Refuse un tableau dont une flèche contredit les valeurs à ses bouts.
    fn check_arrow(&self, zone: Zone, from: Limit, to: Limit) -> Result<(), Error> {
        let Zone::Sign(sign @ (1 | -1)) = zone else { return Ok(()) };
        let coherent = match (from, to) {
            _ if self.table.kind == Kind::Sign => true,
            (Limit::Unknown, _) | (_, Limit::Unknown) => true,
            (Limit::Infinite(a), Limit::Infinite(b)) => (b - a).signum() == sign,
            (Limit::Infinite(a), _) => -a == sign,
            (_, Limit::Infinite(b)) => b == sign,
            (Limit::Number(a), Limit::Number(b)) => b.add(a.neg()).sign() != -sign,
        };
        if coherent {
            Ok(())
        } else {
            Err(Error::Unsure)
        }
    }

    /// Ajoute une colonne ; renvoie la valeur ou la limite de chaque côté.
    fn push(
        &mut self,
        len: &mut usize,
        f: Id,
        p: Point,
        mark: Mark,
        left: Zone,
        right: Zone,
    ) -> Result<[Limit; 2], Error> {
        let infinite = p.x.is_infinite();
        let value = if infinite { Num::UNDEFINED } else { self.exprs.eval(f, p.num()) };
        let mut sides = [Value::None; 2];
        let mut limits = [if value.is_known() { Limit::Number(value) } else { Limit::Unknown }; 2];
        if self.table.kind == Kind::Variation && !value.is_defined() {
            for (i, (zone, side)) in [(left, -1), (right, 1)].into_iter().enumerate() {
                if zone != Zone::Undefined {
                    limits[i] = self.limit(f, p, side);
                    sides[i] = match limits[i] {
                        Limit::Number(y) => Value::Number(Label::new(y)),
                        Limit::Infinite(1) => Value::PlusInfinity,
                        Limit::Infinite(_) => Value::MinusInfinity,
                        Limit::Unknown => Value::Unknown,
                    };
                }
            }
        }
        let column = self.table.columns.get_mut(*len).ok_or(Error::TooMany)?;
        *column = Column {
            x: match p.x {
                f64::INFINITY => Value::PlusInfinity,
                f64::NEG_INFINITY => Value::MinusInfinity,
                _ => Value::Number(Label::new(p.num())),
            },
            at: p.x,
            mark,
            value: match value.is_known() {
                true => Value::Number(Label::new(value)),
                false if value.is_defined() => Value::Unknown,
                false => Value::None,
            },
            left: sides[0],
            right: sides[1],
        };
        *len += 1;
        Ok(limits)
    }

    // --- Limites ---

    /// Limite de `root` en `p` par le côté `side` (sans effet à l'infini).
    fn limit(&mut self, root: Id, p: Point, side: Side) -> Limit {
        let set = self.exprs.reachable(root);
        for id in (0..=root).filter(|&id| set.contains(id)) {
            self.limits[id as usize] = self.node_limit(id, p, side);
        }
        self.limits[root as usize]
    }

    fn node_limit(&mut self, id: Id, p: Point, side: Side) -> Limit {
        match self.known_limit(id, p) {
            Some(Limit::Number(y)) if !y.is_known() => Limit::Unknown,
            Some(limit) => limit,
            // Forme indéterminée, ou division par zéro.
            None => self.numeric_limit(id, p, side),
        }
    }

    /// Limite d'après celles des enfants, déjà calculées ; `None` si elles ne
    /// suffisent pas.
    fn known_limit(&mut self, id: Id, p: Point) -> Option<Limit> {
        use Limit::{Infinite, Number, Unknown};
        let l = |id: Id| self.limits[id as usize];
        let node = self.exprs.node(id);
        if node.children().into_iter().flatten().any(|c| matches!(l(c), Unknown)) {
            return Some(Unknown);
        }
        match node {
            Node::Rat(p, q) => Some(Number(Num::ratio(p, q))),
            Node::Pi => Some(Number(Num::new(core::f64::consts::PI, 1.3e-16))),
            Node::Constant => Some(Unknown),
            Node::X if p.x.is_infinite() => Some(Infinite(if p.x > 0.0 { 1 } else { -1 })),
            Node::X => Some(Number(p.num())),
            Node::Add(a, b) => match (l(a), l(b)) {
                (Number(a), Number(b)) => Some(Number(a.add(b))),
                (Infinite(a), Infinite(b)) if a != b => None,
                (Infinite(a), _) | (_, Infinite(a)) => Some(Infinite(a)),
                _ => None,
            },
            Node::Mul(a, b) => match (l(a), l(b)) {
                (Number(a), Number(b)) => Some(Number(a.mul(b))),
                (Infinite(a), Infinite(b)) => Some(Infinite(a * b)),
                (Infinite(a), Number(b)) | (Number(b), Infinite(a)) if b.sign() != 0 => {
                    Some(Infinite(a * b.sign()))
                }
                _ => None,
            },
            Node::Div(a, b) => match (l(a), l(b)) {
                (Number(a), Number(b)) if b.sign() != 0 => Some(Number(a.div(b))),
                (Number(_), Infinite(_)) => Some(Number(Num::ZERO)),
                (Infinite(a), Number(b)) if b.sign() != 0 => Some(Infinite(a * b.sign())),
                _ => None,
            },
            Node::Pow(a, n) => match (l(a), self.exprs.node(n)) {
                (Number(a), Node::Rat(n, 1)) if n >= 0 || a.sign() != 0 => Some(Number(a.powi(n))),
                (Infinite(a), Node::Rat(n, 1)) if n > 0 => {
                    Some(Infinite(if n % 2 == 0 { 1 } else { a }))
                }
                (Infinite(_), Node::Rat(..=-1, _)) => Some(Number(Num::ZERO)),
                (Infinite(1), Node::Rat(..)) => Some(Infinite(1)),
                (Number(a), _) if a.sign() > 0 => match l(n) {
                    Number(n) => Some(Number(a.pow(n))),
                    _ => None,
                },
                (Number(a), Node::Rat(1.., _)) => Some(Number(a.pow(match l(n) {
                    Number(n) => n,
                    _ => Num::UNKNOWN,
                }))),
                _ => None,
            },
            Node::Exp(a) => Some(match l(a) {
                Infinite(1) => Infinite(1),
                Infinite(_) => Number(Num::ZERO),
                Number(a) => Number(a.exp()),
                Unknown => Unknown,
            }),
            Node::Ln(a) => match l(a) {
                Infinite(1) => Some(Infinite(1)),
                Number(a) if a.maybe_zero() => Some(Infinite(-1)),
                Number(a) => Some(Number(a.ln())),
                _ => Some(Unknown),
            },
            Node::Sqrt(a) => match l(a) {
                Infinite(1) => Some(Infinite(1)),
                Number(a) => Some(Number(a.sqrt())),
                _ => Some(Unknown),
            },
            Node::Sin(a) | Node::Cos(a) => Some(match (l(a), node) {
                (Number(a), Node::Sin(_)) => Number(a.sin()),
                (Number(a), _) => Number(a.cos()),
                _ => Unknown,
            }),
            Node::Atan(a) => Some(match l(a) {
                Number(a) => Number(a.atan()),
                Infinite(s) => Number(Num::new(s as f64 * core::f64::consts::FRAC_PI_2, 1e-16)),
                Unknown => Unknown,
            }),
            Node::Asin(a) => match l(a) {
                Number(a) => Some(Number(a.asin())),
                _ => Some(Unknown),
            },
            Node::Abs(a) => match l(a) {
                Number(a) => Some(Number(a.abs())),
                _ => Some(Infinite(1)),
            },
            Node::Sign(a) => match l(a) {
                Number(a) if a.sign() != 0 => Some(Number(Num::new(a.sign() as f64, 0.0))),
                Infinite(a) => Some(Number(Num::new(a as f64, 0.0))),
                _ => None,
            },
        }
    }

    /// Limite d'après les valeurs prises de plus en plus près du point.
    fn numeric_limit(&mut self, id: Id, p: Point, side: Side) -> Limit {
        let at = |t: Num| {
            // t tend vers l'infini.
            if p.x.is_infinite() {
                return if p.x > 0.0 { t } else { t.neg() };
            }
            let h = Num::ONE.div(t);
            let h = if side > 0 { h } else { h.neg() };
            if p.x == 0.0 {
                h
            } else if abs(h.value()) < 1e-10 * abs(p.x) {
                // p n'est pas connu assez précisément pour s'en approcher plus.
                Num::UNKNOWN
            } else {
                Num::new(p.x + h.value(), 0.0)
            }
        };

        // 10, 100, 10^4, 10^8... : le carré à chaque pas. Une puissance de t ou
        // de ln(t) se voit alors au rapport de deux valeurs successives.
        let mut t = Num::new(10.0, 0.0);
        let mut previous: Option<Num> = None;
        let mut trend = None;
        for _ in 0..13 {
            let y = self.exprs.eval(id, at(t));
            t = t.mul(t);
            if y.is_precise() {
                trend = previous.map(|x| (y.log2() - x.log2(), y));
                previous = Some(y);
            }
        }
        match trend {
            Some((slope, y)) if slope >= 0.6 && y.log2() > 5.0 => {
                return Limit::Infinite(y.sign());
            }
            Some((slope, y)) if slope <= -0.6 && y.log2() < -5.0 => {
                return Limit::Number(Num::ZERO);
            }
            _ => {}
        }

        // Limite finie : les valeurs doivent se stabiliser.
        let mut t = Num::new(10.0, 0.0);
        let mut previous: Option<f64> = None;
        let mut best = (f64::INFINITY, 0.0);
        for _ in 0..12 {
            let y = self.exprs.eval(id, at(t));
            t = t.mul(Num::new(10.0, 0.0));
            if y.is_known() {
                let (value, error) = (y.value(), y.error());
                if let Some(previous) = previous {
                    let gap = abs(value - previous) + error;
                    if gap < best.0 {
                        best = (gap, value);
                    }
                }
                previous = Some(value);
            }
        }
        let (gap, value) = best;
        if gap <= 1e-5 * abs(value).max(1.0) {
            Limit::Number(Num::new(value, gap))
        } else {
            Limit::Unknown
        }
    }
}

fn add_inside(p: Point, lo: Point, hi: Point, out: &mut Points) -> Result<(), Error> {
    let close = |a: Point| abs(p.x - a.x) <= 2.0 * (p.err + a.err);
    if p.x <= lo.x || p.x >= hi.x || close(lo) || close(hi) {
        return Ok(());
    }
    out.insert(p)
}

/// Milieu de `a` et `b`, tant qu'il existe un flottant entre les deux.
fn between(a: f64, b: f64) -> Option<f64> {
    let x = a + (b - a) / 2.0;
    (a < x && x < b).then_some(x)
}

/// Un des 9 points témoins de `]a, b[`.
fn inside(a: f64, b: f64, i: usize) -> f64 {
    const PARTS: [f64; 9] = [0.001, 0.07, 0.21, 0.37, 0.5, 0.66, 0.81, 0.94, 0.999];
    const STEPS: [f64; 9] = [0.001, 0.1, 0.7, 1.9, 4.3, 11.0, 47.0, 310.0, 5300.0];
    match (a.is_infinite(), b.is_infinite()) {
        (false, false) => a + (b - a) * PARTS[i],
        (false, true) => a + STEPS[i] * abs(a).max(1.0),
        (true, false) => b - STEPS[i] * abs(b).max(1.0),
        (true, true) => (i as f64 - 3.9) * STEPS[i],
    }
}

/// Suite croissante de points pour balayer un segment ouvert.
struct Scan {
    /// Origine des distances : `a` puis `b` si les deux sont finis.
    origins: [f64; 2],
    /// Distances maximales parcourues depuis chaque origine.
    spans: [f64; 2],
    step: f64,
    /// Moitié en cours ; la première s'éloigne de `a`, la seconde rejoint `b`.
    half: usize,
    index: i32,
}

/// Distances : d'abord minuscules (les zéros de `ln(x)+50`), puis à pas
/// constant, puis de plus en plus grandes (ceux de `ln(x)-50`).
const FINE: i32 = 36;
const LINEAR: i32 = 290;
const FAR: f64 = 1e280;

impl Scan {
    fn new(a: f64, b: f64, periodic: bool) -> Self {
        let (origins, spans) = match (a.is_infinite(), b.is_infinite()) {
            (false, false) => ([a, b], [(b - a) / 2.0; 2]),
            (false, true) => ([a, 0.0], [FAR, -1.0]),
            (true, false) => ([0.0, b], [-1.0, FAR]),
            // Deux demi-droites depuis 0, la négative d'abord.
            (true, true) => ([0.0, 0.0], [FAR, FAR]),
        };
        let widest = spans[0].max(spans[1]);
        let step = if periodic { widest / 1000.0 } else { (widest / LINEAR as f64).min(0.07) };
        let half = if spans[0] < 0.0 { 1 } else { 0 };
        let mut scan = Self { origins, spans, step, half, index: 0 };
        if a.is_infinite() && b.is_infinite() {
            // Comme ]-oo, 0] puis [0, +oo[ : l'ordre des moitiés est inversé.
            scan.half = 2;
        }
        scan.index = if scan.outward() { 0 } else { scan.last_index(scan.half % 2) };
        scan
    }

    /// Les moitiés 0 et 3 s'éloignent de leur origine, 1 et 2 s'en rapprochent.
    fn outward(&self) -> bool {
        matches!(self.half, 0 | 3)
    }

    fn distance(&self, i: i32) -> f64 {
        if i < FINE {
            let k = FINE - i;
            return self.step * libm::scalbn(1.0, -k - k * k / 2);
        }
        let i = i - FINE + 1;
        // Linéaire sur 290 pas (1000 pour les fonctions périodiques).
        let linear =
            if self.spans[0].max(self.spans[1]) <= 1001.0 * self.step { 1000 } else { LINEAR };
        if i <= linear {
            return self.step * i as f64;
        }
        let k = (i - linear) as f64;
        self.step * linear as f64 * libm::pow(1.1, k + k * k * k / 1e4)
    }

    fn last_index(&self, side: usize) -> i32 {
        let mut i = 0;
        while self.distance(i + 1) <= self.spans[side] {
            i += 1;
        }
        i
    }
}

impl Iterator for Scan {
    type Item = f64;

    fn next(&mut self) -> Option<f64> {
        loop {
            let side = self.half % 2;
            let outward = self.outward();
            if self.half > 3 || self.spans[side] < 0.0 {
                return None;
            }
            let d = if self.index >= 0 { self.distance(self.index) } else { f64::INFINITY };
            if d <= self.spans[side] {
                self.index += if outward { 1 } else { -1 };
                let origin = self.origins[side];
                if d + abs(origin) == abs(origin) {
                    continue;
                }
                // Vers la droite de l'origine pour 0 et 3, vers sa gauche sinon.
                return Some(if outward { origin + d } else { origin - d });
            }
            // Moitié suivante : 0 -> 1 et 2 -> 3, puis fin.
            if self.half == 1 || self.half == 3 {
                return None;
            }
            self.half += 1;
            self.index = if self.outward() { 0 } else { self.last_index(self.half % 2) };
        }
    }
}

/// Valeur du polynôme et borne de son erreur.
fn horner(poly: &[f64], x: f64) -> (f64, f64) {
    let (mut y, mut size) = (0.0, 0.0);
    for &c in poly.iter().rev() {
        y = y * x + c;
        size = size * abs(x) + abs(c) + abs(y);
    }
    (y, 4e-16 * size)
}

/// Toutes les racines réelles, triées et sans multiplicité. Renvoie leur nombre.
///
/// Entre deux racines de la dérivée, un polynôme est monotone : on remonte donc
/// les dérivées une par une, de la plus simple jusqu'au polynôme lui-même.
fn poly_roots(poly: &Poly, degree: usize, roots: &mut [Point; MAX_DEGREE]) -> usize {
    let mut n = 0;
    for k in 1..=degree {
        // Dérivée d'ordre degree - k, de degré k.
        let mut p = *poly;
        for order in 0..degree - k {
            for i in 1..=degree - order {
                p[i - 1] = p[i] * i as f64;
            }
            p[degree - order] = 0.0;
        }
        let p = &p[..=k];
        let lead = p[k];
        let bound = 1.0 + p[..k].iter().fold(0.0f64, |m, &c| m.max(abs(c / lead)));

        let critical = *roots;
        let stops = critical[..n].iter().map(|r| r.x).chain([bound]);
        let mut found = 0;
        let mut add = |x: f64, err: f64| {
            // La dichotomie autour de 0 s'arrête au plus petit des f64.
            let x = if abs(x) < 1e-200 { 0.0 } else { x };
            if found == 0 || x > roots[found - 1].x + roots[found - 1].err + err {
                let exact = snap(x, err.max(4e-16 * abs(x))).filter(|x| {
                    let (y, bound) = horner(p, x.value());
                    abs(y) <= bound
                });
                roots[found] = match exact {
                    Some(x) => Point { x: x.value(), err: x.error() },
                    None => Point { x, err },
                };
                found += 1;
            }
        };
        let sign = |x: f64| {
            let (y, err) = horner(p, x);
            if abs(y) <= err {
                0.0
            } else {
                y.signum()
            }
        };
        let mut a = -bound;
        let mut sign_a = sign(a);
        for (i, b) in stops.enumerate() {
            let sign_b = sign(b);
            if sign_b == 0.0 {
                add(b, critical.get(i).map_or(0.0, |r| r.err).max(2e-16 * abs(b)));
            } else if sign_a * sign_b < 0.0 {
                let (mut left, mut right) = (a, b);
                while let Some(x) = between(left, right) {
                    if horner(p, x).0 * sign_a > 0.0 {
                        left = x;
                    } else {
                        right = x;
                    }
                }
                let x = right;
                let slope = p.iter().enumerate().skip(1).rev();
                let slope = abs(slope.fold(0.0, |s, (i, &c)| s * x + c * i as f64));
                let err = if slope > 0.0 { horner(p, x).1 / slope } else { 0.0 };
                add(x, err.min(1e-6 * abs(x).max(1.0)).max(2e-16 * abs(x)));
            }
            (a, sign_a) = (b, sign_b);
        }
        n = found;
    }
    n
}
