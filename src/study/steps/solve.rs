//! Étapes d'une équation f(x) = 0 : factorisation, discriminant, ou fonction
//! réciproque.
use super::{abs, number, write_rational, Look, Math, Number, NONE};
use crate::expr::formula::{Rat, RatPoly};
use crate::expr::{rat_add, rat_mul, Id, Node, MAX_DEGREE};
use crate::num::Num;
use crate::study::{Point, Workspace};

const MAX_FOUND: usize = 16;
/// Équations imbriquées, comme `ln(x^2-3)=0`.
const MAX_DEPTH: usize = 3;
/// Plus grande racine entière essayée.
const MAX_TRIAL: i64 = 12;

/// Solutions trouvées en suivant les étapes, à comparer à la réponse.
struct Found {
    items: [f64; MAX_FOUND],
    len: usize,
    /// Les solutions se répètent : `items` n'en contient que quelques-unes.
    periodic: bool,
    /// Équation du second degré : elle a toujours des solutions complexes.
    quadratic: bool,
}

/// Ce que donne `coef * g(u) + constante = 0`.
enum Isolated {
    /// Ce n'est pas la forme de l'équation.
    No,
    /// Déjà résolue, ou sans solution.
    Done,
    /// Il reste à résoudre `u` égal à chaque constante.
    Equal(Id, [Option<Id>; 2]),
}

impl Found {
    fn push(&mut self, x: f64) -> Option<()> {
        if self.items[..self.len].iter().any(|y| abs(x - y) <= 1e-9 * abs(x).max(1.0)) {
            return Some(());
        }
        *self.items.get_mut(self.len)? = x;
        self.len += 1;
        Some(())
    }
}

fn horner(poly: &RatPoly, x: Rat) -> Option<Rat> {
    poly.iter().rev().try_fold((0, 1), |y, &c| rat_add(rat_mul(y, x)?, c))
}

/// Quotient de `poly` par `x - r`, où r est une racine.
pub(super) fn divide(poly: &RatPoly, r: Rat) -> Option<RatPoly> {
    let mut out = [(0, 1); MAX_DEGREE + 1];
    let mut carry = (0, 1);
    for i in (1..=MAX_DEGREE).rev() {
        carry = rat_add(rat_mul(carry, r)?, poly[i])?;
        out[i - 1] = carry;
    }
    Some(out)
}

pub(super) fn degree(poly: &RatPoly) -> usize {
    poly.iter().rposition(|c| c.0 != 0).unwrap_or(0)
}

fn negative((p, q): Rat) -> Rat {
    (-p, q)
}

fn inverse((p, q): Rat) -> Option<Rat> {
    match p {
        0 => None,
        p => Some((q * p.signum(), p.abs())),
    }
}

/// Un nombre dans un calcul : entre parenthèses s'il a un signe ou une barre.
fn operand(r: Rat) -> Number {
    let text = write_rational(r);
    if r.0 >= 0 && r.1 == 1 {
        return text;
    }
    let mut out = Number::new();
    out.push(b"(");
    out.push(text.as_bytes());
    out.push(b")");
    out
}

impl Workspace {
    #[inline(never)]
    pub(super) fn explain_solutions(&mut self, f: Id, answer: &[u8]) -> Option<()> {
        let quadratic = self.exact_poly(f).is_some_and(|poly| degree(&poly) == 2);
        let mut found = Found { items: [0.0; MAX_FOUND], len: 0, periodic: false, quadratic };
        self.explain_zeros(f, &mut found, 0)?;

        // Une étape peut donner une solution où f n'est pas définie.
        let mut len = 0;
        for i in 0..found.len {
            let x = found.items[i];
            if self.is_listed(answer, found.periodic, Point { x, err: 1e-9 }).ok()? {
                found.items[len] = x;
                len += 1;
                continue;
            }
            if self.exprs.eval(f, Num::new(x, 0.0)).is_defined() {
                return None;
            }
            let text = number(Num::new(x, 0.0))?;
            self.steps.plain("À exclure, car f n'y est pas définie :", &[b"x=", text.as_bytes()]);
        }
        if answer == NONE {
            let real = !self.complex_roots.is_empty();
            self.steps.result(if real { "Aucune solution réelle" } else { "Aucune solution" }, &[]);
            if real {
                let roots = self.complex_roots.as_bytes();
                self.steps.result("Dans les complexes : x =", &[roots]);
            }
            return (len == 0).then_some(());
        }
        let count = answer.split(|&c| c == b',').count();
        let general = answer.contains(&b'k');
        if general != found.periodic || !general && count != len {
            return None;
        }
        self.steps.result(if count > 1 { "Solutions : x =" } else { "Solution : x =" }, &[answer]);
        if general {
            self.steps.plain("où k est un entier quelconque", &[]);
        }
        Some(())
    }

    /// Résout `id = 0`.
    #[inline(never)]
    fn explain_zeros(&mut self, id: Id, found: &mut Found, depth: usize) -> Option<()> {
        if depth > MAX_DEPTH || !self.exprs.depends_on_x(id) {
            return None;
        }
        if self.explain_product(id, found, depth)? || self.explain_expanded(id, found)? {
            return Some(());
        }
        match self.explain_isolated(id, found, depth)? {
            Isolated::No => {}
            Isolated::Done => return Some(()),
            Isolated::Equal(u, targets) => {
                for target in targets.into_iter().flatten() {
                    if let Some(rest) = self.explain_equal(u, target, found)? {
                        self.explain_zeros(rest, found, depth + 1)?;
                    }
                }
                return Some(());
            }
        }
        let factored = self.explain_factored(id)?;
        self.explain_product(factored, found, depth)?.then_some(())
    }

    /// Renvoie faux si `id` n'est pas un polynôme.
    #[inline(never)]
    fn explain_expanded(&mut self, id: Id, found: &mut Found) -> Option<bool> {
        let Some(mut poly) = self.exact_poly(id) else { return Some(false) };
        let node = self.exprs.polynomial_node(&poly);
        self.explain_rewriting("On développe :", id, node)?;
        self.explain_polynomial(&mut poly, found).map(|()| true)
    }

    /// Peut-être un produit, une fois tout mis en facteur.
    #[inline(never)]
    fn explain_factored(&mut self, id: Id) -> Option<Id> {
        let factored = self.exprs.simplify(id);
        let factored = self.exprs.tidy(factored);
        self.explain_rewriting("On factorise :", id, factored)?.then_some(factored)
    }

    /// Écrit `to = 0`, sauf si `from` s'écrit pareil : renvoie alors faux.
    #[inline(never)]
    fn explain_rewriting(&mut self, label: &'static str, from: Id, to: Id) -> Option<bool> {
        let after = self.written(to)?;
        if self.written(from)?.as_bytes() == after.as_bytes() {
            return Some(false);
        }
        if !self.is_same(from, after.as_bytes()) {
            return None;
        }
        self.steps.plain(label, &[after.as_bytes(), b"=0"]);
        Some(true)
    }

    // --- Produits et quotients ---

    /// Renvoie faux si `id` n'est pas un produit.
    #[inline(never)]
    fn explain_product(&mut self, id: Id, found: &mut Found, depth: usize) -> Option<bool> {
        let product = self.exprs.product(id)?;
        let factors = &product.factors[..product.len];
        let varying = factors.iter().filter(|f| self.exprs.depends_on_x(f.0));
        let above = varying.clone().filter(|f| f.1 > 0).count();
        let below = varying.count() - above;
        if above + below == 1 && above == 1 {
            // Un seul facteur, à la puissance 1 : rien à séparer, sauf x lui-même.
            let &(base, half) = factors.iter().find(|f| self.exprs.depends_on_x(f.0))?;
            if half == 2 && (matches!(self.exprs.node(base), Node::Add(..)) || base == id) {
                return Some(false);
            }
        }
        if above + below > 1 || below > 0 {
            self.steps.title(
                match (above, below) {
                    (0 | 1, _) => "Un quotient est nul quand son numérateur est nul.",
                    (_, 0) => "Un produit est nul quand un de ses facteurs est nul.",
                    _ => "Il faut qu'un facteur du numérateur soit nul.",
                },
                &[],
            );
        }
        if above == 0 {
            self.steps.plain("Ici, le numérateur n'est jamais nul.", &[]);
        }
        for &(base, half) in factors {
            if half < 0 || !self.exprs.depends_on_x(base) {
                continue;
            }
            let never = match self.exprs.node(base) {
                Node::Exp(_) => true,
                Node::Pow(k, _) => self.constant(k).is_some_and(|k| k.sign() > 0),
                _ => false,
            };
            if self.exprs.node(base) == Node::X {
                let label = if above > 1 { "Un facteur nul :" } else { "Donc" };
                self.steps.plain(label, &[b"x=0"]);
                found.push(0.0)?;
                continue;
            }
            self.explain_factor(base, never)?;
            if !never {
                self.explain_zeros(base, found, depth + 1)?;
            }
        }
        Some(true)
    }

    #[inline(never)]
    fn explain_factor(&mut self, base: Id, never: bool) -> Option<()> {
        let text = self.written(base)?;
        if never {
            self.steps.plain("Une exponentielle n'est jamais nulle :", &[text.as_bytes()]);
        } else {
            self.steps.title("On résout", &[text.as_bytes(), b"=0"]);
        }
        Some(())
    }

    // --- Polynômes ---

    #[inline(never)]
    fn polynomial_text(&mut self, poly: &RatPoly) -> Option<Math> {
        let node = self.exprs.polynomial_node(poly);
        self.written(node)
    }

    #[inline(never)]
    fn explain_polynomial(&mut self, poly: &mut RatPoly, found: &mut Found) -> Option<()> {
        let zero = (0, 1);
        loop {
            let n = degree(poly);
            if n == 0 {
                return None;
            }
            let lonely = poly[1..n].iter().all(|c| c.0 == 0);
            if n == 1 || lonely {
                return self.explain_power(poly, n, found);
            }
            let root = if poly[0] == zero {
                zero
            } else if n == 2 {
                let roots = self.explain_quadratic(poly, b"x")?;
                if roots[0].is_none() && found.quadratic {
                    self.explain_complex_roots(poly)?;
                }
                return roots.into_iter().flatten().try_for_each(|x| found.push(x.value()));
            } else {
                let mut trials = (1..=MAX_TRIAL).flat_map(|r| [(r, 1), (-r, 1)]);
                match trials.find(|&r| horner(poly, r) == Some(zero)) {
                    Some(root) => root,
                    None => return self.explain_square(poly, found),
                }
            };
            let rest = divide(poly, root)?;
            let text = self.polynomial_text(&rest)?;
            if root == zero {
                self.steps.plain("On met x en facteur :", &[b"x*(", text.as_bytes(), b")=0"]);
                self.steps.plain("Une solution est", &[b"x=0"]);
            } else {
                let r = write_rational(root);
                let factor = self.polynomial_text(&{
                    let mut factor = [zero; MAX_DEGREE + 1];
                    (factor[0], factor[1]) = (negative(root), (1, 1));
                    factor
                })?;
                self.steps.plain("En essayant, on trouve la solution", &[b"x=", r.as_bytes()]);
                let parts = [b"(", factor.as_bytes(), b")*(", text.as_bytes(), b")=0"];
                self.steps.plain("Donc on factorise :", &parts);
            }
            found.push(root.0 as f64)?;
            self.steps.title("Il reste à résoudre", &[text.as_bytes(), b"=0"]);
            *poly = rest;
        }
    }

    /// `a*x^n + c = 0`
    #[inline(never)]
    fn explain_power(&mut self, poly: &RatPoly, n: usize, found: &mut Found) -> Option<()> {
        let value = rat_mul(negative(poly[0]), inverse(poly[n])?)?;
        let right = write_rational(value);
        if n == 1 {
            if poly[1] != (1, 1) && poly[0].0 != 0 {
                let (a, b) = (operand(poly[1]), write_rational(negative(poly[0])));
                self.steps.plain("On isole x :", &[a.as_bytes(), b"*x=", b.as_bytes()]);
            }
            self.steps.plain("Donc", &[b"x=", right.as_bytes()]);
            return found.push(value.0 as f64 / value.1 as f64);
        }
        let power = write_rational((n as i64, 1));
        self.steps.plain("On isole :", &[b"x^", power.as_bytes(), b"=", right.as_bytes()]);
        self.explain_root(value, n, found)?;
        if n == 2 && value.0 < 0 && found.quadratic {
            self.explain_complex_roots(poly)?;
        }
        Some(())
    }

    /// `x^n = value`
    #[inline(never)]
    fn explain_root(&mut self, value: Rat, n: usize, found: &mut Found) -> Option<()> {
        let y = value.0 as f64 / value.1 as f64;
        if value.0 == 0 {
            self.steps.plain("Donc", &[b"x=0"]);
            return found.push(0.0);
        }
        if n.is_multiple_of(2) && value.0 < 0 {
            self.steps.plain("Une puissance paire n'est jamais négative : aucune solution.", &[]);
            return Some(());
        }
        let size = match n {
            2 => libm::sqrt(abs(y)),
            3 => libm::cbrt(abs(y)),
            _ => libm::pow(abs(y), 1.0 / n as f64),
        };
        let x = if y < 0.0 { -size } else { size };
        let text = number(Num::new(x, 2e-16 * size))?;
        self.steps.plain("Donc", &[b"x=", text.as_bytes()]);
        found.push(x)?;
        if n.is_multiple_of(2) {
            let text = number(Num::new(-x, 2e-16 * size))?;
            self.steps.plain("ou", &[b"x=", text.as_bytes()]);
            found.push(-x)?;
        }
        Some(())
    }

    /// `a*x^4 + b*x^2 + c = 0`, avec `X = x^2`.
    #[inline(never)]
    fn explain_square(&mut self, poly: &RatPoly, found: &mut Found) -> Option<()> {
        if degree(poly) != 4 || poly[1].0 != 0 || poly[3].0 != 0 {
            return None;
        }
        let mut half = [(0, 1); MAX_DEGREE + 1];
        (half[0], half[1], half[2]) = (poly[0], poly[2], poly[4]);
        self.steps.plain("On pose", &[b"X=x^2"]);
        let squares = self.explain_quadratic(&half, b"X")?;
        for square in squares.into_iter().flatten() {
            let text = number(square)?;
            self.steps.title("On revient à x :", &[b"x^2=", text.as_bytes()]);
            if square.sign() < 0 {
                self.steps.plain("Un carré n'est jamais négatif : aucune solution.", &[]);
                continue;
            }
            for (label, x) in [("Donc", square.sqrt()), ("ou", square.sqrt().neg())] {
                let text = number(x)?;
                self.steps.plain(label, &[b"x=", text.as_bytes()]);
                found.push(x.value())?;
            }
        }
        Some(())
    }

    /// Discriminant puis racines.
    #[inline(never)]
    fn explain_quadratic(&mut self, poly: &RatPoly, name: &[u8]) -> Option<[Option<Num>; 2]> {
        let mut roots = [None; 2];
        let &[c, b, a, ..] = poly;
        let (ta, tb, tc) = (write_rational(a), write_rational(b), write_rational(c));
        self.steps.plain("", &[b"a=", ta.as_bytes(), b",b=", tb.as_bytes(), b",c=", tc.as_bytes()]);
        let square = rat_mul(b, b)?;
        let product = rat_mul((4, 1), rat_mul(a, c)?)?;
        let delta = rat_add(square, negative(product))?;
        let value = write_rational(delta);
        self.steps.rule("Discriminant :", &[b"delta=b^2-4*a*c"]);
        let (oa, ob, oc) = (operand(a), operand(b), operand(c));
        self.steps.plain(
            "",
            &[
                b"delta=",
                ob.as_bytes(),
                b"^2-4*",
                oa.as_bytes(),
                b"*",
                oc.as_bytes(),
                b"=",
                value.as_bytes(),
            ],
        );
        if delta.0 < 0 {
            self.steps.plain("Δ < 0 : aucune solution réelle.", &[]);
            return Some(roots);
        }
        let double = rat_mul((2, 1), a)?;
        let (below, above) = (operand(double), write_rational(negative(b)));
        let ratio = |(p, q): Rat| Num::ratio(p, q);
        if delta.0 == 0 {
            self.steps.plain("Δ = 0 : une seule solution.", &[]);
            let root = write_rational(rat_mul(negative(b), inverse(double)?)?);
            self.steps.plain("", &[name, b"=-b/(2*a)=", root.as_bytes()]);
            roots[0] = Some(ratio(negative(b)).div(ratio(double)));
            return Some(roots);
        }
        self.steps.plain("Δ > 0 : deux solutions.", &[]);
        let root = ratio(delta).sqrt();
        for (i, sign) in [b"-", b"+"].into_iter().enumerate() {
            let signed = if i == 0 { root.neg() } else { root };
            let x = ratio(negative(b)).add(signed).div(ratio(double));
            let text = number(x)?;
            self.steps.rule("", &[name, b"=(-b", sign, b"sqrt(delta))/(2*a)"]);
            let mut plain = Math::new();
            for part in [b"(", above.as_bytes(), sign, b"sqrt(", value.as_bytes(), b"))/"] {
                plain.push(part);
            }
            plain.push(below.as_bytes());
            // Rien à simplifier : inutile de l'écrire deux fois.
            let (equal, text): (&[u8], &[u8]) = match text.as_bytes() {
                same if same == plain.as_bytes() => (b"", b""),
                rounded @ [b'~', ..] => (b"", rounded),
                exact => (b"=", exact),
            };
            self.steps.plain("", &[name, b"=", plain.as_bytes(), equal, text]);
            roots[i] = Some(x);
        }
        Some(roots)
    }

    // --- Une seule fonction de x ---

    /// `coef * g(u) + constante = 0`
    #[inline(never)]
    fn explain_isolated(&mut self, id: Id, found: &mut Found, depth: usize) -> Option<Isolated> {
        let (terms, len) = self.exprs.terms(id)?;
        let (mut left, mut constant) = (None, self.exprs.int(0));
        for &term in terms[..len].iter().rev() {
            if !self.exprs.depends_on_x(term) {
                constant = self.exprs.add(constant, term);
            } else if left.replace(term).is_some() {
                return Some(Isolated::No);
            }
        }
        let left = left?;
        // tan(u) = sin(u)/cos(u)
        let product = self.exprs.product(left)?;
        let mut varying = [(0, 0); 2];
        let mut count = 0;
        for &f in product.factors[..product.len].iter().filter(|f| self.exprs.depends_on_x(f.0)) {
            match varying.get_mut(count) {
                Some(slot) => *slot = f,
                None => return Some(Isolated::No),
            }
            count += 1;
        }
        varying[..count].sort_unstable_by_key(|f| -f.1);
        let node = |i: usize| self.exprs.node(varying[i].0);
        let tangent = match (node(0), node(1), varying[0].1, varying[1].1) {
            (Node::Sin(u), Node::Cos(v), 2, -2) if count == 2 && u == v => Some(u),
            _ => None,
        };
        if count > 1 && tangent.is_none() {
            return Some(Isolated::No);
        }
        let (base, half) = varying[0];
        // g(u), puis sa valeur.
        let g = match (tangent, half) {
            (Some(u), _) => {
                let (sin, cos) = (self.exprs.insert(Node::Sin(u)), self.exprs.insert(Node::Cos(u)));
                self.exprs.div(sin, cos)
            }
            (None, 2) => base,
            (None, 1) => self.exprs.insert(Node::Sqrt(base)),
            (None, -2) => {
                let one = self.exprs.int(1);
                self.exprs.div(one, base)
            }
            _ => return Some(Isolated::No),
        };
        let coef = self.exprs.div(left, g);
        if self.exprs.depends_on_x(coef) {
            return Some(Isolated::No);
        }
        let right = self.exprs.negate(constant);
        let right = self.exprs.div(right, coef);
        let value = self.constant(right)?;
        let (g_text, right_text) = (self.written(g)?, self.written(right)?);
        if depth == 0 || g_text.as_bytes() != self.written(id)?.as_bytes() {
            self.steps.plain("On isole :", &[g_text.as_bytes(), b"=", right_text.as_bytes()]);
        }

        if let Some(u) = tangent {
            return self
                .explain_angle(u, Node::Sin(u), true, value, found)
                .map(|()| Isolated::Done);
        }
        let one = self.exprs.int(1);
        if half == -2 {
            if value.maybe_zero() {
                self.steps.plain("Un inverse n'est jamais nul : aucune solution.", &[]);
                return Some(Isolated::Done);
            }
            let target = self.exprs.div(one, right);
            self.steps.rule("On prend l'inverse :", &[b"1/u=k->u=1/k"]);
            return Some(Isolated::Equal(base, [Some(target), None]));
        }
        if half == 1 {
            if value.sign() < 0 {
                self.steps.plain("Une racine n'est jamais négative : aucune solution.", &[]);
                return Some(Isolated::Done);
            }
            let two = self.exprs.int(2);
            let target = self.exprs.pow(right, two);
            self.steps.rule("On met au carré :", &[b"sqrt(u)=k->u=k^2"]);
            return Some(Isolated::Equal(base, [Some(target), None]));
        }
        match self.exprs.node(base) {
            Node::Exp(u) => {
                if value.sign() <= 0 {
                    self.steps.plain("Une exponentielle est toujours positive :", &[]);
                    self.steps.plain("aucune solution.", &[]);
                    return Some(Isolated::Done);
                }
                let target = match self.exprs.node(right) {
                    Node::Rat(1, 1) => self.exprs.int(0),
                    _ => self.exprs.insert(Node::Ln(right)),
                };
                self.steps.rule("Avec le logarithme :", &[b"exp(u)=k->u=ln(k)"]);
                return Some(Isolated::Equal(u, [Some(target), None]));
            }
            Node::Ln(u) => {
                let target = match self.exprs.node(right) {
                    Node::Rat(0, _) => one,
                    _ => self.exprs.insert(Node::Exp(right)),
                };
                self.steps.rule("Avec l'exponentielle :", &[b"ln(u)=k->u=exp(k)"]);
                return Some(Isolated::Equal(u, [Some(target), None]));
            }
            Node::Abs(u) => {
                if value.sign() < 0 {
                    self.steps.plain("Une valeur absolue n'est jamais négative :", &[]);
                    self.steps.plain("aucune solution.", &[]);
                    return Some(Isolated::Done);
                }
                let other = (value.sign() > 0).then(|| self.exprs.negate(right));
                return Some(Isolated::Equal(u, [Some(right), other]));
            }
            node @ (Node::Sin(u) | Node::Cos(u)) => {
                self.explain_angle(u, node, false, value, found)?;
            }
            _ => return Some(Isolated::No),
        }
        Some(Isolated::Done)
    }

    /// `u = target`, où `target` est une constante. Renvoie ce qui reste à annuler.
    #[inline(never)]
    fn explain_equal(&mut self, u: Id, target: Id, found: &mut Found) -> Option<Option<Id>> {
        let value = self.constant(target)?;
        let (left, right) = (self.written(u)?, self.written(target)?);
        if self.exprs.node(u) == Node::X {
            self.steps.plain("Donc", &[b"x=", right.as_bytes()]);
            return found.push(value.value()).map(|()| None);
        }
        self.steps.title("On résout", &[left.as_bytes(), b"=", right.as_bytes()]);
        let poly = self.exact_poly(u)?;
        if degree(&poly) != 1 {
            let difference = self.minus(u, target);
            let poly = self.exact_poly(difference)?;
            if degree(&poly) == 0 {
                return None;
            }
            let node = self.exprs.polynomial_node(&poly);
            // Sinon, la suite isole x^n directement.
            if poly[1..degree(&poly)].iter().any(|c| c.0 != 0) {
                let text = self.written(node)?;
                self.steps.plain("On regroupe :", &[text.as_bytes(), b"=0"]);
            }
            return Some(Some(node));
        }
        // a*x + b = target
        let shift = self.rational(poly[0]);
        let top = self.minus(target, shift);
        let slope = self.rational(poly[1]);
        let x = self.exprs.div(top, slope);
        let text = self.written(x)?;
        self.steps.plain("Donc", &[b"x=", text.as_bytes()]);
        let x = self.constant(x)?;
        found.push(x.value()).map(|()| None)
    }

    /// `sin(u)`, `cos(u)` ou `tan(u)` égal à `value`, avec u affine.
    #[inline(never)]
    fn explain_angle(
        &mut self,
        u: Id,
        node: Node,
        tangent: bool,
        value: Num,
        found: &mut Found,
    ) -> Option<()> {
        let k = value.value();
        let sine = matches!(node, Node::Sin(_));
        if !tangent && abs(k) > 1.0 + 1e-12 {
            self.steps.plain("Un sinus ou un cosinus reste entre -1 et 1 :", &[]);
            self.steps.plain("aucune solution.", &[]);
            return Some(());
        }
        let half_turn = core::f64::consts::PI;
        let unit = k.clamp(-1.0, 1.0);
        let first = match (tangent, sine) {
            (true, _) => libm::atan(k),
            (_, true) => libm::asin(unit),
            _ => libm::acos(unit),
        };
        let second = if sine { half_turn - first } else { -first };
        let formula: &[u8] = match (tangent, sine) {
            (true, _) => b"tan(u)=tan(a)->u=a+k*pi",
            (_, true) => b"sin(u)=sin(a)->u=a+2*k*pi,u=pi-a+2*k*pi",
            _ => b"cos(u)=cos(a)->u=a+2*k*pi,u=-a+2*k*pi",
        };
        let error = 1e-15;
        let angle = number(Num::new(first, error))?;
        let (poly, degree) = self.exprs.polynomial(u)?;
        if degree != 1 {
            return None;
        }
        let unknown = self.written(u)?;
        self.steps.plain("Un angle qui convient :", &[b"a=", angle.as_bytes()]);
        self.steps.rule("", &[formula]);
        let turn: &[u8] = if tangent { b"k*pi" } else { b"2*k*pi" };
        for (i, a) in [first, second].into_iter().enumerate() {
            // La même solution, à un tour près.
            let double = abs(libm::sin((second - first) / 2.0)) < 1e-9;
            if i == 1 && (tangent || double) {
                break;
            }
            let label = if i == 0 { "Donc" } else { "ou" };
            let text = number(Num::new(a, error))?;
            let (text, plus): (&[u8], &[u8]) =
                if abs(a) < 1e-12 { (b"", b"") } else { (text.as_bytes(), b"+") };
            self.steps.push(Look::Plain, label, &[unknown.as_bytes(), b"=", text, plus, turn]);
            found.push((a - poly[0]) / poly[1])?;
        }
        found.periodic = true;
        if self.exprs.node(u) != Node::X {
            self.steps.plain("Puis on isole x.", &[]);
        }
        Some(())
    }
}
