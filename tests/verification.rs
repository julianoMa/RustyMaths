//! Vérification des réponses de l'IA, et réponses calculées sans elle.
use std::mem::MaybeUninit;

use rustymaths::query::Task;
use rustymaths::study::Verdict::{self, Missing, Right, Unsure, Wrong};
use rustymaths::study::{Error, Workspace};
use rustymaths::text::Text;

fn check(task: Task, cases: &[(&str, &str, &str, Verdict)]) {
    let mut failures = String::new();
    for &(expr, point, answer, expected) in cases {
        let mut slot = Box::new(MaybeUninit::uninit());
        let work = Workspace::init(&mut slot);
        let found = work.check(task, expr.as_bytes(), point.as_bytes(), answer.as_bytes());
        if found != expected {
            failures += &format!("{expr} [{point}] {answer} : {found:?}, attendu {expected:?}\n");
        }
    }
    assert!(failures.is_empty(), "\n{failures}");
}

#[test]
fn derivees_exactes() {
    let derive = |expr: &str| {
        let mut slot = Box::new(MaybeUninit::uninit());
        let mut out = Text::<168>::new();
        let result = Workspace::init(&mut slot).exact(Task::Derive, expr.as_bytes(), b"", &mut out);
        result.map(|_| out.as_str().to_string())
    };
    for (expr, expected) in [
        ("5", "0"),
        ("x^3-3x+1", "3*x^2-3"),
        ("(x+1)*(x-4)", "2*x-3"),
        ("(x+1)^7", "7*(x+1)^6"),
        ("exp(x^2)", "2*x*exp(x^2)"),
        ("x*exp(x)-exp(x)", "x*exp(x)"),
        ("x*ln(x)-x", "ln(x)"),
        ("ln(x)/x", "(1-ln(x))/x^2"),
        ("4-ln(x)+x", "-1/x+1"),
        ("tan(x)", "1/cos(x)^2"),
        ("sqrt(3x+1)", "3/(2*sqrt(3*x+1))"),
        ("x^(1/2)*(x+1)", "(3*x+1)/(2*sqrt(x))"),
        ("sin(x)^2+cos(x)^2", "0"),
        ("x^(1/3)", "x^(-2/3)/3"),
        ("x^x", "(ln(x)+1)*x^x"),
        ("log(x)", "1/(x*ln(10))"),
    ] {
        assert_eq!(derive(expr).as_deref(), Ok(expected), "{expr}");
    }
    assert_eq!(derive("x+*2"), Err(Error::Syntax));
}

#[test]
fn derivees_et_primitives() {
    check(
        Task::Derive,
        &[
            ("x^2", "", "2*x", Right),
            ("exp(x^2)", "", "exp(x)+x*exp(x)", Wrong),
            ("tan(x)", "", "tan(x)^2+1", Right),
            ("x^2", "", "2*x+", Unsure),
        ],
    );
    check(
        Task::Primitive,
        &[
            ("x^2", "", "x^3/3+C", Right),
            ("x^2", "", "1/3*x^3   + C", Right),
            ("x^2", "", "x^3/2+C", Wrong),
            ("0", "", "C", Right),
            ("1/x", "", "ln(|x|)+C", Right),
            ("-1/(2x)", "", "C-ln(|x|)/2", Right),
            ("-5/(x^2+9)", "", "-5*arctan(x/3)/3+C", Right),
            ("1/sqrt(1-x^2)", "", "arcsin(x)+C", Right),
            ("x", "", "C*x^2/2", Unsure),
        ],
    );
}

#[test]
fn equations() {
    check(
        Task::Solve,
        &[
            ("x^2-5x+6", "", "2,3", Right),
            ("x^2-5x+6", "", "2", Missing),
            ("x^2-5x+6", "", "2,4", Wrong),
            ("x^2-5x+6", "", "aucune", Wrong),
            ("x^2+1", "", "aucune", Right),
            ("x^3-x", "", "(0-sqrt(8))/2, (0+sqrt(8))/2", Wrong),
            ("x^2-x-1", "", "(1-sqrt(5))/2,(1+sqrt(5))/2", Right),
            ("(x-1)^2", "", "1", Right),
            // -1 annule le numérateur, mais f n'y est pas définie.
            ("(x^2-1)/(x+1)", "", "-1,1", Wrong),
            ("(x^2-1)/(x+1)", "", "1", Right),
            ("exp(x-6)-3", "", "ln(3)+6", Right),
            ("exp(x)", "", "aucune", Right),
            ("sin(x)", "", "k*pi", Right),
            ("sin(x)", "", "2*k*pi", Missing),
            ("sin(x)", "", "k*pi/2", Wrong),
            ("sin(x)", "", "0", Missing),
            ("cos(x)-1", "", "0", Missing),
            ("cos(x/20)", "", "aucune", Wrong),
            ("sin(x)-2", "", "aucune", Right),
            ("cos(x)", "", "pi/2+k*pi", Right),
            ("x-x", "", "aucune", Unsure),
            ("sqrt(x^2)-x", "", "0", Unsure),
        ],
    );
}

#[test]
fn limites() {
    check(
        Task::Limit,
        &[
            ("sin(x)/x", "0", "1", Right),
            ("sin(x)/x", "0", "0", Wrong),
            ("(tan(x)-x)/x^3", "0", "1/3", Right),
            ("sin(x)/x", "oo", "0", Right),
            ("sin(x)", "oo", "aucune", Right),
            ("cos(9x)", "oo", "aucune", Right),
            ("sin(x)", "oo", "1", Wrong),
            ("x+sin(x)", "oo", "oo", Right),
            ("1/x", "0", "aucune", Right),
            ("1/x", "0", "oo", Wrong),
            ("1/x", "0+", "oo", Right),
            ("1/x", "0-", "-oo", Right),
            ("ln(x)", "0", "-oo", Right),
            ("(1+1/x)^x", "oo", "exp(1)", Right),
            ("x^2+x", "2", "6", Right),
            ("x^2+x", "2", "5", Wrong),
            ("x^2", "abc", "0", Unsure),
        ],
    );
}

/// Réponse calculée sans l'IA ; `~` annonce une valeur arrondie.
fn exact(task: Task, cases: &[(&str, &str, &str)]) {
    for &(expr, point, expected) in cases {
        let mut slot = Box::new(MaybeUninit::uninit());
        let mut out = Text::<168>::new();
        let work = Workspace::init(&mut slot);
        let found = work.exact(task, expr.as_bytes(), point.as_bytes(), &mut out);
        let verdict = if expected.contains('~') { Verdict::Rounded } else { Verdict::Exact };
        if expected.is_empty() {
            assert!(found.is_err(), "{expr} : {out:?}");
        } else {
            assert_eq!((out.as_str(), found), (expected, Ok(verdict)), "{expr}");
        }
    }
}

#[test]
fn primitives_sans_ia() {
    exact(
        Task::Primitive,
        &[
            ("0", "", "C"),
            ("3x^2-4x+1", "", "x^3-2*x^2+x+C"),
            ("(2x+1)^5", "", "(2*x+1)^6/12+C"),
            ("cos(x)^2", "", "x/2+sin(2*x)/4+C"),
            ("tan(x)^2", "", "tan(x)-x+C"),
            ("tan(x)", "", "-ln(|cos(x)|)+C"),
            ("ln(x)", "", "x*ln(x)-x+C"),
            ("x*exp(2x)", "", "(2*x-1)*exp(2*x)/4+C"),
            ("x*exp(x^2)", "", "exp(x^2)/2+C"),
            ("exp(-x)*cos(x)", "", "(sin(x)-cos(x))*exp(-x)/2+C"),
            ("x/(x^2+1)", "", "ln(x^2+1)/2+C"),
            ("1/(x^2+9)", "", "arctan(x/3)/3+C"),
            ("1/(x*(x+1))", "", "ln(|x|)-ln(|x+1|)+C"),
            ("1/sqrt(4-x^2)", "", "arcsin(x/2)+C"),
            ("9x^4*ln(x)", "", "9*x^5*ln(x)/5-9*x^5/25+C"),
            // pi ne doit pas devenir 355/113.
            ("pi*x", "", "pi*x^2/2+C"),
            ("exp(x^2)", "", ""),
            ("x*tan(x)", "", ""),
        ],
    );
}

#[test]
fn equations_sans_ia() {
    exact(
        Task::Solve,
        &[
            ("x^2-5x+6", "", "2,3"),
            ("x^2+1", "", "aucune"),
            ("x^3-x-1", "", "~1.324718"),
            ("exp(2x)-3exp(x)+2", "", "0,ln(2)"),
            ("x^2/x", "", "aucune"),
            ("sin(x)", "", "k*pi"),
            ("cos(x)+1", "", "pi+2*k*pi"),
            ("sin(x)-1/2", "", "pi/6+2*k*pi,5*pi/6+2*k*pi"),
            ("tan(2x)-1", "", "pi/8+k*pi/2"),
            ("sin(pi*x)-1/2", "", "1/6+2*k,5/6+2*k"),
            ("sin(x)-0.3", "", "~0.3046927+2*k*pi,~2.8369+2*k*pi"),
            // La première solution est loin de 0.
            ("cos(x/20)", "", "10*pi+20*k*pi"),
            ("sin(x)-2", "", "aucune"),
            ("x+sin(x)", "", ""),
            ("x-x", "", ""),
        ],
    );
}

#[test]
fn limites_sans_ia() {
    exact(
        Task::Limit,
        &[
            ("sin(x)/x", "0", "1"),
            ("sin(x)/x", "oo", "0"),
            ("sin(x)", "oo", "aucune"),
            ("1/x", "0", "aucune"),
            ("1/x", "0-", "-oo"),
            ("x^4", "6", "1296"),
            ("(1-cos(4x))/x^2", "0", "8"),
            ("(tan(x)-x)/x^3", "0", "1/3"),
            ("sqrt(x^2+x)-x", "oo", "1/2"),
            ("(1+1/x)^x", "oo", "~2.718282"),
            ("sqrt(x)", "-3", ""),
        ],
    );
}
