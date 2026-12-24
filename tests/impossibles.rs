//! Fonctions dont on affirme que la primitive ne s'écrit pas avec les fonctions usuelles.
use rustymaths::memory::Memory;
use rustymaths::query::Task;
use rustymaths::text::Text;

fn impossible(expr: &str) -> bool {
    let mut memory = Box::new(Memory::new());
    memory.new_workspace().has_no_primitive(expr.as_bytes())
}

#[test]
fn theoremes() {
    for expr in [
        "x*tan(x)",
        "x/tan(x)",
        "tan(x^2)",
        "x/sin(x)",
        "3x^2/cos(2x+1)",
        "exp(x^2)",
        "exp(-x^2/2)",
        "x^2*exp(-x^2)",
        "1/exp(x^2)",
        "exp(x)/x",
        "exp(1/x)",
        "x*exp(1/x)",
        "exp(x+1/x)",
        "exp(-x^2)*cos(x)",
        "sin(x)/x",
        "cos(3x)/x^2",
        "sin(x^2)",
        "x^2*cos(x^2)",
        "sin(1/x)",
        "1/ln(x)",
        "x/ln(x)^2",
        "x^x",
        "sqrt(x^3+1)",
        "1/sqrt(1-x^4)",
        "sqrt(x)*sqrt(1+x^2)",
        "(x^3+1)^(1/3)",
        "2pi*exp(x^2)",
        "exp(x^2)+x",
        "ln(x)+sin(x)/x-3",
        "x^2*exp(x^2)+exp(x^2)",
    ] {
        assert!(impossible(expr), "{expr}");
    }
}

#[test]
fn dans_le_doute() {
    for expr in [
        // Ces primitives existent, même si l'application n'en trouve pas toutes.
        "x*exp(x^2)",
        "x*tan(x^2)",
        "tan(x)",
        "x*tan(x)^2",
        "1/sin(x)",
        "1/(x*ln(x))",
        "1/(x*ln(x)^2)",
        "x^2*(x^3+1)^(1/2)",
        "x^2*sqrt(1+x^2)",
        "x/sqrt(1-x^4)",
        "(x^3+1)^(1/3)*x",
        "(x^3+1)^(2/3)",
        "1/(x*sqrt(x^3+1))",
        "1/(x^2+1)^(3/2)",
        "x^3*sin(x^2)",
        "exp(1/x)/x^2",
        "exp(1/x)/x^3",
        // Les deux termes se compensent.
        "exp(x)/x-exp(x)/x^2",
        "(1/x-1/x^2)*exp(x)",
        "cos(x)/x-sin(x)/x^2",
        "(1+2x^2)*exp(x^2)",
        "ln(ln(x))+1/ln(x)",
        "1/ln(x)-1/ln(x)^2",
        "x^x*(ln(x)+1)",
        // Pas de théorème dans l'application pour ces formes.
        "ln(x)/(x+1)",
        "exp(exp(x))",
        "x+*2",
        "x",
    ] {
        assert!(!impossible(expr), "{expr}");
    }
}

/// Une dérivée a toujours une primitive usuelle.
#[test]
fn derivees() {
    let outer = ["1", "x", "x^2", "1/x", "(x^2-3x+1)", "(x+2)/x^3", "sqrt(x)"];
    let inner = [
        "exp(x^2)",
        "exp(-x^3+x)",
        "exp(2x-1/x)",
        "exp(1/x^2)",
        "exp(x)",
        "sin(x)",
        "cos(x^2)",
        "sin(1/x)",
        "sin(x^3-x)*exp(x)",
        "cos(x)*exp(-x^2)",
        "exp(1/x)*sin(x)",
        "ln(x)",
        "ln(3x^2)^3",
        "1/ln(x)",
        "tan(x)",
        "tan(x^2)",
        "ln(cos(x))",
        "ln(cos(x^2))",
        "ln(sin(1/x))",
        "sqrt(x^3+1)",
        "1/sqrt(1-x^4)",
        "(x^5-2)^(2/3)",
        "x^x",
    ];
    for f in outer {
        for g in inner {
            let expr = format!("{f}*{g}");
            let mut derivative = Text::<168>::new();
            let mut memory = Box::new(Memory::new());
            let work = memory.new_workspace();
            if work.exact(Task::Derive, expr.as_bytes(), b"", &mut derivative).is_ok() {
                assert!(!impossible(derivative.as_str()), "{expr} : {derivative:?}");
            }
        }
    }
}
