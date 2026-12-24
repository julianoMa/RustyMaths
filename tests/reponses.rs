//! Réponses du modèle PyTorch de `entrainement/`, que le moteur doit retrouver.
use rustymaths::model::{Model, State};
use rustymaths::query::{ask, space_operators, Task};
use rustymaths::text::Text;

static WEIGHTS: &[u8] = include_bytes!("../assets/weights.bin");

#[test]
fn memes_reponses_que_l_entrainement() {
    let model = Model::load(WEIGHTS).unwrap();
    let mut state = Box::new(State::new());
    for (task, expr, point, expected) in [
        (Task::Derive, "x^3+2*x", "", "3*x^2+2"),
        (Task::Derive, "x*cos(x)", "", "cos(x)-x*sin(x)"),
        (Task::Derive, "exp(x^2)", "", "2*x*exp(x^2)"),
        (Task::Primitive, "x^2", "", "x^3/3+C"),
        (Task::Primitive, "3*x^4-2*x+1", "", "3*x^5/5-x^2+x+C"),
        (Task::Solve, "x^2-5*x+6", "", "2,3"),
        (Task::Solve, "x^3-x", "", "-1,0,1"),
        (Task::Solve, "x^2+1", "", "aucune"),
        (Task::Limit, "sin(x)/x", "0", "1"),
        (Task::Limit, "1/x", "oo", "0"),
        (
            Task::Derive,
            "sin(x)+cos(x)+tan(x)+x^3+x^4+x^5+x^6+x^7+x^8+x^9+1+2+3+4",
            "",
            "Trop long pour ma memoire",
        ),
    ] {
        let mut out = Text::<80>::new();
        let spaced = space_operators(expr.as_bytes());
        assert!(ask(
            &model,
            &mut state,
            task,
            spaced.as_bytes(),
            point.as_bytes(),
            &mut out,
            || false
        ));
        assert_eq!(out.as_str(), expected, "{expr}");
    }
}
