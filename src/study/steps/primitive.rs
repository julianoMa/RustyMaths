//! Étapes d'une primitive : chaque terme, avec sa forme usuelle ou une intégration
//! par parties.
use super::{write_rational, Math};
use crate::expr::{Id, Node, Product};
use crate::study::{Verdict, Workspace};

/// Intégrations par parties à la suite, pour `x^3*exp(x)`.
const MAX_PARTS: usize = 3;

/// Une forme `u' * g(u)`.
struct Pattern {
    u: Id,
    /// `g(u)`
    outer: Id,
    /// `u' * g(u)` et sa primitive, comme dans un cours.
    formula: &'static [u8],
    /// `g(u)` seul.
    shape: &'static [u8],
    /// Exposant, quand la formule a un `n`.
    power: Option<i32>,
}

impl Workspace {
    #[inline(never)]
    pub(super) fn explain_primitive(&mut self, f: Id, answer: &[u8]) -> Option<()> {
        let whole = self.antiderivative(f)?;
        if answer.strip_suffix(b"+C") != Some(whole.as_bytes()) {
            return None;
        }
        // Un produit de sommes se développe, sauf s'il a une forme connue.
        let (terms, len) = self.exprs.terms(f)?;
        if len > 1 {
            self.steps.plain("On cherche une primitive de chaque terme.", &[]);
        }
        for &term in terms[..len].iter().rev() {
            if len > 1 {
                let text = self.written(term)?;
                self.steps.title("Primitive de", &[text.as_bytes()]);
            } else {
                self.steps.title("Primitive de f(x)", &[]);
            }
            self.explain_term(term, len > 1)?;
        }
        self.steps.result("F(x) =", &[answer]);
        Some(())
    }

    /// `conclude` : écrire aussi la primitive trouvée.
    #[inline(never)]
    fn explain_term(&mut self, term: Id, conclude: bool) -> Option<()> {
        if !self.explain_direct(term)? && !self.explain_parts(term)? {
            // Un polynôme, une fois développé.
            let poly = self.exact_poly(term)?;
            let node = self.exprs.polynomial_node(&poly);
            let text = self.written(node)?;
            self.steps.plain("On développe :", &[text.as_bytes()]);
            self.steps.rule("Puis, pour chaque terme :", &[b"int(x^n)=x^(n+1)/(n+1)"]);
        }
        if conclude {
            let text = self.antiderivative(term)?;
            self.steps.plain("Donc", &[text.as_bytes()]);
        }
        Some(())
    }

    /// Primitive usuelle, ou forme `u' * g(u)`. Renvoie faux pour les autres.
    #[inline(never)]
    fn explain_direct(&mut self, term: Id) -> Option<bool> {
        if !self.exprs.depends_on_x(term) {
            self.steps.rule("Une constante :", &[b"int(k)=k*x"]);
            return Some(true);
        }
        let product = self.exprs.product(term)?;
        let varying = |f: &&(Id, i32)| self.exprs.depends_on_x(f.0);
        let mut factors = product.factors[..product.len].iter().filter(varying);
        let (first, second) = (factors.next().copied()?, factors.next());
        if second.is_none() {
            if let Some(formula) = self.usual_primitive(first.0, first.1) {
                if self.exprs.node(first.0) == Node::X && (first.1 < 0 || first.1 % 2 != 0) {
                    self.explain_exponent(first.1);
                }
                self.steps.rule("Primitive usuelle :", &[formula]);
                return Some(true);
            }
        }
        for i in 0..product.len {
            let (base, half) = product.factors[i];
            if !self.exprs.depends_on_x(base) || self.exprs.node(base) == Node::X {
                continue;
            }
            for inside in [true, false] {
                let mark = self.exprs.mark();
                if let Some(pattern) = self.pattern(base, half, inside) {
                    if self.explain_pattern(term, &pattern)? {
                        return Some(true);
                    }
                }
                self.exprs.rollback(mark);
            }
        }
        Some(false)
    }

    /// Écrit `sqrt(x)` ou `1/x^2` comme une puissance.
    fn explain_exponent(&mut self, half: i32) {
        if half == -2 {
            return;
        }
        let n = if half % 2 == 0 { (half as i64 / 2, 1) } else { (half as i64, 2) };
        let n = write_rational(n);
        let mut text = Math::new();
        let x = self.exprs.insert(Node::X);
        let node = self.exprs.half_powers(x, half);
        if self.exprs.write(node, &mut text, 0).is_some() {
            self.steps.plain("", &[text.as_bytes(), b"=x^(", n.as_bytes(), b")"]);
        }
    }

    /// Formule pour `base^(half/2)`, si c'est une fonction usuelle de x.
    fn usual_primitive(&self, base: Id, half: i32) -> Option<&'static [u8]> {
        let is_x = |u: Id| self.exprs.node(u) == Node::X;
        Some(match (self.exprs.node(base), half) {
            (Node::X, -2) => b"int(1/x)=ln(|x|)",
            (Node::X, _) => b"int(x^n)=x^(n+1)/(n+1)",
            (Node::Exp(u), 2) if is_x(u) => b"int(exp(x))=exp(x)",
            (Node::Sin(u), 2) if is_x(u) => b"int(sin(x))=-cos(x)",
            (Node::Cos(u), 2) if is_x(u) => b"int(cos(x))=sin(x)",
            (Node::Cos(u), -4) if is_x(u) => b"int(1/cos(x)^2)=tan(x)",
            _ => return None,
        })
    }

    /// Forme à essayer pour le facteur `base^(half/2)` : `u` est à l'intérieur de
    /// la fonction, ou est la fonction elle-même.
    fn pattern(&mut self, base: Id, half: i32, inside: bool) -> Option<Pattern> {
        let outer = self.exprs.half_powers(base, half);
        if inside {
            let (u, formula, shape): (_, &[u8], &[u8]) = match (self.exprs.node(base), half) {
                (Node::Exp(u), 2) => (u, b"int(u'*exp(u))=exp(u)", b"exp(u)"),
                (Node::Sin(u), 2) => (u, b"int(u'*sin(u))=-cos(u)", b"sin(u)"),
                (Node::Cos(u), 2) => (u, b"int(u'*cos(u))=sin(u)", b"cos(u)"),
                (Node::Cos(u), -4) => (u, b"int(u'/cos(u)^2)=tan(u)", b"1/cos(u)^2"),
                _ => return None,
            };
            return Some(Pattern { u, outer, formula, shape, power: None });
        }
        let (formula, shape, power): (&[u8], &[u8], _) = match half {
            -2 => (b"int(u'/u)=ln(|u|)", b"1/u", None),
            -1 => (b"int(u'/sqrt(u))=2*sqrt(u)", b"1/sqrt(u)", None),
            1 => (b"int(u'*sqrt(u))=2*u*sqrt(u)/3", b"sqrt(u)", None),
            2 => (b"int(u'*u)=u^2/2", b"u", None),
            n if n % 2 == 0 => (b"int(u'*u^n)=u^(n+1)/(n+1)", b"u^n", Some(n / 2)),
            _ => return None,
        };
        Some(Pattern { u: base, outer, formula, shape, power })
    }

    fn explain_pattern(&mut self, term: Id, pattern: &Pattern) -> Option<bool> {
        let slope = self.exprs.derive(pattern.u);
        let model = self.exprs.mul(slope, pattern.outer);
        let Some(coef) = self.ratio(term, model) else { return Some(false) };
        let (u, slope) = (self.written(pattern.u)?, self.derivative(pattern.u)?);
        self.steps.rule("Forme connue :", &[pattern.formula]);
        self.steps.plain("avec", &[b"u=", u.as_bytes(), b",u'=", slope.as_bytes()]);
        if let Some(n) = pattern.power {
            self.steps.plain("et", &[b"n=", write_rational((n as i64, 1)).as_bytes()]);
        }
        if coef != (1, 1) {
            let (text, coef) = (self.written(term)?, write_rational(coef));
            // u' * 1/u s'écrit u'/u.
            let [before, shape, after]: [&[u8]; 3] = match pattern.shape.strip_prefix(b"1/") {
                Some(shape) => [b"*(u'/", shape, b")"],
                None => [b"*u'*", pattern.shape, b""],
            };
            let parts = [text.as_bytes(), b"=", coef.as_bytes(), before, shape, after];
            self.steps.plain("car", &parts);
        }
        Some(true)
    }

    // --- Intégration par parties ---

    /// Polynôme fois exponentielle, sinus, cosinus ou `ln(x)`. Renvoie faux pour
    /// les autres formes.
    #[inline(never)]
    fn explain_parts(&mut self, term: Id) -> Option<bool> {
        let mut term = term;
        for round in 0..=MAX_PARTS {
            if round > 0 && self.explain_direct(term)? {
                return Some(true);
            }
            let Some((u, dv)) = (round < MAX_PARTS).then(|| self.split_parts(term)).flatten()
            else {
                // Déjà commencé : il faut aller au bout.
                return if round == 0 { Some(false) } else { None };
            };
            let du = self.exprs.derive(u);
            let du = self.exprs.tidy(du);
            let v = self.exprs.integrate(dv, 0)?;
            let v = self.exprs.tidy(v);
            let slope = self.exprs.derive(v);
            if self.compare(dv, slope, dv) != Verdict::Right {
                return None;
            }
            let rest = self.exprs.mul(du, v);
            let rest = self.exprs.tidy(rest);
            let done = self.exprs.mul(u, v);
            self.steps.rule("Intégration par parties :", &[b"int(u*v')=u*v-int(u'*v)"]);
            let (a, b) = (self.written(u)?, self.written(dv)?);
            self.steps.plain("", &[b"u=", a.as_bytes(), b",v'=", b.as_bytes()]);
            let (a, b) = (self.written(du)?, self.written(v)?);
            self.steps.plain("", &[b"u'=", a.as_bytes(), b",v=", b.as_bytes()]);
            let (left, right) = (self.written(done)?, self.written(rest)?);
            self.steps.plain("Donc", &[left.as_bytes(), b"-int(", right.as_bytes(), b")"]);
            self.steps.title("Il reste", &[b"int(", right.as_bytes(), b")"]);
            term = rest;
        }
        None
    }

    /// `u` et `v'` pour une intégration par parties.
    fn split_parts(&mut self, term: Id) -> Option<(Id, Id)> {
        let product = self.exprs.product(term)?;
        let mut poly = Product { coef: product.coef, factors: product.factors, len: 0 };
        let mut wave = None;
        for &(base, half) in &product.factors[..product.len] {
            let polynomial = half > 0 && half % 2 == 0 && self.exprs.polynomial(base).is_some();
            if polynomial || !self.exprs.depends_on_x(base) {
                poly.factors[poly.len] = (base, half);
                poly.len += 1;
            } else if half != 2 || wave.replace(base).is_some() {
                return None;
            }
        }
        let wave = wave?;
        let poly = self.exprs.build(&poly);
        match self.exprs.node(wave) {
            Node::Ln(u) if self.exprs.node(u) == Node::X => Some((wave, poly)),
            Node::Exp(u) | Node::Sin(u) | Node::Cos(u) => {
                let affine = self.exprs.polynomial(u)?.1 == 1;
                (affine && self.exprs.depends_on_x(poly)).then_some((poly, wave))
            }
            _ => None,
        }
    }
}
