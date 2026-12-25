//! Suites : premiers termes, variation, limite et seuil.
//!
//! Un sens de variation ou une limite n'est affirmé que s'il est établi : par l'étude d'une
//! fonction, par la forme de la suite, ou par le théorème de la limite monotone. Sinon, les
//! premiers termes ne donnent qu'une conjecture, présentée comme telle.
use super::inequality::push_bound;
use super::limit::{equal, target};
use super::{fill, number, write_rational, Math, Number, Workspace};
use crate::expr::{Id, Node, MAX_DEGREE};
use crate::label::Label;
use crate::num::Num;
use crate::study::{abs, Error, Kind, Limit, Point, Points, Value, Zone};
use crate::text::Text;

/// Termes affichés.
const SHOWN: i64 = 6;
/// Termes examinés pour une conjecture.
const SAMPLE: i64 = 200;
/// Derniers rangs vérifiés un par un avant celui où une étude commence à valoir.
const MAX_START: i64 = 2000;
/// Termes calculés un par un pour chercher un seuil.
const MAX_WALK: i64 = 20_000;
/// Au-delà, un rang n'est plus un entier exact dans les calculs.
const MAX_RANK: i64 = 1 << 52;

const INFINITY: Point = Point { x: f64::INFINITY, err: 0.0 };

/// Ce qui définit la suite.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sequence {
    /// `u(n) = f(n)`
    Explicit,
    /// `u(n+1) = f(u(n))`
    Recurrence,
}

/// La suite étudiée.
#[derive(Clone, Copy)]
struct Terms {
    kind: Sequence,
    f: Id,
    /// Premier rang, et premier terme.
    start: i64,
    first: Num,
}

/// Monotone à partir du rang `from` : croissante (1), décroissante (-1) ou constante (0).
#[derive(Clone, Copy)]
struct Trend {
    sign: i8,
    from: i64,
}

/// Ce que l'étude a établi.
#[derive(Clone, Copy, Default)]
struct Known {
    trend: Option<Trend>,
    /// `Some(None)` : il est établi qu'il n'y a pas de limite.
    limit: Option<Option<Limit>>,
}

/// Quand une suite franchit un seuil.
#[derive(Clone, Copy)]
enum Crossing {
    /// Pour tous les rangs à partir de celui-ci.
    From(i64),
    /// Pour la première fois à ce rang ; vrai s'il est établi que ça ne dure pas.
    First(i64, bool),
    Never,
    /// Pas jusqu'à ce rang.
    Unknown(i64),
}

impl Workspace {
    /// Étudie la suite définie par `expr`. `first` est le premier terme d'une récurrence, et
    /// `threshold` un seuil à franchir, ou rien. Tout est dans `steps`. La mémoire doit venir
    /// d'être initialisée.
    #[inline(never)]
    pub fn sequence(
        &mut self,
        kind: Sequence,
        expr: &[u8],
        first: &[u8],
        threshold: &[u8],
    ) -> Result<(), Error> {
        let recurrence = kind == Sequence::Recurrence;
        let f = self.exprs.parse_sequence(expr, recurrence).map_err(|_| Error::Syntax)?;
        let terms = match kind {
            Sequence::Explicit => self.first_rank(f)?,
            Sequence::Recurrence => {
                let first = self.finite(first)?;
                Terms { kind, f, start: 0, first }
            }
        };
        let threshold = match threshold {
            b"" => None,
            text => Some((text, self.finite(text)?)),
        };
        self.steps.clear();
        self.push_definition(&terms, expr)?;
        if self.push_terms(&terms)? {
            let known = match kind {
                Sequence::Explicit => self.study_explicit(&terms)?,
                Sequence::Recurrence => self.study_recurrence(&terms)?,
            };
            self.push_trend(&terms, known.trend)?;
            self.push_limit(&terms, known.limit)?;
            if let Some((text, level)) = threshold {
                self.push_threshold(&terms, &known, text, level)?;
            }
        }
        if self.exprs.is_stopped() || self.steps.full {
            return Err(Error::TooLong);
        }
        Ok(())
    }

    fn finite(&mut self, text: &[u8]) -> Result<Num, Error> {
        match self.bound(text)? {
            p if p.x.is_infinite() => Err(Error::Interval),
            p => Ok(p.num()),
        }
    }

    /// Le rang à partir duquel tous les termes existent, d'après les premiers.
    #[inline(never)]
    fn first_rank(&mut self, f: Id) -> Result<Terms, Error> {
        let missing = |w: &mut Self, n: i64| !w.exprs.eval_whole(f, n).is_defined();
        let last = (0..=SAMPLE).rev().find(|&n| missing(self, n));
        let start = last.map_or(0, |n| n + 1);
        if start > SAMPLE / 2 {
            return Err(Error::Broken);
        }
        let first = self.exprs.eval_whole(f, start);
        Ok(Terms { kind: Sequence::Explicit, f, start, first })
    }

    /// Terme de rang `n`, d'après celui qui le précède.
    fn term(&mut self, terms: &Terms, n: i64, previous: Num) -> Num {
        match terms.kind {
            _ if n == terms.start => terms.first,
            Sequence::Explicit => self.exprs.eval_whole(terms.f, n),
            Sequence::Recurrence => self.exprs.eval(terms.f, previous),
        }
    }

    // --- Présentation ---

    #[inline(never)]
    fn push_definition(&mut self, terms: &Terms, expr: &[u8]) -> Result<(), Error> {
        match terms.kind {
            Sequence::Explicit => {
                self.steps.title("Suite", &[b"u(n)=", expr]);
                if terms.start > 0 {
                    let start = rank(terms.start);
                    self.steps.plain("Définie à partir du rang", &[start.as_bytes()]);
                }
            }
            Sequence::Recurrence => {
                self.steps.title("Suite", &[b"u(n+1)=", expr]);
            }
        }
        Ok(())
    }

    /// Les premiers termes ; faux si l'un d'eux n'existe pas.
    #[inline(never)]
    fn push_terms(&mut self, terms: &Terms) -> Result<bool, Error> {
        self.steps.plain("Premiers termes :", &[]);
        let mut u = terms.first;
        for n in terms.start..terms.start + SHOWN {
            u = self.term(terms, n, u);
            let n = rank(n);
            if !u.is_defined() {
                self.steps.result(
                    "La suite s'interrompt : ce terme n'existe pas,",
                    &[b"u(", n.as_bytes(), b")"],
                );
                return Ok(false);
            }
            if !u.is_known() {
                self.steps.plain("Les suivants sont trop grands pour être calculés.", &[]);
                break;
            }
            let value = number(u).ok_or(Error::TooLong)?;
            let long = Label::new(u).long;
            // Une forme exacte compliquée est suivie de sa valeur.
            let decimal: [&[u8]; 2] = match value.as_bytes() {
                [b'~', ..] => [b"", b""],
                text if text.len() > 5 && text != long.as_bytes() => [b"~", long.as_bytes()],
                _ => [b"", b""],
            };
            let (n, equal, value) = (n.as_bytes(), equal(&value), value.as_bytes());
            self.steps.plain("", &[b"u(", n, b")", equal, value, decimal[0], decimal[1]]);
        }
        Ok(true)
    }

    // --- Suite explicite ---

    #[inline(never)]
    fn study_explicit(&mut self, terms: &Terms) -> Result<Known, Error> {
        let mut known = Known::default();
        self.steps.title("Variation", &[]);
        let mark = self.exprs.mark();
        if let Some(q) = self.common_ratio(terms) {
            let text = number(q).ok_or(Error::TooLong)?;
            self.steps.plain("Suite géométrique de raison", &[text.as_bytes()]);
            known.limit = geometric_limit(q, terms.first);
        }
        if !self.exprs.is_periodic(terms.f) {
            let lo = Point { x: terms.start as f64, err: 0.0 };
            if self.study_between(Kind::Variation, terms.f, lo, INFINITY).is_ok() {
                known.trend = self.last_run(terms)?;
            }
        }
        self.exprs.rollback(mark);
        if known.limit.is_none() {
            known.limit = match self.signed_powers(terms.f) {
                0 => self.proven_limit(terms.f).map(Some),
                _ => self.alternating_limit(terms.f),
            };
        }
        self.exprs.rollback(mark);
        Ok(known)
    }

    /// Le sens de variation de f jusqu'à l'infini donne celui de la suite.
    #[inline(never)]
    fn last_run(&mut self, terms: &Terms) -> Result<Option<Trend>, Error> {
        let (columns, zones) = (self.table.columns(), self.table.zones());
        let Some(&Zone::Sign(sign)) = zones.last() else { return Ok(None) };
        let mut i = zones.len() - 1;
        while i > 0 && zones[i - 1] == zones[i] && !matches!(columns[i].value, Value::None) {
            i -= 1;
        }
        let column = columns[i];
        let outside = matches!(column.value, Value::None);
        // Une abscisse entière peut être connue à un arrondi près.
        let near = libm::round(column.at);
        let whole = abs(column.at - near) < 1e-9;
        let from = if whole { near } else { libm::ceil(column.at) };
        if from >= MAX_RANK as f64 {
            return Ok(None);
        }
        let from = (from as i64 + (whole && outside) as i64).max(terms.start);
        let mut formula: Math = Text::new();
        self.exprs.write(terms.f, &mut formula, 0).ok_or(Error::TooLong)?;
        let mut left = Number::new();
        push_bound(&column.x, &mut left);
        let open: &[u8] = if outside { b"]" } else { b"[" };
        self.steps.plain("On étudie la fonction", &[b"f(x)=", formula.as_bytes()]);
        let label = match sign {
            1 => "Sa dérivée est positive : f est croissante sur",
            -1 => "Sa dérivée est négative : f est décroissante sur",
            _ => "Elle est constante sur",
        };
        self.steps.plain(label, &[open, left.as_bytes(), b",+oo["]);
        let from = self.earliest(terms, sign, from);
        Ok(Some(Trend { sign, from }))
    }

    /// Le plus petit rang d'où la suite varie dans le sens `sign`, sachant que c'est vrai à
    /// partir du rang `from`.
    #[inline(never)]
    fn earliest(&mut self, terms: &Terms, sign: i8, from: i64) -> i64 {
        if from - terms.start > MAX_START {
            return from;
        }
        let (mut u, mut start) = (terms.first, terms.start);
        for n in terms.start..from {
            let next = self.term(terms, n + 1, u);
            let gap = next.add(u.neg());
            let same = is_zero(gap) || gap.sign() == sign;
            if !same {
                start = n + 1;
            }
            u = next;
        }
        start
    }

    /// La raison, si la suite est un produit de constantes et d'exponentielles de `n`.
    #[inline(never)]
    fn common_ratio(&mut self, terms: &Terms) -> Option<Num> {
        let product = self.exprs.product(terms.f)?;
        let mut count = 0;
        for &(base, half) in &product.factors[..product.len] {
            if !self.exprs.depends_on_x(base) {
                continue;
            }
            let u = match self.exprs.node(base) {
                Node::Exp(u) => u,
                Node::Pow(q, u) if !self.exprs.depends_on_x(q) => u,
                _ => return None,
            };
            if half % 2 != 0 || !self.is_affine(u) {
                return None;
            }
            count += 1;
        }
        let next = self.exprs.eval_whole(terms.f, terms.start + 1);
        let ratio = next.div(terms.first);
        (count > 0 && ratio.is_known()).then_some(ratio)
    }

    /// La limite en +∞ d'une fonction, si une méthode du cours y mène.
    #[inline(never)]
    fn proven_limit(&mut self, f: Id) -> Option<Limit> {
        let f = self.exprs.powers_as_exp(f);
        let limit = self.find_limit(f, b"oo").ok()??;
        let text = target(limit, 0)?;
        // Seule la preuve compte : ses lignes parlent d'une fonction.
        let (len, used, full) = (self.steps.len, self.steps.used, self.steps.full);
        let proven = self.explain_limit(f, b"oo", text.as_bytes()).is_some();
        (self.steps.len, self.steps.used, self.steps.full) = (len, used, full);
        (proven && !self.exprs.is_full()).then_some(limit)
    }

    /// Une somme où des termes comme `(-2)^n` changent de signe à chaque rang : chacun doit
    /// tendre vers 0, ou un seul empêche la suite d'avoir une limite.
    #[inline(never)]
    fn alternating_limit(&mut self, f: Id) -> Option<Option<Limit>> {
        let (terms, len) = self.exprs.terms(f)?;
        let mut rest = self.exprs.int(0);
        let (mut found, mut diverging) = (0, 0);
        for &term in &terms[..len] {
            match self.alternates(term)? {
                None => rest = self.exprs.add(rest, term),
                Some(changes) => {
                    found += 1;
                    match self.proven_limit(term)? {
                        Limit::Number(y) if y.maybe_zero() => {}
                        _ if changes => diverging += 1,
                        _ => return None,
                    }
                }
            }
        }
        if found == 0 {
            return None;
        }
        let rest = self.proven_limit(rest)?;
        match (diverging, rest) {
            (0, _) => Some(Some(rest)),
            (1, Limit::Number(_)) => Some(None),
            _ => None,
        }
    }

    /// Nombre de puissances `q^u`, avec q négatif et u variable.
    #[inline(never)]
    fn signed_powers(&mut self, root: Id) -> i32 {
        let set = self.exprs.reachable(root);
        let mut count = 0;
        for id in (0..=root).filter(|&id| set.contains(id)) {
            if let Node::Pow(q, u) = self.exprs.node(id) {
                let negative = !self.exprs.depends_on_x(q)
                    && self.exprs.depends_on_x(u)
                    && self.exprs.eval(q, Num::ZERO).sign() < 0;
                count += negative as i32;
            }
        }
        count
    }

    /// Le terme a-t-il un facteur `q^u`, avec q négatif ? Vrai s'il change de signe à chaque
    /// rang. `None` si sa forme n'est pas claire.
    #[inline(never)]
    fn alternates(&mut self, term: Id) -> Option<Option<bool>> {
        let powers = self.signed_powers(term);
        if powers == 0 {
            return Some(None);
        }
        let product = self.exprs.product(term)?;
        for &(base, half) in &product.factors[..product.len] {
            let Node::Pow(q, u) = self.exprs.node(base) else { continue };
            if self.exprs.depends_on_x(q) || self.exprs.eval(q, Num::ZERO).sign() >= 0 {
                continue;
            }
            // Un exposant entier à chaque rang, qui change de parité.
            let poly = self.exprs.exact_polynomial(u, 0)?;
            let whole = poly.iter().all(|c| c.1 == 1) && poly[2..].iter().all(|c| c.0 == 0);
            return (powers == 1 && half % 2 == 0 && whole)
                .then_some(Some(poly[1].0 % 2 != 0 && half / 2 % 2 != 0));
        }
        None
    }

    // --- Suite récurrente ---

    #[inline(never)]
    fn study_recurrence(&mut self, terms: &Terms) -> Result<Known, Error> {
        self.steps.title("Variation", &[]);
        if let Some(known) = self.study_affine(terms)? {
            return Ok(known);
        }
        let mark = self.exprs.mark();
        let known = self.by_monotone_limit(terms);
        self.exprs.rollback(mark);
        Ok(known?.unwrap_or_default())
    }

    /// `u(n+1) = a*u(n)+b` : suite arithmétique, géométrique, ou qui s'y ramène.
    #[inline(never)]
    fn study_affine(&mut self, terms: &Terms) -> Result<Option<Known>, Error> {
        let Some(poly) = self.exact_poly(terms.f) else { return Ok(None) };
        if poly[2..=MAX_DEGREE].iter().any(|c| c.0 != 0) || poly[1].0 == 0 {
            return Ok(None);
        }
        let (a, b) = (Num::ratio(poly[1].0, poly[1].1), Num::ratio(poly[0].0, poly[0].1));
        let text = |y: Num| number(y).ok_or(Error::TooLong);
        let start = terms.start;
        if poly[1] == (1, 1) {
            let sign = poly[0].0.signum() as i8;
            self.steps.plain("Suite arithmétique de raison", &[text(b)?.as_bytes()]);
            self.push_arithmetic(terms.first, b);
            let limit = if sign == 0 { Limit::Number(terms.first) } else { Limit::Infinite(sign) };
            let trend = Some(Trend { sign, from: start });
            return Ok(Some(Known { trend, limit: Some(Some(limit)) }));
        }
        // Le point fixe, et l'écart du premier terme avec lui.
        let fixed = b.div(Num::ONE.add(a.neg()));
        let gap = terms.first.add(fixed.neg());
        if is_zero(gap) {
            self.steps.plain("Le deuxième terme est égal au premier :", &[b"u(1)=u(0)"]);
            let trend = Some(Trend { sign: 0, from: start });
            return Ok(Some(Known { trend, limit: Some(Some(Limit::Number(terms.first))) }));
        }
        if poly[0].0 == 0 {
            self.steps.plain("Suite géométrique de raison", &[text(a)?.as_bytes()]);
            self.push_geometric(terms.first, a, Num::ZERO);
        } else {
            let (l, q) = (text(fixed)?, text(a)?);
            let (slope, rest) = (write_rational(poly[1]), write_rational(poly[0]));
            let equation = fill(b"l=a*l", &[(b'a', slope.as_bytes())]).ok_or(Error::TooLong)?;
            let plus: &[u8] = if poly[0].0 < 0 { b"" } else { b"+" };
            self.steps.plain("On résout", &[equation.as_bytes(), plus, rest.as_bytes()]);
            self.steps.plain("On trouve", &[b"l", equal(&l), l.as_bytes()]);
            self.steps.plain("Alors u(n)-l est géométrique, de raison", &[q.as_bytes()]);
            self.push_geometric(gap, a, fixed);
        }
        let away = if abs(a.value()) > 1.0 { 1 } else { -1 };
        let trend = (a.sign() > 0).then(|| Trend { sign: gap.sign() * away, from: start });
        let limit = match (away, a.sign()) {
            _ if poly[1] == (-1, 1) => None,
            (-1, _) => Some(Limit::Number(fixed)),
            (_, 1) => Some(Limit::Infinite(gap.sign())),
            _ => None,
        };
        Ok(Some(Known { trend, limit: Some(limit) }))
    }

    /// `u(n) = first+r*n`, si ces nombres sont exacts.
    #[inline(never)]
    fn push_arithmetic(&mut self, first: Num, r: Num) {
        let (Some(start), Some(size)) = (exact(first), exact(r.abs())) else { return };
        let (start, size) = (start.as_bytes(), size.as_bytes());
        let start: &[u8] = if start == b"0" { b"" } else { start };
        let sign: &[u8] = match r.sign() {
            0 => return,
            1 if start.is_empty() => b"",
            1 => b"+",
            _ => b"-",
        };
        let times: [&[u8]; 2] = if size == b"1" { [b"", b"n"] } else { [size, b"*n"] };
        self.steps.plain("Donc", &[b"u(n)=", start, sign, times[0], times[1]]);
    }

    /// `u(n) = c*q^n+l`, si ces nombres sont exacts.
    #[inline(never)]
    fn push_geometric(&mut self, c: Num, q: Num, l: Num) {
        let (Some(size), Some(q), Some(rest)) = (exact(c.abs()), exact(q), exact(l.abs())) else {
            return;
        };
        let formula: &[u8] = if size.as_bytes() == b"1" { b"q^n" } else { b"c*q^n" };
        let values = [(b'c', size.as_bytes()), (b'q', q.as_bytes())];
        let Some(text) = fill(formula, &values) else { return };
        let minus: &[u8] = if c.sign() < 0 { b"-" } else { b"" };
        let (sign, rest): (&[u8], &[u8]) = match l.sign() {
            1 => (b"+", rest.as_bytes()),
            -1 => (b"-", rest.as_bytes()),
            _ => (b"", b""),
        };
        self.steps.plain("Donc", &[b"u(n)=", minus, text.as_bytes(), sign, rest]);
    }

    /// Quand f est croissante entre un terme et le point fixe suivant, la suite est monotone
    /// à partir de ce terme et tend vers ce point ; sans point fixe, elle tend vers l'infini.
    #[inline(never)]
    fn by_monotone_limit(&mut self, terms: &Terms) -> Result<Option<Known>, Error> {
        if self.exprs.is_periodic(terms.f) {
            return Ok(None);
        }
        if let Some(known) = self.by_repetition(terms) {
            return Ok(Some(known));
        }
        let Some(fixed) = self.fixed_points(terms.f) else { return Ok(None) };
        let everywhere = Point { x: f64::NEG_INFINITY, err: 0.0 };
        if self.study_between(Kind::Variation, terms.f, everywhere, INFINITY).is_err() {
            return Ok(None);
        }
        let mut u = terms.first;
        for n in terms.start..terms.start + 10 {
            let next = self.term(terms, n + 1, u);
            let gap = next.add(u.neg());
            if !gap.is_known() {
                return Ok(None);
            }
            let sign = gap.sign();
            if sign == 0 {
                return Ok(None);
            }
            if let Some(end) = self.reaches(&fixed, u, sign) {
                let from = self.earliest(terms, sign, n);
                self.explain_monotone(n, sign, u, end)?;
                let limit = match end {
                    p if p.x.is_infinite() => Limit::Infinite(sign),
                    p => Limit::Number(p.num()),
                };
                return Ok(Some(Known {
                    trend: Some(Trend { sign, from }),
                    limit: Some(Some(limit)),
                }));
            }
            u = next;
        }
        Ok(None)
    }

    /// Dès que deux termes qui se suivent sont égaux, tous les suivants le sont aussi.
    #[inline(never)]
    fn by_repetition(&mut self, terms: &Terms) -> Option<Known> {
        let mut u = terms.first;
        for n in terms.start..terms.start + 10 {
            let next = self.term(terms, n + 1, u);
            let gap = next.add(u.neg());
            // Plus loin, deux termes très proches pourraient n'être égaux qu'à l'arrondi près.
            if is_zero(gap) && (gap.error() == 0.0 || n < terms.start + 2) {
                let (from, next) = (rank(n), rank(n + 1));
                let parts = [b"u(", next.as_bytes(), b")=u(", from.as_bytes(), b")"];
                self.steps.plain("Tous les termes suivants sont égaux, car", &parts);
                let trend = Some(Trend { sign: 0, from: self.earliest(terms, 0, n) });
                return Some(Known { trend, limit: Some(Some(Limit::Number(u))) });
            }
            u = next;
        }
        None
    }

    /// Toutes les solutions de `f(x) = x`.
    #[inline(never)]
    fn fixed_points(&mut self, f: Id) -> Option<Points> {
        let x = self.exprs.insert(Node::X);
        let g = self.minus(f, x);
        let mut points = self.find_zeros(g).ok()?;
        let mut len = 0;
        for i in 0..points.len {
            let p = points.items[i];
            let y = self.exprs.eval(g, p.num());
            if !y.is_defined() || !y.maybe_zero() {
                continue;
            }
            if !self.is_isolated(g, p) {
                return None;
            }
            points.items[len] = p;
            len += 1;
        }
        points.len = len;
        Some(points)
    }

    /// Le premier point fixe après `u` dans le sens `sign`, ou l'infini, si f est définie et
    /// croissante jusque-là.
    #[inline(never)]
    fn reaches(&self, fixed: &Points, u: Num, sign: i8) -> Option<Point> {
        let mut end = Point { x: f64::INFINITY * sign as f64, err: 0.0 };
        for &p in fixed.as_slice() {
            match p.num().add(u.neg()).sign() {
                // u est peut-être ce point fixe.
                0 => return None,
                side if side == sign && (p.x - end.x) * (sign as f64) < 0.0 => end = p,
                _ => {}
            }
        }
        let (columns, zones) = (self.table.columns(), self.table.zones());
        let is_defined = |i: usize| !matches!(columns[i].value, Value::None);
        let mut i = 0;
        while i < zones.len() {
            let first = i;
            while i + 1 < zones.len()
                && zones[i] == Zone::Sign(1)
                && zones[i + 1] == Zone::Sign(1)
                && is_defined(i + 1)
            {
                i += 1;
            }
            i += 1;
            if zones[first] != Zone::Sign(1) {
                continue;
            }
            // Les deux bouts du trajet sont-ils dans cet intervalle ?
            let inside = |x: f64, err: f64| {
                let (low, high) = (columns[first].at, columns[i].at);
                let slack = err + 1e-12 * abs(x);
                (x - slack > low || is_defined(first) && x + slack >= low)
                    && (x + slack < high || is_defined(i) && x - slack <= high)
            };
            let there = match end.x.is_infinite() {
                true => (if sign > 0 { columns[i].at } else { columns[first].at }) == end.x,
                false => inside(end.x, end.err),
            };
            if there && inside(u.value(), u.error()) {
                return Some(end);
            }
        }
        None
    }

    #[inline(never)]
    fn explain_monotone(&mut self, n: i64, sign: i8, u: Num, end: Point) -> Result<(), Error> {
        let (from, next) = (rank(n), rank(n + 1));
        let value = number(u).ok_or(Error::TooLong)?;
        let infinite = end.x.is_infinite();
        let limit = match infinite {
            true => target(Limit::Infinite(sign), 0),
            false => number(end.num()),
        }
        .ok_or(Error::TooLong)?;
        let (value, limit) = (value.as_bytes(), limit.as_bytes());
        let (open, close): (&[u8], &[u8]) = match (sign, infinite) {
            (1, true) => (b"[", b"["),
            (-1, true) => (b"]", b"]"),
            _ => (b"[", b"]"),
        };
        let (low, high) = if sign > 0 { (value, limit) } else { (limit, value) };
        self.steps
            .plain("On pose u(n+1)=f(u(n)). f est croissante sur", &[open, low, b",", high, close]);
        let compare: &[u8] = if sign > 0 { b")>u(" } else { b")<u(" };
        self.steps.plain("Or", &[b"u(", next.as_bytes(), compare, from.as_bytes(), b")"]);
        if infinite {
            self.steps.plain("et f(x)=x n'a pas de solution dans cet intervalle.", &[]);
        } else {
            self.steps.plain("et la seule solution de f(x)=x dans cet intervalle est", &[limit]);
        }
        self.steps.plain("Par récurrence, la suite reste dans cet intervalle.", &[]);
        Ok(())
    }

    // --- Conclusions ---

    #[inline(never)]
    fn push_trend(&mut self, terms: &Terms, trend: Option<Trend>) -> Result<(), Error> {
        if let Some(Trend { sign, from }) = trend {
            let label = match (sign, from > terms.start) {
                (1, false) => "La suite est croissante.",
                (-1, false) => "La suite est décroissante.",
                (_, false) => "La suite est constante.",
                (1, true) => "La suite est croissante à partir du rang",
                (-1, true) => "La suite est décroissante à partir du rang",
                (_, true) => "La suite est constante à partir du rang",
            };
            let from = if from > terms.start { rank(from) } else { Number::new() };
            self.steps.result(label, &[from.as_bytes()]);
            return Ok(());
        }
        // Deux écarts de signes contraires suffisent à prouver que la suite n'est pas monotone.
        let mut witness = [None; 2];
        let mut u = terms.first;
        let mut last = terms.start;
        for n in terms.start..terms.start + SAMPLE {
            let next = self.term(terms, n + 1, u);
            let gap = next.add(u.neg());
            if !gap.is_known() {
                break;
            }
            match gap.sign() {
                1 => witness[0] = witness[0].or(Some(n)),
                -1 => witness[1] = witness[1].or(Some(n)),
                _ => {}
            }
            (u, last) = (next, n + 1);
        }
        match witness {
            [Some(up), Some(down)] => {
                let mut pair = [(up, b")>u("), (down, b")<u(")];
                if down < up {
                    pair.swap(0, 1);
                }
                for (n, compare) in pair {
                    let (n, next) = (rank(n), rank(n + 1));
                    self.steps.plain("", &[b"u(", next.as_bytes(), compare, n.as_bytes(), b")"]);
                }
                self.steps.result("La suite n'est pas monotone.", &[]);
            }
            [None, None] => self.steps.plain("Je ne trouve pas son sens de variation.", &[]),
            [up, _] => {
                self.steps.plain(
                    "Rien ne le prouve ici, mais d'après les termes jusqu'à",
                    &[b"u(", rank(last).as_bytes(), b")"],
                );
                let label = match up {
                    Some(_) => "Conjecture : la suite semble croissante.",
                    None => "Conjecture : la suite semble décroissante.",
                };
                self.steps.result(label, &[]);
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn push_limit(&mut self, terms: &Terms, limit: Option<Option<Limit>>) -> Result<(), Error> {
        self.steps.title("Limite", &[]);
        match limit {
            Some(Some(limit)) => {
                let text = target(limit, 0).ok_or(Error::TooLong)?;
                self.steps.result("La suite tend vers", &[text.as_bytes()]);
            }
            Some(None) => self.steps.result("La suite n'a pas de limite.", &[]),
            None => match self.guess(terms).and_then(|limit| target(limit, 0)) {
                Some(text) => {
                    self.steps
                        .plain("Rien ne le prouve ici, mais d'après les termes calculés :", &[]);
                    self.steps
                        .result("Conjecture : la suite semble tendre vers", &[text.as_bytes()]);
                }
                None => self.steps.plain("Je ne trouve pas de limite.", &[]),
            },
        }
        Ok(())
    }

    /// Vers quoi les termes semblent tendre.
    #[inline(never)]
    fn guess(&mut self, terms: &Terms) -> Option<Limit> {
        if terms.kind == Sequence::Explicit && !self.exprs.is_periodic(terms.f) {
            if let Ok(Some(limit)) = self.find_limit(terms.f, b"oo") {
                return Some(limit);
            }
        }
        // Les écarts entre termes, dans deux tranches de plus en plus lointaines.
        let mut u = terms.first;
        let empty = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut early, mut late) = (empty, empty);
        let mut rises = 0;
        for i in 0..=SAMPLE {
            u = self.term(terms, terms.start + i, u);
            if !u.is_known() || !u.value().is_finite() {
                break;
            }
            let x = u.value();
            // Une croissance très rapide : le même signe, de plus en plus grand.
            rises = if abs(x) > 1e9 { rises + 1 } else { 0 };
            let widen = |r: (f64, f64)| (r.0.min(x), r.1.max(x));
            if (SAMPLE / 4..SAMPLE / 2).contains(&i) {
                early = widen(early);
            } else if i >= SAMPLE - SAMPLE / 4 {
                late = widen(late);
            }
        }
        if late.1 < late.0 {
            // Les termes ont dépassé ce qu'on sait calculer.
            return None;
        }
        let gap = late.1 - late.0;
        let middle = (late.0 + late.1) / 2.0;
        if rises > 20 && late.0 * late.1 > 0.0 && abs(late.1) != abs(late.0) {
            return Some(Limit::Infinite(if late.0 > 0.0 { 1 } else { -1 }));
        }
        let settled = gap <= 1e-6 * abs(middle).max(1.0) && gap <= early.1 - early.0 + 1e-12;
        settled.then(|| Limit::Number(Num::new(middle, gap.max(1e-12 * abs(middle)))))
    }

    // --- Seuil ---

    /// À partir de quel rang la suite dépasse-t-elle `level`, vers le haut si elle commence
    /// en dessous et vers le bas sinon ?
    #[inline(never)]
    fn push_threshold(
        &mut self,
        terms: &Terms,
        known: &Known,
        text: &[u8],
        level: Num,
    ) -> Result<(), Error> {
        self.steps.title("Seuil", &[text]);
        let side = |u: Num| if is_zero(u.add(level.neg())) { 0 } else { u.add(level.neg()).sign() };
        let next = self.term(terms, terms.start + 1, terms.first);
        let direction = match side(terms.first) {
            0 => next.add(terms.first.neg()).sign(),
            side => -side,
        };
        if direction == 0 {
            self.steps.plain("Le premier terme est égal au seuil, et le suivant aussi.", &[]);
            return Ok(());
        }

        let mut above = direction > 0;
        let mut outcome = self.search(terms, known, direction, side)?;
        if let Crossing::First(_, true) = outcome {
            // Un aller-retour : le dernier passage est celui qui compte.
            if let last @ Crossing::From(_) = self.search(terms, known, -direction, side)? {
                (above, outcome) = (!above, last);
            }
        }
        let relation: &[u8] = if above { b">" } else { b"<" };
        self.steps.plain("On cherche à partir de quel rang", &[b"u(n)", relation, text]);
        let (label, n) = match outcome {
            Crossing::From(n) => ("C'est vrai à partir de", n),
            Crossing::First(n, _) => ("Premier rang où c'est vrai :", n),
            Crossing::Never => {
                let label = match above {
                    true => "Jamais : la suite ne dépasse pas ce seuil.",
                    false => "Jamais : la suite ne descend pas sous ce seuil.",
                };
                self.steps.result(label, &[]);
                return Ok(());
            }
            Crossing::Unknown(n) => {
                self.steps.plain("Aucun rang trouvé jusqu'à", &[b"n=", rank(n).as_bytes()]);
                return Ok(());
            }
        };
        for n in (n - 1).max(terms.start)..=n {
            if let Some(value) = self.value_of(terms, n).and_then(number) {
                let n = rank(n);
                self.steps.plain("", &[b"u(", n.as_bytes(), b")", equal(&value), value.as_bytes()]);
            }
        }
        self.steps.result(label, &[b"n=", rank(n).as_bytes()]);
        match outcome {
            Crossing::First(_, true) => self.steps.plain("Mais ce n'est plus vrai ensuite.", &[]),
            Crossing::First(..) => self.steps.plain("Rien ne prouve que ça le reste ensuite.", &[]),
            _ => {}
        }
        Ok(())
    }

    /// Cherche où `side` devient égal à `direction`, et si c'est définitif.
    #[inline(never)]
    fn search(
        &mut self,
        terms: &Terms,
        known: &Known,
        direction: i8,
        side: impl Fn(Num) -> i8,
    ) -> Result<Crossing, Error> {
        // De quel côté du seuil est la limite, si elle est établie ?
        let limit = match known.limit {
            Some(Some(Limit::Number(l))) => Some(side(l)),
            Some(Some(Limit::Infinite(sign))) => Some(sign),
            _ => None,
        };
        // Le premier rang trouvé, et le début de la série en cours.
        let (mut first, mut run) = (None, None);
        let (mut u, mut n) = (terms.first, terms.start);
        loop {
            u = self.term(terms, n, u);
            if self.exprs.is_stopped() {
                return Err(Error::TooLong);
            }
            if !u.is_known() {
                return Ok(first.map_or(Crossing::Unknown(n - 1), |n| Crossing::First(n, false)));
            }
            let side = side(u);
            let passes = side == direction;
            run = if passes { run.or(Some(n)) } else { None };
            first = first.or(run);
            let lost =
                |first: Option<i64>| first.map_or(Crossing::Never, |n| Crossing::First(n, true));
            match (known.trend, run) {
                (None, Some(n)) => return Ok(Crossing::First(n, false)),
                (Some(t), Some(start)) if n >= t.from => {
                    // La suite s'éloigne du seuil, ou revient vers lui sans l'atteindre.
                    let stays = t.sign == direction || t.sign == 0 || limit == Some(direction);
                    return Ok(match (stays, limit) {
                        (true, _) => Crossing::From(start),
                        (_, Some(side)) if side != 0 => lost(first),
                        _ => Crossing::First(first.unwrap_or(start), false),
                    });
                }
                (Some(t), None) if n >= t.from => {
                    if t.sign != direction || limit.is_some_and(|side| side != direction) {
                        return Ok(lost(first));
                    }
                }
                _ => {}
            }
            if n - terms.start >= MAX_WALK {
                break;
            }
            n += 1;
        }
        let monotone = known.trend.is_some_and(|t| n >= t.from);
        if monotone && terms.kind == Sequence::Explicit {
            if let Some(n) = self.far_threshold(terms, n, |u| side(u) == direction) {
                return Ok(Crossing::From(n));
            }
        }
        Ok(first.map_or(Crossing::Unknown(n), |n| Crossing::First(n, false)))
    }

    /// Le terme de rang `n`, assez petit pour une récurrence.
    fn value_of(&mut self, terms: &Terms, n: i64) -> Option<Num> {
        let mut u = terms.first;
        match terms.kind {
            Sequence::Explicit => u = self.exprs.eval_whole(terms.f, n),
            Sequence::Recurrence => {
                for k in terms.start..=n {
                    u = self.term(terms, k, u);
                }
            }
        }
        u.is_known().then_some(u)
    }

    /// Le premier rang après `low` où `passes`, pour une suite explicite monotone depuis.
    #[inline(never)]
    fn far_threshold(
        &mut self,
        terms: &Terms,
        mut low: i64,
        passes: impl Fn(Num) -> bool,
    ) -> Option<i64> {
        let mut high = low;
        loop {
            high = high.checked_mul(2).filter(|&n| n < MAX_RANK)?;
            let u = self.exprs.eval_whole(terms.f, high);
            if !u.is_known() {
                return None;
            }
            if passes(u) {
                break;
            }
            low = high;
        }
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            let u = self.exprs.eval_whole(terms.f, middle);
            if !u.is_known() {
                return None;
            }
            if passes(u) {
                high = middle;
            } else {
                low = middle;
            }
        }
        Some(high)
    }
}

fn rank(n: i64) -> Number {
    write_rational((n, 1))
}

/// Limite de `c*q^n`, avec c non nul ; `None` dans le doute.
fn geometric_limit(q: Num, first: Num) -> Option<Option<Limit>> {
    let compare = |x: Num| x.add(Num::ONE.neg()).sign();
    match (q.sign(), compare(q.abs())) {
        (_, -1) => Some(Some(Limit::Number(Num::ZERO))),
        (1, 1) if first.sign() != 0 => Some(Some(Limit::Infinite(first.sign()))),
        (-1, 1) if first.sign() != 0 => Some(None),
        _ => None,
    }
}

/// L'écriture exacte d'un nombre, si on la connaît.
fn exact(y: Num) -> Option<Number> {
    number(y).filter(|text| !text.as_bytes().starts_with(b"~"))
}

/// Un zéro exact, ou à l'arrondi près.
fn is_zero(y: Num) -> bool {
    y.is_known() && y.maybe_zero()
}
