//! Tangente à la courbe en un point : son équation, puis de quoi la tracer.
use super::{shape, Math, Workspace};
use crate::expr::Id;
use crate::label::Label;
use crate::num::Num;
use crate::study::check::agree;
use crate::study::exact::push_value;
use crate::study::{Column, Error, Kind, Limit, Mark, Point, Value, Zone};
use crate::text::Text;

/// La droite qui passe par (`at`, `value`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tangent {
    pub at: f64,
    pub value: f64,
    /// `None` pour une droite verticale.
    pub slope: Option<f64>,
}

impl Tangent {
    pub fn y(&self, x: f64) -> Option<f64> {
        self.slope.map(|slope| self.value + slope * (x - self.at))
    }
}

type Equation = Text<96>;

impl Workspace {
    /// Cherche la tangente au point d'abscisse `point`. L'équation et la méthode sont dans
    /// `steps`, la droite dans `line`, et la courbe est prête à être tracée. La mémoire doit
    /// venir d'être initialisée.
    #[inline(never)]
    pub fn tangent(&mut self, expr: &[u8], point: &[u8]) -> Result<(), Error> {
        let f = self.exprs.parse(expr).map_err(|_| Error::Syntax)?;
        let p = self.bound(point)?;
        if p.x.is_infinite() {
            return Err(Error::Interval);
        }
        let y = self.exprs.eval(f, p.num());
        if !y.is_defined() {
            return Err(Error::Outside);
        }
        let slope = self.slope(f, p)?;
        if !y.is_known() || !y.value().is_finite() {
            return Err(Error::Unsure);
        }
        self.steps.clear();
        self.explain_tangent(f, point, p, y, slope)?;
        if self.steps.full {
            return Err(Error::TooLong);
        }
        self.line = Some(Tangent { at: p.x, value: y.value(), slope: slope.map(Num::value) });
        self.prepare_curve(f, p, y);
        Ok(())
    }

    /// f'(p) ; `None` si la tangente est verticale.
    #[inline(never)]
    fn slope(&mut self, f: Id, p: Point) -> Result<Option<Num>, Error> {
        let simple = self.exprs.simplify(f);
        let derivative = self.exprs.derive(simple);
        self.check_size()?;
        let slope = self.exprs.eval(derivative, p.num());
        if slope.is_known() && slope.value().is_finite() {
            return Ok(Some(slope));
        }
        // La formule de f' n'a pas de sens ici : f' a-t-elle une limite ?
        let mut found = None;
        for side in [-1, 1] {
            if !self.is_defined_near(f, p, side) {
                continue;
            }
            let limit = match self.limit(derivative, p, side) {
                Limit::Unknown => return Err(Error::Unsure),
                // Une pointe aussi a une tangente verticale.
                Limit::Infinite(_) => Limit::Infinite(1),
                limit => limit,
            };
            match found {
                None => found = Some(limit),
                Some(other) => match agree(limit, other) {
                    Some(true) => {}
                    Some(false) => return Err(Error::Corner),
                    None => return Err(Error::Unsure),
                },
            }
        }
        match found {
            Some(Limit::Number(slope)) => Ok(Some(slope)),
            Some(_) => Ok(None),
            None => Err(Error::Corner),
        }
    }

    #[inline(never)]
    fn explain_tangent(
        &mut self,
        f: Id,
        point: &[u8],
        p: Point,
        y: Num,
        slope: Option<Num>,
    ) -> Result<(), Error> {
        let mut value = Equation::new();
        push_value(y, &mut value)?;
        self.steps.title("Tangente au point d'abscisse", &[point]);
        let Some(slope) = slope else {
            push_equal(&mut self.steps, [b"f(", point, b")"], &value);
            self.steps.plain("f' tend vers l'infini : la tangente est verticale.", &[]);
            self.steps.result("Équation :", &[b"x=", point]);
            return Ok(());
        };
        self.steps.rule("Formule :", &[b"y=f'(a)*(x-a)+f(a)"]);
        push_equal(&mut self.steps, [b"f(", point, b")"], &value);
        self.explain_slope(f);
        let mut text = Equation::new();
        push_value(slope, &mut text)?;
        push_equal(&mut self.steps, [b"f'(", point, b")"], &text);
        let height = y.add(slope.mul(p.num()).neg());
        let equation = equation(slope, height)?;
        self.steps.result("Équation :", &[equation.as_bytes()]);
        Ok(())
    }

    /// La formule de f'(x), si elle est assez courte.
    #[inline(never)]
    fn explain_slope(&mut self, f: Id) {
        let mark = self.exprs.mark();
        let text: Option<Math> = self.derivative(f);
        if let Some(text) = text {
            self.steps.plain("", &[b"f'(x)=", text.as_bytes()]);
        }
        self.exprs.rollback(mark);
    }

    /// Le tableau de variation donne les couleurs et les asymptotes de la courbe. S'il
    /// échoue, elle est seulement tracée.
    #[inline(never)]
    fn prepare_curve(&mut self, f: Id, p: Point, y: Num) {
        let end = |x| Point { x, err: 0.0 };
        let (lo, hi) = match self.exprs.is_periodic(f) {
            true => (end(p.x - 5.0), end(p.x + 5.0)),
            false => (end(f64::NEG_INFINITY), end(f64::INFINITY)),
        };
        let mark = self.exprs.mark();
        if self.study_between(Kind::Variation, f, lo, hi).is_ok() {
            return;
        }
        self.exprs.rollback(mark);
        // Un tableau sans largeur : la courbe entière est hors de l'étude.
        let column = Column {
            x: Value::Number(Label::new(p.num())),
            at: p.x,
            mark: Mark::Plain,
            value: Value::Number(Label::new(y)),
            left: Value::None,
            right: Value::None,
        };
        (self.table.columns[0], self.table.columns[1]) = (column, column);
        self.table.zones[0] = Zone::Sign(0);
        self.table.len = 2;
    }
}

/// `name = value`, où un arrondi, qui commence par `~`, remplace le signe égal.
fn push_equal(steps: &mut super::Steps, [a, b, c]: [&[u8]; 3], value: &Equation) {
    let equal: &[u8] = if value.as_bytes().starts_with(b"~") { b"" } else { b"=" };
    steps.plain("", &[a, b, c, equal, value.as_bytes()]);
}

/// `y=m*x+p`, ou `y~m*x+p` avec des valeurs arrondies.
fn equation(slope: Num, height: Num) -> Result<Equation, Error> {
    let (mut m, mut p) = (Equation::new(), Equation::new());
    let exact = push_value(slope, &mut m)? & push_value(height, &mut p)?;
    let bare = |text: &[u8]| if let [b'~', rest @ ..] = text { rest.len() } else { text.len() };
    let m = &m.as_bytes()[m.len() - bare(m.as_bytes())..];
    let p = &p.as_bytes()[p.len() - bare(p.as_bytes())..];

    let mut out = Equation::new();
    let mut push = |part: &[u8]| out.push(part).then_some(()).ok_or(Error::TooLong);
    push(if exact { b"y=" } else { b"y~" })?;
    match m {
        b"0" => return push(p).map(|()| out),
        b"1" => push(b"x")?,
        b"-1" => push(b"-x")?,
        m if shape(m).sum => {
            push(b"(")?;
            push(m)?;
            push(b")*x")?;
        }
        m => {
            push(m)?;
            push(b"*x")?;
        }
    }
    if p != b"0" {
        push(if p.starts_with(b"-") { b"" } else { b"+" })?;
        push(p)?;
    }
    Ok(out)
}
