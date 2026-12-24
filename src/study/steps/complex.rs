//! Calculs avec i : forme algébrique, conjugué, module, argument, puis formes
//! trigonométrique et exponentielle, avec les étapes.
//!
//! Les parties réelle et imaginaire sont des nombres avec leur marge d'erreur, écrits sous
//! leur forme exacte quand `Label` la reconnaît.
use super::{shape, Workspace};
use crate::expr::formula::RatPoly;
use crate::expr::{rat_mul, Id, Node, MAX_NODES};
use crate::label::snap;
use crate::num::Num;
use crate::study::exact::push_value;
use crate::study::{Error, Limit, Mistake};
use crate::text::Text;

/// Plus grand exposant calculé.
const MAX_POWER: i64 = 200;

/// Un nombre complexe écrit, ou un morceau de formule.
type Part = Text<96>;

#[derive(Clone, Copy, Debug)]
struct Complex {
    re: Num,
    im: Num,
}

impl Complex {
    const ONE: Self = Self { re: Num::ONE, im: Num::ZERO };

    fn real(re: Num) -> Self {
        Self { re, im: Num::ZERO }
    }

    fn is_real(self) -> bool {
        self.im.maybe_zero()
    }

    fn is_zero(self) -> bool {
        self.re.maybe_zero() && self.im.maybe_zero()
    }

    /// Oublie les écarts d'arrondi quand la vraie valeur est évidente.
    fn tidy(self) -> Self {
        Self { re: tidy(self.re), im: tidy(self.im) }
    }

    fn add(self, other: Self) -> Self {
        Self { re: self.re.add(other.re), im: self.im.add(other.im) }.tidy()
    }

    fn mul(self, other: Self) -> Self {
        let re = self.re.mul(other.re).add(self.im.mul(other.im).neg());
        let im = self.re.mul(other.im).add(self.im.mul(other.re));
        Self { re, im }.tidy()
    }

    fn conjugate(self) -> Self {
        Self { im: self.im.neg(), ..self }
    }

    fn square_modulus(self) -> Num {
        tidy(self.re.mul(self.re).add(self.im.mul(self.im)))
    }

    fn div(self, other: Self) -> Self {
        let (above, below) = (self.mul(other.conjugate()), other.square_modulus());
        Self { re: above.re.div(below), im: above.im.div(below) }.tidy()
    }

    fn powi(self, n: i64) -> Self {
        let power = (0..n.abs()).fold(Self::ONE, |power, _| power.mul(self));
        if n < 0 {
            Self::ONE.div(power)
        } else {
            power
        }
    }

    fn modulus(self) -> Num {
        match (self.re.maybe_zero(), self.im.maybe_zero()) {
            (true, _) => self.im.abs(),
            (_, true) => self.re.abs(),
            _ => tidy(self.square_modulus().sqrt()),
        }
    }

    /// Dans ]-pi ; pi], pour un nombre qui n'est pas nul.
    fn argument(self) -> Num {
        let half = Num::new(core::f64::consts::FRAC_PI_2, 1e-16);
        if self.re.maybe_zero() {
            return if self.im.sign() < 0 { half.neg() } else { half };
        }
        let angle = if self.is_real() { Num::ZERO } else { self.im.div(self.re).atan() };
        match (self.re.sign() > 0, self.im.sign() < 0) {
            (true, _) => angle,
            (false, true) => angle.add(half.neg()).add(half.neg()),
            (false, false) => angle.add(half).add(half),
        }
    }
}

fn tidy(y: Num) -> Num {
    if y.maybe_zero() && y.error() < 1e-9 {
        return Num::ZERO;
    }
    snap(y.value(), y.error()).unwrap_or(y)
}

/// Écrit un nombre sans le signe d'arrondi ; faux dans `exact` s'il est arrondi.
fn real(y: Num, exact: &mut bool) -> Result<Part, Error> {
    let mut text = Part::new();
    if push_value(y, &mut text)? {
        return Ok(text);
    }
    *exact = false;
    let mut out = Part::new();
    out.push(&text.as_bytes()[1..]);
    Ok(out)
}

fn join(parts: &[&[u8]]) -> Result<Part, Error> {
    let mut out = Part::new();
    parts.iter().all(|part| out.push(part)).then_some(out).ok_or(Error::TooLong)
}

/// `text * i`, comme `-3*i/2` ou `i*sqrt(3)/2`.
fn times_i(text: &[u8]) -> Result<Part, Error> {
    if shape(text).sum {
        return join(&[b"i*(", text, b")"]);
    }
    let (sign, body): (&[u8], &[u8]) = match text {
        [b'-', body @ ..] => (b"-", body),
        _ => (b"", text),
    };
    let digit = |i: usize| match body[i] {
        b'0'..=b'9' | b'.' => true,
        b'E' => i > 0,
        b'-' => i > 0 && body[i - 1] == b'E',
        _ => false,
    };
    let len = (0..body.len()).take_while(|&i| digit(i)).count();
    let (number, rest) = body.split_at(len);
    match number {
        b"" => join(&[sign, b"i*", rest]),
        b"1" => join(&[sign, b"i", rest]),
        _ => join(&[sign, number, b"*i", rest]),
    }
}

/// Forme algébrique.
fn algebraic(z: Complex, exact: &mut bool) -> Result<Part, Error> {
    let re = real(z.re, exact)?;
    if z.is_real() {
        return Ok(re);
    }
    let im = times_i(real(z.im, exact)?.as_bytes())?;
    if z.re.maybe_zero() {
        return Ok(im);
    }
    let plus: &[u8] = if im.as_bytes().starts_with(b"-") { b"" } else { b"+" };
    join(&[re.as_bytes(), plus, im.as_bytes()])
}

/// Entre parenthèses pour un produit, s'il en faut.
fn factor(text: Part) -> Result<Part, Error> {
    let shape = shape(text.as_bytes());
    match shape.sum || shape.negative {
        true => join(&[b"(", text.as_bytes(), b")"]),
        false => Ok(text),
    }
}

/// Entre parenthèses pour une puissance, s'il en faut.
fn base(text: Part) -> Result<Part, Error> {
    let shape = shape(text.as_bytes());
    match shape.sum || shape.negative || shape.product || shape.quotient || shape.power {
        true => join(&[b"(", text.as_bytes(), b")"]),
        false => Ok(text),
    }
}

/// `=` ou `~`, selon que la suite est exacte.
fn equal(exact: bool) -> &'static [u8] {
    if exact {
        b"="
    } else {
        b"~"
    }
}

impl Workspace {
    /// La faute d'un calcul avec i, s'il y en a une.
    pub fn complex_mistake(&mut self, text: &[u8]) -> Option<Mistake> {
        let error = self.exprs.parse_complex(text).err()?;
        Some(Mistake { at: error.at as usize, message: error.message() })
    }

    /// Calcule `text`, où `i` est l'unité imaginaire. Tout est dans `steps`. La mémoire
    /// doit venir d'être initialisée.
    #[inline(never)]
    pub fn complex(&mut self, text: &[u8]) -> Result<(), Error> {
        self.steps.clear();
        let root = self.exprs.parse_complex(text).map_err(|_| Error::Syntax)?;
        // Chaque valeur prend deux places dans `limits`, qui ne sert pas ici.
        if self.exprs.is_full() || 2 * root as usize + 1 >= MAX_NODES {
            return Err(Error::TooLong);
        }
        let set = self.exprs.reachable(root);
        for id in (0..=root).filter(|&id| set.contains(id)) {
            let z = self.complex_node(id)?;
            for y in [z.re, z.im] {
                if !y.is_defined() {
                    return Err(Error::Domain);
                }
                if !y.is_known() || !y.value().is_finite() {
                    return Err(Error::Unsure);
                }
            }
            self.keep(id, z);
        }
        let z = self.kept(root);
        self.explain_forms(z)?;
        if self.steps.full {
            return Err(Error::TooLong);
        }
        Ok(())
    }

    fn keep(&mut self, id: Id, z: Complex) {
        let at = 2 * id as usize;
        (self.limits[at], self.limits[at + 1]) = (Limit::Number(z.re), Limit::Number(z.im));
    }

    fn kept(&self, id: Id) -> Complex {
        let at = 2 * id as usize;
        match (self.limits[at], self.limits[at + 1]) {
            (Limit::Number(re), Limit::Number(im)) => Complex { re, im },
            _ => Complex::real(Num::UNKNOWN),
        }
    }

    /// Valeur d'un nœud d'après celles de ses enfants, avec l'étape qui y mène.
    #[inline(never)]
    fn complex_node(&mut self, id: Id) -> Result<Complex, Error> {
        let node = self.exprs.node(id);
        // Les autres fonctions ne s'appliquent ici qu'aux réels.
        let real = |z: Complex, f: fn(Num) -> Num| match z.is_real() {
            true => Ok(Complex::real(f(z.re)).tidy()),
            false => Err(Error::Domain),
        };
        let z = match node {
            Node::Rat(p, q) => Complex::real(Num::ratio(p, q)),
            Node::Pi => Complex::real(Num::new(core::f64::consts::PI, 1.3e-16)),
            // La lettre i.
            Node::Constant => Complex { re: Num::ZERO, im: Num::ONE },
            Node::X => return Err(Error::Domain),
            Node::Add(a, b) => {
                let (a, b) = (self.kept(a), self.kept(b));
                let z = a.add(b);
                if !a.is_real() && !b.is_real() {
                    self.explain_add(a, b, z)?;
                }
                z
            }
            Node::Mul(a, b) => {
                let (a, b) = (self.kept(a), self.kept(b));
                let z = a.mul(b);
                if !a.is_real() && !b.is_real() {
                    self.explain_mul(a, b, z)?;
                }
                z
            }
            Node::Div(a, b) => {
                let (a, b) = (self.kept(a), self.kept(b));
                if b.is_zero() {
                    return Err(Error::Zero);
                }
                let z = a.div(b);
                if !b.is_real() {
                    self.explain_div(a, b, z)?;
                }
                z
            }
            Node::Pow(a, n) => {
                let (a, exponent) = (self.kept(a), self.kept(n));
                match self.exprs.node(n) {
                    Node::Rat(n, 1) => {
                        if n < 0 && a.is_zero() {
                            return Err(Error::Zero);
                        }
                        if a.is_real() {
                            return Ok(Complex::real(a.re.powi(n)).tidy());
                        }
                        if n.abs() > MAX_POWER {
                            return Err(Error::TooLong);
                        }
                        let z = a.powi(n);
                        self.explain_pow(a, n, z)?;
                        z
                    }
                    _ if a.is_real() && exponent.is_real() => {
                        Complex::real(a.re.pow(exponent.re)).tidy()
                    }
                    _ => return Err(Error::Domain),
                }
            }
            Node::Exp(a) => {
                let a = self.kept(a);
                let size = a.re.exp();
                let z = Complex { re: size.mul(a.im.cos()), im: size.mul(a.im.sin()) }.tidy();
                if !a.is_real() {
                    self.explain_exp(a, z)?;
                }
                z
            }
            Node::Abs(a) => Complex::real(self.kept(a).modulus()),
            Node::Ln(a) => real(self.kept(a), Num::ln)?,
            Node::Sqrt(a) => real(self.kept(a), Num::sqrt)?,
            Node::Sin(a) => real(self.kept(a), Num::sin)?,
            Node::Cos(a) => real(self.kept(a), Num::cos)?,
            Node::Atan(a) => real(self.kept(a), Num::atan)?,
            Node::Asin(a) => real(self.kept(a), Num::asin)?,
            Node::Sign(_) => return Err(Error::Domain),
        };
        Ok(z)
    }

    // --- Étapes ---

    /// Le résultat d'une étape.
    fn push_step(&mut self, label: &'static str, z: Complex) -> Result<(), Error> {
        let mut exact = true;
        let text = algebraic(z, &mut exact)?;
        self.steps.plain(label, &[equal(exact), text.as_bytes()]);
        Ok(())
    }

    /// Titre avec deux nombres séparés par `sign`.
    #[inline(never)]
    fn push_title(
        &mut self,
        label: &'static str,
        a: Complex,
        sign: &[u8],
        b: Complex,
    ) -> Result<(), Error> {
        let a = factor(algebraic(a, &mut true)?)?;
        let b = factor(algebraic(b, &mut true)?)?;
        // Un produit au dénominateur garde ses parenthèses.
        let group = sign == b"/" && shape(b.as_bytes()).product;
        let (open, close): (&[u8], &[u8]) = if group { (b"(", b")") } else { (b"", b"") };
        self.steps.title(label, &[a.as_bytes(), sign, open, b.as_bytes(), close]);
        Ok(())
    }

    #[inline(never)]
    fn explain_add(&mut self, a: Complex, b: Complex, z: Complex) -> Result<(), Error> {
        self.push_title("On ajoute", a, b"+", b)?;
        if !a.re.maybe_zero() || !b.re.maybe_zero() {
            let exact = &mut true;
            let (c, d) = (real(a.re, exact)?, factor(real(b.re, exact)?)?);
            let (e, f) = (real(a.im, exact)?, factor(real(b.im, exact)?)?);
            let [c, d, e, f] = [&c, &d, &e, &f].map(|t| t.as_bytes());
            self.steps.plain("", &[equal(*exact), b"(", c, b"+", d, b")+i*(", e, b"+", f, b")"]);
        }
        self.push_step("", z)
    }

    #[inline(never)]
    fn explain_mul(&mut self, a: Complex, b: Complex, z: Complex) -> Result<(), Error> {
        self.push_title("On multiplie", a, b"*", b)?;
        self.steps.rule("On développe, avec", &[b"i^2=-1"]);
        if !a.re.maybe_zero() && !b.re.maybe_zero() {
            let exact = &mut true;
            let (c, d) = (factor(real(a.re, exact)?)?, factor(real(a.im, exact)?)?);
            let (e, f) = (factor(real(b.re, exact)?)?, factor(real(b.im, exact)?)?);
            let [c, d, e, f] = [&c, &d, &e, &f].map(|t| t.as_bytes());
            let re: [&[u8]; 8] = [equal(*exact), b"(", c, b"*", e, b"-", d, b"*"];
            let im: [&[u8]; 9] = [f, b")+i*(", c, b"*", f, b"+", d, b"*", e];
            let mut parts: [&[u8]; 18] = [b")"; 18];
            parts[..8].copy_from_slice(&re);
            parts[8..17].copy_from_slice(&im);
            self.steps.plain("", &parts);
        }
        self.push_step("", z)
    }

    #[inline(never)]
    fn explain_div(&mut self, a: Complex, b: Complex, z: Complex) -> Result<(), Error> {
        self.push_title("On divise", a, b"/", b)?;
        let conjugate = b.conjugate();
        let text = algebraic(conjugate, &mut true)?;
        let label = "On multiplie en haut et en bas par le conjugué :";
        self.steps.rule(label, &[text.as_bytes()]);
        self.explain_square_modulus("En bas :", b, false)?;

        let exact = &mut true;
        let left = factor(algebraic(a, exact)?)?;
        let right = factor(text)?;
        let above = algebraic(a.mul(conjugate), exact)?;
        let parts = [left.as_bytes(), b"*", right.as_bytes(), equal(*exact), above.as_bytes()];
        self.steps.plain("En haut :", &parts);
        self.push_step("Donc", z)
    }

    /// `a^2+b^2=` valeur, ou sa racine carrée.
    #[inline(never)]
    fn explain_square_modulus(
        &mut self,
        label: &'static str,
        z: Complex,
        root: bool,
    ) -> Result<(), Error> {
        let exact = &mut true;
        let a = base(real(z.re, exact)?)?;
        let b = base(real(z.im, exact)?)?;
        let value = real(if root { z.modulus() } else { z.square_modulus() }, exact)?;
        let (open, close): (&[u8], &[u8]) = if root { (b"|z|=sqrt(", b")") } else { (b"", b"") };
        let (a, b, equal) = (a.as_bytes(), b.as_bytes(), equal(*exact));
        self.steps.plain(label, &[open, a, b"^2+", b, b"^2", close, equal, value.as_bytes()]);
        Ok(())
    }

    #[inline(never)]
    fn explain_pow(&mut self, a: Complex, n: i64, z: Complex) -> Result<(), Error> {
        let mut power = Part::new();
        crate::label::push_int(n, &mut power);
        let text = base(algebraic(a, &mut true)?)?;
        self.steps.title("On calcule", &[text.as_bytes(), b"^", power.as_bytes()]);
        if n == 2 {
            if !a.re.maybe_zero() {
                self.steps.rule("", &[b"(a+i*b)^2=a^2-b^2+2*i*a*b"]);
            }
        } else {
            let exact = &mut true;
            let (r, t) = (real(a.modulus(), exact)?, real(a.argument(), exact)?);
            // Sans angle exact, on multiplie simplement.
            if *exact && !a.re.maybe_zero() {
                self.steps.rule("", &[b"(r*exp(i*t))^n=r^n*exp(i*n*t)"]);
                self.steps.plain("Ici", &[b"r=", r.as_bytes(), b",t=", t.as_bytes()]);
            }
        }
        self.push_step("", z)
    }

    #[inline(never)]
    fn explain_exp(&mut self, a: Complex, z: Complex) -> Result<(), Error> {
        let text = algebraic(a, &mut true)?;
        self.steps.title("On calcule", &[b"exp(", text.as_bytes(), b")"]);
        self.steps.rule("", &[b"exp(i*t)=cos(t)+i*sin(t)"]);
        let angle = real(a.im, &mut true)?;
        for (name, y) in [(&b"cos("[..], a.im.cos()), (b"sin(", a.im.sin())] {
            let exact = &mut true;
            let y = real(tidy(y), exact)?;
            self.steps.plain("", &[name, angle.as_bytes(), b")", equal(*exact), y.as_bytes()]);
        }
        self.push_step("Donc", z)
    }

    /// Toutes les écritures du résultat.
    #[inline(never)]
    fn explain_forms(&mut self, z: Complex) -> Result<(), Error> {
        let exact = &mut true;
        let text = algebraic(z, exact)?;
        self.steps.result("Forme algébrique :", &[b"z", equal(*exact), text.as_bytes()]);
        let text = algebraic(z.conjugate(), &mut true)?;
        self.steps.plain("Conjugué :", &[text.as_bytes()]);

        self.steps.title("Module et argument", &[]);
        if z.re.maybe_zero() || z.is_real() {
            let exact = &mut true;
            let r = real(z.modulus(), exact)?;
            self.steps.plain("", &[b"|z|", equal(*exact), r.as_bytes()]);
        } else {
            self.explain_square_modulus("", z, true)?;
        }
        if z.is_zero() {
            self.steps.plain("0 n'a pas d'argument.", &[]);
            return Ok(());
        }
        self.explain_argument(z)?;
        self.explain_polar(z)
    }

    #[inline(never)]
    fn explain_argument(&mut self, z: Complex) -> Result<(), Error> {
        self.steps.rule("On cherche t avec", &[b"cos(t)=a/|z|,sin(t)=b/|z|"]);
        let r = z.modulus();
        for (name, y) in [(&b"cos(t)"[..], z.re), (b"sin(t)", z.im)] {
            let exact = &mut true;
            let y = real(tidy(y.div(r)), exact)?;
            self.steps.plain("", &[name, equal(*exact), y.as_bytes()]);
        }
        let exact = &mut true;
        let t = real(z.argument(), exact)?;
        self.steps.plain("Donc arg(z) :", &[b"t", equal(*exact), t.as_bytes()]);
        Ok(())
    }

    #[inline(never)]
    fn explain_polar(&mut self, z: Complex) -> Result<(), Error> {
        let exact = &mut true;
        let r = factor(real(z.modulus(), exact)?)?;
        let t = real(z.argument(), exact)?;
        let one = r.as_bytes() == b"1";
        let (r, times): (&[u8], &[u8]) = if one { (b"", b"") } else { (r.as_bytes(), b"*") };
        let (open, close): (&[u8], &[u8]) = if one { (b"", b"") } else { (b"(", b")") };
        let (t, equal) = (t.as_bytes(), equal(*exact));
        let parts = [b"z", equal, r, times, open, b"cos(", t, b")+i*sin(", t, b")", close];
        self.steps.result("Forme trigonométrique :", &parts);
        let angle = if t == b"0" { join(&[b"i*0"])? } else { times_i(t)? };
        let parts = [b"z", equal, r, times, b"exp(", angle.as_bytes(), b")"];
        self.steps.result("Forme exponentielle :", &parts);
        Ok(())
    }

    // --- Équations du second degré ---

    /// Les deux racines conjuguées de `a*x^2+b*x+c`, quand le discriminant est négatif.
    /// Elles s'ajoutent à `complex_roots`.
    #[inline(never)]
    pub(super) fn explain_complex_roots(&mut self, poly: &RatPoly) -> Option<()> {
        let &[c, b, a, ..] = poly;
        let ratio = |r: (i64, i64)| Num::ratio(r.0, r.1);
        let product = ratio(rat_mul((4, 1), rat_mul(a, c)?)?);
        let delta = ratio(rat_mul(b, b)?).add(product.neg());
        let double = ratio(rat_mul((2, 1), a)?);
        let half = delta.abs().sqrt().div(double.abs());
        let re = ratio(b).neg().div(double);

        self.steps.title("Dans les complexes", &[]);
        if b.0 != 0 {
            self.steps.rule("Deux solutions :", &[b"x=(-b-i*sqrt(-delta))/(2*a)"]);
            self.steps.rule("et", &[b"x=(-b+i*sqrt(-delta))/(2*a)"]);
        }
        for im in [half.neg(), half] {
            let exact = &mut true;
            let text = algebraic(Complex { re, im }.tidy(), exact).ok()?;
            self.steps.plain("", &[b"x", equal(*exact), text.as_bytes()]);
            let roots = &mut self.complex_roots;
            let sign: &[u8] = if *exact { b"" } else { b"~" };
            let done = (roots.is_empty() || roots.push(b","))
                && roots.push(sign)
                && roots.push(text.as_bytes());
            done.then_some(())?;
        }
        Some(())
    }
}
