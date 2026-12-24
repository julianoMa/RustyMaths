//! Vérification des réponses de l'IA, et dérivées exactes.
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
        let result = Workspace::init(&mut slot).derivative(expr.as_bytes(), &mut out);
        result.map(|()| out.as_str().to_string())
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
