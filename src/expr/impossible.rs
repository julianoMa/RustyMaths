//! Fonctions dont la primitive ne s'écrit pas avec les fonctions usuelles.
//!
//! On ne l'affirme que pour des formes où c'est un théorème, avec des coefficients
//! rationnels exacts. `None` veut dire que la forme n'est pas reconnue.
use super::formula::{multiply, RatPoly};
use super::{rat_add, rat_mul, Exprs, Id, Node, Product, MAX_DEGREE};

type Rat = (i64, i64);
/// Partie réelle et partie imaginaire.
type Complex = [Rat; 2];

/// Exposants de x acceptés : de `-SHIFT` à `SHIFT`.
const SHIFT: i32 = MAX_DEGREE as i32;
const SIZE: usize = 2 * MAX_DEGREE + 1;

const NIL: Complex = [(0, 1); 2];

fn is_nil(c: Complex) -> bool {
    c[0].0 == 0 && c[1].0 == 0
}

fn negated((p, q): Rat) -> Rat {
    (-p, q)
}

fn add(a: Complex, b: Complex) -> Option<Complex> {
    Some([rat_add(a[0], b[0])?, rat_add(a[1], b[1])?])
}

fn mul(a: Complex, b: Complex) -> Option<Complex> {
    Some([
        rat_add(rat_mul(a[0], b[0])?, negated(rat_mul(a[1], b[1])?))?,
        rat_add(rat_mul(a[0], b[1])?, rat_mul(a[1], b[0])?)?,
    ])
}

/// `a/b`, avec `b` non nul.
fn div(a: Complex, b: Complex) -> Option<Complex> {
    let size = rat_add(rat_mul(b[0], b[0])?, rat_mul(b[1], b[1])?)?;
    let top = mul(a, [b[0], negated(b[1])])?;
    let inverse = (size.1, size.0);
    Some([rat_mul(top[0], inverse)?, rat_mul(top[1], inverse)?])
}

/// Somme de `c*x^n`, où n peut être négatif.
#[derive(Clone, Copy)]
struct Laurent([Complex; SIZE]);

impl Laurent {
    const ZERO: Self = Self([NIL; SIZE]);

    fn one() -> Self {
        let mut one = Self::ZERO;
        one.0[SHIFT as usize] = [(1, 1), (0, 1)];
        one
    }

    fn get(&self, n: i32) -> Complex {
        usize::try_from(n + SHIFT).ok().and_then(|i| self.0.get(i).copied()).unwrap_or(NIL)
    }

    /// Ajoute `c*x^n`.
    fn add_term(&mut self, n: i32, c: Complex) -> Option<()> {
        if is_nil(c) {
            return Some(());
        }
        let slot = self.0.get_mut(usize::try_from(n + SHIFT).ok()?)?;
        *slot = add(*slot, c)?;
        Some(())
    }

    /// Exposants et coefficients non nuls, dans l'ordre.
    fn terms(&self) -> impl DoubleEndedIterator<Item = (i32, Complex)> + '_ {
        (-SHIFT..=SHIFT).map(|n| (n, self.get(n))).filter(|t| !is_nil(t.1))
    }

    fn low(&self) -> Option<i32> {
        self.terms().next().map(|t| t.0)
    }

    fn high(&self) -> Option<i32> {
        self.terms().next_back().map(|t| t.0)
    }

    /// Ajoute `factor * other`.
    fn add_scaled(&mut self, other: &Self, factor: Complex) -> Option<()> {
        for (n, c) in other.terms() {
            self.add_term(n, mul(c, factor)?)?;
        }
        Some(())
    }

    fn times(&self, other: &Self) -> Option<Self> {
        let mut out = Self::ZERO;
        for (n, a) in self.terms() {
            for (m, b) in other.terms() {
                out.add_term(n + m, mul(a, b)?)?;
            }
        }
        Some(out)
    }

    fn derivative(&self) -> Option<Self> {
        let mut out = Self::ZERO;
        for (n, c) in self.terms() {
            out.add_term(n - 1, mul(c, [(n as i64, 1), (0, 1)])?)?;
        }
        Some(out)
    }
}

/// Le polynôme `poly(x + shift)`.
fn shifted(poly: &RatPoly, shift: Rat) -> Option<RatPoly> {
    let mut out = *poly;
    for start in 0..out.len() {
        for i in (start..out.len() - 1).rev() {
            out[i] = rat_add(out[i], rat_mul(out[i + 1], shift)?)?;
        }
    }
    Some(out)
}

/// `f*exp(g)`, où `slope` est g' non nulle, a-t-elle une primitive usuelle ?
///
/// Théorème de Liouville : seulement si `h' + h*g' = f` pour une fraction rationnelle h.
/// Les pôles de h ne peuvent être qu'en 0, et son terme extrême se lit sur celui de f :
/// il n'y a donc qu'un candidat, qu'on construit terme par terme.
fn has_exp_primitive(f: &Laurent, slope: &Laurent) -> Option<bool> {
    let (Some(low), Some(high)) = (f.low(), f.high()) else { return Some(true) };
    let (first, last) = (slope.low()?, slope.high()?);
    // g' n'a pas de terme en 1/x : son plus haut degré est positif, ou le plus bas est < -1.
    let down = last >= 0;
    let lead = slope.get(if down { last } else { first });
    let end = |edge: i32| if first < -1 { edge - first } else { (edge + 1).min(0) };
    let (mut n, step, stop) =
        if down { (high - last, -1, end(low)) } else { (low - first, 1, (high + 1).max(0)) };
    let mut rest = *f;
    while if down { n >= stop } else { n <= stop } {
        let c = rest.get(n + if down { last } else { first });
        if !is_nil(c) {
            let c = div(c, lead)?;
            let minus = [negated(c[0]), negated(c[1])];
            rest.add_term(n - 1, mul(minus, [(n as i64, 1), (0, 1)])?)?;
            for (m, s) in slope.terms() {
                rest.add_term(n + m, mul(minus, s)?)?;
            }
        }
        n += step;
    }
    Some(rest.low().is_none())
}

impl Exprs {
    /// Vrai s'il est démontré que `root` n'a pas de primitive usuelle.
    #[inline(never)]
    pub(crate) fn has_no_primitive(&mut self, root: Id) -> bool {
        let Some((terms, len)) = self.terms(root) else { return false };
        // Une somme : un seul terme doit poser problème, car plusieurs peuvent se compenser.
        let (mut hard, mut count) = (None, 0);
        for &term in &terms[..len] {
            let mark = self.len;
            let term = self.tidy(term);
            if self.integrate(term, 0).is_some() {
                self.rollback(mark);
            } else {
                hard = Some(term);
                count += 1;
            }
        }
        if count > 1 {
            // Ensemble, ils sont peut-être un seul produit.
            hard = Some(self.tidy(root));
        }
        let Some(term) = hard else { return false };
        let answer = self.is_impossible(term);
        !self.full && answer == Some(true)
    }

    fn is_impossible(&mut self, term: Id) -> Option<bool> {
        let mut product = self.product(term)?;
        // Un facteur constant ne change rien.
        let mut i = 0;
        while i < product.len {
            if self.depends_on_x(product.factors[i].0) {
                i += 1;
            } else {
                product.len -= 1;
                product.factors[i] = product.factors[product.len];
            }
        }
        // Dans cet ordre : chaque forme en exclut d'autres.
        self.power_of_x(&product)
            .or_else(|| self.binomial(&product))
            .or_else(|| self.over_ln(&product))
            .or_else(|| self.times_ln(&product))
            .or_else(|| self.over_wave(&product))
            .or_else(|| self.exponential(&product))
    }

    /// x^x.
    fn power_of_x(&self, product: &Product) -> Option<bool> {
        let &[(base, 2)] = &product.factors[..product.len] else { return None };
        let Node::Pow(a, n) = self.node(base) else { return None };
        (self.node(a) == Node::X && self.node(n) == Node::X).then_some(true)
    }

    /// `x^m * (a*x^n+b)^p` : d'après Tchebychev, il faut que p, (m+1)/n ou leur somme
    /// soit un entier.
    fn binomial(&self, product: &Product) -> Option<bool> {
        let mut m = (0, 1);
        let mut found = None;
        for &(base, half) in &product.factors[..product.len] {
            let (base, power) = match self.node(base) {
                Node::Pow(a, n) => match self.node(n) {
                    Node::Rat(p, q) => (a, rat_mul((p, q), (half as i64, 2))?),
                    _ => return None,
                },
                _ => (base, rat_mul((1, 1), (half as i64, 2))?),
            };
            if self.node(base) == Node::X {
                m = rat_add(m, power)?;
            } else if found.replace((base, power)).is_some() {
                return None;
            }
        }
        let (base, p) = found?;
        let poly = self.exact_polynomial(base, 0)?;
        let n = poly.iter().rposition(|c| c.0 != 0)?;
        if n == 0 || poly[0].0 == 0 || poly[1..n].iter().any(|c| c.0 != 0) {
            return None;
        }
        let r = rat_mul(rat_add(m, (1, 1))?, (1, n as i64))?;
        Some([p, r, rat_add(p, r)?].iter().all(|r| r.1 != 1))
    }

    /// Polynôme en x et 1/x divisé par une puissance de `ln(c*x^n)`. Avec `x = e^t`,
    /// chaque terme devient `e^(k*t)/t^m`, sans primitive usuelle si k n'est pas nul.
    fn over_ln(&self, product: &Product) -> Option<bool> {
        let is_ln = |f: &&(Id, i32)| matches!(self.node(f.0), Node::Ln(_));
        let &(ln, half) = product.factors[..product.len].iter().find(is_ln)?;
        let Node::Ln(u) = self.node(ln) else { return None };
        if half > 0 || half % 2 != 0 || self.laurent(u)?.terms().count() != 1 {
            return None;
        }
        let f = self.rational_part(product, ln)?;
        let hard = f.terms().any(|(n, _)| n != -1);
        Some(hard)
    }

    /// `p*ln(u)/(a*x+b)^k`, où p et u sont des polynômes. D'après Liouville, il faut que
    /// `p/(a*x+b)^k - c*u'/u` soit une dérivée de fraction, donc sans résidu : ou bien le
    /// premier n'en a pas, ou bien u n'a pas d'autre racine que `-b/a`.
    fn times_ln(&self, product: &Product) -> Option<bool> {
        let mut top: RatPoly = [(0, 1); MAX_DEGREE + 1];
        top[0] = (1, 1);
        let mut found = (None, None);
        for &(base, half) in &product.factors[..product.len] {
            if half % 2 != 0 {
                return None;
            }
            match self.node(base) {
                Node::Ln(u) if half == 2 => {
                    if found.0.replace(self.exact_polynomial(u, 0)?).is_some() {
                        return None;
                    }
                }
                _ if half < 0 => {
                    if found.1.replace((self.exact_polynomial(base, 0)?, -half / 2)).is_some() {
                        return None;
                    }
                }
                _ => {
                    let poly = self.exact_polynomial(base, 0)?;
                    for _ in 0..half / 2 {
                        top = multiply(&top, &poly)?;
                    }
                }
            }
        }
        let (u, (below, k)) = (found.0?, found.1?);
        if below[1].0 == 0 || below[2..].iter().any(|c| c.0 != 0) {
            return None;
        }
        let inverse =
            if below[1].0 > 0 { (below[1].1, below[1].0) } else { (-below[1].1, -below[1].0) };
        let root = negated(rat_mul(below[0], inverse)?);
        // Développés en puissances de `x - root`.
        let (top, u) = (shifted(&top, root)?, shifted(&u, root)?);
        let residue = top.get(k as usize - 1).is_some_and(|c| c.0 != 0);
        // u a une autre racine, réelle ou complexe, s'il a plusieurs termes.
        let other_root = u.iter().filter(|c| c.0 != 0).count() > 1;
        Some(residue && other_root)
    }

    /// Polynôme f en x et 1/x multiplié par `tan(v)`, `1/tan(v)`, `1/cos(v)` ou `1/sin(v)`.
    /// Une fraction de `e^(iv)` à pôles simples, dont les résidus sont proportionnels à
    /// `f/v'` : la primitive n'est usuelle que si ce rapport est constant.
    fn over_wave(&self, product: &Product) -> Option<bool> {
        let factors = &product.factors[..product.len];
        let wave = |id: Id| match self.node(id) {
            Node::Sin(v) => Some((v, true)),
            Node::Cos(v) => Some((v, false)),
            _ => None,
        };
        let &(below, _) = factors.iter().find(|f| f.1 == -2 && wave(f.0).is_some())?;
        let (v, is_sin) = wave(below)?;
        let mut f = Laurent::one();
        for &(base, half) in factors.iter().filter(|f| f.0 != below) {
            match wave(base) {
                Some((u, other)) if u == v && other != is_sin && half == 2 => {}
                Some(_) => return None,
                None => f = f.times(&self.laurent_power(base, half)?)?,
            }
        }
        let slope = self.laurent(v)?.derivative()?;
        // f/v' est-il constant ?
        let n = slope.high()?;
        let ratio = div(f.get(n), slope.get(n))?;
        f.add_scaled(&slope, [negated(ratio[0]), negated(ratio[1])])?;
        Some(f.low().is_some())
    }

    /// `f * exp(u) * sin(v)`, ou l'un des deux seulement : `f * exp(u+iv)`, ou sa partie
    /// imaginaire.
    fn exponential(&self, product: &Product) -> Option<bool> {
        let (mut f, mut g) = (Laurent::one(), Laurent::ZERO);
        let mut wave = false;
        for &(base, half) in &product.factors[..product.len] {
            match self.node(base) {
                Node::Exp(u) => {
                    let scale = rat_mul((1, 1), (half as i64, 2))?;
                    g.add_scaled(&self.laurent(u)?, [scale, (0, 1)])?;
                }
                Node::Sin(v) | Node::Cos(v) if half == 2 && !wave => {
                    wave = true;
                    g.add_scaled(&self.laurent(v)?, [(0, 1), (1, 1)])?;
                }
                _ => f = f.times(&self.laurent_power(base, half)?)?,
            }
        }
        has_exp_primitive(&f, &g.derivative()?).map(|usual| !usual)
    }

    // --- Polynômes en x et 1/x ---

    /// Le produit des facteurs autres que `except`.
    fn rational_part(&self, product: &Product, except: Id) -> Option<Laurent> {
        let mut out = Laurent::one();
        for &(base, half) in product.factors[..product.len].iter().filter(|f| f.0 != except) {
            out = out.times(&self.laurent_power(base, half)?)?;
        }
        Some(out)
    }

    /// `base^(half/2)`.
    fn laurent_power(&self, base: Id, half: i32) -> Option<Laurent> {
        if half % 2 != 0 || half.abs() > 2 * SHIFT {
            return None;
        }
        let poly = self.exact_polynomial(base, 0)?;
        let mut factor = Laurent::ZERO;
        for (n, &c) in poly.iter().enumerate() {
            factor.add_term(n as i32, [c, (0, 1)])?;
        }
        if half < 0 {
            // Seul `1/(c*x^n)` convient.
            let (n, c) = factor.terms().next()?;
            if factor.high() != Some(n) {
                return None;
            }
            factor = Laurent::ZERO;
            factor.add_term(-n, div([(1, 1), (0, 1)], c)?)?;
        }
        let mut out = Laurent::one();
        for _ in 0..half.abs() / 2 {
            out = out.times(&factor)?;
        }
        Some(out)
    }

    fn laurent(&self, id: Id) -> Option<Laurent> {
        if self.exact_polynomial(id, 0).is_some() {
            return self.laurent_power(id, 2);
        }
        let mut out = Laurent::ZERO;
        let (terms, len) = self.terms(id)?;
        for &term in &terms[..len] {
            let product = self.product(term)?;
            let mut part = Laurent::one();
            for &(base, half) in &product.factors[..product.len] {
                part = part.times(&self.laurent_power(base, half)?)?;
            }
            out.add_scaled(&part, [product.coef, (0, 1)])?;
        }
        Some(out)
    }
}
