//! Inéquations, résolues avec le tableau de signe de la différence des deux membres.
use super::Workspace;
use crate::expr::{Id, Node};
use crate::study::{Column, Error, Kind, Mark, Table, Value, Zone};
use crate::text::Text;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relation {
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl Relation {
    pub const ALL: [Self; 4] = [Self::Less, Self::LessOrEqual, Self::Greater, Self::GreaterOrEqual];

    /// En ASCII, comme dans les formules.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Less => "<",
            Self::LessOrEqual => "<=",
            Self::Greater => ">",
            Self::GreaterOrEqual => ">=",
        }
    }

    /// Un nombre de ce signe convient-il ?
    fn accepts(self, sign: i8) -> bool {
        match self {
            Self::Less => sign < 0,
            Self::LessOrEqual => sign <= 0,
            Self::Greater => sign > 0,
            Self::GreaterOrEqual => sign >= 0,
        }
    }
}

pub(super) type Set = Text<160>;

impl Workspace {
    /// Résout `left relation right` ; un second membre vide vaut 0. Les solutions et la
    /// méthode sont dans `steps`, et le tableau de signe dans `table`. La mémoire doit
    /// venir d'être initialisée.
    #[inline(never)]
    pub fn inequality(
        &mut self,
        left: &[u8],
        relation: Relation,
        right: &[u8],
    ) -> Result<(), Error> {
        let f = self.exprs.parse(left).map_err(|_| Error::Syntax)?;
        let g = match right {
            b"" => None,
            _ => Some(self.exprs.parse(right).map_err(|_| Error::Syntax)?),
        }
        .filter(|&g| self.exprs.node(g) != Node::Rat(0, 1));
        let difference = match g {
            Some(g) => {
                let minus = self.exprs.int(-1);
                let minus = self.exprs.insert(Node::Mul(minus, g));
                self.exprs.insert(Node::Add(f, minus))
            }
            None => f,
        };
        self.study_node(Kind::Sign, difference, b"")?;
        // Une solution isolée pourrait manquer.
        if self.table.isolated {
            return Err(Error::Unsure);
        }
        self.table.difference = g.is_some();

        self.steps.clear();
        self.explain_question(f, relation, g).ok_or(Error::TooLong)?;
        self.explain_points()?;
        let set = solutions(&self.table, relation).ok_or(Error::TooLong)?;
        match set.as_bytes() {
            b"" => self.steps.result("Aucune solution", &[]),
            b"]-oo,+oo[" => self.steps.result("Tous les réels sont solutions", &[]),
            set => self.steps.result("Solutions : S =", &[set]),
        }
        if self.steps.full {
            return Err(Error::TooLong);
        }
        Ok(())
    }

    #[inline(never)]
    fn explain_question(&mut self, f: Id, relation: Relation, g: Option<Id>) -> Option<()> {
        let left = self.written(f)?;
        let symbol = relation.symbol().as_bytes();
        let Some(g) = g else {
            self.steps.title("On résout", &[left.as_bytes(), symbol, b"0"]);
            self.steps.plain("On étudie le signe de f(x).", &[]);
            return Some(());
        };
        let right = self.written(g)?;
        self.steps.title("On résout", &[left.as_bytes(), symbol, right.as_bytes()]);
        let sum = super::shape(right.as_bytes());
        let (open, close): (&[u8], &[u8]) =
            if sum.sum || sum.negative { (b"-(", b")") } else { (b"-", b"") };
        let parts = [b"d(x)=", left.as_bytes(), open, right.as_bytes(), close];
        self.steps.plain("On étudie le signe de la différence :", &parts);
        self.steps.plain("Il faut", &[b"d(x)", symbol, b"0"]);
        Some(())
    }

    /// Les zéros et les valeurs interdites.
    #[inline(never)]
    fn explain_points(&mut self) -> Result<(), Error> {
        for (mark, label) in
            [(Mark::Zero, "S'annule pour x ="), (Mark::Undefined, "N'est pas définie pour x =")]
        {
            let mut out = Set::new();
            for column in self.table.columns().iter().filter(|c| c.mark == mark) {
                let fits = (out.is_empty() || out.push(b",")) && push_bound(&column.x, &mut out);
                fits.then_some(()).ok_or(Error::TooLong)?;
            }
            if !out.is_empty() {
                self.steps.plain(label, &[out.as_bytes()]);
            }
        }
        if self.table.restricted {
            self.steps.plain("Avec sin, cos ou tan, l'étude se fait sur", &[b"[0,2*pi]"]);
        }
        Ok(())
    }
}

pub(super) fn push_bound<const N: usize>(x: &Value, out: &mut Text<N>) -> bool {
    match x {
        Value::PlusInfinity => out.push(b"+oo"),
        Value::MinusInfinity => out.push(b"-oo"),
        Value::Number(label) if !label.exact.is_empty() => out.push(label.exact.as_bytes()),
        Value::Number(label) => out.push(b"~") && out.push(label.long.as_bytes()),
        _ => false,
    }
}

/// Ensemble des solutions, comme `]-oo,1[U{2}`. `None` s'il est trop long.
pub(super) fn solutions(table: &Table, relation: Relation) -> Option<Set> {
    let zone = |zone| matches!(zone, Zone::Sign(sign) if relation.accepts(sign));
    set_where(table, zone, |column, beside| match column.mark {
        Mark::Undefined => false,
        Mark::Zero => relation.accepts(0),
        // Même signe que juste à côté, là où f est définie.
        Mark::Plain => beside,
    })
}

/// Réunion des zones et des colonnes choisies ; `point` sait si une zone voisine l'est.
pub(super) fn set_where(
    table: &Table,
    zone: impl Fn(Zone) -> bool,
    point: impl Fn(&Column, bool) -> bool,
) -> Option<Set> {
    let (columns, zones) = (table.columns(), table.zones());
    let zone = |i: Option<usize>| i.and_then(|i| zones.get(i)).is_some_and(|&z| zone(z));
    let mut set = Set::new();
    let begin = |set: &mut Set, open: &[u8], x: &Value| {
        let first = set.is_empty();
        (first || set.push(b"U")) && set.push(open) && push_bound(x, set)
    };
    for (i, column) in columns.iter().enumerate() {
        let (before, after) = (zone(i.checked_sub(1)), zone(Some(i)));
        let here = column.at.is_finite() && point(column, before || after);
        if before && !(here && after) {
            let close: &[u8] = if here { b"]" } else { b"[" };
            (set.push(b",") && push_bound(&column.x, &mut set) && set.push(close)).then_some(())?;
        }
        if after && !(here && before) {
            let open: &[u8] = if here { b"[" } else { b"]" };
            begin(&mut set, open, &column.x).then_some(())?;
        }
        if here && !before && !after {
            (begin(&mut set, b"{", &column.x) && set.push(b"}")).then_some(())?;
        }
    }
    Some(set)
}
