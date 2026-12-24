//! Arrêt d'un calcul en cours, comme avec la touche Retour.
use std::cell::Cell;

use rustymaths::memory::Memory;
use rustymaths::model::{Model, State};
use rustymaths::query::{ask, Task};
use rustymaths::study::{Kind, Relation};
use rustymaths::text::Text;

static WEIGHTS: &[u8] = include_bytes!("../assets/weights.bin");

thread_local! {
    /// Nombre d'appels de `stop`, et celui à partir duquel elle est vraie.
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static LIMIT: Cell<u32> = const { Cell::new(u32::MAX) };
}

fn stop() -> bool {
    CALLS.set(CALLS.get() + 1);
    CALLS.get() > LIMIT.get()
}

fn start(limit: u32) {
    CALLS.set(0);
    LIMIT.set(limit);
}

const EXPRS: [&str; 8] = [
    "tan(x)-1",
    "sin(x)+x",
    "x^3-x-1",
    "x^9-x^7+3x^5-x+1",
    "tan(x)+1/(x-1)",
    "(x+1)*exp(2x)*sin(x)/(1+x^2)",
    "sqrt(x/(x+1))-ln(x)",
    "x^x-2",
];

/// Un calcul arrêté finit aussitôt : `stop` n'est plus appelée.
#[test]
fn calculs() {
    let mut memory = Box::new(Memory::new());
    let mut stopped = 0;
    for expr in EXPRS.map(str::as_bytes) {
        for limit in [0, 1, 2, 5, 11, 23, 60] {
            let mut out = Text::<168>::new();
            for action in 0..10 {
                start(limit);
                let work = memory.new_workspace().stop_when(stop);
                match action {
                    0 => drop(work.study(Kind::Sign, expr, b"")),
                    1 => drop(work.study(Kind::Variation, expr, b"")),
                    2 => drop(work.exact(Task::Solve, expr, b"", &mut out)),
                    3 => drop(work.exact(Task::Limit, expr, b"oo", &mut out)),
                    4 => drop(work.tangent(expr, b"2")),
                    5 => drop(work.inequality(expr, Relation::Less, b"x")),
                    6 => drop(work.check(Task::Solve, expr, b"", b"0,1")),
                    7 => drop(work.integral(expr, b"0.1,30")),
                    8 => drop(work.has_no_primitive(expr)),
                    _ => drop(work.explain(Task::Solve, expr, b"", b"0,1")),
                }
                assert_eq!(work.is_stopped(), CALLS.get() > limit);
                assert!(CALLS.get() <= limit + 1);
                stopped += work.is_stopped() as u32;
            }
        }
    }
    assert!(stopped > 100, "{stopped}");
}

#[test]
fn modele() {
    let model = Model::load(WEIGHTS).unwrap();
    let mut state = Box::new(State::new());
    let mut out = Text::<80>::new();
    for limit in [0, 7, 60] {
        start(limit);
        assert!(!ask(&model, &mut state, Task::Derive, b"x^3 +2*x", b"", &mut out, stop));
        assert_eq!(CALLS.get(), limit + 1);
    }
    // La question suivante n'en garde pas de trace.
    start(u32::MAX);
    assert!(ask(&model, &mut state, Task::Derive, b"x^3 +2*x", b"", &mut out, stop));
    assert_eq!(out.as_str(), "3*x^2+2");
}
