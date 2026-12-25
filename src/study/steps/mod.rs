//! Étapes de calcul : la méthode d'un cours, à partir du même calcul exact que la
//! réponse, jamais de l'IA.
//!
//! Chaque formule écrite est relue et comparée au calcul. Au moindre doute, ou si
//! aucune méthode claire ne convient, il n'y a pas d'étapes du tout.
use core::ptr::addr_of_mut;

use super::check::{NONE, SAMPLES};
use super::exact::push_value;
use super::{abs, Verdict, Workspace};
use crate::expr::formula::RatPoly;
use crate::expr::{Id, Node};
use crate::label::{fraction, push_int};
use crate::num::Num;
use crate::query::Task;
use crate::text::Text;

mod complex;
mod derive;
mod full;
mod inequality;
mod limit;
mod primitive;
mod sequence;
mod solve;
mod tangent;

pub use inequality::Relation;
pub use sequence::Sequence;
pub use tangent::Tangent;

const MAX_LINES: usize = 90;
const MAX_TEXT: usize = 4000;

/// Une formule, de la même taille qu'une réponse.
type Math = Text<168>;
/// Un nombre : les formules entières prennent trop de place sur la pile.
type Number = Text<48>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// Début d'une étape.
    Title,
    /// Formule du cours.
    Rule,
    Plain,
    /// La réponse.
    Result,
}

#[derive(Clone, Copy)]
struct Line {
    look: Look,
    label: &'static str,
    start: u16,
    end: u16,
}

/// Lignes à afficher : une phrase, une formule, ou les deux.
pub struct Steps {
    lines: [Line; MAX_LINES],
    text: [u8; MAX_TEXT],
    len: usize,
    used: usize,
    full: bool,
}

impl Steps {
    /// Initialise sur place.
    ///
    /// # Safety
    /// `p` doit pointer vers une place valide, même non initialisée.
    pub(super) unsafe fn init(p: *mut Self) {
        const EMPTY: Line = Line { look: Look::Plain, label: "", start: 0, end: 0 };
        for i in 0..MAX_LINES {
            addr_of_mut!((*p).lines[i]).write(EMPTY);
        }
        addr_of_mut!((*p).text).write_bytes(0, 1);
        addr_of_mut!((*p).len).write(0);
        addr_of_mut!((*p).used).write(0);
        addr_of_mut!((*p).full).write(false);
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Aspect, phrase et formule de chaque ligne.
    pub fn lines(&self) -> impl Iterator<Item = (Look, &'static str, &[u8])> {
        self.lines[..self.len]
            .iter()
            .map(|l| (l.look, l.label, &self.text[l.start as usize..l.end as usize]))
    }

    /// La ligne `i` va-t-elle avec celle d'avant ? Une étape à découvrir est faite de lignes
    /// qui n'ont de sens qu'ensemble : un titre et sa règle, ou une phrase et sa fin.
    fn continues(&self, i: usize) -> bool {
        let (before, line) = (self.lines[i - 1], self.lines[i]);
        let is_formula = |line: Line| line.look == Look::Plain && line.label.is_empty();
        if line.look == Look::Result {
            return false;
        }
        before.look == Look::Title
            || before.start == before.end && before.label.ends_with(':')
            || line.label.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            || is_formula(before) && is_formula(line)
    }

    /// Nombre d'étapes à découvrir une par une.
    pub fn count(&self) -> usize {
        (0..self.len).filter(|&i| i == 0 || !self.continues(i)).count()
    }

    /// Nombre de lignes des `count` premières étapes.
    pub fn lines_of(&self, count: usize) -> usize {
        let mut starts = (0..self.len).filter(|&i| i == 0 || !self.continues(i));
        starts.nth(count).unwrap_or(self.len)
    }

    fn clear(&mut self) {
        (self.len, self.used, self.full) = (0, 0, false);
    }

    /// Ajoute une ligne dont la formule est faite de plusieurs morceaux.
    fn push(&mut self, look: Look, label: &'static str, parts: &[&[u8]]) {
        let start = self.used;
        for part in parts {
            let end = self.used + part.len();
            let Some(room) = self.text.get_mut(self.used..end) else {
                self.full = true;
                return;
            };
            room.copy_from_slice(part);
            self.used = end;
        }
        match self.lines.get_mut(self.len) {
            Some(line) => {
                *line = Line { look, label, start: start as u16, end: self.used as u16 };
                self.len += 1;
            }
            None => self.full = true,
        }
    }

    fn title(&mut self, label: &'static str, parts: &[&[u8]]) {
        self.push(Look::Title, label, parts);
    }

    fn rule(&mut self, label: &'static str, parts: &[&[u8]]) {
        self.push(Look::Rule, label, parts);
    }

    fn plain(&mut self, label: &'static str, parts: &[&[u8]]) {
        self.push(Look::Plain, label, parts);
    }

    fn result(&mut self, label: &'static str, parts: &[&[u8]]) {
        self.push(Look::Result, label, parts);
    }
}

impl Workspace {
    /// Prépare les étapes qui mènent à `answer`, une réponse juste. Renvoie faux
    /// s'il n'y a pas de méthode claire. La mémoire doit venir d'être initialisée.
    // À part, comme `exact` : leurs piles ne doivent pas s'ajouter.
    #[inline(never)]
    pub fn explain(&mut self, task: Task, expr: &[u8], point: &[u8], answer: &[u8]) -> bool {
        let done = match self.exprs.parse(expr) {
            Ok(f) => match task {
                Task::Derive => self.explain_derivative(f, answer),
                Task::Primitive => self.explain_primitive(f, answer),
                Task::Solve => self.explain_solutions(f, answer),
                Task::Limit => self.explain_limit(f, point, answer),
            },
            Err(_) => None,
        };
        if done.is_none() || self.steps.full || self.exprs.is_full() {
            self.steps.clear();
            self.complex_roots.clear();
        }
        !self.steps.is_empty()
    }

    // --- Outils communs ---

    /// Écrit une expression.
    #[inline(never)]
    fn written(&self, id: Id) -> Option<Math> {
        let mut out = Math::new();
        self.exprs.write(id, &mut out, 0)?;
        Some(out)
    }

    /// Écrit la dérivée d'une expression, comme dans les réponses.
    #[inline(never)]
    fn derivative(&mut self, id: Id) -> Option<Math> {
        let mut out = Math::new();
        self.exprs.write_derivative(id, &mut out)?;
        self.is_derivative(id, out.as_bytes()).then_some(out)
    }

    /// Relit `text` et vérifie que c'est la dérivée de `id`.
    #[inline(never)]
    fn is_derivative(&mut self, id: Id, text: &[u8]) -> bool {
        let mark = self.exprs.mark();
        let verdict = self.check_function(Task::Derive, id, text);
        self.exprs.rollback(mark);
        verdict == Verdict::Right
    }

    /// Écrit une primitive, sans la constante.
    #[inline(never)]
    fn antiderivative(&mut self, id: Id) -> Option<Math> {
        let mut out = Math::new();
        self.exprs.write_primitive(id, &mut out)?;
        let mark = self.exprs.mark();
        let verdict = self.check_function(Task::Primitive, id, out.as_bytes());
        self.exprs.rollback(mark);
        if verdict != Verdict::Right || !out.as_bytes().ends_with(b"+C") {
            return None;
        }
        out.pop();
        out.pop();
        Some(out)
    }

    /// Relit `text` et vérifie que c'est la même fonction que `id`.
    #[inline(never)]
    fn is_same(&mut self, id: Id, text: &[u8]) -> bool {
        let mark = self.exprs.mark();
        let same = match self.exprs.parse_answer(text) {
            Ok(found) => self.compare(id, found, id) == Verdict::Right,
            Err(_) => false,
        };
        self.exprs.rollback(mark);
        same
    }

    /// Le rapport `a/b`, s'il est constant et rationnel.
    #[inline(never)]
    fn ratio(&mut self, a: Id, b: Id) -> Option<(i64, i64)> {
        let (mut found, mut count) = (None, 0);
        for x in SAMPLES {
            let x = Num::new(x, 0.0);
            let y = self.exprs.eval(a, x);
            let y = y.div(self.exprs.eval(b, x));
            if !y.is_known() || y.error() > 1e-10 * abs(y.value()).max(1e-3) {
                continue;
            }
            let first = *found.get_or_insert(y.value());
            if abs(y.value() - first) > 1e-9 * abs(first).max(1e-3) {
                return None;
            }
            count += 1;
        }
        let found = found.filter(|_| count >= 3)?;
        fraction(found, 1e-9 * abs(found), 1000).filter(|f| f.0 != 0)
    }

    /// Valeur d'une expression sans x.
    fn constant(&mut self, id: Id) -> Option<Num> {
        let y = self.exprs.eval(id, Num::ZERO);
        (!self.exprs.depends_on_x(id) && y.is_known()).then_some(y)
    }

    fn rational(&mut self, (p, q): (i64, i64)) -> Id {
        self.exprs.insert(Node::Rat(p, q))
    }

    // Les fonctions `#[inline(never)]` gardent leurs formules hors de la pile de
    // celles qui les appellent.

    /// Coefficients exacts d'un polynôme, même écrit avec des divisions.
    #[inline(never)]
    fn exact_poly(&mut self, id: Id) -> Option<RatPoly> {
        if let Some(poly) = self.exprs.exact_polynomial(id, 0) {
            return Some(poly);
        }
        self.exprs.polynomial(id)?;
        let tidy = self.exprs.tidy(id);
        self.exprs.exact_polynomial(tidy, 0)
    }

    /// `u - v`, simplifiée.
    fn minus(&mut self, u: Id, v: Id) -> Id {
        let v = self.exprs.negate(v);
        self.exprs.add(u, v)
    }
}

/// Un nombre, sous sa forme exacte ou arrondie.
fn number(y: Num) -> Option<Number> {
    let mut out = Number::new();
    push_value(y, &mut out).ok()?;
    Some(out)
}

fn write_rational((p, q): (i64, i64)) -> Number {
    let mut out = Number::new();
    push_int(p, &mut out);
    if q != 1 {
        out.push(b"/");
        push_int(q, &mut out);
    }
    out
}

/// Ce que contient un texte hors de ses parenthèses.
#[derive(Default)]
struct Shape {
    /// Commence par un signe moins.
    negative: bool,
    sum: bool,
    product: bool,
    quotient: bool,
    power: bool,
}

fn shape(text: &[u8]) -> Shape {
    let (mut shape, mut depth) = (Shape::default(), 0);
    for (i, &c) in text.iter().enumerate() {
        match c {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ if depth > 0 => {}
            b'-' if i == 0 => shape.negative = true,
            b'+' | b'-' if text[i - 1] != b'^' => shape.sum = true,
            b'*' => shape.product = true,
            b'/' => (shape.product, shape.quotient) = (true, true),
            b'^' => shape.power = true,
            _ => {}
        }
    }
    shape
}

/// Remplace les lettres isolées d'une formule par leur valeur, entre parenthèses
/// quand il en faut. Les noms de fonctions restent.
fn fill(formula: &[u8], values: &[(u8, &[u8])]) -> Option<Math> {
    let mut out = Math::new();
    let letter = |i: usize| formula.get(i).is_some_and(|c| c.is_ascii_alphabetic());
    for (i, &c) in formula.iter().enumerate() {
        let alone = letter(i) && !letter(i + 1) && !(i > 0 && letter(i - 1));
        let value = values.iter().find(|v| alone && v.0 == c);
        let Some(&(_, value)) = value else {
            out.push(&[c]).then_some(())?;
            continue;
        };
        let before = if i > 0 { formula[i - 1] } else { b'(' };
        let after = formula.get(i + 1).copied().unwrap_or(b')');
        let shape = shape(value);
        let first = before == b'(';
        let group = shape.sum && !(first && matches!(after, b')' | b'+' | b'-'))
            || shape.negative && (!first || after == b'^')
            || shape.product && (before == b'/' || matches!(before, b'^') || after == b'^')
            || shape.quotient && after == b'/'
            || shape.power && after == b'^';
        let parts: [&[u8]; 3] = if group { [b"(", value, b")"] } else { [b"", value, b""] };
        for part in parts {
            out.push(part).then_some(())?;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remplacement() {
        for (formula, u, expected) in [
            ("k*exp(u)", "x+1", "2*exp(x+1)"),
            ("u*k", "x+1", "(x+1)*2"),
            ("k/u^2", "3*x", "2/(3*x)^2"),
            ("k-u", "-x", "2-(-x)"),
            ("u*k", "-x", "-x*2"),
            ("u^2", "x^-1", "(x^-1)^2"),
            ("k/u", "x/2", "2/(x/2)"),
            ("sqrt(u)*sin(u)", "x", "sqrt(x)*sin(x)"),
        ] {
            let out = fill(formula.as_bytes(), &[(b'u', u.as_bytes()), (b'k', b"2")]).unwrap();
            assert_eq!(out.as_str(), expected);
        }
    }
}
