//! Inéquations, comparées à des ensembles de solutions trouvés à la main.
use rustymaths::memory::Memory;
use rustymaths::study::{Error, Look, Relation};

/// L'ensemble des solutions, ou la phrase qui le remplace.
fn solve(left: &str, relation: &str, right: &str) -> Result<String, Error> {
    let mut memory = Box::new(Memory::new());
    let work = memory.new_workspace();
    let relation = Relation::ALL.into_iter().find(|r| r.symbol() == relation).unwrap();
    work.inequality(left.as_bytes(), relation, right.as_bytes())?;
    let (_, label, set) = work.steps.lines().find(|l| l.0 == Look::Result).unwrap();
    let set = std::str::from_utf8(set).unwrap();
    Ok(if set.is_empty() { label.into() } else { set.into() })
}

#[test]
fn ensembles() {
    const NONE: &str = "Aucune solution";
    const ALL: &str = "Tous les réels sont solutions";
    for (left, relation, right, expected) in [
        ("x^2-5x+6", "<", "", "]2,3["),
        ("x^2-5x+6", "<=", "0", "[2,3]"),
        ("x^2-5x+6", ">", "", "]-oo,2[U]3,+oo["),
        ("x^2-5x+6", ">=", "", "]-oo,2]U[3,+oo["),
        ("2x+1", ">", "4-x", "]1,+oo["),
        ("-2x", "<=", "-3", "[3/2,+oo["),
        ("x^2", ">", "", "]-oo,0[U]0,+oo["),
        ("x^2", ">=", "", ALL),
        ("x^2", "<=", "", "{0}"),
        ("x^2", "<", "", NONE),
        ("x^2+1", ">", "", ALL),
        ("x^2*(x-1)", ">=", "", "{0}U[1,+oo["),
        ("(x+1)/(x-2)", "<=", "", "[-1,2["),
        ("(x+1)/(x-2)", ">=", "", "]-oo,-1]U]2,+oo["),
        ("1/x", "<", "1", "]-oo,0[U]1,+oo["),
        ("(x^2-1)/(x-1)", ">", "", "]-1,1[U]1,+oo["),
        ("ln(x)", "<=", "1", "]0,exp(1)]"),
        ("ln(x)", ">", "-oo", "erreur"),
        ("sqrt(x)", "<", "2", "[0,4["),
        ("sqrt(x)", ">", "2", "]4,+oo["),
        ("sqrt(4-x^2)", ">=", "", "[-2,2]"),
        ("sqrt(4-x^2)", ">", "", "]-2,2["),
        ("exp(x)", ">", "2", "]ln(2),+oo["),
        ("exp(x)", "<", "0", NONE),
        ("x^2", "<", "2", "]-sqrt(2),sqrt(2)["),
        ("sin(x)", ">", "1/2", "]pi/6,5*pi/6["),
        ("cos(x)", ">=", "0", "[0,pi/2]U[3*pi/2,2*pi]"),
        ("(x+1)/(x-2)", "<=", "4-x/2", "]-oo,2["),
        ("(sin(x)+cos(x))*exp(-x)", ">", "1/2", "[0,~1.013481["),
        ("x", "<=", "x", ALL),
        ("x", "<", "x", NONE),
        ("abs(x-1)", "<", "3", "]-2,4["),
        ("exp(x)", ">", "x+2", "]-oo,~-1.841406[U]~1.146193,+oo["),
        // Un point isolé du domaine manquerait au tableau.
        ("sqrt(x^2*(x-1))", ">=", "", "erreur"),
    ] {
        let found = solve(left, relation, right).unwrap_or("erreur".into());
        assert_eq!(found, expected, "{left} {relation} {right}");
    }
}

/// L'ensemble trouvé contient les mêmes points que l'inéquation, valeur par valeur.
#[test]
fn points_au_hasard() {
    let mut memory = Box::new(Memory::new());
    let mut checked = 0;
    for a in -3..=3i32 {
        for b in -3..=3i32 {
            for (left, f) in [
                (format!("(x-{})*(x-{})", a + 3, b + 3), 0),
                (format!("(x-{})/(x-{})", a + 3, b + 3), 1),
                (format!("x^3+{}x^2-{}x", a + 3, b + 3), 2),
            ] {
                let (p, q) = ((a + 3) as f64, (b + 3) as f64);
                let f = |x: f64| match f {
                    0 => (x - p) * (x - q),
                    1 => (x - p) / (x - q),
                    _ => x * x * x + p * x * x - q * x,
                };
                for relation in Relation::ALL {
                    let work = memory.new_workspace();
                    work.inequality(left.as_bytes(), relation, b"1/2").unwrap();
                    let (_, label, set) = work.steps.lines().find(|l| l.0 == Look::Result).unwrap();
                    let set = String::from_utf8(set.to_vec()).unwrap();
                    for i in -40..=40 {
                        let x = i as f64 * 0.2137;
                        let y = f(x) - 0.5;
                        let expected = match relation {
                            Relation::Less => y < 0.0,
                            Relation::LessOrEqual => y <= 0.0,
                            Relation::Greater => y > 0.0,
                            Relation::GreaterOrEqual => y >= 0.0,
                        };
                        let expected = expected && y.is_finite();
                        assert_eq!(contains(&set, label, x), expected, "{left} {x} {set}");
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 10000);
}

fn contains(set: &str, label: &str, x: f64) -> bool {
    if set.is_empty() {
        return label.starts_with("Tous");
    }
    set.split('U').any(|part| {
        let mut bounds = part[1..part.len() - 1].split(',').map(value);
        let low = bounds.next().unwrap();
        let Some(high) = bounds.next() else { return x == low };
        low < x && x < high || part.starts_with('[') && x == low || part.ends_with(']') && x == high
    })
}

fn value(text: &str) -> f64 {
    use rustymaths::expr::Exprs;
    use rustymaths::num::Num;
    match text.trim_start_matches('~') {
        "-oo" => f64::NEG_INFINITY,
        "+oo" => f64::INFINITY,
        text => {
            let mut slot = Box::new(std::mem::MaybeUninit::uninit());
            let exprs = Exprs::init(&mut slot);
            let id = exprs.parse(text.as_bytes()).unwrap();
            exprs.eval(id, Num::ZERO).value()
        }
    }
}
