//! Étude complète d'une fonction, comme au bac : ensemble de définition, limites, dérivée,
//! signe de la dérivée et variations, tirés du tableau de variation.
use super::inequality::{push_bound, set_where, solutions, Set};
use super::{shape, Math, Number, Relation, Steps, Workspace};
use crate::expr::Id;
use crate::study::{Column, Error, Kind, Mark, Table, Value, Zone};

const LIMITS: &str = "Limites aux bornes";

impl Workspace {
    /// Étudie `expr` sur `interval`, ou partout s'il est vide. La méthode est dans `steps` et
    /// le tableau de variation dans `table`. La mémoire doit venir d'être initialisée.
    #[inline(never)]
    pub fn full_study(&mut self, expr: &[u8], interval: &[u8]) -> Result<(), Error> {
        let f = self.exprs.parse(expr).map_err(|_| Error::Syntax)?;
        self.study_node(Kind::Variation, f, interval)?;
        self.steps.clear();
        if self.table.restricted {
            self.steps.plain("Avec sin, cos ou tan, l'étude se fait sur", &[b"[0,2*pi]"]);
        }
        let everywhere = interval.is_empty() && !self.table.restricted;
        push_domain(&self.table, everywhere, &mut self.steps);
        push_limits(&self.table, &mut self.steps);
        self.push_derivative(f);
        push_signs(&self.table, &mut self.steps);
        push_variations(&self.table, &mut self.steps);
        if self.steps.full {
            return Err(Error::TooLong);
        }
        Ok(())
    }

    #[inline(never)]
    fn push_derivative(&mut self, f: Id) {
        self.steps.title("Dérivée", &[]);
        let mark = self.exprs.mark();
        let text: Option<Math> = self.derivative(f);
        let full = self.exprs.is_full();
        self.exprs.rollback(mark);
        match text.filter(|_| !full) {
            Some(text) => self.steps.plain("", &[b"f'(x)=", text.as_bytes()]),
            None => self.steps.plain("Je ne sais pas écrire sa formule.", &[]),
        }
    }
}

/// Une ligne avec un ensemble, ou un renvoi au tableau s'il est trop long.
fn push_set(steps: &mut Steps, label: &'static str, set: Option<Set>) {
    match set {
        Some(set) if set.is_empty() => {}
        Some(set) => steps.plain(label, &[set.as_bytes()]),
        None => {
            steps.plain(label, &[]);
            steps.plain("trop d'intervalles : voir le tableau", &[]);
        }
    }
}

#[inline(never)]
fn push_domain(table: &Table, everywhere: bool, steps: &mut Steps) {
    steps.title("Ensemble de définition", &[]);
    let set = set_where(
        table,
        |zone| zone != Zone::Undefined,
        |column, _| !matches!(column.value, Value::None),
    );
    match set {
        Some(set) if set.as_bytes() == b"]-oo,+oo[" => {
            steps.plain("f est définie pour tous les réels.", &[]);
        }
        set if everywhere => push_set(steps, "f est définie sur", set),
        set => push_set(steps, "Sur cet intervalle, f est définie sur", set),
    }
    if table.isolated {
        steps.plain("et en un point isolé, que l'étude ignore.", &[]);
    }
}

/// Les limites à l'infini et de chaque côté des valeurs interdites.
#[inline(never)]
fn push_limits(table: &Table, steps: &mut Steps) {
    let is_limit = |v: &Value| !matches!(v, Value::None);
    if !table.columns().iter().any(|c| is_limit(&c.left) || is_limit(&c.right)) {
        return;
    }
    steps.title(LIMITS, &[]);
    for column in table.columns() {
        let (left, right) = (written(&column.left), written(&column.right));
        if column.at.is_infinite() {
            let limit = if left.is_empty() { &right } else { &left };
            push_limit(column, limit, b"", steps);
        } else if left.as_bytes() == right.as_bytes() {
            push_limit(column, &left, b"", steps);
        } else {
            push_limit(column, &left, b"^-", steps);
            push_limit(column, &right, b"^+", steps);
        }
    }
}

fn push_limit(column: &Column, limit: &Number, side: &[u8], steps: &mut Steps) {
    let x = written(&column.x);
    // Le signe se poserait sur le dernier facteur seulement.
    let group = !side.is_empty() && {
        let shape = shape(x.as_bytes());
        shape.sum || shape.product
    };
    let (open, close): (&[u8], &[u8]) = if group { (b"(", b")") } else { (b"", b"") };
    match limit.as_bytes() {
        b"" => {}
        b"?" => {
            let parts = [b"x->", open, x.as_bytes(), close, side];
            steps.plain("Limite non trouvée quand", &parts);
        }
        limit => {
            let parts = [b"x->", open, x.as_bytes(), close, side, b",f(x)->", limit];
            steps.plain("Quand", &parts);
        }
    }
}

/// Une valeur du tableau ; vide s'il n'y en a pas, `?` si elle est inconnue.
fn written(value: &Value) -> Number {
    let mut out = Number::new();
    match value {
        Value::None => {}
        Value::Unknown => {
            out.push(b"?");
        }
        value => {
            push_bound(value, &mut out);
        }
    }
    out
}

#[inline(never)]
fn push_signs(table: &Table, steps: &mut Steps) {
    steps.title("Signe de f'(x)", &[]);
    if table.zones().iter().all(|z| matches!(z, Zone::Undefined | Zone::Sign(0))) {
        steps.plain("f'(x) est toujours nulle.", &[]);
        return;
    }
    for (mark, label) in [
        (Mark::Zero, "f'(x) s'annule pour x ="),
        (Mark::Undefined, "f'(x) n'est pas définie pour x ="),
    ] {
        let mut out = Set::new();
        let mut fits = true;
        let points = table.columns().iter();
        for column in points.filter(|c| c.mark == mark && !matches!(c.value, Value::None)) {
            fits &= (out.is_empty() || out.push(b",")) && push_bound(&column.x, &mut out);
        }
        push_set(steps, label, fits.then_some(out));
    }
    push_set(steps, "f'(x) > 0 sur", solutions(table, Relation::Greater));
    push_set(steps, "f'(x) < 0 sur", solutions(table, Relation::Less));
}

/// Les plus grands intervalles où f est monotone, puis ses extremums locaux.
#[inline(never)]
fn push_variations(table: &Table, steps: &mut Steps) {
    steps.title("Variations", &[]);
    let (columns, zones) = (table.columns(), table.zones());
    let mut start = 0;
    for (i, &zone) in zones.iter().enumerate() {
        let end = &columns[i + 1];
        // Un point où f' s'annule sans changer de signe n'arrête pas f.
        if zones.get(i + 1) == Some(&zone) && !matches!(end.value, Value::None) {
            continue;
        }
        let first = &columns[start];
        start = i + 1;
        let label = match zone {
            Zone::Undefined => continue,
            Zone::Sign(1) => "f est croissante sur",
            Zone::Sign(-1) => "f est décroissante sur",
            Zone::Sign(_) => "f est constante sur",
        };
        let closed = |c: &Column| c.at.is_finite() && !matches!(c.value, Value::None);
        let open: &[u8] = if closed(first) { b"[" } else { b"]" };
        let close: &[u8] = if closed(end) { b"]" } else { b"[" };
        let (from, to) = (written(&first.x), written(&end.x));
        steps.result(label, &[open, from.as_bytes(), b",", to.as_bytes(), close]);
    }
    for (i, column) in columns.iter().enumerate().skip(1) {
        let label = match (zones[i - 1], zones.get(i)) {
            _ if matches!(column.value, Value::None) => continue,
            (Zone::Sign(1), Some(Zone::Sign(-1))) => "Maximum local :",
            (Zone::Sign(-1), Some(Zone::Sign(1))) => "Minimum local :",
            _ => continue,
        };
        let (x, y) = (written(&column.x), written(&column.value));
        // `≈` remplace le signe égal.
        let equal = |y: &Number| if y.as_bytes().starts_with(b"~") { "" } else { "=" };
        let (x, y, before, after) = (x.as_bytes(), y.as_bytes(), equal(&x), equal(&y));
        if before.is_empty() {
            steps.plain(label, &[b"x", x, b",f(x)", after.as_bytes(), y]);
        } else {
            steps.plain(label, &[b"f(", x, b")", after.as_bytes(), y]);
        }
    }
}
