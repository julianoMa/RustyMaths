//! Étapes d'une limite : continuité, simplification, termes dominants, croissances
//! comparées ou opérations sur les limites.
use super::solve::{degree, divide};
use super::{abs, fill, number, Number, NONE};
use crate::expr::formula::RatPoly;
use crate::expr::{Id, Node, NodeSet, MAX_DEGREE};
use crate::num::Num;
use crate::study::check::{agree, trim};
use crate::study::{Limit, Point, Side, Workspace};

/// Écrit une limite ; un zéro garde son signe.
pub(super) fn target(limit: Limit, zero: i8) -> Option<Number> {
    let mut out = Number::new();
    match limit {
        Limit::Infinite(1) => out.push(b"oo"),
        Limit::Infinite(_) => out.push(b"-oo"),
        Limit::Unknown => return None,
        Limit::Number(y) if y.maybe_zero() && zero != 0 => {
            out.push(if zero > 0 { b"0^+" } else { b"0^-" })
        }
        Limit::Number(y) => return number(y),
    };
    Some(out)
}

impl Workspace {
    #[inline(never)]
    pub(super) fn explain_limit(&mut self, f: Id, point: &[u8], answer: &[u8]) -> Option<()> {
        let found = self.find_limit(f, point).ok()?;
        let (point, sides): (_, &[Side]) = match trim(point) {
            [rest @ .., b'+'] => (rest, &[1]),
            [rest @ .., b'-'] => (rest, &[-1]),
            _ => (point, &[-1, 1]),
        };
        let p = self.bound(point).ok()?;
        let sides = if p.x.is_infinite() { &[1] } else { sides };

        if !self.exprs.depends_on_x(f) {
            self.steps.title("Fonction constante", &[]);
            self.steps.plain("Sa limite est sa valeur.", &[]);
            self.steps.result("Limite :", &[answer]);
            return Some(());
        }
        let done = self.by_continuity(f, p, point, found)
            || self.by_leading_terms(f, p, found)?
            || self.by_simplifying(f, p, point, sides, found)?
            || self.by_operations(f, p, point, sides, found)?
            || self.by_slope(f, p, point, found)?
            || self.by_growth(f, p, found)?
            || self.by_squeeze(f, p, found)?;
        if !done {
            return None;
        }
        if answer == NONE {
            self.steps.result("Pas de limite", &[]);
        } else {
            self.steps.result("Limite :", &[answer]);
        }
        Some(())
    }

    fn is_found(&self, y: Num, found: Option<Limit>) -> bool {
        y.is_known() && found.is_some_and(|l| agree(Limit::Number(y), l) == Some(true))
    }

    fn by_continuity(&mut self, f: Id, p: Point, point: &[u8], found: Option<Limit>) -> bool {
        if p.x.is_infinite() {
            return false;
        }
        let y = self.exprs.eval(f, p.num());
        if !y.is_defined() || !self.is_found(y, found) {
            return false;
        }
        let Some(value) = number(y) else { return false };
        self.steps.title("Continuité", &[]);
        self.steps.plain("f est définie et continue en ce point :", &[]);
        self.steps.plain("on remplace x par", &[point]);
        self.steps.plain("", &[b"f(", point, b")", equal(&value), value.as_bytes()]);
        true
    }

    /// Terme de plus haut degré d'un polynôme.
    fn leading(&mut self, id: Id) -> Option<(Id, usize)> {
        let poly = self.exact_poly(id)?;
        let n = degree(&poly);
        let mut lead: RatPoly = [(0, 1); MAX_DEGREE + 1];
        lead[n] = poly[n];
        Some((self.exprs.polynomial_node(&lead), n))
    }

    /// Polynôme ou fraction de polynômes à l'infini.
    fn by_leading_terms(&mut self, f: Id, p: Point, found: Option<Limit>) -> Option<bool> {
        if p.x.is_finite() {
            return Some(false);
        }
        let (above, below) = match self.exprs.node(f) {
            Node::Div(a, b) if self.exprs.depends_on_x(b) => (a, Some(b)),
            _ => (f, None),
        };
        let Some((mut lead, n)) = self.leading(above) else { return Some(false) };
        if below.is_none() && n == 0 {
            return Some(false);
        }
        let text = self.written(lead)?;
        self.steps.title("À l'infini, le plus haut degré l'emporte", &[]);
        if let Some(below) = below {
            let Some((other, _)) = self.leading(below) else {
                self.steps.clear();
                return Some(false);
            };
            self.steps.plain("Terme dominant en haut :", &[text.as_bytes()]);
            let text = self.written(other)?;
            self.steps.plain("Terme dominant en bas :", &[text.as_bytes()]);
            lead = self.exprs.div(lead, other);
            let text = self.written(lead)?;
            self.steps.plain("Leur quotient vaut", &[text.as_bytes()]);
        } else {
            self.steps.plain("f se comporte comme", &[text.as_bytes()]);
        }
        let limit = self.limit(lead, p, 1);
        (agree(limit, found?) == Some(true)).then_some(true)
    }

    /// Forme 0/0 de deux polynômes, à diviser par `x - a`.
    fn by_simplifying(
        &mut self,
        f: Id,
        p: Point,
        point: &[u8],
        sides: &[Side],
        found: Option<Limit>,
    ) -> Option<bool> {
        let Node::Div(a, b) = self.exprs.node(f) else { return Some(false) };
        if !self.is_zero_over_zero(a, b, p) {
            return Some(false);
        }
        let polys = (self.exact_poly(a), self.exact_poly(b));
        let (Some(mut a), Some(mut b)) = polys else { return Some(false) };
        let at = self.exprs.parse(point).ok()?;
        let at = self.exprs.simplify(at);
        let Node::Rat(r, q) = self.exprs.node(at) else { return Some(false) };
        self.steps.title("Forme indéterminée 0/0", &[]);
        let x = self.exprs.insert(Node::X);
        let factor = self.minus(x, at);
        let factor = self.exprs.tidy(factor);
        let factor = self.written(factor)?;
        self.steps.plain("On met en facteur", &[factor.as_bytes()]);
        let is_root = |poly: &RatPoly, w: &mut Self| {
            let node = w.exprs.polynomial_node(poly);
            degree(poly) > 0 && w.exprs.eval(node, Num::ratio(r, q)).maybe_zero()
        };
        let mut power = 0;
        while is_root(&a, self) && is_root(&b, self) {
            (a, b) = (divide(&a, (r, q))?, divide(&b, (r, q))?);
            power += 1;
        }
        let exponent = number(Num::new(power as f64, 0.0))?;
        let (raise, exponent): (&[u8], &[u8]) =
            if power > 1 { (b"^", exponent.as_bytes()) } else { (b"", b"") };
        let (a, b) = (self.exprs.polynomial_node(&a), self.exprs.polynomial_node(&b));
        for (label, id) in [("En haut :", a), ("En bas :", b)] {
            let text = self.written(id)?;
            let factor = factor.as_bytes();
            let (open, text, close): (&[u8], &[u8], &[u8]) = match text.as_bytes() {
                b"1" => (b"", b"", b""),
                text => (b"*(", text, b")"),
            };
            self.steps.plain(label, &[b"(", factor, b")", raise, exponent, open, text, close]);
        }
        let rest = self.exprs.insert(Node::Div(a, b));
        let simple = self.exprs.div(a, b);
        let text = self.written(simple)?;
        self.steps.plain("On simplifie :", &[text.as_bytes()]);
        let y = self.exprs.eval(rest, Num::ratio(r, q));
        if !y.is_defined() {
            // Il reste une division par zéro.
            return self.by_operations(rest, p, point, sides, found)?.then_some(true);
        }
        if !self.is_found(y, found) {
            return None;
        }
        self.steps.plain("Puis on remplace x par", &[point]);
        Some(true)
    }

    fn is_zero_over_zero(&mut self, a: Id, b: Id, p: Point) -> bool {
        p.x.is_finite()
            && [a, b].into_iter().all(|id| {
                let y = self.exprs.eval(id, p.num());
                self.exprs.depends_on_x(id) && y.is_known() && y.maybe_zero()
            })
    }

    /// Forme 0/0 où le dénominateur est affine : c'est un nombre dérivé.
    fn by_slope(&mut self, f: Id, p: Point, point: &[u8], found: Option<Limit>) -> Option<bool> {
        let Node::Div(a, b) = self.exprs.node(f) else { return Some(false) };
        if !self.is_zero_over_zero(a, b, p) {
            return Some(false);
        }
        let Some((poly, 1)) = self.exprs.polynomial(b) else { return Some(false) };
        let slope = self.exprs.derive(a);
        let y = self.exprs.eval(slope, p.num());
        let (top, derivative) = (self.written(a)?, self.derivative(a)?);
        let limit = y.div(Num::new(poly[1], abs(poly[1]) * 2e-16));
        if !self.is_found(limit, found) {
            return None;
        }
        let y = number(y)?;
        self.steps.title("Forme indéterminée 0/0", &[]);
        self.steps.plain("On pose", &[b"g(x)=", top.as_bytes()]);
        self.steps.plain("On a", &[b"g(", point, b")=0"]);
        let formula = fill(b"(g(x)-g(a))/(x-a)->g'(a)", &[(b'a', point)])?;
        self.steps.rule("C'est un taux d'accroissement :", &[formula.as_bytes()]);
        self.steps.plain("", &[b"g'(x)=", derivative.as_bytes()]);
        self.steps.plain("", &[b"g'(", point, b")", equal(&y), y.as_bytes()]);
        if poly[1] != 1.0 {
            let coef = number(Num::new(poly[1], 0.0))?;
            self.steps.plain("Le dénominateur a pour pente", &[coef.as_bytes()]);
            self.steps.plain("donc on divise par", &[coef.as_bytes()]);
        }
        Some(true)
    }

    pub(super) fn is_affine(&mut self, u: Id) -> bool {
        let slope = self.exprs.derive(u);
        self.exprs.depends_on_x(u) && !self.exprs.depends_on_x(slope)
    }

    /// Croissances comparées.
    fn by_growth(&mut self, f: Id, p: Point, found: Option<Limit>) -> Option<bool> {
        let product = self.exprs.product(f)?;
        let mut special = None;
        for &(base, half) in &product.factors[..product.len] {
            let node = self.exprs.node(base);
            if !self.exprs.depends_on_x(base) || node == Node::X {
                continue;
            }
            match node {
                Node::Exp(u) | Node::Ln(u) if special.is_none() => {
                    // Une fonction affine, ou x lui-même près de 0.
                    if !self.is_affine(u) {
                        return Some(false);
                    }
                    if p.x.is_finite() && (p.x != 0.0 || self.exprs.node(u) != Node::X) {
                        return Some(false);
                    }
                    special = Some((node, half));
                }
                _ if p.x.is_infinite()
                    && half % 2 == 0
                    && self.exprs.polynomial(base).is_some() => {}
                _ => return Some(false),
            }
        }
        let limit = found?;
        let simple = match limit {
            Limit::Infinite(_) => true,
            Limit::Number(y) => y.maybe_zero(),
            Limit::Unknown => false,
        };
        if !simple || product.len < 2 {
            return Some(false);
        }
        match special {
            Some((Node::Exp(_), _)) if p.x.is_infinite() => {
                self.steps.title("Croissances comparées", &[]);
                self.steps
                    .plain("À l'infini, l'exponentielle l'emporte sur les puissances de x.", &[]);
                let example: &[u8] = if p.x > 0.0 { b"exp(x)/x^n->oo" } else { b"x^n*exp(x)->0" };
                self.steps.rule("Par exemple", &[example]);
            }
            Some((Node::Ln(_), _)) => {
                self.steps.title("Croissances comparées", &[]);
                self.steps.plain("Les puissances de x l'emportent sur le logarithme.", &[]);
                let example: &[u8] =
                    if p.x.is_infinite() { b"ln(x)/x^n->0" } else { b"x^n*ln(x)->0" };
                self.steps.rule("Par exemple", &[example]);
            }
            _ => return Some(false),
        }
        Some(true)
    }

    /// Sinus ou cosinus divisé par ce qui tend vers l'infini.
    fn by_squeeze(&mut self, f: Id, p: Point, found: Option<Limit>) -> Option<bool> {
        let Node::Div(a, b) = self.exprs.node(f) else { return Some(false) };
        let wave = matches!(self.exprs.node(a), Node::Sin(_) | Node::Cos(_));
        if !wave || p.x.is_finite() || !matches!(self.limit(b, p, 1), Limit::Infinite(_)) {
            return Some(false);
        }
        if !self.is_found(Num::ZERO, found) {
            return None;
        }
        let (above, below) = (self.written(a)?, self.written(b)?);
        self.steps.title("Théorème des gendarmes", &[]);
        self.steps.plain("Reste entre -1 et 1 :", &[above.as_bytes()]);
        self.steps.plain("Tend vers l'infini :", &[below.as_bytes()]);
        self.steps.plain("Donc le quotient tend vers 0.", &[]);
        Some(true)
    }

    // --- Opérations sur les limites ---

    /// Une limite par côté, d'après celles des morceaux de f.
    fn by_operations(
        &mut self,
        f: Id,
        p: Point,
        point: &[u8],
        sides: &[Side],
        found: Option<Limit>,
    ) -> Option<bool> {
        let mut limits = [None; 2];
        for (limit, &side) in limits.iter_mut().zip(sides) {
            if !self.is_defined_near(f, p, side) {
                continue;
            }
            *limit = Some(match self.is_determined(f, p, side) {
                true => self.limit(f, p, side),
                false => return Some(false),
            });
        }
        // Les deux côtés doivent mener à la réponse.
        let agreed = match limits {
            [Some(a), Some(b)] => agree(a, b)?.then_some(a),
            [Some(a), None] | [None, Some(a)] => Some(a),
            _ => return Some(false),
        };
        let coherent = match (agreed, found) {
            (None, None) => true,
            (Some(a), Some(b)) => agree(a, b) == Some(true),
            _ => false,
        };
        if !coherent {
            return None;
        }
        for (&side, limit) in sides.iter().zip(limits) {
            let Some(limit) = limit else { continue };
            if p.x.is_infinite() {
                self.steps.title("Limite de chaque morceau", &[]);
            } else if side < 0 {
                self.steps.title("À gauche, pour x plus petit que", &[point]);
            } else {
                self.steps.title("À droite, pour x plus grand que", &[point]);
            }
            self.explain_pieces(f, p, side)?;
            let text = target(limit, 0)?;
            self.steps.plain("Donc", &[b"f(x)->", text.as_bytes()]);
        }
        if agreed.is_none() {
            self.steps.plain("Les limites à gauche et à droite diffèrent.", &[]);
        }
        Some(true)
    }

    fn explain_pieces(&mut self, f: Id, p: Point, side: Side) -> Option<()> {
        let (terms, len) = self.exprs.terms(f)?;
        let children = self.exprs.node(f).children();
        let mut pieces = [None; 24];
        if len > 1 {
            pieces.iter_mut().zip(terms[..len].iter().rev()).for_each(|(p, &t)| *p = Some(t));
        } else {
            pieces[..2].copy_from_slice(&children);
        }
        for piece in pieces.into_iter().flatten() {
            if !self.exprs.depends_on_x(piece) {
                continue;
            }
            let limit = self.limit(piece, p, side);
            let zero = if len > 1 { 0 } else { self.sign_near(piece, p, side) };
            let (text, limit) = (self.written(piece)?, target(limit, zero)?);
            self.steps.plain("", &[text.as_bytes(), b"->", limit.as_bytes()]);
        }
        Some(())
    }

    /// Signe constant tout près du point, ou 0.
    fn sign_near(&mut self, id: Id, p: Point, side: Side) -> i8 {
        let signs = [1e4, 1e5, 1e6].map(|t| {
            let x = Self::approach(p, side, t);
            self.exprs.eval(id, Num::new(x, 0.0)).sign()
        });
        if signs == [signs[0]; 3] {
            signs[0]
        } else {
            0
        }
    }

    /// La limite se déduit-elle, opération par opération, de celles des morceaux ?
    fn is_determined(&mut self, f: Id, p: Point, side: Side) -> bool {
        self.limit(f, p, side);
        let mut needed = NodeSet::new();
        needed.insert(f);
        for id in (0..=f).rev() {
            // Une constante ou un polynôme a toujours une limite connue.
            let known = |id| !self.exprs.depends_on_x(id) || self.exprs.polynomial(id).is_some();
            if !needed.contains(id) || known(id) {
                continue;
            }
            if self.known_limit(id, p).is_none() {
                // Une division par zéro a une limite si le signe est constant.
                let zero = |l| matches!(l, Limit::Number(y) if Num::maybe_zero(y));
                let limit = |id: Id| self.limits[id as usize];
                let below = match self.exprs.node(id) {
                    Node::Div(a, b) if zero(limit(b)) && !zero(limit(a)) => b,
                    Node::Pow(a, n)
                        if zero(limit(a)) && matches!(self.exprs.node(n), Node::Rat(..=-1, 1)) =>
                    {
                        a
                    }
                    _ => return false,
                };
                if self.sign_near(below, p, side) == 0 {
                    return false;
                }
            }
            self.exprs.node(id).children().into_iter().flatten().for_each(|c| needed.insert(c));
        }
        !matches!(self.limits[f as usize], Limit::Unknown)
    }
}

/// Le signe égal, déjà compris dans `≈`.
pub(super) fn equal(value: &Number) -> &'static [u8] {
    if value.as_bytes().starts_with(b"~") {
        b""
    } else {
        b"="
    }
}
