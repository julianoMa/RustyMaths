//! Étapes de calcul affichées sous les réponses.
use rustymaths::memory::Memory;
use rustymaths::query::Task::{self, Derive, Limit, Primitive, Solve};
use rustymaths::study::Look;
use rustymaths::text::Text;

/// Les étapes, une par ligne ; vide s'il n'y en a pas.
fn steps(task: Task, expr: &str, point: &str) -> String {
    let mut memory = Box::new(Memory::new());
    let mut answer = Text::<168>::new();
    let (expr, point) = (expr.as_bytes(), point.as_bytes());
    if memory.new_workspace().exact(task, expr, point, &mut answer).is_err() {
        return "pas de réponse".into();
    }
    let work = memory.new_workspace();
    work.explain(task, expr, point, answer.as_bytes());
    let mut out = String::new();
    for (look, label, formula) in work.steps.lines() {
        let mark = match look {
            Look::Title => "# ",
            Look::Rule => "| ",
            Look::Plain => "  ",
            Look::Result => "= ",
        };
        let formula = std::str::from_utf8(formula).unwrap();
        out += &format!("{mark}{label} {formula}\n");
    }
    out
}

/// Les accents que l'écran sait écrire, et rien qui manque à la police.
fn is_displayable(c: char) -> bool {
    c.is_ascii() || "àèéùÀÉΔ·".contains(c)
}

#[test]
fn methodes() {
    for (task, expr, point, expected) in [
        (Derive, "x^2*exp(3x)", "", "u=x^2,u'=2*x"),
        (Derive, "x^2*exp(3x)", "", "Donc 2*x*exp(3*x)+x^2*3*exp(3*x)"),
        (Derive, "sin(x)/x", "", "Quotient : (u/v)'=(u'*v-u*v')/v^2"),
        (Derive, "ln(x^2+1)", "", "Donc 2*x/(x^2+1)"),
        (Derive, "x^3-3x+1", "", "(-3*x)'=-3"),
        (Solve, "x^2-5x+6", "", "delta=(-5)^2-4*1*6=1"),
        (Solve, "2x^2+x+4", "", "Δ < 0 : aucune solution réelle."),
        (Solve, "x^3-6x^2+11x-6", "", "(x-1)*(x^2-5*x+6)=0"),
        (Solve, "x^4-5x^2+6", "", "On pose X=x^2"),
        (Solve, "(x^2-1)/(x-1)", "", "À exclure, car f n'y est pas définie : x=1"),
        (Solve, "sin(x)-1/2", "", "ou x=5*pi/6+2*k*pi"),
        (Solve, "x*exp(x)-exp(x)", "", "On factorise : (x-1)*exp(x)=0"),
        (Primitive, "x*exp(x^2)", "", "x*exp(x^2)=1/2*u'*exp(u)"),
        (Primitive, "x*exp(x)", "", "Donc x*exp(x)-int(exp(x))"),
        (Primitive, "3x^4-2x+1", "", "Donc 3*x^5/5"),
        (Limit, "(x^2-4)/(x-2)", "2", "On simplifie : x+2"),
        (Limit, "sin(x)/x", "0", "g'(0)=1"),
        (Limit, "(3x^2+1)/(2x^2-x)", "oo", "Leur quotient vaut 3/2"),
        (Limit, "1/x", "0", "= Pas de limite"),
        (Limit, "x*exp(x)", "-oo", "Croissances comparées"),
    ] {
        let steps = steps(task, expr, point);
        assert!(steps.contains(expected), "{expr}\n{steps}");
        assert!(steps.lines().any(|line| line.starts_with("= ")), "{expr}\n{steps}");
    }
}

/// Les étapes à découvrir une par une : combien, et le nombre de lignes de chacune.
#[test]
fn une_par_une() {
    for (task, expr, point, expected) in [
        // La règle avec le titre, u et u', le résultat brut, puis simplifié.
        (Derive, "1/(x+x)", "", &[2, 1, 1, 1][..]),
        // « on remplace x par 2 » finit une phrase.
        (Limit, "x^2", "2", &[3, 1, 1]),
        // « ou x=... » et « où k est un entier » vont avec ce qui précède.
        (Solve, "sin(x)-1/2", "", &[1, 1, 1, 2, 2]),
    ] {
        let mut memory = Box::new(Memory::new());
        let mut answer = Text::<168>::new();
        let (expr, point) = (expr.as_bytes(), point.as_bytes());
        memory.new_workspace().exact(task, expr, point, &mut answer).unwrap();
        let work = memory.new_workspace();
        assert!(work.explain(task, expr, point, answer.as_bytes()));
        let steps = &work.steps;
        let ends: Vec<_> = (0..=steps.count()).map(|count| steps.lines_of(count)).collect();
        let sizes: Vec<_> = ends.windows(2).map(|w| w[1] - w[0]).collect();
        assert_eq!(sizes, expected);
        assert_eq!((steps.lines_of(steps.count()), steps.lines_of(99)), (steps.len(), steps.len()));
    }
}

/// Mieux vaut ne rien montrer qu'une méthode qui ne convient pas.
#[test]
fn sans_methode_claire() {
    for (task, expr, point) in [
        (Solve, "exp(x)-x-2", ""),
        (Solve, "x^3-x-1", ""),
        (Primitive, "sin(x)^2", ""),
        (Primitive, "1/(x^2-1)", ""),
        (Limit, "sin(x)", "oo"),
        (Limit, "exp(x)-x", "oo"),
    ] {
        assert_eq!(steps(task, expr, point), "", "{expr}");
    }
}

/// Des expressions tirées au hasard : aucun échec, et des étapes complètes ou rien.
#[test]
fn expressions_quelconques() {
    const LEAVES: [&str; 12] =
        ["x", "2", "3x", "x^2", "-x", "1/2", "(x+1)", "(2x-3)", "pi", "x^3", "(x^2-4)", "7"];
    const SHAPES: [&str; 18] = [
        "A+B", "A-B", "A*B", "A/B", "(A)^2", "exp(A)", "ln(A)", "sqrt(A)", "sin(A)", "cos(A)",
        "tan(A)", "(A)*(B)", "(A)/(B)", "(A)^(B)", "1/(A)", "abs(A)", "(A)^3", "x*(A)",
    ];
    let mut seed = 7u32;
    let mut pick = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 16) as usize % n
    };
    let mut shown = [0; 4];
    for i in 0..CASES {
        let mut expr = String::from(LEAVES[pick(12)]);
        for _ in 0..1 + pick(3) {
            let other = LEAVES[pick(12)];
            expr = SHAPES[pick(18)].replace('B', "#").replace('A', &expr).replace('#', other);
        }
        let point = ["0", "1", "oo", "-oo", "2", "0+", "-1/2", "pi"][pick(8)];
        let task = [Derive, Primitive, Solve, Limit][i % 4];
        let steps = steps(task, &expr, point);
        if steps.is_empty() || steps == "pas de réponse" {
            continue;
        }
        shown[i % 4] += 1;
        assert!(steps.lines().any(|line| line.starts_with("= ")), "{expr}\n{steps}");
        assert!(steps.lines().all(|l| l.chars().all(is_displayable)), "{expr}\n{steps}");
        if std::env::var("ETAPES").is_ok() {
            println!("=== {i} {expr} [{point}]\n{steps}");
        }
    }
    println!("{shown:?} sur {}", CASES / 4);
    assert!(shown.iter().all(|&n| n > CASES / 40));
}

const CASES: usize = 4000;
