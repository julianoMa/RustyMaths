//! Écriture d'une dérivée ou d'une primitive exacte, sous une forme proche de celle d'un cours.
use super::{gcd, rat_add, rat_mul, reduce, Exprs, Id, Node, Product, MAX_DEGREE};
use crate::label::push_int;
use crate::text::Text;

pub(crate) type Rat = (i64, i64);
/// Coefficients exacts, du terme constant au plus haut degré.
pub(crate) type RatPoly = [Rat; MAX_DEGREE + 1];

const ZERO: RatPoly = [(0, 1); MAX_DEGREE + 1];
/// Chaque niveau occupe environ 1 Ko de pile.
const POLY_DEPTH: usize = 8;
const WRITE_DEPTH: usize = 12;
pub(crate) const MAX_TERMS: usize = 24;

/// Somme en cours d'écriture : un polynôme et d'autres termes.
pub(super) struct Sum {
    poly: RatPoly,
    others: [Id; MAX_TERMS],
    len: usize,
}

impl Sum {
    pub(super) fn new() -> Self {
        Self { poly: ZERO, others: [0; MAX_TERMS], len: 0 }
    }
}

impl Exprs {
    /// Écrit la dérivée de `root`. Renvoie `None` si elle ne tient pas dans
    /// `out` ou si le calcul déborde.
    pub fn write_derivative<const N: usize>(&mut self, root: Id, out: &mut Text<N>) -> Option<()> {
        // Terme par terme, pour garder la forme de la somme de départ.
        let (terms, len) = self.terms(root)?;
        let many = len > 1;
        let mut sum = Sum::new();
        for &term in terms[..len].iter().rev() {
            let derivative = self.derive(term);
            let derivative = self.tidy(derivative);
            self.collect_terms(derivative, many, &mut sum)?;
        }
        self.write_sum(&sum, out)
    }

    pub(super) fn collect_terms(&mut self, id: Id, many: bool, sum: &mut Sum) -> Option<()> {
        let (parts, len) = self.terms(id)?;
        for &part in parts[..len].iter().rev() {
            self.collect(part, len > 1 || many, sum)?;
        }
        Some(())
    }

    pub(super) fn write_sum<const N: usize>(&mut self, sum: &Sum, out: &mut Text<N>) -> Option<()> {
        // Le polynôme d'abord, sauf une simple constante : ln(x)+1.
        // De même s'il commence par un signe moins : x*ln(x)-x.
        let poly = self.polynomial_node(&sum.poly);
        let leading = sum.poly.iter().rfind(|c| c.0 != 0);
        let last = matches!(self.node(poly), Node::Rat(..)) || leading.is_some_and(|c| c.0 < 0);
        let mut total = if last { None } else { Some(poly) };
        for &term in &sum.others[..sum.len] {
            total = Some(match total {
                None => term,
                Some(total) => self.insert(Node::Add(total, term)),
            });
        }
        let total = match total {
            Some(total) if !last || self.node(poly) == Node::Rat(0, 1) => total,
            Some(total) => self.insert(Node::Add(total, poly)),
            None => poly,
        };
        out.clear();
        self.write(total, out, 0)?;
        (!self.is_full()).then_some(())
    }

    /// Termes d'une somme, du dernier au premier.
    pub(crate) fn terms(&self, root: Id) -> Option<([Id; MAX_TERMS], usize)> {
        let (mut done, mut len) = ([0; MAX_TERMS], 0);
        let (mut todo, mut waiting) = ([root; MAX_TERMS], 1);
        while waiting > 0 {
            waiting -= 1;
            if let Node::Add(a, b) = self.node(todo[waiting]) {
                todo[waiting] = a;
                *todo.get_mut(waiting + 1)? = b;
                waiting += 2;
            } else {
                *done.get_mut(len)? = todo[waiting];
                len += 1;
            }
        }
        Some((done, len))
    }

    /// Ajoute un terme à la somme, avec ceux qui lui ressemblent. `expand` :
    /// développer les petits polynômes.
    fn collect(&mut self, term: Id, expand: bool, sum: &mut Sum) -> Option<()> {
        let mut product = self.product(term)?;
        if product.coef.0 == 0 {
            return Some(());
        }
        if let Some(poly) = self.exact_polynomial(term, 0).filter(|_| expand) {
            if poly[4..].iter().all(|c| c.0 == 0) {
                for (total, coef) in sum.poly.iter_mut().zip(poly) {
                    *total = rat_add(*total, coef)?;
                }
                return Some(());
            }
        }
        self.extract_contents(&mut product)?;
        let term = self.build(&product);
        let degree = match product.factors[..product.len] {
            [] => Some(0),
            [(base, half)] if half > 0 && half % 2 == 0 && self.node(base) == Node::X => {
                Some(half as usize / 2)
            }
            _ => None,
        };
        if let Some(coef) = degree.and_then(|n| sum.poly.get_mut(n)) {
            *coef = rat_add(*coef, product.coef)?;
            return Some(());
        }
        for i in 0..sum.len {
            let other = self.product(sum.others[i])?;
            if !self.alike(&product, &other) {
                continue;
            }
            let merged = self.add(sum.others[i], term);
            let merged = self.tidy(merged);
            let merged = self.extracted(merged)?;
            sum.len -= 1;
            sum.others.copy_within(i + 1..=sum.len, i);
            // Une somme factorisée reste un seul terme.
            if !matches!(self.node(merged), Node::Rat(0, _)) {
                *sum.others.get_mut(sum.len)? = merged;
                sum.len += 1;
            }
            return Some(());
        }
        *sum.others.get_mut(sum.len)? = term;
        sum.len += 1;
        Some(())
    }

    /// Le terme, où le coefficient commun de chaque somme est en facteur.
    pub(crate) fn extracted(&mut self, term: Id) -> Option<Id> {
        let mut product = self.product(term)?;
        self.extract_contents(&mut product)?;
        Some(self.build(&product))
    }

    /// Met en facteur le coefficient commun de chaque somme du numérateur.
    fn extract_contents(&mut self, product: &mut Product) -> Option<()> {
        for i in 0..product.len {
            let (base, half) = product.factors[i];
            if half != 2 || !matches!(self.node(base), Node::Add(..)) {
                continue;
            }
            let (terms, len) = self.terms(base)?;
            let (mut p, mut q, mut negative) = (0, 1, true);
            for &term in &terms[..len] {
                let coef = self.product(term)?.coef;
                p = gcd(p, coef.0.unsigned_abs());
                q = (q / gcd(q, coef.1 as u64)).checked_mul(coef.1 as u64)?;
                negative &= coef.0 < 0;
            }
            let (p, q) = (i64::try_from(p).ok()?, i64::try_from(q).ok()?);
            let content = (if negative { -p } else { p }, q);
            if content == (1, 1) || p == 0 {
                continue;
            }
            let mut sum = None;
            for &term in terms[..len].iter().rev() {
                let mut part = self.product(term)?;
                part.coef = rat_mul(part.coef, reduce(q as i128, content.0 as i128)?)?;
                let part = self.build(&part);
                sum = Some(match sum {
                    None => part,
                    Some(sum) => self.insert(Node::Add(sum, part)),
                });
            }
            product.coef = rat_mul(product.coef, content)?;
            product.factors[i].0 = sum?;
        }
        Some(())
    }

    /// Mêmes facteurs au coefficient près, ou même exponentielle.
    fn alike(&self, a: &Product, b: &Product) -> bool {
        let same = |f: &(Id, i32)| b.exponent(f.0) == f.1;
        let factors = &a.factors[..a.len];
        a.len == b.len && factors.iter().all(same)
            || factors.iter().any(|f| matches!(self.node(f.0), Node::Exp(_)) && same(f))
    }

    /// Développe et ordonne chaque somme qui est un polynôme.
    pub(crate) fn tidy(&mut self, root: Id) -> Id {
        let set = self.reachable(root);
        for id in (0..=root).filter(|&id| set.contains(id)) {
            let image = |child: Id| self.images[child as usize];
            let result = match self.node(id) {
                Node::Add(a, b) => {
                    let sum = self.add(image(a), image(b));
                    match self.node(sum) {
                        Node::Rat(..) => sum,
                        _ => match self.exact_polynomial(sum, 0) {
                            Some(poly) => self.polynomial_node(&poly),
                            None => sum,
                        },
                    }
                }
                Node::Mul(a, b) => self.mul(image(a), image(b)),
                Node::Div(a, b) => self.div(image(a), image(b)),
                Node::Pow(a, n) => self.pow(image(a), image(n)),
                node => self.insert(node),
            };
            self.images[id as usize] = result;
        }
        self.images[root as usize]
    }

    pub(crate) fn exact_polynomial(&self, id: Id, depth: usize) -> Option<RatPoly> {
        if depth > POLY_DEPTH {
            return None;
        }
        let mut out = ZERO;
        match self.node(id) {
            Node::Rat(p, q) => out[0] = (p, q),
            Node::X => out[1] = (1, 1),
            Node::Add(..) => {
                let (terms, len) = self.terms(id)?;
                for &term in &terms[..len] {
                    let term = self.exact_polynomial(term, depth + 1)?;
                    for (o, t) in out.iter_mut().zip(term) {
                        *o = rat_add(*o, t)?;
                    }
                }
            }
            Node::Mul(a, b) => {
                let a = self.exact_polynomial(a, depth + 1)?;
                out = multiply(&a, &self.exact_polynomial(b, depth + 1)?)?;
            }
            Node::Pow(a, n) => {
                let Node::Rat(n @ 0..=12, 1) = self.node(n) else { return None };
                let base = self.exact_polynomial(a, depth + 1)?;
                out[0] = (1, 1);
                for _ in 0..n {
                    out = multiply(&out, &base)?;
                }
            }
            _ => return None,
        }
        Some(out)
    }

    pub(crate) fn polynomial_node(&mut self, poly: &RatPoly) -> Id {
        let mut sum = None;
        let count = poly.iter().filter(|c| c.0 != 0).count();
        let top = poly.iter().rposition(|c| c.0 != 0).unwrap_or(0);
        let low = poly.iter().position(|c| c.0 != 0).unwrap_or(0);
        // 1-x plutôt que -x+1.
        let reversed = count == 2 && poly[top].0 < 0 && poly[low].0 > 0;
        for i in 0..poly.len() {
            let n = if reversed { i } else { poly.len() - 1 - i };
            if poly[n].0 == 0 {
                continue;
            }
            let x = self.insert(Node::X);
            let mut product = Product { coef: poly[n], factors: [(x, 2 * n as i32); 12], len: 1 };
            if n == 0 {
                product.len = 0;
            }
            let term = self.build(&product);
            sum = Some(match sum {
                None => term,
                Some(sum) => self.insert(Node::Add(sum, term)),
            });
        }
        sum.unwrap_or_else(|| self.int(0))
    }

    // --- Texte ---

    pub(crate) fn write<const N: usize>(
        &self,
        id: Id,
        out: &mut Text<N>,
        depth: usize,
    ) -> Option<()> {
        if depth > WRITE_DEPTH {
            return None;
        }
        let (terms, len) = self.terms(id)?;
        for (i, &term) in terms[..len].iter().rev().enumerate() {
            let product = self.product(term)?;
            if product.coef.0 < 0 {
                push(out, b"-")?;
            } else if i > 0 {
                push(out, b"+")?;
            }
            self.write_product(&product, out, depth)?;
        }
        Some(())
    }

    /// Valeur absolue du coefficient, puis les facteurs.
    fn write_product<const N: usize>(
        &self,
        product: &Product,
        out: &mut Text<N>,
        depth: usize,
    ) -> Option<()> {
        // sin(u)^n / cos(u)^n s'écrit tan(u)^n.
        let mut factors = product.factors;
        let (mut len, mut tangent) = (product.len, None);
        for &(sin, half) in &product.factors[..product.len] {
            let Node::Sin(u) = self.node(sin) else { continue };
            let cos = |f: &&(Id, i32)| f.1 == -half && self.node(f.0) == Node::Cos(u);
            let cos = product.factors[..product.len].iter().find(cos).map(|f| f.0);
            if let (Some(cos), true) = (cos, half > 0 && half % 2 == 0) {
                tangent = Some((u, half / 2));
                len = 0;
                for &f in product.factors[..product.len].iter().filter(|f| f.0 != sin && f.0 != cos)
                {
                    factors[len] = f;
                    len += 1;
                }
                break;
            }
        }
        let factors = &factors[..len];
        let (p, q) = (product.coef.0.checked_abs()?, product.coef.1);
        let count = |side: i32| {
            let halves = factors.iter().map(|f| f.1 * side).filter(|&half| half > 0);
            halves.map(|half| (half > 1) as usize + (half % 2) as usize).sum::<usize>()
        };
        for (side, coef) in [(1, p), (-1, q)] {
            let tangent = tangent.filter(|_| side > 0);
            let count = count(side) + (coef != 1) as usize + tangent.is_some() as usize;
            if side < 0 {
                if count == 0 {
                    break;
                }
                push(out, b"/")?;
            }
            let group = side < 0 && count > 1;
            if group {
                push(out, b"(")?;
            }
            let mut first = true;
            if coef != 1 || count == 0 {
                push_number(coef, out)?;
                first = false;
            }
            for rank in 0..4 {
                for &(base, half) in factors.iter().filter(|f| self.rank(f.0) == rank) {
                    let half = half * side;
                    if half > 1 {
                        separate(&mut first, out)?;
                        self.write_power(base, half / 2, out, depth)?;
                    }
                    if half > 0 && half % 2 == 1 {
                        separate(&mut first, out)?;
                        push(out, b"sqrt(")?;
                        self.write(base, out, depth + 1)?;
                        push(out, b")")?;
                    }
                }
            }
            if let Some((u, n)) = tangent {
                separate(&mut first, out)?;
                push(out, b"tan(")?;
                self.write(u, out, depth + 1)?;
                push(out, b")")?;
                if n != 1 {
                    push(out, b"^")?;
                    push_number(n as i64, out)?;
                }
            }
            if group {
                push(out, b")")?;
            }
        }
        Some(())
    }

    /// Ordre des facteurs : nombres, x, sommes, puis fonctions.
    fn rank(&self, id: Id) -> u8 {
        match self.node(id) {
            Node::Rat(..) | Node::Pi => 0,
            Node::X => 1,
            Node::Add(..) => 2,
            _ => 3,
        }
    }

    fn write_power<const N: usize>(
        &self,
        base: Id,
        n: i32,
        out: &mut Text<N>,
        depth: usize,
    ) -> Option<()> {
        let name: &[u8] = match self.node(base) {
            Node::X => b"x",
            Node::Pi => b"pi",
            Node::Exp(_) => b"exp",
            Node::Ln(_) => b"ln",
            Node::Sin(_) => b"sin",
            Node::Cos(_) => b"cos",
            Node::Atan(_) => b"arctan",
            Node::Asin(_) => b"arcsin",
            Node::Add(..) => b"",
            Node::Abs(u) => {
                push(out, b"|")?;
                self.write(u, out, depth + 1)?;
                push(out, b"|")?;
                if n != 1 {
                    push(out, b"^")?;
                    push_number(n as i64, out)?;
                }
                return Some(());
            }
            Node::Pow(a, exponent) => {
                if n != 1 {
                    push(out, b"(")?;
                }
                let bare = matches!(self.node(a), Node::Rat(0.., 1) | Node::X);
                if !bare {
                    push(out, b"(")?;
                }
                self.write(a, out, depth + 1)?;
                push(out, if bare { b"^" } else { b")^" })?;
                let bare = matches!(self.node(exponent), Node::Rat(0.., 1) | Node::X);
                if !bare {
                    push(out, b"(")?;
                }
                self.write(exponent, out, depth + 1)?;
                if !bare {
                    push(out, b")")?;
                }
                if n == 1 {
                    return Some(());
                }
                push(out, b")^")?;
                return push_number(n as i64, out);
            }
            _ => return None,
        };
        push(out, name)?;
        let inner = match self.node(base) {
            Node::Add(..) => Some(base),
            node => node.children()[0],
        };
        if let Some(inner) = inner {
            push(out, b"(")?;
            self.write(inner, out, depth + 1)?;
            push(out, b")")?;
        }
        if n != 1 {
            push(out, b"^")?;
            push_number(n as i64, out)?;
        }
        Some(())
    }
}

pub(super) fn multiply(a: &RatPoly, b: &RatPoly) -> Option<RatPoly> {
    let mut out = ZERO;
    for (i, &a) in a.iter().enumerate().filter(|(_, a)| a.0 != 0) {
        for (j, &b) in b.iter().enumerate().filter(|(_, b)| b.0 != 0) {
            let coef = out.get_mut(i + j)?;
            *coef = rat_add(*coef, rat_mul(a, b)?)?;
        }
    }
    Some(out)
}

fn push<const N: usize>(out: &mut Text<N>, text: &[u8]) -> Option<()> {
    out.push(text).then_some(())
}

fn push_number<const N: usize>(n: i64, out: &mut Text<N>) -> Option<()> {
    // Au plus 19 chiffres.
    let mut digits = Text::<24>::new();
    push_int(n, &mut digits);
    push(out, digits.as_bytes())
}

fn separate<const N: usize>(first: &mut bool, out: &mut Text<N>) -> Option<()> {
    if core::mem::replace(first, false) {
        Some(())
    } else {
        push(out, b"*")
    }
}
