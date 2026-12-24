//! Études complètes, comparées à des études faites à la main.
use rustymaths::memory::Memory;
use rustymaths::study::{Error, Look};

/// Les lignes de l'étude, sans la distinction entre les titres et le reste.
fn study(expr: &str, interval: &str) -> Result<Vec<String>, Error> {
    let mut memory = Box::new(Memory::new());
    let work = memory.new_workspace();
    work.full_study(expr.as_bytes(), interval.as_bytes())?;
    assert!(work.table().columns().len() >= 2, "{expr}");
    let lines = work.steps.lines().map(|(look, label, text)| {
        let mark = if look == Look::Title { "# " } else { "" };
        let text = std::str::from_utf8(text).unwrap();
        format!("{mark}{label} {text}").trim().to_string()
    });
    let lines: Vec<_> = lines.collect();
    if std::env::var("ETAPES").is_ok() {
        println!("=== {expr} [{interval}]\n{}", lines.join("\n"));
    }
    Ok(lines)
}

#[test]
fn etude_entiere() {
    let expected = [
        "# Ensemble de définition",
        "f est définie sur ]-oo,4[U]4,+oo[",
        "# Limites aux bornes",
        "Quand x->-oo,f(x)->-oo",
        "Quand x->4^-,f(x)->-oo",
        "Quand x->4^+,f(x)->+oo",
        "Quand x->+oo,f(x)->+oo",
        "# Dérivée",
        "f'(x)=(x^2-8*x-1)/(x-4)^2",
        "# Signe de f'(x)",
        "f'(x) s'annule pour x = 4-sqrt(17),4+sqrt(17)",
        "f'(x) > 0 sur ]-oo,4-sqrt(17)[U]4+sqrt(17),+oo[",
        "f'(x) < 0 sur ]4-sqrt(17),4[U]4,4+sqrt(17)[",
        "# Variations",
        "f est croissante sur ]-oo,4-sqrt(17)]",
        "f est décroissante sur [4-sqrt(17),4[",
        "f est décroissante sur ]4,4+sqrt(17)]",
        "f est croissante sur [4+sqrt(17),+oo[",
        "Maximum local : f(4-sqrt(17))=8-2*sqrt(17)",
        "Minimum local : f(4+sqrt(17))=8+2*sqrt(17)",
    ];
    assert_eq!(study("(x^2+1)/(x-4)", "").unwrap(), expected);
}

#[test]
fn lignes_attendues() {
    let cases: [(&str, &str, &[&str]); 12] = [
        ("x^3", "", &["f'(x) s'annule pour x = 0", "f est croissante sur ]-oo,+oo["]),
        (
            "x^2",
            "0,5",
            &["Sur cet intervalle, f est définie sur [0,5]", "f est croissante sur [0,5]"],
        ),
        ("5", "", &["f'(x) est toujours nulle.", "f est constante sur ]-oo,+oo["]),
        ("sqrt(x)", "", &["f est définie sur [0,+oo[", "f'(x) n'est pas définie pour x = 0"]),
        ("abs(x)", "", &["Je ne sais pas écrire sa formule.", "Minimum local : f(0)=0"]),
        ("ln(x)/x", "", &["Quand x->0^+,f(x)->-oo", "Maximum local : f(exp(1))=exp(-1)"]),
        // La même limite des deux côtés, puis une valeur à grouper.
        ("(x^2-1)/(x-1)", "", &["Quand x->1,f(x)->2", "f est croissante sur ]1,+oo["]),
        ("tan(x)", "", &["Quand x->(pi/2)^-,f(x)->+oo"]),
        (
            "sin(x)",
            "",
            &[
                "Avec sin, cos ou tan, l'étude se fait sur [0,2*pi]",
                "f est décroissante sur [pi/2,3*pi/2]",
            ],
        ),
        ("exp(1/x)", "0,oo", &["Quand x->0^+,f(x)->+oo", "Quand x->+oo,f(x)->1"]),
        ("x^3-x-7", "", &["Maximum local : f(-sqrt(3)/3)~-6.6151"]),
        ("sqrt(x^2*(x-1))", "", &["et en un point isolé, que l'étude ignore."]),
    ];
    for (expr, interval, expected) in cases {
        let lines = study(expr, interval).unwrap();
        for line in expected {
            assert!(lines.iter().any(|l| l == line), "{expr} : {line}\n{}", lines.join("\n"));
        }
    }
    // Sans borne infinie ni valeur interdite, il n'y a pas de limite à donner.
    assert!(!study("x^2", "0,5").unwrap().contains(&"# Limites aux bornes".to_string()));
}

#[test]
fn etudes_refusees() {
    for (expr, interval, error) in [
        ("x+", "", Error::Syntax),
        ("x", "3,1", Error::Interval),
        ("ln(-1-x^2)", "", Error::Undefined),
        ("sin(x)", "0,oo", Error::Periodic),
    ] {
        assert_eq!(study(expr, interval), Err(error), "{expr}");
    }
}
