//! Réponses calculées sans l'IA.
use super::check::{Period, NONE};
use super::{abs, Error, Limit, Point, Verdict, Workspace};
use crate::expr::Id;
use crate::label::{push_int, Label};
use crate::num::Num;
use crate::query::Task;
use crate::text::Text;

/// Écart toléré entre deux solutions séparées d'une période.
const PERIOD_GAP: f64 = 1e-8;

fn push<const N: usize>(out: &mut Text<N>, text: &[u8]) -> Result<(), Error> {
    out.push(text).then_some(()).ok_or(Error::TooLong)
}

/// Écrit un nombre ; renvoie faux s'il est arrondi.
pub(super) fn push_value<const N: usize>(y: Num, out: &mut Text<N>) -> Result<bool, Error> {
    let label = Label::new(y);
    if !label.exact.is_empty() {
        push(out, label.exact.as_bytes())?;
        return Ok(true);
    }
    push(out, b"~")?;
    push(out, label.long.as_bytes())?;
    Ok(false)
}

impl Workspace {
    /// Répond sans l'IA : `Exact`, ou `Rounded` si une valeur est arrondie. La
    /// mémoire doit venir d'être initialisée.
    #[inline(never)]
    pub fn exact<const N: usize>(
        &mut self,
        task: Task,
        expr: &[u8],
        point: &[u8],
        out: &mut Text<N>,
    ) -> Result<Verdict, Error> {
        let f = self.exprs.parse(expr).map_err(|_| Error::Syntax)?;
        out.clear();
        let exact = match task {
            Task::Derive => self.exprs.write_derivative(f, out).map(|()| true),
            Task::Primitive => self.exprs.write_primitive(f, out).map(|()| true),
            Task::Solve => Some(self.write_solutions(f, out)?),
            Task::Limit => Some(self.write_limit(f, point, out)?),
        };
        if !exact.ok_or(Error::TooLong)? {
            return Ok(Verdict::Rounded);
        }
        // Le texte affiché est relu et vérifié, comme une réponse de l'IA.
        let verdict = match task {
            Task::Derive | Task::Primitive => self.check_function(task, f, out.as_bytes()),
            // La recherche vient de donner toutes les solutions.
            Task::Solve => self.check_listed(f, out.as_bytes())?,
            Task::Limit => Verdict::Right,
        };
        match verdict {
            Verdict::Right => Ok(Verdict::Exact),
            _ => Err(Error::Unsure),
        }
    }

    /// Est-il démontré que `expr` n'a pas de primitive écrite avec les fonctions usuelles ?
    /// Faux dans le doute. La mémoire doit venir d'être initialisée.
    #[inline(never)]
    pub fn has_no_primitive(&mut self, expr: &[u8]) -> bool {
        self.exprs.parse(expr).is_ok_and(|f| self.exprs.has_no_primitive(f))
    }

    /// L'IA ne sait pas écrire les racines d'un polynôme de degré 3 ou plus que `exact` a
    /// dû arrondir. La mémoire doit venir d'être initialisée.
    #[inline(never)]
    pub fn has_hard_roots(&mut self, expr: &[u8]) -> bool {
        let Ok(f) = self.exprs.parse(expr) else { return false };
        let poly = self.exprs.exact_polynomial(f, 0);
        poly.is_some_and(|poly| poly[3..].iter().any(|c| c.0 != 0))
    }

    fn write_solutions<const N: usize>(&mut self, f: Id, out: &mut Text<N>) -> Result<bool, Error> {
        let mut zeros = self.find_zeros(f)?;
        let mut len = 0;
        for i in 0..zeros.len {
            let p = zeros.items[i];
            let y = self.exprs.eval(f, p.num());
            if !y.is_defined() || !y.maybe_zero() {
                continue;
            }
            if !self.is_isolated(f, p) {
                return Err(Error::Unsure);
            }
            zeros.items[len] = p;
            len += 1;
        }
        let zeros = &zeros.items[..len];
        let period = match self.exprs.is_periodic(f) {
            true => Some(self.period(f).ok_or(Error::Unsure)?),
            false => None,
        };
        if zeros.is_empty() {
            push(out, NONE)?;
            return Ok(true);
        }
        if let Some(period) = period {
            return write_family(zeros, period, out);
        }
        let mut exact = true;
        for (i, p) in zeros.iter().enumerate() {
            if i > 0 {
                push(out, b",")?;
            }
            exact &= push_value(p.num(), out)?;
        }
        Ok(exact)
    }

    fn write_limit<const N: usize>(
        &mut self,
        f: Id,
        point: &[u8],
        out: &mut Text<N>,
    ) -> Result<bool, Error> {
        match self.find_limit(f, point)? {
            None => push(out, NONE)?,
            Some(Limit::Infinite(1)) => push(out, b"oo")?,
            Some(Limit::Infinite(_)) => push(out, b"-oo")?,
            Some(Limit::Number(y)) => return push_value(y, out),
            Some(Limit::Unknown) => return Err(Error::Unsure),
        }
        Ok(true)
    }
}

/// Solutions d'une équation trigonométrique, comme `pi/6+2*k*pi`, d'après celles
/// d'une période centrée sur 0.
fn write_family<const N: usize>(
    zeros: &[Point],
    period: Period,
    out: &mut Text<N>,
) -> Result<bool, Error> {
    // La vraie période peut être plus courte : k*pi pour sin(x).
    let within = |x: f64, period: Period| {
        let half = period.value() / 2.0;
        x > -half + PERIOD_GAP && x <= half + PERIOD_GAP
    };
    let count = zeros.iter().filter(|p| within(p.x, period)).count();
    let repeats = |n: usize| {
        let shift = period.value() / n as f64;
        zeros.iter().filter(|p| within(p.x, period)).all(|p| {
            let next = p.x + shift;
            let next = if within(next, period) { next } else { next - period.value() };
            zeros.iter().any(|other| abs(other.x - next) < PERIOD_GAP)
        })
    };
    let n = (1..=count).rev().find(|&n| count % n == 0 && repeats(n)).ok_or(Error::Unsure)?;
    let period = period.divided(n as i64);

    let (mut exact, mut written) = (true, 0);
    for zero in zeros.iter().filter(|p| within(p.x, period)) {
        if written > 0 {
            push(out, b",")?;
        }
        written += 1;
        if abs(zero.x) > PERIOD_GAP {
            exact &= push_value(zero.num(), out)?;
            push(out, b"+")?;
        }
        if period.p != 1 {
            push_int(period.p, out);
            push(out, b"*")?;
        }
        push(out, if period.pi { b"k*pi" } else { b"k" })?;
        if period.q != 1 {
            push(out, b"/")?;
            push_int(period.q, out);
        }
    }
    if written == count / n {
        Ok(exact)
    } else {
        Err(Error::Unsure)
    }
}
