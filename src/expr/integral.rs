//! Primitives des formes courantes.
//!
//! Pour chaque terme, on propose des fonctions dont les dérivées ressemblent au
//! terme, puis on cherche par le calcul numérique les coefficients rationnels qui
//! conviennent. Une mauvaise proposition ne donne donc rien, et la réponse est
//! encore vérifiée à la fin.
use super::formula::{Sum, MAX_TERMS};
use super::{gcd, Exprs, Id, Node, Product, MAX_DEGREE, MAX_FACTORS};
use crate::label::fraction;
use crate::num::{abs, Num};
use crate::text::Text;

const MAX_BASIS: usize = 12;
/// Points de plus que d'inconnues, pour rejeter les mauvaises propositions.
const EXTRA_ROWS: usize = 3;
const MAX_ROWS: usize = MAX_BASIS + EXTRA_ROWS;
/// Écart accepté, pour des équations dont le plus grand coefficient vaut 1.
const TOLERANCE: f64 = 1e-8;
/// Écart relatif entre un coefficient et la fraction qui l'approche.
const FRACTION_GAP: f64 = 1e-9;
const MAX_DENOMINATOR: i64 = 1000;
/// Développements successifs d'un produit de sommes.
const EXPAND_DEPTH: usize = 3;

#[rustfmt::skip]
const SAMPLES: [f64; 26] = [
    0.31, -0.42, 0.77, -0.93, 1.21, -1.52, 1.64, -1.86, 2.35, -2.71, 3.32, 0.12, -3.94,
    4.63, -5.27, 5.76, 7.13, -8.34, 8.92, 12.4, -12.7, 17.3, 23.1, -19.6, 0.053, -0.071,
];

/// Fonctions proposées.
struct Basis {
    items: [Id; MAX_BASIS],
    len: usize,
}

impl Basis {
    fn new() -> Self {
        Self { items: [0; MAX_BASIS], len: 0 }
    }

    fn push(&mut self, id: Id) -> Option<()> {
        *self.items.get_mut(self.len)? = id;
        self.len += 1;
        Some(())
    }
}

/// Un terme : `x^... * p(x) * autres facteurs`.
struct Parts {
    /// Degré du produit des facteurs polynomiaux.
    degree: usize,
    /// Les autres facteurs.
    others: [(Id, i32); MAX_FACTORS],
    len: usize,
}

impl Exprs {
    /// Écrit une primitive de `root`, si elle a une forme connue.
    #[inline(never)]
    pub fn write_primitive<const N: usize>(&mut self, root: Id, out: &mut Text<N>) -> Option<()> {
        let mark = self.len;
        let sum = match self.integrate_sum(root) {
            Some(sum) => sum,
            None => {
                // Les termes n'ont peut-être une primitive qu'ensemble.
                self.rollback(mark);
                let whole = self.tidy(root);
                let mut sum = Sum::new();
                let primitive = self.integrate(whole, 0)?;
                self.collect_terms(primitive, false, &mut sum)?;
                sum
            }
        };
        self.write_sum(&sum, out)?;
        if out.as_bytes() == b"0" {
            out.clear();
            return out.push(b"C").then_some(());
        }
        out.push(b"+C").then_some(())
    }

    fn integrate_sum(&mut self, root: Id) -> Option<Sum> {
        let (terms, len) = self.terms(root)?;
        let mut sum = Sum::new();
        for &term in terms[..len].iter().rev() {
            let term = self.tidy(term);
            let primitive = self.integrate(term, 0)?;
            self.collect_terms(primitive, len > 1, &mut sum)?;
        }
        Some(sum)
    }

    pub(crate) fn integrate(&mut self, term: Id, depth: usize) -> Option<Id> {
        let x = self.insert(Node::X);
        if !self.depends_on_x(term) {
            return Some(self.mul(term, x));
        }
        let mut product = self.product(term)?;
        // Les constantes comme 9/2, pi ou ln(10) sortent de l'intégrale.
        if product.coef != (1, 1) {
            let constant = self.insert(Node::Rat(product.coef.0, product.coef.1));
            product.coef = (1, 1);
            let rest = self.build(&product);
            let primitive = self.integrate(rest, depth)?;
            return self.scaled(primitive, constant);
        }
        let is_constant = |f: &&(Id, i32)| !self.depends_on_x(f.0);
        if let Some(&(base, half)) = product.factors[..product.len].iter().find(is_constant) {
            product.push(base, -half)?;
            let rest = self.build(&product);
            let primitive = self.integrate(rest, depth)?;
            let mut constant = Product { coef: (1, 1), factors: [(0, 0); MAX_FACTORS], len: 0 };
            constant.push(base, half)?;
            let constant = self.build(&constant);
            return self.scaled(primitive, constant);
        }
        if let Some(found) = self.substitute(term, &product) {
            return Some(found);
        }
        if let Some(mut poly) = self.exact_polynomial(term, 0) {
            poly.copy_within(..MAX_DEGREE, 1);
            poly[0] = (0, 1);
            for (n, coef) in poly.iter_mut().enumerate().skip(1) {
                *coef = super::rat_mul(*coef, (1, n as i64))?;
            }
            return Some(self.polynomial_node(&poly));
        }
        let parts = self.parts(&product);
        for rule in [Self::waves, Self::logarithms, Self::powers, Self::rational] {
            let mark = self.len;
            let mut basis = Basis::new();
            if rule(self, &parts, &mut basis).is_some() {
                if let Some(found) = self.fit(term, &basis) {
                    return Some(found);
                }
            }
            self.rollback(mark);
        }
        self.expand(&product, depth)
    }

    /// Multiplie chaque terme d'une somme par une constante.
    fn scaled(&mut self, sum: Id, constant: Id) -> Option<Id> {
        let (terms, len) = self.terms(sum)?;
        let mut total = None;
        for &term in terms[..len].iter().rev() {
            let part = self.mul(constant, term);
            total = Some(match total {
                None => part,
                Some(total) => self.insert(Node::Add(total, part)),
            });
        }
        total
    }

    /// Développe un facteur qui est une somme.
    fn expand(&mut self, product: &Product, depth: usize) -> Option<Id> {
        if depth == EXPAND_DEPTH {
            return None;
        }
        let is_sum = |f: &(Id, i32)| f.1 >= 2 && matches!(self.node(f.0), Node::Add(..));
        let i = product.factors[..product.len].iter().position(is_sum)?;
        let mut rest = Product { coef: product.coef, factors: product.factors, len: product.len };
        let sum = rest.factors[i].0;
        rest.push(sum, -2)?;
        let rest = self.build(&rest);
        let (terms, len): ([Id; MAX_TERMS], usize) = self.terms(sum)?;
        let mut total = None;
        for &term in terms[..len].iter().rev() {
            let term = self.mul(term, rest);
            let part = self.integrate(term, depth + 1)?;
            total = Some(match total {
                None => part,
                Some(total) => self.insert(Node::Add(total, part)),
            });
        }
        total
    }

    // --- Recherche des coefficients ---

    /// Combinaison de `basis` dont la dérivée est `target`.
    fn fit(&mut self, target: Id, basis: &Basis) -> Option<Id> {
        let n = basis.len;
        let mut derivatives = [0; MAX_BASIS];
        for (d, &f) in derivatives.iter_mut().zip(&basis.items[..n]) {
            *d = self.derive(f);
        }
        if self.full || n == 0 {
            return None;
        }

        // Une équation par point : somme des coef * f'(x) = target(x).
        let mut rows = [[0.0; MAX_BASIS + 1]; MAX_ROWS];
        let mut count = 0;
        for x in SAMPLES {
            if count == n + EXTRA_ROWS {
                break;
            }
            let x = Num::new(x, 0.0);
            let row = &mut rows[count];
            let mut largest = 0.0f64;
            for (i, cell) in row[..=n].iter_mut().enumerate() {
                let y = self.eval(if i < n { derivatives[i] } else { target }, x);
                let known = y.is_known() && y.error() <= 1e-10 * abs(y.value()).max(1.0);
                *cell = if known { y.value() } else { f64::INFINITY };
                largest = largest.max(abs(*cell));
            }
            if largest > 0.0 && largest < 1e15 {
                row[..=n].iter_mut().for_each(|cell| *cell /= largest);
                count += 1;
            }
        }
        if count < n + EXTRA_ROWS {
            return None;
        }
        let rows = &mut rows[..count];

        // Pivot de Gauss.
        let mut used = 0;
        let mut pivots = [None; MAX_BASIS];
        for column in 0..n {
            let size = |row: &[f64; MAX_BASIS + 1]| abs(row[column]);
            let mut best = used;
            for i in used..count {
                if size(&rows[i]) > size(&rows[best]) {
                    best = i;
                }
            }
            if size(&rows[best]) < TOLERANCE {
                continue; // Fonction inutile : son coefficient reste nul.
            }
            rows.swap(used, best);
            let pivot = rows[used];
            for (_, row) in rows.iter_mut().enumerate().filter(|(i, _)| *i != used) {
                let factor = row[column] / pivot[column];
                for (cell, p) in row[..=n].iter_mut().zip(&pivot) {
                    *cell -= factor * p;
                }
            }
            pivots[column] = Some(used);
            used += 1;
        }
        if rows[used..].iter().any(|row| abs(row[n]) > TOLERANCE) {
            return None;
        }

        let mut total = None;
        for column in 0..n {
            let Some(row) = pivots[column] else { continue };
            let coef = rows[row][n] / rows[row][column];
            let error = FRACTION_GAP * abs(coef).max(0.1);
            let (p, q) = fraction(coef, error, MAX_DENOMINATOR)?;
            if p == 0 {
                continue;
            }
            let coef = self.insert(Node::Rat(p, q));
            let part = self.mul(coef, basis.items[column]);
            total = Some(match total {
                None => part,
                Some(total) => self.insert(Node::Add(total, part)),
            });
        }
        total
    }

    // --- Propositions ---

    /// `u' * u^n`, `u' * exp(u)`, `u' * cos(u)`... pour chaque facteur du terme.
    fn substitute(&mut self, term: Id, product: &Product) -> Option<Id> {
        for &(base, half) in &product.factors[..product.len] {
            if !self.depends_on_x(base) {
                continue;
            }
            for rule in 0..2 {
                let mark = self.len;
                let primitive = match rule {
                    0 => self.outer_primitive(base, half),
                    _ if half == -2 => Some(self.ln_abs(base)),
                    _ => Some(self.half_powers(base, half + 2)),
                };
                if let Some(primitive) = primitive {
                    let mut basis = Basis::new();
                    basis.push(primitive)?;
                    if let Some(found) = self.fit(term, &basis) {
                        return Some(found);
                    }
                }
                self.rollback(mark);
            }
        }
        None
    }

    /// Primitive de `base^(half/2)` par rapport à l'intérieur de la fonction.
    fn outer_primitive(&mut self, base: Id, half: i32) -> Option<Id> {
        match (self.node(base), half) {
            (Node::Exp(_), 2) => Some(base),
            (Node::Sin(u), 2) => Some(self.insert(Node::Cos(u))),
            (Node::Cos(u), 2) => Some(self.insert(Node::Sin(u))),
            (Node::Cos(u), -4) => {
                let sin = self.insert(Node::Sin(u));
                Some(self.div(sin, base))
            }
            (Node::Sin(u), -4) => {
                let cos = self.insert(Node::Cos(u));
                Some(self.div(cos, base))
            }
            (Node::Pow(a, n), 2) if !self.depends_on_x(n) => Some(self.mul(a, base)),
            (Node::Pow(a, _), 2) if !self.depends_on_x(a) => {
                let ln = self.insert(Node::Ln(a));
                Some(self.div(base, ln))
            }
            _ => None,
        }
    }

    fn parts(&self, product: &Product) -> Parts {
        let mut parts = Parts { degree: 0, others: [(0, 0); MAX_FACTORS], len: 0 };
        for &(base, half) in &product.factors[..product.len] {
            if !self.depends_on_x(base) {
                continue;
            }
            match self.polynomial(base) {
                Some((_, degree)) if half > 0 && half % 2 == 0 => {
                    parts.degree += degree * half as usize / 2;
                }
                _ => {
                    parts.others[parts.len] = (base, half);
                    parts.len += 1;
                }
            }
        }
        parts
    }

    /// Polynôme fois exponentielle, sinus et cosinus de fonctions affines.
    fn waves(&mut self, parts: &Parts, basis: &mut Basis) -> Option<()> {
        let one = self.int(1);
        let (mut exp, mut angles, mut waves) = (one, [None; 2], 0);
        let mut tangent = 0;
        for &(base, half) in &parts.others[..parts.len] {
            if let Node::Exp(_) = self.node(base) {
                let power = self.half_powers(base, half);
                exp = self.mul(exp, power);
                continue;
            }
            let (Node::Sin(u) | Node::Cos(u)) = self.node(base) else { return None };
            if half % 2 != 0 || self.polynomial(u)?.1 > 1 {
                return None;
            }
            waves += half / 2;
            tangent += (abs(half as f64) == 4.0) as i32;
            if angles[0].is_none() || angles[0] == Some(u) {
                angles[0] = Some(u);
            } else if angles[1].is_none() || angles[1] == Some(u) {
                angles[1] = Some(u);
            } else {
                return None;
            }
        }
        let x = self.insert(Node::X);
        if waves == 0 && tangent == 2 {
            // tan(u)^2
            let (sin, cos) =
                (self.insert(Node::Sin(angles[0]?)), self.insert(Node::Cos(angles[0]?)));
            basis.push(self.div(sin, cos))?;
            return basis.push(x);
        }
        if waves < 0 || waves > 4 || parts.others[..parts.len].iter().any(|f| f.1 < 0 && waves > 0)
        {
            return None;
        }
        for j in 0..=parts.degree {
            let power = self.half_powers(x, 2 * j as i32);
            let factor = self.mul(power, exp);
            match angles {
                [None, _] => basis.push(factor)?,
                [Some(u), None] => {
                    if waves % 2 == 0 {
                        // sin(u)^2 contient une constante.
                        let constant = if exp == one { self.mul(factor, x) } else { factor };
                        basis.push(constant)?;
                    }
                    for k in (1..=waves as i64).filter(|k| (k - waves as i64) % 2 == 0) {
                        let k = self.int(k);
                        let angle = self.mul(k, u);
                        let angle = self.tidy(angle);
                        for wave in [Node::Sin(angle), Node::Cos(angle)] {
                            let wave = self.insert(wave);
                            basis.push(self.mul(factor, wave))?;
                        }
                    }
                }
                [Some(u), Some(v)] => {
                    if waves != 2 {
                        return None;
                    }
                    for a in [Node::Sin(u), Node::Cos(u)] {
                        for b in [Node::Sin(v), Node::Cos(v)] {
                            let (a, b) = (self.insert(a), self.insert(b));
                            let wave = self.mul(a, b);
                            basis.push(self.mul(factor, wave))?;
                        }
                    }
                }
            }
        }
        Some(())
    }

    /// Polynôme ou puissance de x, fois `ln(ax+b)^m`.
    fn logarithms(&mut self, parts: &Parts, basis: &mut Basis) -> Option<()> {
        let x = self.insert(Node::X);
        let (mut ln, mut power) = (None, 0);
        for &(base, half) in &parts.others[..parts.len] {
            match self.node(base) {
                Node::Ln(u) if ln.is_none() && matches!(half, 2 | 4 | 6) => {
                    ln = Some((base, half / 2, self.polynomial(u)?));
                }
                Node::X => power = half,
                _ => return None,
            }
        }
        let (ln, m, (inside, degree)) = ln?;
        if degree != 1 {
            return None;
        }
        for j in 0..=parts.degree as i32 + 1 {
            // Le terme sans x ne sert que pour ln(ax+b), avec b non nul.
            if j == 0 && (power != 0 || inside[0] == 0.0) {
                continue;
            }
            let factor = self.half_powers(x, power + 2 * j);
            for i in 0..=m {
                if j == 0 && i == 0 {
                    continue;
                }
                let logs = self.half_powers(ln, 2 * i);
                basis.push(self.mul(factor, logs))?;
            }
        }
        Some(())
    }

    /// Polynôme fois une puissance quelconque de `ax+b`, ou `1/sqrt(c-ax^2)`.
    fn powers(&mut self, parts: &Parts, basis: &mut Basis) -> Option<()> {
        let [(u, half)] = parts.others[..parts.len] else { return None };
        let (poly, degree) = self.polynomial(u)?;
        if degree == 1 {
            for j in 0..=parts.degree as i32 {
                let half = half + 2 + 2 * j;
                let part = if half == 0 { self.ln_abs(u) } else { self.half_powers(u, half) };
                basis.push(part)?;
            }
            return Some(());
        }
        if degree != 2 || half != -1 || poly[1] != 0.0 || poly[0] <= 0.0 || poly[2] >= 0.0 {
            return None;
        }
        // arcsin(x*r) / r'
        let (p, q) = fraction(-poly[2] / poly[0], 1e-12, MAX_DENOMINATOR)?;
        let ratio = self.sqrt_of(p, q)?;
        let x = self.insert(Node::X);
        let inside = self.mul(x, ratio);
        let arcsin = self.insert(Node::Asin(inside));
        let (p, q) = fraction(-poly[2], 1e-12, MAX_DENOMINATOR)?;
        let scale = self.sqrt_of(p, q)?;
        basis.push(self.div(arcsin, scale))?;
        basis.push(self.half_powers(u, 1))
    }

    /// Fraction de polynômes dont le dénominateur est un produit de facteurs de
    /// degré 1 ou 2.
    fn rational(&mut self, parts: &Parts, basis: &mut Basis) -> Option<()> {
        let x = self.insert(Node::X);
        let mut below = 0;
        for &(u, half) in &parts.others[..parts.len] {
            let (poly, degree) = self.polynomial(u)?;
            if half % 2 != 0 || half > 0 {
                return None;
            }
            below += degree * (-half / 2) as usize;
            for n in 1..-half / 2 {
                basis.push(self.half_powers(u, -2 * n))?;
            }
            let [c, b, a, ..] = poly;
            let delta = b * b - 4.0 * a * c;
            let root = libm::sqrt(abs(delta));
            let rational = fraction(root, 1e-12 * root, MAX_DENOMINATOR);
            match rational {
                Some(_) if degree == 2 && delta > 0.0 => {
                    // Deux racines rationnelles : ln|x-r| pour chacune.
                    for root in [root, -root] {
                        let r = (-b + root) / (2.0 * a);
                        let (p, q) = fraction(r, 1e-12 * abs(r).max(1.0), MAX_DENOMINATOR)?;
                        let (r, q) = (self.insert(Node::Rat(-p, 1)), self.int(q));
                        let scaled = self.mul(q, x);
                        let factor = if p == 0 { x } else { self.insert(Node::Add(scaled, r)) };
                        basis.push(self.ln_abs(factor))?;
                    }
                }
                _ => basis.push(self.ln_abs(u))?,
            }
            if degree == 2 && delta < 0.0 {
                // arctan((2ax+b)/s) / s, avec s^2 = 4ac-b^2
                let (p, q) = fraction(-delta, 1e-12 * -delta, MAX_DENOMINATOR)?;
                let s = self.sqrt_of(p, q)?;
                let slope = self.derive(u);
                let slope = self.tidy(slope);
                let inside = self.div(slope, s);
                let inside = self.extracted(inside)?;
                let arctan = self.insert(Node::Atan(inside));
                basis.push(self.div(arctan, s))?;
            }
        }
        if below == 0 {
            return None;
        }
        for j in 1..=(parts.degree + 1).saturating_sub(below) {
            basis.push(self.half_powers(x, 2 * j as i32))?;
        }
        Some(())
    }

    // --- Briques ---

    /// `base^(half/2)`
    pub(crate) fn half_powers(&mut self, base: Id, half: i32) -> Id {
        let mut product = Product { coef: (1, 1), factors: [(0, 0); MAX_FACTORS], len: 0 };
        if half != 0 {
            product.factors[0] = (base, half);
            product.len = 1;
        }
        self.build(&product)
    }

    /// `sqrt(p/q)`, sans racine quand elle est rationnelle.
    fn sqrt_of(&mut self, p: i64, q: i64) -> Option<Id> {
        // sqrt(p/q) = sqrt(p*q)/q = r*sqrt(s)/q
        let (mut r, mut s, mut d) = (1i64, p.checked_mul(q)?, 2i64);
        if !(1..=1_000_000).contains(&s) {
            return None;
        }
        while d * d <= s {
            while s % (d * d) == 0 {
                s /= d * d;
                r *= d;
            }
            d += 1;
        }
        let g = gcd(r as u64, q as u64) as i64;
        let coef = self.insert(Node::Rat(r / g, q / g));
        if s == 1 {
            return Some(coef);
        }
        let s = self.int(s);
        let root = self.insert(Node::Sqrt(s));
        Some(self.mul(coef, root))
    }

    /// `ln(u)` si u est toujours positif, `ln(|u|)` sinon.
    fn ln_abs(&mut self, u: Id) -> Id {
        let positive = SAMPLES.iter().all(|&x| {
            let y = self.eval(u, Num::new(x, 0.0));
            !y.is_defined() || y.sign() > 0
        });
        let inside = if positive { u } else { self.insert(Node::Abs(u)) };
        self.insert(Node::Ln(inside))
    }
}
