//! Tangentes, comparées à des équations trouvées à la main.
use rustymaths::memory::Memory;
use rustymaths::study::{Error, Look};

fn tangent(expr: &str, point: &str) -> Result<String, Error> {
    let mut memory = Box::new(Memory::new());
    let work = memory.new_workspace();
    work.tangent(expr.as_bytes(), point.as_bytes())?;
    if std::env::var("ETAPES").is_ok() {
        println!("=== {expr} [{point}] {} colonnes", work.table().columns().len());
        for (_, label, text) in work.steps.lines() {
            println!("{label} {}", std::str::from_utf8(text).unwrap());
        }
    }
    let line = work.line.unwrap();
    // La courbe est prête, et passe par le point de contact.
    assert!(work.table().columns().len() >= 2, "{expr}");
    let y = work.value_at(line.at).unwrap();
    assert!((y - line.value).abs() < 1e-9 * (1.0 + y.abs()), "{expr}");
    // La pente est celle d'une petite corde.
    let h = 1e-5;
    if let (Some(slope), Some(a), Some(b)) =
        (line.slope, work.value_at(line.at - h), work.value_at(line.at + h))
    {
        assert!((slope - (b - a) / (2.0 * h)).abs() < 1e-3 * (1.0 + slope.abs()), "{expr}");
    }
    let (_, _, text) = work.steps.lines().find(|l| l.0 == Look::Result).unwrap();
    Ok(String::from_utf8(text.to_vec()).unwrap())
}

#[test]
fn equations() {
    for (expr, point, expected) in [
        ("x^2", "1", "y=2*x-1"),
        ("x^2", "-3", "y=-6*x-9"),
        ("x^3-3x+1", "2", "y=9*x-15"),
        ("x^3-3x+1", "1", "y=-1"),
        ("x^2-x", "1", "y=x-1"),
        ("-x", "5", "y=-x"),
        ("exp(x)", "0", "y=x+1"),
        ("exp(x)", "1", "y=exp(1)*x"),
        ("ln(x)", "exp(1)", "y=exp(-1)*x"),
        ("ln(x)", "2", "y=1/2*x-1+ln(2)"),
        ("1/x", "1/2", "y=-4*x+4"),
        ("sqrt(x)", "4", "y=1/4*x+1"),
        ("sqrt(x)", "0", "x=0"),
        ("sin(x)", "0", "y=x"),
        ("sin(x)", "pi/2", "y=1"),
        ("tan(x)", "0", "y=x"),
        ("cos(50x)", "0", "y=1"),
        ("x^2", "(1+sqrt(5))/2", "y=(1+sqrt(5))*x+(-3-sqrt(5))/2"),
        ("x*abs(x)", "0", "y=0"),
        ("cos(x)", "1", "y~-0.841471*x+1.381773"),
        ("3", "2", "y=3"),
    ] {
        assert_eq!(tangent(expr, point).as_deref(), Ok(expected), "{expr} en {point}");
    }
}

#[test]
fn sans_tangente() {
    for (expr, point, expected) in [
        ("abs(x)", "0", Error::Corner),
        ("1/x", "0", Error::Outside),
        ("ln(x)", "-1", Error::Outside),
        ("x", "oo", Error::Interval),
        ("x", "x", Error::Interval),
    ] {
        assert_eq!(tangent(expr, point), Err(expected), "{expr} en {point}");
    }
}
