//! Tableaux de signe et de variation, comparés à des études faites à la main.
use std::mem::MaybeUninit;

use rustymaths::study::{Error, Kind, Mark, Value, Workspace, Zone};

fn text(value: &Value) -> String {
    match value {
        Value::None => String::new(),
        Value::Unknown => "?".into(),
        Value::PlusInfinity => "+oo".into(),
        Value::MinusInfinity => "-oo".into(),
        Value::Number(label) if label.exact.is_empty() => format!("~{}", label.short.as_str()),
        Value::Number(label) => label.exact.as_str().into(),
    }
}

/// Une colonne s'écrit `x`, `x:0` (zéro), `x:||` (non défini), suivie de la
/// valeur ou des limites ; une zone s'écrit `+`, `-`, `=` ou `#` (non définie).
fn table(kind: Kind, expr: &str, interval: &str) -> Result<String, Error> {
    let mut slot = Box::new(MaybeUninit::uninit());
    let work = Workspace::init(&mut slot);
    work.study(kind, expr.as_bytes(), interval.as_bytes())?;
    let table = work.table();
    let mut out = String::new();
    for (i, c) in table.columns().iter().enumerate() {
        out += &text(&c.x);
        out += match c.mark {
            Mark::Plain => "",
            Mark::Zero => ":0",
            Mark::Undefined => ":||",
        };
        if kind == Kind::Variation {
            out += &match (&c.value, text(&c.left), text(&c.right)) {
                (Value::None, l, r) if l.is_empty() || r.is_empty() => format!("[{l}{r}]"),
                (Value::None, l, r) => format!("[{l}|{r}]"),
                (value, ..) => format!("[{}]", text(value)),
            };
        }
        out += match table.zones().get(i) {
            None => "",
            Some(Zone::Undefined) => " # ",
            Some(Zone::Sign(0)) => " = ",
            Some(Zone::Sign(1)) => " + ",
            Some(Zone::Sign(_)) => " - ",
        };
    }
    Ok(out)
}

fn check(kind: Kind, cases: &[(&str, &str, &str)]) {
    let mut failures = String::new();
    for &(expr, interval, expected) in cases {
        let found = table(kind, expr, interval).unwrap_or_else(|e| format!("{e:?}"));
        if found != expected {
            failures += &format!("{expr} [{interval}]\n  attendu {expected}\n  obtenu  {found}\n");
        }
    }
    assert!(failures.is_empty(), "\n{failures}");
}

#[test]
fn signes() {
    check(
        Kind::Sign,
        &[
            ("x^2-5*x+6", "", "-oo + 2:0 - 3:0 + +oo"),
            ("-2*x+3", "", "-oo + 3/2:0 - +oo"),
            ("x^2+1", "", "-oo + +oo"),
            ("(x-1)^2", "", "-oo + 1:0 + +oo"),
            ("x^2-2*x+1", "", "-oo + 1:0 + +oo"),
            ("x^3-3*x^2+3*x-1", "", "-oo - 1:0 + +oo"),
            ("x^2-x-1", "", "-oo + (1-sqrt(5))/2:0 - (1+sqrt(5))/2:0 + +oo"),
            ("x^4-4*x^2+4", "", "-oo + -sqrt(2):0 + sqrt(2):0 + +oo"),
            ("x^2-1000000", "", "-oo + -1000:0 - 1000:0 + +oo"),
            ("(x+1)/(x-2)", "", "-oo + -1:0 - 2:|| + +oo"),
            ("(x^2-1)/(x-1)", "", "-oo - -1:0 + 1:|| + +oo"),
            ("1/x^2", "", "-oo + 0:|| + +oo"),
            ("1-1/x^2", "", "-oo + -1:0 - 0:|| - 1:0 + +oo"),
            ("ln(x)", "", "0:|| - 1:0 + +oo"),
            ("ln(x)-1", "", "0:|| - exp(1):0 + +oo"),
            ("ln(x^2-3)", "", "-oo + -2:0 - -sqrt(3):|| # sqrt(3):|| - 2:0 + +oo"),
            ("exp(x)-2", "", "-oo - ln(2):0 + +oo"),
            ("exp(2x)-3exp(x)+2", "", "-oo + 0:0 - ln(2):0 + +oo"),
            ("x*exp(-x)", "", "-oo - 0:0 + +oo"),
            ("sqrt(x)-2", "", "0 - 4:0 + +oo"),
            ("sqrt(4-x^2)", "", "-2:0 + 2:0"),
            ("sin(x)", "", "0:0 + pi:0 - 2*pi:0"),
            ("2*cos(x)-1", "-pi,pi", "-pi - -pi/3:0 + pi/3:0 - pi"),
            ("1-sin(x)", "0,2pi", "0 + pi/2:0 + 2*pi"),
            ("tan(x)", "0,pi", "0:0 + pi/2:|| - pi:0"),
            ("x^2-4", "0,5", "0 - 2:0 + 5"),
            ("5", "", "-oo + +oo"),
            ("x-x", "", "-oo = +oo"),
            ("sin(x)-x", "-1,1", "-1 + 0:0 - 1"),
            ("ln(x)+50", "", "0:|| - exp(-50):0 + +oo"),
            ("ln(x)-20", "", "0:|| - exp(20):0 + +oo"),
        ],
    );
}

#[test]
fn variations() {
    check(
        Kind::Variation,
        &[
            ("x^2", "", "-oo[+oo] - 0:0[0] + +oo[+oo]"),
            ("x^3-3*x+1", "", "-oo[-oo] + -1:0[3] - 1:0[-1] + +oo[+oo]"),
            ("x^3", "", "-oo[-oo] + 0:0[0] + +oo[+oo]"),
            ("-x^2+4*x-1", "0,5", "0[-1] + 2:0[3] - 5[-6]"),
            ("1/x", "", "-oo[0] - 0:||[-oo|+oo] - +oo[0]"),
            ("x+1/x", "", "-oo[-oo] + -1:0[-2] - 0:||[-oo|+oo] - 1:0[2] + +oo[+oo]"),
            ("(2*x+1)/(x-1)", "", "-oo[2] - 1:||[-oo|+oo] - +oo[2]"),
            ("(x^2-1)/(x-1)", "", "-oo[-oo] + 1:||[2|2] + +oo[+oo]"),
            ("x*exp(x)", "", "-oo[0] - -1:0[-exp(-1)] + +oo[+oo]"),
            ("x^2*exp(-x)", "", "-oo[+oo] - 0:0[0] + 2:0[4*exp(-2)] - +oo[0]"),
            ("ln(x)/x", "", "0:||[-oo] + exp(1):0[exp(-1)] - +oo[0]"),
            ("x*ln(x)", "", "0:||[0] - exp(-1):0[-exp(-1)] + +oo[+oo]"),
            ("x-ln(x)", "", "0:||[+oo] - 1:0[1] + +oo[+oo]"),
            ("exp(x)/x^3", "", "-oo[0] - 0:||[-oo|+oo] - 3:0[exp(3)/27] + +oo[+oo]"),
            ("exp(1/x)", "", "-oo[1] - 0:||[0|+oo] - +oo[1]"),
            ("exp(x)-x", "", "-oo[+oo] - 0:0[1] + +oo[+oo]"),
            ("sqrt(x)", "", "0:||[0] + +oo[+oo]"),
            ("sqrt(x^2+1)-x", "", "-oo[+oo] - +oo[0]"),
            ("sqrt(x^2+x)-x", "1,oo", "1[-1+sqrt(2)] + +oo[1/2]"),
            ("sqrt(4-x^2)", "", "-2:||[0] + 0:0[2] - 2:||[0]"),
            ("sin(x)", "", "0[0] + pi/2:0[1] - 3*pi/2:0[-1] + 2*pi[0]"),
            ("sin(x)/x", "-1,1", "-1[~0.8415] + 0:||[1|1] - 1[~0.8415]"),
            ("tan(x)", "0,pi", "0[0] + pi/2:||[+oo|-oo] + pi[0]"),
            ("x+sin(x)", "0,2pi", "0[0] + pi:0[pi] + 2*pi[2*pi]"),
            ("abs(x)", "", "-oo[+oo] - 0:||[0] + +oo[+oo]"),
            ("sqrt(x^4)", "", "-oo[+oo] - 0:0[0] + +oo[+oo]"),
            ("3", "", "-oo[3] = +oo[3]"),
            ("sin(x)^2+cos(x)^2", "0,1", "0[1] = 1[1]"),
            ("ln(x)", "", "0:||[-oo] + +oo[+oo]"),
            ("x*sqrt(x/3)", "", "0:0[0] + +oo[+oo]"),
            ("5-1/ln(x)", "", "0:||[5] + 1:||[+oo|-oo] + +oo[5]"),
            ("exp(x)/(exp(x)+1)", "", "-oo[0] + +oo[1]"),
            ("exp(-x^2)", "", "-oo[0] + 0:0[1] - +oo[0]"),
            ("x^x", "", "0:||[1] - exp(-1):0[~0.6922] + +oo[+oo]"),
            ("x^4-2*x^2", "", "-oo[+oo] - -1:0[-1] + 0:0[0] - 1:0[-1] + +oo[+oo]"),
        ],
    );
}

#[test]
fn erreurs() {
    for (expr, interval, expected) in [
        ("x+", "", Error::Syntax),
        ("x", "3,1", Error::Interval),
        ("x", "2", Error::Interval),
        ("x", "0,x", Error::Interval),
        ("sin(x)", "0,oo", Error::Periodic),
        ("sin(50*x)", "", Error::TooMany),
        ("ln(-1-x^2)", "", Error::Undefined),
        // Un extremum en exp(730), trop loin pour les f64 : pas de tableau faux.
        ("(ln(x)-9^3)*x", "", Error::Unsure),
        ("1/0", "", Error::Undefined),
    ] {
        assert_eq!(table(Kind::Variation, expr, interval), Err(expected), "{expr}");
    }
}

/// Chaque faute est montrée au bon endroit.
#[test]
fn fautes_de_saisie() {
    let mut slot = Box::new(MaybeUninit::uninit());
    let work = Workspace::init(&mut slot);
    assert_eq!(work.mistake(b"x+1"), None);
    assert_eq!(work.mistake(b"x+*2").unwrap().at, 2);
    for (text, at) in [
        ("", None),
        ("0,5", None),
        ("-oo,exp(1)", None),
        ("-pi,oo", None),
        ("3", Some(1)),
        ("0,", Some(2)),
        ("3,1", Some(1)),
        ("0,x", Some(2)),
        ("0,2+x", Some(4)),
        ("0,2+", Some(4)),
        ("0,1,2", Some(3)),
        ("ln(0),1", Some(0)),
    ] {
        assert_eq!(work.interval_mistake(text.as_bytes()).map(|m| m.at), at, "{text}");
    }
    for (text, at) in
        [("0+", None), ("-oo", None), ("pi/2-", None), ("x", Some(0)), ("1/", Some(2))]
    {
        assert_eq!(work.point_mistake(text.as_bytes()).map(|m| m.at), at, "{text}");
    }
}

/// Le modèle et l'étude se partagent la mémoire : passer de l'un à l'autre ne
/// change pas les réponses.
#[test]
fn memoire_partagee() {
    use rustymaths::memory::Memory;
    use rustymaths::model::Model;
    use rustymaths::query::{ask, Task};
    use rustymaths::text::Text;

    let model = Model::load(include_bytes!("../assets/weights.bin")).unwrap();
    let mut memory = Box::new(Memory::new());
    for _ in 0..2 {
        assert!(memory.workspace().is_none());
        memory.new_workspace().study(Kind::Sign, b"x-1", b"").unwrap();
        assert_eq!(memory.workspace().unwrap().table().columns().len(), 3);
        let mut out = Text::<80>::new();
        assert!(ask(&model, memory.state(), Task::Derive, b"x^3 +2*x", b"", &mut out, || false));
        assert_eq!(out.as_str(), "3*x^2+2");
    }
}
