//! Expressions en x : lecture, dérivation, simplification et évaluation.
//!
//! Les nœuds sont rangés dans un tableau fixe, sans doublon, et un nœud vient
//! toujours après ses enfants : parcourir le tableau suffit, sans récursion.
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;

use crate::num::Num;

pub(crate) mod formula;
mod impossible;
mod integral;

pub const MAX_NODES: usize = 700;
const MAX_DEPTH: usize = 16;
const MAX_FACTORS: usize = 12;
/// Degré maximal reconnu comme polynôme.
pub const MAX_DEGREE: usize = 12;
/// Nombre d'opérations entre deux appels de `stop` : environ un centième de seconde.
const STOP_PERIOD: usize = 1000;

pub type Id = u16;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Node {
    /// Fraction irréductible, de dénominateur positif.
    Rat(i64, i64),
    Pi,
    /// La constante d'intégration : sa valeur est inconnue. Dans un calcul complexe, i.
    Constant,
    X,
    Add(Id, Id),
    Mul(Id, Id),
    Div(Id, Id),
    Pow(Id, Id),
    Exp(Id),
    Ln(Id),
    Sqrt(Id),
    Sin(Id),
    Cos(Id),
    Atan(Id),
    Asin(Id),
    Abs(Id),
    Sign(Id),
}

impl Node {
    pub fn children(self) -> [Option<Id>; 2] {
        match self {
            Node::Rat(..) | Node::Pi | Node::Constant | Node::X => [None, None],
            Node::Add(a, b) | Node::Mul(a, b) | Node::Div(a, b) | Node::Pow(a, b) => {
                [Some(a), Some(b)]
            }
            Node::Exp(a)
            | Node::Ln(a)
            | Node::Sqrt(a)
            | Node::Sin(a)
            | Node::Cos(a)
            | Node::Atan(a)
            | Node::Asin(a)
            | Node::Abs(a)
            | Node::Sign(a) => [Some(a), None],
        }
    }
}

/// Ensemble de nœuds.
#[derive(Clone, Copy)]
pub struct NodeSet([u32; MAX_NODES.div_ceil(32)]);

impl NodeSet {
    pub fn contains(&self, id: Id) -> bool {
        self.0[id as usize / 32] >> (id % 32) & 1 != 0
    }

    pub(crate) const fn new() -> Self {
        Self([0; MAX_NODES.div_ceil(32)])
    }

    pub(crate) fn insert(&mut self, id: Id) {
        self.0[id as usize / 32] |= 1 << (id % 32);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// Le texte s'arrête trop tôt.
    End,
    /// Un signe sans rien à sa gauche ou à sa droite.
    Missing,
    /// `()`
    Empty,
    Unopened,
    Comma,
    Infinity,
    /// Un nombre avec deux points, un point tout seul, ou trop de chiffres.
    Dots,
    Digit,
    Long,
    /// Trop de parenthèses imbriquées.
    Deep,
    /// Un x où il n'en faut pas.
    Letter,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SyntaxError {
    /// Position dans le texte.
    pub at: u8,
    pub why: Why,
}

/// Coefficients d'un polynôme, du terme constant au plus haut degré.
pub type Poly = [f64; MAX_DEGREE + 1];

pub struct Exprs {
    nodes: [Node; MAX_NODES],
    len: usize,
    /// Le tableau a débordé : les résultats ne valent plus rien.
    full: bool,
    /// Valeurs calculées par la dernière évaluation.
    values: [Num; MAX_NODES],
    /// Nœuds à calculer, dans l'ordre, pour évaluer `order_root`.
    order: [Id; MAX_NODES],
    order_len: usize,
    order_root: Option<Id>,
    /// Demande d'arrêt, réponse reçue, et opérations faites depuis le dernier appel.
    stop: fn() -> bool,
    stopped: bool,
    work: usize,
    /// x est un entier : une puissance d'exposant entier a un sens pour toute base.
    whole: bool,
    /// Image de chaque nœud pendant une dérivation ou une simplification.
    images: [Id; MAX_NODES],
}

/// Produit `coef * f1^(n1/2) * f2^(n2/2) * ...`
pub(crate) struct Product {
    pub coef: (i64, i64),
    pub factors: [(Id, i32); MAX_FACTORS],
    pub len: usize,
}

impl Product {
    /// Multiplie par `base^(half/2)`.
    fn push(&mut self, base: Id, half: i32) -> Option<()> {
        if half == 0 {
            return Some(());
        }
        for i in 0..self.len {
            if self.factors[i].0 == base {
                self.factors[i].1 += half;
                if self.factors[i].1 == 0 {
                    self.len -= 1;
                    self.factors[i] = self.factors[self.len];
                }
                return Some(());
            }
        }
        *self.factors.get_mut(self.len)? = (base, half);
        self.len += 1;
        Some(())
    }

    fn exponent(&self, base: Id) -> i32 {
        self.factors[..self.len].iter().find(|f| f.0 == base).map_or(0, |f| f.1)
    }
}

pub(crate) fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Fraction réduite, si elle tient dans des i64.
fn reduce(p: i128, q: i128) -> Option<(i64, i64)> {
    if q == 0 {
        return None;
    }
    let (p, q) = if q < 0 { (-p, -q) } else { (p, q) };
    // Assez court pour des i64 dans la grande majorité des cas.
    let (p, q) = (i64::try_from(p).ok()?, i64::try_from(q).ok()?);
    let g = gcd(p.unsigned_abs(), q as u64).max(1) as i64;
    Some((p / g, q / g))
}

pub(crate) fn rat_mul(a: (i64, i64), b: (i64, i64)) -> Option<(i64, i64)> {
    reduce(a.0 as i128 * b.0 as i128, a.1 as i128 * b.1 as i128)
}

pub(crate) fn rat_add(a: (i64, i64), b: (i64, i64)) -> Option<(i64, i64)> {
    reduce(a.0 as i128 * b.1 as i128 + b.0 as i128 * a.1 as i128, a.1 as i128 * b.1 as i128)
}

impl Exprs {
    /// Initialise sur place : la structure est trop grosse pour la pile.
    pub fn init(slot: &mut MaybeUninit<Self>) -> &mut Self {
        let p = slot.as_mut_ptr();
        // SAFETY: chaque champ est écrit avant de rendre la référence.
        unsafe {
            for i in 0..MAX_NODES {
                addr_of_mut!((*p).nodes[i]).write(Node::X);
                addr_of_mut!((*p).values[i]).write(Num::ZERO);
                addr_of_mut!((*p).order[i]).write(0);
                addr_of_mut!((*p).images[i]).write(0);
            }
            addr_of_mut!((*p).len).write(0);
            addr_of_mut!((*p).full).write(false);
            addr_of_mut!((*p).order_len).write(0);
            addr_of_mut!((*p).order_root).write(None);
            addr_of_mut!((*p).stop).write(|| false);
            addr_of_mut!((*p).stopped).write(false);
            addr_of_mut!((*p).work).write(0);
            addr_of_mut!((*p).whole).write(false);
            &mut *p
        }
    }

    /// Nombre de nœuds, à rendre à `rollback`.
    pub(crate) fn mark(&self) -> usize {
        self.len
    }

    /// Oublie les nœuds ajoutés depuis que le tableau en comptait `len`.
    pub(crate) fn rollback(&mut self, len: usize) {
        self.len = len;
        self.full = false;
        self.order_root = None;
    }

    pub fn is_full(&self) -> bool {
        self.full
    }

    pub fn node(&self, id: Id) -> Node {
        self.nodes[id as usize]
    }

    pub(crate) fn insert(&mut self, node: Node) -> Id {
        if let Some(i) = self.nodes[..self.len].iter().position(|&n| n == node) {
            return i as Id;
        }
        if self.len == MAX_NODES {
            self.full = true;
            return 0;
        }
        self.nodes[self.len] = node;
        self.len += 1;
        (self.len - 1) as Id
    }

    pub fn int(&mut self, n: i64) -> Id {
        self.insert(Node::Rat(n, 1))
    }

    /// Les nœuds dont dépend `root`, lui compris.
    pub fn reachable(&self, root: Id) -> NodeSet {
        let mut set = NodeSet::new();
        set.insert(root);
        for id in (0..=root).rev() {
            if set.contains(id) {
                self.node(id).children().into_iter().flatten().for_each(|c| set.insert(c));
            }
        }
        set
    }

    pub fn depends_on_x(&self, root: Id) -> bool {
        let set = self.reachable(root);
        (0..=root).any(|id| set.contains(id) && self.node(id) == Node::X)
    }

    /// Contient un sinus ou un cosinus qui varie avec x.
    pub fn is_periodic(&self, root: Id) -> bool {
        let set = self.reachable(root);
        (0..=root).any(|id| {
            set.contains(id)
                && matches!(self.node(id), Node::Sin(u) | Node::Cos(u) if self.depends_on_x(u))
        })
    }

    // --- Lecture ---

    pub fn parse(&mut self, text: &[u8]) -> Result<Id, SyntaxError> {
        self.read(text, Reading::Function)
    }

    /// Lit une réponse du modèle, où `C` est une constante et `k`, comme x, la
    /// variable.
    pub fn parse_answer(&mut self, text: &[u8]) -> Result<Id, SyntaxError> {
        self.read(text, Reading::Answer)
    }

    /// Lit un calcul sans x, où `Node::Constant` est la lettre `i`.
    pub fn parse_complex(&mut self, text: &[u8]) -> Result<Id, SyntaxError> {
        self.read(text, Reading::Complex)
    }

    /// Lit une suite : la variable est `n`, ou `u(n)` pour une récurrence.
    pub fn parse_sequence(&mut self, text: &[u8], recurrence: bool) -> Result<Id, SyntaxError> {
        self.read(text, if recurrence { Reading::Recurrence } else { Reading::Rank })
    }

    fn read(&mut self, text: &[u8], reading: Reading) -> Result<Id, SyntaxError> {
        let mut parser = Parser { exprs: self, text, len: text.len(), depth: 0, reading };
        let id = parser.expression(0)?;
        match parser.peek() {
            None => Ok(id),
            Some(_) => Err(parser.unexpected()),
        }
    }

    // --- Évaluation ---

    /// Pendant les prochains calculs, `stop` est appelée souvent. Dès qu'elle est vraie,
    /// plus aucune valeur n'est connue : la recherche en cours finit alors aussitôt, et son
    /// résultat est à jeter.
    pub fn stop_when(&mut self, stop: fn() -> bool) {
        self.stop = stop;
    }

    /// `stop` a-t-elle arrêté le calcul ?
    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// Valeur pour un x entier, où `(-2)^x` existe.
    pub fn eval_whole(&mut self, root: Id, n: i64) -> Num {
        self.whole = true;
        let y = self.eval(root, Num::new(n as f64, 0.0));
        self.whole = false;
        y
    }

    pub fn eval(&mut self, root: Id, x: Num) -> Num {
        if self.stopped {
            return Num::UNKNOWN;
        }
        if self.order_root != Some(root) {
            let set = self.reachable(root);
            self.order_len = 0;
            for id in (0..=root).filter(|&id| set.contains(id)) {
                self.order[self.order_len] = id;
                self.order_len += 1;
            }
            self.order_root = Some(root);
        }
        self.work += self.order_len;
        if self.work >= STOP_PERIOD {
            self.work = 0;
            self.stopped = (self.stop)();
        }
        for i in 0..self.order_len {
            let id = self.order[i] as usize;
            let v = |id: Id| self.values[id as usize];
            self.values[id] = match self.nodes[id] {
                Node::Rat(p, q) => Num::ratio(p, q),
                Node::Pi => Num::new(core::f64::consts::PI, 1.3e-16),
                Node::Constant => Num::UNKNOWN,
                Node::X => x,
                Node::Add(a, b) => v(a).add(v(b)),
                Node::Mul(a, b) => v(a).mul(v(b)),
                Node::Div(a, b) => v(a).div(v(b)),
                Node::Pow(a, b) => match self.nodes[b as usize] {
                    Node::Rat(n, 1) => v(a).powi(n),
                    _ => match v(b).whole().filter(|_| self.whole) {
                        Some(n) => v(a).powi(n),
                        None => v(a).pow(v(b)),
                    },
                },
                Node::Exp(a) => v(a).exp(),
                Node::Ln(a) => v(a).ln(),
                Node::Sqrt(a) => v(a).sqrt(),
                Node::Sin(a) => v(a).sin(),
                Node::Cos(a) => v(a).cos(),
                Node::Atan(a) => v(a).atan(),
                Node::Asin(a) => v(a).asin(),
                Node::Abs(a) => v(a).abs(),
                Node::Sign(a) => match v(a) {
                    u if u.sign() != 0 => Num::new(u.sign() as f64, 0.0),
                    u if u.is_known() => Num::UNDEFINED,
                    u => u,
                },
            };
        }
        self.values[root as usize]
    }

    // --- Simplification ---

    fn split(&self, id: Id, power: i32, out: &mut Product, depth: usize) -> Option<()> {
        if depth > MAX_DEPTH {
            return out.push(id, 2 * power);
        }
        match self.node(id) {
            Node::Rat(p, q) if p != 0 || power > 0 => {
                for _ in 0..power.unsigned_abs() {
                    let r = if power > 0 { (p, q) } else { reduce(q as i128, p as i128)? };
                    out.coef = rat_mul(out.coef, r)?;
                }
                Some(())
            }
            Node::Mul(a, b) => {
                self.split(a, power, out, depth + 1)?;
                self.split(b, power, out, depth + 1)
            }
            Node::Div(a, b) => {
                self.split(a, power, out, depth + 1)?;
                self.split(b, -power, out, depth + 1)
            }
            Node::Pow(a, n) => match self.node(n) {
                Node::Rat(n, 1) if n.abs() <= 1000 && power.abs() <= 1000 => {
                    self.split(a, power * n as i32, out, depth + 1)
                }
                _ => out.push(id, 2 * power),
            },
            Node::Sqrt(a) => out.push(a, power),
            _ => out.push(id, 2 * power),
        }
    }

    pub(crate) fn product(&self, id: Id) -> Option<Product> {
        let mut out = Product { coef: (1, 1), factors: [(0, 0); MAX_FACTORS], len: 0 };
        self.split(id, 1, &mut out, 0)?;
        Some(out)
    }

    /// `base^(half/2)` avec `half > 0`.
    fn half_power(&mut self, base: Id, half: i32) -> Id {
        let whole = match half / 2 {
            0 => return self.insert(Node::Sqrt(base)),
            1 => base,
            n => {
                let n = self.int(n as i64);
                self.insert(Node::Pow(base, n))
            }
        };
        if half % 2 == 0 {
            return whole;
        }
        let root = self.insert(Node::Sqrt(base));
        self.insert(Node::Mul(whole, root))
    }

    pub(crate) fn build(&mut self, product: &Product) -> Id {
        if product.coef.0 == 0 {
            return self.int(0);
        }
        let (mut num, mut den) = (None, None);
        for &(base, half) in &product.factors[..product.len] {
            let power = self.half_power(base, half.abs());
            let side = if half > 0 { &mut num } else { &mut den };
            *side = Some(match *side {
                None => power,
                Some(other) => self.insert(Node::Mul(other, power)),
            });
        }
        let coef = self.insert(Node::Rat(product.coef.0, product.coef.1));
        let num = match num {
            None => coef,
            Some(num) if product.coef == (1, 1) => num,
            Some(num) => self.insert(Node::Mul(coef, num)),
        };
        match den {
            None => num,
            Some(den) => self.insert(Node::Div(num, den)),
        }
    }

    pub fn mul(&mut self, a: Id, b: Id) -> Id {
        let raw = Node::Mul(a, b);
        self.combine(raw)
    }

    pub fn div(&mut self, a: Id, b: Id) -> Id {
        let raw = Node::Div(a, b);
        self.combine(raw)
    }

    /// Range un produit ou un quotient sous forme `coef * num / den`.
    fn combine(&mut self, raw: Node) -> Id {
        let id = self.insert(raw);
        match self.product(id) {
            Some(product) => self.build(&product),
            None => id,
        }
    }

    /// Somme, en mettant en facteur tout ce qui est commun aux deux termes.
    pub fn add(&mut self, a: Id, b: Id) -> Id {
        match (self.node(a), self.node(b)) {
            (Node::Rat(0, _), _) => return b,
            (_, Node::Rat(0, _)) => return a,
            (Node::Rat(p, q), Node::Rat(r, s)) => {
                if let Some((p, q)) = rat_add((p, q), (r, s)) {
                    return self.insert(Node::Rat(p, q));
                }
            }
            _ => {}
        }
        self.factored_sum(a, b).unwrap_or_else(|| self.insert(Node::Add(a, b)))
    }

    fn factored_sum(&mut self, a: Id, b: Id) -> Option<Id> {
        let (mut pa, mut pb) = (self.product(a)?, self.product(b)?);
        let mut common = Product { coef: (1, 1), factors: [(0, 0); MAX_FACTORS], len: 0 };
        for &(base, _) in pa.factors[..pa.len].iter().chain(&pb.factors[..pb.len]) {
            if common.exponent(base) == 0 {
                common.push(base, pa.exponent(base).min(pb.exponent(base)))?;
            }
        }
        if common.len == 0 {
            let (p, q) = self.pythagoras(&pa, &pb)?;
            return Some(self.insert(Node::Rat(p, q)));
        }
        for &(base, half) in &common.factors[..common.len] {
            pa.push(base, -half)?;
            pb.push(base, -half)?;
        }
        let sum = if let Some((p, q)) = self.pythagoras(&pa, &pb) {
            self.insert(Node::Rat(p, q))
        } else if pa.len == 0 && pb.len == 0 {
            let (p, q) = rat_add(pa.coef, pb.coef)?;
            self.insert(Node::Rat(p, q))
        } else {
            let (a, b) = (self.build(&pa), self.build(&pb));
            self.insert(Node::Add(a, b))
        };
        let common = self.build(&common);
        Some(self.mul(common, sum))
    }

    /// `c*sin(u)^2 + c*cos(u)^2` vaut c.
    fn pythagoras(&self, a: &Product, b: &Product) -> Option<(i64, i64)> {
        let (&[(f, 4)], &[(g, 4)]) = (&a.factors[..a.len], &b.factors[..b.len]) else {
            return None;
        };
        match (self.node(f), self.node(g)) {
            (Node::Sin(u), Node::Cos(v)) | (Node::Cos(u), Node::Sin(v)) => {
                (u == v && a.coef == b.coef).then_some(a.coef)
            }
            _ => None,
        }
    }

    pub(crate) fn pow(&mut self, a: Id, n: Id) -> Id {
        match self.node(n) {
            Node::Rat(0, _) => self.int(1),
            Node::Rat(1, 1) => a,
            Node::Rat(1, 2) => self.insert(Node::Sqrt(a)),
            Node::Rat(_, 1) => self.combine(Node::Pow(a, n)),
            Node::Rat(half @ -1000..=1000, 2) => {
                let mut factors = [(0, 0); MAX_FACTORS];
                factors[0] = (a, half as i32);
                self.build(&Product { coef: (1, 1), factors, len: 1 })
            }
            _ => self.insert(Node::Pow(a, n)),
        }
    }

    /// Même expression, factorisée. Peut être définie en plus de points.
    pub fn simplify(&mut self, root: Id) -> Id {
        let set = self.reachable(root);
        for id in (0..=root).filter(|&id| set.contains(id)) {
            let image = |child: Id| self.images[child as usize];
            let result = match self.node(id) {
                node @ (Node::Rat(..) | Node::Pi | Node::Constant | Node::X) => self.insert(node),
                Node::Add(a, b) => self.add(image(a), image(b)),
                Node::Mul(a, b) => self.mul(image(a), image(b)),
                Node::Div(a, b) => self.div(image(a), image(b)),
                Node::Pow(a, b) => self.pow(image(a), image(b)),
                Node::Exp(a) => self.insert(Node::Exp(image(a))),
                Node::Ln(a) => self.insert(Node::Ln(image(a))),
                Node::Sqrt(a) => self.insert(Node::Sqrt(image(a))),
                Node::Sin(a) => self.insert(Node::Sin(image(a))),
                Node::Cos(a) => self.insert(Node::Cos(image(a))),
                Node::Atan(a) => self.insert(Node::Atan(image(a))),
                Node::Asin(a) => self.insert(Node::Asin(image(a))),
                Node::Abs(a) => self.insert(Node::Abs(image(a))),
                Node::Sign(a) => self.insert(Node::Sign(image(a))),
            };
            self.images[id as usize] = result;
        }
        self.images[root as usize]
    }

    /// La même expression où chaque puissance `q^u`, avec q constant, devient
    /// `exp(u*ln|q|)` : la valeur absolue, si q est négatif.
    pub(crate) fn powers_as_exp(&mut self, root: Id) -> Id {
        let set = self.reachable(root);
        for id in (0..=root).filter(|&id| set.contains(id)) {
            let image = |child: Id| self.images[child as usize];
            let result = match self.node(id) {
                Node::Pow(q, u) if self.depends_on_x(u) && !self.depends_on_x(q) => {
                    let (mut q, u) = (image(q), image(u));
                    if self.eval(q, Num::ZERO).sign() < 0 {
                        q = self.negate(q);
                    }
                    if self.node(q) == Node::Rat(1, 1) {
                        q
                    } else {
                        let ln = self.insert(Node::Ln(q));
                        let power = self.mul(u, ln);
                        self.insert(Node::Exp(power))
                    }
                }
                Node::Add(a, b) => self.add(image(a), image(b)),
                Node::Mul(a, b) => self.mul(image(a), image(b)),
                Node::Div(a, b) => self.div(image(a), image(b)),
                Node::Pow(a, b) => self.pow(image(a), image(b)),
                // Une puissance plus profonde reste telle quelle.
                node => self.insert(node),
            };
            self.images[id as usize] = result;
        }
        self.images[root as usize]
    }

    /// Dérivée par rapport à x, simplifiée.
    pub fn derive(&mut self, root: Id) -> Id {
        let set = self.reachable(root);
        for id in (0..=root).filter(|&id| set.contains(id)) {
            let d = |child: Id| self.images[child as usize];
            let result = match self.node(id) {
                Node::Rat(..) | Node::Pi | Node::Constant | Node::Sign(_) => self.int(0),
                Node::X => self.int(1),
                Node::Add(a, b) => self.add(d(a), d(b)),
                Node::Mul(a, b) => {
                    let (da, db) = (d(a), d(b));
                    let left = self.mul(da, b);
                    let right = self.mul(a, db);
                    self.add(left, right)
                }
                Node::Div(a, b) => {
                    let (da, db) = (d(a), d(b));
                    let left = self.mul(da, b);
                    let right = self.mul(a, db);
                    let right = self.negate(right);
                    let num = self.add(left, right);
                    let two = self.int(2);
                    let den = self.pow(b, two);
                    self.div(num, den)
                }
                Node::Pow(a, n) => self.derive_pow(id, a, n, d(a), d(n)),
                Node::Exp(a) => self.mul(id, d(a)),
                Node::Ln(a) => self.div(d(a), a),
                Node::Sqrt(a) => {
                    let da = d(a);
                    let two = self.int(2);
                    let den = self.mul(two, id);
                    self.div(da, den)
                }
                Node::Sin(a) => {
                    let da = d(a);
                    let cos = self.insert(Node::Cos(a));
                    self.mul(cos, da)
                }
                Node::Cos(a) => {
                    let da = d(a);
                    let sin = self.insert(Node::Sin(a));
                    let product = self.mul(sin, da);
                    self.negate(product)
                }
                Node::Atan(a) | Node::Asin(a) => {
                    let da = d(a);
                    let (one, two) = (self.int(1), self.int(2));
                    let square = self.pow(a, two);
                    let den = if matches!(self.node(id), Node::Atan(_)) {
                        self.add(one, square)
                    } else {
                        let minus = self.negate(square);
                        let inner = self.add(one, minus);
                        self.insert(Node::Sqrt(inner))
                    };
                    self.div(da, den)
                }
                Node::Abs(a) => {
                    let da = d(a);
                    let sign = self.insert(Node::Sign(a));
                    self.mul(sign, da)
                }
            };
            self.images[id as usize] = result;
        }
        self.images[root as usize]
    }

    pub(crate) fn negate(&mut self, a: Id) -> Id {
        let minus = self.int(-1);
        self.mul(minus, a)
    }

    fn derive_pow(&mut self, id: Id, a: Id, n: Id, da: Id, dn: Id) -> Id {
        if !self.depends_on_x(n) {
            // n * a^(n-1) * a'
            let minus = self.int(-1);
            let less = self.add(n, minus);
            let power = self.pow(a, less);
            let outer = self.mul(n, power);
            return self.mul(outer, da);
        }
        // a^n * (n' * ln(a) + n * a'/a)
        let ln = self.insert(Node::Ln(a));
        let left = self.mul(dn, ln);
        let ratio = self.div(da, a);
        let right = self.mul(n, ratio);
        let sum = self.add(left, right);
        self.mul(id, sum)
    }

    // --- Polynômes ---

    /// Coefficients et degré, si l'expression est un polynôme en x.
    pub fn polynomial(&self, id: Id) -> Option<(Poly, usize)> {
        let poly = self.poly(id, 0)?;
        Some((poly, degree(&poly)))
    }

    fn poly(&self, id: Id, depth: usize) -> Option<Poly> {
        if depth > 2 * MAX_DEPTH {
            return None;
        }
        let mut out = [0.0; MAX_DEGREE + 1];
        match self.node(id) {
            Node::Rat(p, q) => out[0] = p as f64 / q as f64,
            Node::Pi => out[0] = core::f64::consts::PI,
            Node::X => out[1] = 1.0,
            Node::Add(a, b) => {
                out = self.poly(a, depth + 1)?;
                let b = self.poly(b, depth + 1)?;
                out.iter_mut().zip(b).for_each(|(o, b)| *o += b);
            }
            Node::Mul(a, b) => {
                out = poly_mul(&self.poly(a, depth + 1)?, &self.poly(b, depth + 1)?)?;
            }
            Node::Div(a, b) => {
                let Node::Rat(p, q) = self.node(b) else { return None };
                if p == 0 {
                    return None;
                }
                out = self.poly(a, depth + 1)?;
                out.iter_mut().for_each(|o| *o = *o * q as f64 / p as f64);
            }
            Node::Pow(a, n) => {
                let Node::Rat(n @ 0..=12, 1) = self.node(n) else { return None };
                let base = self.poly(a, depth + 1)?;
                out[0] = 1.0;
                for _ in 0..n {
                    out = poly_mul(&out, &base)?;
                }
            }
            _ => return None,
        }
        Some(out)
    }
}

fn degree(poly: &Poly) -> usize {
    poly.iter().rposition(|&c| c != 0.0).unwrap_or(0)
}

fn poly_mul(a: &Poly, b: &Poly) -> Option<Poly> {
    let mut out = [0.0; MAX_DEGREE + 1];
    for (i, &a) in a.iter().enumerate().filter(|(_, &a)| a != 0.0) {
        for (j, &b) in b.iter().enumerate().filter(|(_, &b)| b != 0.0) {
            *out.get_mut(i + j)? += a * b;
        }
    }
    Some(out)
}

/// Ce qu'on lit, dont dépend le sens des lettres.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Function,
    /// Une réponse : `C` et `k` ont un sens.
    Answer,
    /// Un nombre complexe.
    Complex,
    /// Une suite, selon n ou selon le terme précédent.
    Rank,
    Recurrence,
}

struct Parser<'a> {
    exprs: &'a mut Exprs,
    text: &'a [u8],
    /// Longueur du texte entier.
    len: usize,
    depth: usize,
    reading: Reading,
}

impl Parser<'_> {
    fn error(&self, why: Why) -> SyntaxError {
        SyntaxError { at: (self.len - self.text.len()).min(255) as u8, why }
    }

    /// Le prochain caractère n'a pas sa place ici.
    fn unexpected(&mut self) -> SyntaxError {
        let why = match self.peek() {
            None => Why::End,
            Some(b')') => Why::Unopened,
            Some(b',') => Why::Comma,
            Some(b'+' | b'-' | b'*' | b'/' | b'^') => Why::Missing,
            _ if self.text.starts_with(b"oo") => Why::Infinity,
            _ => Why::Other,
        };
        self.error(why)
    }

    fn peek(&mut self) -> Option<u8> {
        while let [b' ', rest @ ..] = self.text {
            self.text = rest;
        }
        self.text.first().copied()
    }

    fn eat(&mut self, word: &[u8]) -> bool {
        self.peek();
        match self.text.strip_prefix(word) {
            Some(rest) => {
                self.text = rest;
                true
            }
            None => false,
        }
    }

    /// Priorités : 0 pour + et -, 1 pour * et /, 2 pour un signe, 3 pour un
    /// produit sans signe (`1/2x` vaut `1/(2x)`, comme sur la calculatrice), 4
    /// pour les puissances.
    fn expression(&mut self, min: u8) -> Result<Id, SyntaxError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.error(Why::Deep));
        }
        let mut left = if self.eat(b"-") {
            let operand = self.expression(2)?;
            self.negated(operand)
        } else if self.eat(b"+") {
            self.expression(2)?
        } else {
            self.primary()?
        };
        while let Some(c) = self.peek() {
            let priority = match c {
                b'+' | b'-' => 0,
                b'*' | b'/' => 1,
                b'^' => 4,
                b')' | b',' | b'|' => break,
                _ => 3,
            };
            if priority < min {
                break;
            }
            if priority != 3 {
                self.text = &self.text[1..];
            }
            // Associatif à droite pour les puissances, à gauche sinon.
            let right = self.expression(if c == b'^' { 4 } else { priority + 1 })?;
            left = match c {
                b'+' => self.exprs.insert(Node::Add(left, right)),
                b'-' => {
                    let right = self.negated(right);
                    self.exprs.insert(Node::Add(left, right))
                }
                b'/' => self.exprs.insert(Node::Div(left, right)),
                b'^' => self.exprs.insert(Node::Pow(left, right)),
                _ => self.exprs.insert(Node::Mul(left, right)),
            };
            // Une puissance fractionnaire comme (1/3) doit être une constante.
            if let (b'^', Node::Pow(base, n)) = (c, self.exprs.node(left)) {
                if !self.exprs.depends_on_x(n) {
                    let n = self.exprs.simplify(n);
                    left = self.exprs.insert(Node::Pow(base, n));
                }
            }
        }
        self.depth -= 1;
        Ok(left)
    }

    fn negated(&mut self, id: Id) -> Id {
        if let Node::Rat(p, q) = self.exprs.node(id) {
            return self.exprs.insert(Node::Rat(-p, q));
        }
        let minus = self.exprs.int(-1);
        self.exprs.insert(Node::Mul(minus, id))
    }

    fn primary(&mut self) -> Result<Id, SyntaxError> {
        match self.peek() {
            Some(b'0'..=b'9' | b'.') => return self.number(),
            Some(b'(') => return self.group(),
            Some(b'|') => {
                self.eat(b"|");
                let u = self.expression(0)?;
                return if self.eat(b"|") {
                    Ok(self.exprs.insert(Node::Abs(u)))
                } else {
                    Err(self.unexpected())
                };
            }
            Some(b'C') if self.reading == Reading::Answer => {
                self.eat(b"C");
                return Ok(self.exprs.insert(Node::Constant));
            }
            Some(b'k') if self.reading == Reading::Answer => {
                self.eat(b"k");
                return Ok(self.exprs.insert(Node::X));
            }
            _ => {}
        }
        if self.reading == Reading::Complex {
            if self.eat(b"i") {
                return Ok(self.exprs.insert(Node::Constant));
            }
            if self.peek() == Some(b'x') {
                return Err(self.error(Why::Letter));
            }
        }
        let variable: &[u8] = match self.reading {
            Reading::Rank => b"n",
            Reading::Recurrence => b"u(n)",
            _ => b"x",
        };
        if self.eat(variable) {
            return Ok(self.exprs.insert(Node::X));
        }
        if self.eat(b"pi") {
            return Ok(self.exprs.insert(Node::Pi));
        }
        for name in ["exp", "ln", "log", "sqrt", "sin", "cos", "tan", "arctan", "arcsin", "abs"] {
            if !self.eat(name.as_bytes()) {
                continue;
            }
            let u = self.group()?;
            let node = match name {
                "exp" => Node::Exp(u),
                "ln" => Node::Ln(u),
                "log" => {
                    let ten = self.exprs.int(10);
                    Node::Div(self.exprs.insert(Node::Ln(u)), self.exprs.insert(Node::Ln(ten)))
                }
                "sqrt" => Node::Sqrt(u),
                "sin" => Node::Sin(u),
                "cos" => Node::Cos(u),
                "arctan" => Node::Atan(u),
                "arcsin" => Node::Asin(u),
                "tan" => {
                    Node::Div(self.exprs.insert(Node::Sin(u)), self.exprs.insert(Node::Cos(u)))
                }
                _ => Node::Abs(u),
            };
            return Ok(self.exprs.insert(node));
        }
        let error = self.unexpected();
        // Une parenthèse se ferme trop tôt : `(x+)`.
        let why = if error.why == Why::Unopened { Why::Missing } else { error.why };
        Err(SyntaxError { why, ..error })
    }

    /// Parenthèses ; la dernière fermante peut manquer en fin d'expression.
    fn group(&mut self) -> Result<Id, SyntaxError> {
        if !self.eat(b"(") {
            return Err(self.unexpected());
        }
        if self.peek() == Some(b')') {
            return Err(self.error(Why::Empty));
        }
        let id = self.expression(0)?;
        if self.eat(b")") || self.text.is_empty() {
            Ok(id)
        } else {
            Err(self.unexpected())
        }
    }

    fn number(&mut self) -> Result<Id, SyntaxError> {
        let (mut p, mut q, mut digits, mut dot) = (0i64, 1i64, 0, false);
        while let [c @ (b'0'..=b'9' | b'.'), rest @ ..] = self.text {
            if *c == b'.' {
                if dot {
                    return Err(self.error(Why::Dots));
                }
                dot = true;
            } else {
                // Avant 2^58, p ne déborde pas.
                p = p * 10 + (c - b'0') as i64;
                q = if dot { q.saturating_mul(10) } else { q };
                if p >= 1 << 58 || q == i64::MAX {
                    return Err(self.error(Why::Long));
                }
                digits += 1;
            }
            self.text = rest;
        }
        if digits == 0 {
            return Err(self.error(Why::Digit));
        }
        let (p, q) = reduce(p as i128, q as i128).ok_or(self.error(Why::Long))?;
        Ok(self.exprs.insert(Node::Rat(p, q)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::boxed::Box;

    fn value(text: &str, x: f64) -> f64 {
        let mut slot = Box::new(MaybeUninit::uninit());
        let e = Exprs::init(&mut slot);
        let id = e.parse(text.as_bytes()).unwrap();
        e.eval(id, Num::new(x, 0.0)).value()
    }

    #[test]
    fn lecture() {
        for (text, expected) in [
            ("-x^2", -9.0),
            ("2^3^2", 512.0),
            ("2x+1", 7.0),
            ("x(x+1)", 12.0),
            ("1/2x", 1.0 / 6.0),
            ("2x^2", 18.0),
            ("2^-1", 0.5),
            ("x - -2*-x", -3.0),
            ("1.5*x", 4.5),
            ("6/2*3", 9.0),
            ("sqrt(x+1", 2.0),
            ("log(1000)", 3.0),
            ("8^(1/3)", 2.0),
            ("2pi", 2.0 * core::f64::consts::PI),
            ("exp(0)cos(0)", 1.0),
        ] {
            assert!((value(text, 3.0) - expected).abs() < 1e-12, "{text}");
        }
        let mut slot = Box::new(MaybeUninit::uninit());
        let e = Exprs::init(&mut slot);
        for text in ["", "x+", "(", "x)", "1.2.3", "sin x", "x,2", "oo", "*x", "2^", "."] {
            assert!(e.parse(text.as_bytes()).is_err(), "{text}");
        }
    }

    #[test]
    fn fautes() {
        let mut slot = Box::new(MaybeUninit::uninit());
        let e = Exprs::init(&mut slot);
        for (text, at, why) in [
            ("x+", 2, Why::End),
            ("x+*2", 2, Why::Missing),
            ("*x", 0, Why::Missing),
            ("(x+)*2", 3, Why::Missing),
            ("sin()+1", 4, Why::Empty),
            ("x+1)*2", 3, Why::Unopened),
            ("2,5x", 1, Why::Comma),
            ("(x,2)", 2, Why::Comma),
            ("1/oo", 2, Why::Infinity),
            ("2oo", 1, Why::Infinity),
            ("x+1.2.3", 5, Why::Dots),
            (".x", 1, Why::Digit),
            ("x+1234567890123456789", 20, Why::Long),
            ("((((((((((((((((((x", 16, Why::Deep),
            ("x^", 2, Why::End),
            ("ln(", 3, Why::End),
        ] {
            assert_eq!(e.parse(text.as_bytes()), Err(SyntaxError { at, why }), "{text}");
        }
    }

    #[test]
    fn derivees() {
        for text in [
            "x^3-3x+1",
            "(x^2+1)/(x-4)",
            "x^2*exp(-x)",
            "ln(x)/x",
            "sqrt(x^2+1)-x",
            "x^x",
            "tan(x)*cos(2x)",
            "x^(1/3)+x^-2",
            "abs(x-5)*x",
            "log(x+1)*pi",
        ] {
            let mut slot = Box::new(MaybeUninit::uninit());
            let e = Exprs::init(&mut slot);
            let f = e.parse(text.as_bytes()).unwrap();
            let simple = e.simplify(f);
            let d = e.derive(f);
            let mut at = |id, x| e.eval(id, Num::new(x, 0.0)).value();
            let (x, h) = (1.7, 1e-5);
            assert!((at(f, x) - at(simple, x)).abs() < 1e-12, "{text}");
            let slope = (at(f, x + h) - at(f, x - h)) / (2.0 * h);
            assert!((at(d, x) - slope).abs() < 1e-6 * (1.0 + slope.abs()), "{text}");
        }
    }
}
