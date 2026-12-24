//! Étapes d'une dérivée : chaque morceau, du plus petit au plus grand, avec la
//! règle utilisée.
use super::{fill, Look, Math};
use crate::expr::{Id, Node, NodeSet};
use crate::study::Workspace;

/// Une règle de dérivation. `U` et `V` sont les dérivées de `u` et `v`.
struct Rule {
    name: &'static str,
    /// Comme dans un cours.
    formula: &'static [u8],
    /// La dérivée, à remplir.
    applied: &'static [u8],
}

const fn rule(name: &'static str, formula: &'static [u8], applied: &'static [u8]) -> Rule {
    Rule { name, formula, applied }
}

static SCALE: Rule = rule("Constante fois fonction :", b"(k*u)'=k*u'", b"k*U");
static DIVIDE: Rule = rule("Fonction sur constante :", b"(u/k)'=u'/k", b"U/k");
static PRODUCT: Rule = rule("Produit :", b"(u*v)'=u'*v+u*v'", b"U*v+u*V");
static QUOTIENT: Rule = rule("Quotient :", b"(u/v)'=(u'*v-u*v')/v^2", b"(U*v-u*V)/v^2");
static ONE_OVER: Rule = rule("Inverse :", b"(1/u)'=-u'/u^2", b"-U/u^2");
static INVERSE: Rule = rule("Inverse :", b"(k/u)'=-k*u'/u^2", b"-k*U/u^2");
static SQUARE: Rule = rule("Carré :", b"(u^2)'=2*u'*u", b"2*U*u");
static POWER: Rule = rule("Puissance :", b"(u^n)'=n*u'*u^(n-1)", b"n*U*u^m");
static EXP: Rule = rule("Exponentielle :", b"(exp(u))'=u'*exp(u)", b"U*exp(u)");
static LN: Rule = rule("Logarithme :", b"(ln(u))'=u'/u", b"U/u");
static SQRT: Rule = rule("Racine :", b"(sqrt(u))'=u'/(2*sqrt(u))", b"U/(2*sqrt(u))");
static SIN: Rule = rule("Sinus :", b"(sin(u))'=u'*cos(u)", b"U*cos(u)");
static COS: Rule = rule("Cosinus :", b"(cos(u))'=-u'*sin(u)", b"-U*sin(u)");
static TAN: Rule = rule("Tangente :", b"(tan(u))'=u'/cos(u)^2", b"U/cos(u)^2");
static ATAN: Rule = rule("Arctangente :", b"(arctan(u))'=u'/(1+u^2)", b"U/(1+u^2)");
static ASIN: Rule = rule("Arcsinus :", b"(arcsin(u))'=u'/sqrt(1-u^2)", b"U/sqrt(1-u^2)");
static BASE: Rule = rule("Exposant variable :", b"(k^u)'=u'*ln(k)*k^u", b"U*ln(k)*k^u");
static BOTH: Rule =
    rule("Car u^v = exp(v·ln(u)) :", b"(u^v)'=(v'*ln(u)+v*u'/u)*u^v", b"(V*ln(u)+v*U/u)*u^v");

/// Façon de dériver une expression.
enum Form {
    /// Dérivée à connaître, comme celle de `3x^2` ou de `ln(x)`.
    Usual,
    Sum,
    /// Une règle, la fonction `u`, et `v`, `k` ou `n`.
    Rule(&'static Rule, Id, Option<(u8, Id)>),
}

impl Workspace {
    #[inline(never)]
    pub(super) fn explain_derivative(&mut self, f: Id, answer: &[u8]) -> Option<()> {
        if self.derivative(f)?.as_bytes() != answer {
            return None;
        }
        // Les morceaux qui demandent une règle. Un nœud vient toujours après ses
        // enfants : les parcourir dans l'ordre va du plus petit au plus grand.
        let mut needed = NodeSet::new();
        needed.insert(f);
        for id in (0..=f).rev() {
            if !needed.contains(id) {
                continue;
            }
            match self.form(id)? {
                Form::Usual => {}
                Form::Sum => {
                    let (terms, len) = self.exprs.terms(id)?;
                    terms[..len].iter().for_each(|&term| needed.insert(term));
                }
                Form::Rule(_, u, other) => {
                    needed.insert(u);
                    if let Some((b'v', v)) = other {
                        needed.insert(v);
                    }
                }
            }
        }
        for id in (0..=f).filter(|&id| needed.contains(id)) {
            let form = self.form(id)?;
            if id != f && matches!(form, Form::Usual) {
                continue;
            }
            if id == f {
                self.steps.title("Dérivée de f(x)", &[]);
            } else {
                let text = self.written(id)?;
                self.steps.title("Dérivée de", &[text.as_bytes()]);
            }
            match form {
                Form::Rule(rule, u, other) => self.explain_rule(id, rule, u, other, id == f)?,
                _ => self.explain_terms(id, matches!(form, Form::Sum))?,
            }
        }
        self.steps.result("f'(x) =", &[answer]);
        Some(())
    }

    /// Dérivée connue, ou somme.
    fn explain_terms(&mut self, id: Id, sum: bool) -> Option<()> {
        if !self.exprs.depends_on_x(id) {
            self.steps.plain("Une constante a pour dérivée 0.", &[]);
            return Some(());
        }
        let (terms, len) = self.exprs.terms(id)?;
        let has_power = terms[..len].iter().any(|&term| {
            self.exprs.product(term).is_some_and(|p| {
                let x = |f: &(Id, i32)| self.exprs.node(f.0) == Node::X && f.1 != 2;
                p.factors[..p.len].iter().any(x) && p.len == 1
            }) || matches!(self.exprs.node(term), Node::Pow(a, _) if self.exprs.node(a) == Node::X)
        });
        if has_power {
            self.steps.rule("Puissance :", &[b"(x^n)'=n*x^(n-1)"]);
        }
        if len > 1 || sum {
            self.steps.plain("On dérive chaque terme :", &[]);
        } else {
            self.steps.plain("Dérivée usuelle :", &[]);
        }
        for &term in terms[..len].iter().rev() {
            let (text, derivative) = (self.written(term)?, self.derivative(term)?);
            self.steps.plain("", &[b"(", text.as_bytes(), b")'=", derivative.as_bytes()]);
        }
        Some(())
    }

    fn explain_rule(
        &mut self,
        id: Id,
        rule: &'static Rule,
        u: Id,
        other: Option<(u8, Id)>,
        last: bool,
    ) -> Option<()> {
        self.steps.rule(rule.name, &[rule.formula]);
        let (text, derivative) = (self.written(u)?, self.derivative(u)?);
        if !self.is_same(u, text.as_bytes()) {
            return None;
        }
        self.steps.plain("", &[b"u=", text.as_bytes(), b",u'=", derivative.as_bytes()]);

        let (mut second, mut second_derivative) = (Math::new(), Math::new());
        let name = other.map_or(b'k', |o| o.0);
        if let Some((_, v)) = other {
            second = self.written(v)?;
            if name == b'v' {
                second_derivative = self.derivative(v)?;
                let parts = [b"v=", second.as_bytes(), b",v'=", second_derivative.as_bytes()];
                self.steps.plain("", &parts);
            } else {
                // L'exposant `m` de la formule remplie est `n-1`.
                if name == b'n' {
                    let one = self.exprs.int(1);
                    let less = self.minus(v, one);
                    second_derivative = self.written(less)?;
                }
                self.steps.plain("", &[&[name], b"=", second.as_bytes()]);
            }
        }
        let applied = fill(
            rule.applied,
            &[
                (b'u', text.as_bytes()),
                (b'U', derivative.as_bytes()),
                (name, second.as_bytes()),
                (if name == b'n' { b'm' } else { b'V' }, second_derivative.as_bytes()),
            ],
        )?;
        if !self.is_derivative(id, applied.as_bytes()) {
            return None;
        }
        self.steps.plain("Donc", &[applied.as_bytes()]);
        if !last {
            let simple = self.derivative(id)?;
            if simple.as_bytes() != applied.as_bytes() {
                self.steps.push(Look::Plain, "On simplifie :", &[simple.as_bytes()]);
            }
        }
        Some(())
    }

    fn form(&self, id: Id) -> Option<Form> {
        let e = &self.exprs;
        if self.is_usual(id) {
            return Some(Form::Usual);
        }
        let varies = |id: Id| e.depends_on_x(id);
        let one = |rule, u| Some(Form::Rule(rule, u, None));
        let two = |rule, u, name, v| Some(Form::Rule(rule, u, Some((name, v))));
        match e.node(id) {
            Node::Add(..) => Some(Form::Sum),
            Node::Mul(k, u) | Node::Mul(u, k) if !varies(k) => two(&SCALE, u, b'k', k),
            Node::Mul(u, v) => two(&PRODUCT, u, b'v', v),
            Node::Div(u, k) if !varies(k) => two(&DIVIDE, u, b'k', k),
            Node::Div(k, u) if e.node(k) == Node::Rat(1, 1) => one(&ONE_OVER, u),
            Node::Div(k, u) if !varies(k) => two(&INVERSE, u, b'k', k),
            Node::Div(a, b) => match (e.node(a), e.node(b)) {
                (Node::Sin(u), Node::Cos(v)) if u == v => one(&TAN, u),
                _ => two(&QUOTIENT, a, b'v', b),
            },
            Node::Pow(u, n) if e.node(n) == Node::Rat(2, 1) => one(&SQUARE, u),
            Node::Pow(u, n) if !varies(n) => two(&POWER, u, b'n', n),
            Node::Pow(k, u) if !varies(k) => two(&BASE, u, b'k', k),
            Node::Pow(u, v) => two(&BOTH, u, b'v', v),
            Node::Exp(u) => one(&EXP, u),
            Node::Ln(u) => one(&LN, u),
            Node::Sqrt(u) => one(&SQRT, u),
            Node::Sin(u) => one(&SIN, u),
            Node::Cos(u) => one(&COS, u),
            Node::Atan(u) => one(&ATAN, u),
            Node::Asin(u) => one(&ASIN, u),
            _ => None,
        }
    }

    /// Constante, somme de puissances de x, ou fonction usuelle de x.
    fn is_usual(&self, id: Id) -> bool {
        let e = &self.exprs;
        if !e.depends_on_x(id) {
            return true;
        }
        let is_x = |id: Id| e.node(id) == Node::X;
        if let Node::Div(a, b) = e.node(id) {
            if let (Node::Sin(u), Node::Cos(v)) = (e.node(a), e.node(b)) {
                return u == v && is_x(u);
            }
        }
        // x^(1/3) et 2^x
        if let Node::Pow(a, n) = e.node(id) {
            if is_x(a) && !e.depends_on_x(n) || is_x(n) && !e.depends_on_x(a) {
                return true;
            }
        }
        let Some((terms, len)) = e.terms(id) else { return false };
        terms[..len].iter().all(|&term| {
            let Some(product) = e.product(term) else { return false };
            let mut varying = product.factors[..product.len].iter().filter(|f| e.depends_on_x(f.0));
            match (varying.next(), varying.next()) {
                (None, _) => len > 1,
                (Some(&(base, half)), None) => match e.node(base) {
                    Node::X => true,
                    Node::Exp(u) | Node::Ln(u) | Node::Sin(u) | Node::Cos(u) => {
                        len == 1 && half == 2 && is_x(u)
                    }
                    Node::Atan(u) | Node::Asin(u) => len == 1 && half == 2 && is_x(u),
                    _ => false,
                },
                _ => false,
            }
        })
    }
}
