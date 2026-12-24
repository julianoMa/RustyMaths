//! Valeurs approchées d'intégrales, comparées à des valeurs connues.
use rustymaths::memory::Memory;
use rustymaths::study::Error;

fn integral(expr: &str, bounds: &str) -> Result<f64, Error> {
    let mut memory = Box::new(Memory::new());
    let value = memory.new_workspace().integral(expr.as_bytes(), bounds.as_bytes())?;
    Ok(value.as_str().replace("*10^", "e").parse().unwrap())
}

#[test]
fn valeurs() {
    let pi = std::f64::consts::PI;
    for (expr, bounds, expected) in [
        ("x^2", "0,1", 1.0 / 3.0),
        ("x^2", "1,0", -1.0 / 3.0),
        ("x^2", "2,2", 0.0),
        ("0", "0,5", 0.0),
        ("x^3", "-2,2", 0.0),
        ("sin(x)", "-pi,pi", 0.0),
        ("1/x", "1,exp(1)", 1.0),
        ("1/x", "-2,-1", -(2.0f64.ln())),
        ("exp(x^2)", "0,1", 1.462651745907),
        ("exp(-x^2)", "-50,50", pi.sqrt()),
        ("exp(-x^2)", "-1000000,1000000", pi.sqrt()),
        ("exp(-x^2)", "0,1000000", pi.sqrt() / 2.0),
        // Des pics étroits, loin des bornes.
        ("exp(-(x-5000)^2)", "0,20000", pi.sqrt()),
        ("exp(-10000*(x-3)^2)", "0,1000", pi.sqrt() / 100.0),
        ("x*tan(x)", "0,1", 0.428088373),
        ("sin(x)/x", "1,2", 0.659329906436),
        ("sqrt(x)", "0,4", 16.0 / 3.0),
        ("sqrt(1-x^2)", "-1,1", pi / 2.0),
        ("sqrt(2-x^2)", "0,sqrt(2)", pi / 2.0),
        ("abs(x-1/3)", "0,1", 5.0 / 18.0),
        ("cos(50x)", "0,10", 500.0f64.sin() / 50.0),
        ("x^x", "1,2", 2.050446234535),
        ("ln(x)", "0.001,1", -(1.0 - 0.001 + 0.001 * 0.001f64.ln())),
        ("1/(1+x^2)", "0,1000", 1000.0f64.atan()),
    ] {
        let found = integral(expr, bounds).unwrap_or_else(|e| panic!("{expr} [{bounds}] {e:?}"));
        let error = (found - expected).abs();
        assert!(error <= 6e-7 * expected.abs(), "{expr} [{bounds}] {found}, attendu {expected}");
    }
}

/// Aucun nombre quand f n'est pas définie partout, même si un calcul en donnerait un.
#[test]
fn non_definies() {
    for (expr, bounds) in [
        ("x*tan(x)", "0,2"),
        ("x*tan(x)", "0,pi/2"),
        ("tan(x)", "0,pi"),
        ("1/x", "-1,1"),
        ("1/x", "0,1"),
        ("1/x^2", "-1,1"),
        ("1/sqrt(abs(x))", "-1,1"),
        ("1/(x-1/3)", "0,1"),
        ("ln(x)", "0,1"),
        ("ln(x)", "-1,1"),
        ("sqrt(x)", "-1,1"),
        ("sqrt(x^2-1)", "-2,2"),
        ("sin(x)/x", "0,1"),
        ("x^2/x", "-1,1"),
        ("x^x", "-1,1"),
        ("1/(exp(x)-2)", "0,1"),
        ("1/(x-1000)", "0,3000"),
        ("1/(x-1/1000)", "0,1"),
        ("1/cos(x)^2", "0,3"),
    ] {
        assert_eq!(integral(expr, bounds), Err(Error::Gap), "{expr} [{bounds}]");
    }
}

#[test]
fn trop_dur() {
    for (expr, bounds) in [("sin(x^2)", "0,1000"), ("exp(x^2)", "0,40"), ("cos(x)", "0,10^9")] {
        assert_eq!(integral(expr, bounds), Err(Error::Imprecise), "{expr} [{bounds}]");
    }
}

#[test]
fn fautes() {
    let mut memory = Box::new(Memory::new());
    let mut at = |text: &str| {
        memory.new_workspace().bounds_mistake(text.as_bytes()).map(|mistake| mistake.at)
    };
    assert_eq!(at("0,1"), None);
    assert_eq!(at("pi,-exp(1)"), None);
    assert_eq!(at("5"), Some(1));
    assert_eq!(at("0,"), Some(2));
    assert_eq!(at("0,oo"), Some(2));
    assert_eq!(at("-oo,0"), Some(1));
    assert_eq!(at("0,x"), Some(2));
    assert_eq!(at("0,1,2"), Some(3));
}
