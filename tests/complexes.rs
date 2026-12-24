//! Calculs avec i, et racines complexes des équations du second degré.
use rustymaths::memory::Memory;
use rustymaths::query::Task;
use rustymaths::study::{Error, Look};
use rustymaths::text::Text;

fn show(work: &rustymaths::study::Workspace, title: &str) {
    if std::env::var("ETAPES").is_ok() {
        println!("=== {title}");
        for (look, label, text) in work.steps.lines() {
            println!("{look:?} {label} {}", std::str::from_utf8(text).unwrap());
        }
    }
}

/// Formes algébrique, trigonométrique et exponentielle.
fn forms(text: &str) -> Result<Vec<String>, Error> {
    let mut memory = Box::new(Memory::new());
    let work = memory.new_workspace();
    work.complex(text.as_bytes())?;
    show(work, text);
    let results = work.steps.lines().filter(|l| l.0 == Look::Result);
    Ok(results.map(|l| String::from_utf8(l.2.to_vec()).unwrap()).collect())
}

#[test]
fn ecritures() {
    for (text, algebraic, exponential) in [
        ("1+i", "z=1+i", "z=sqrt(2)*exp(i*pi/4)"),
        ("i^2", "z=-1", "z=exp(i*pi)"),
        ("(1+2i)(3-i)", "z=5+5*i", "z=5*sqrt(2)*exp(i*pi/4)"),
        ("(3+2i)-(1+4i)", "z=2-2*i", "z=2*sqrt(2)*exp(-i*pi/4)"),
        ("(1+i)/(1-i)", "z=i", "z=exp(i*pi/2)"),
        ("1/(2+i)", "z=2/5-i/5", "z~sqrt(5)/5*exp(-0.4636476*i)"),
        ("(1+i*sqrt(3))/2", "z=1/2+i*sqrt(3)/2", "z=exp(i*pi/3)"),
        ("2exp(2i*pi/3)", "z=-1+i*sqrt(3)", "z=2*exp(2*i*pi/3)"),
        ("4*(cos(pi/6)+i*sin(pi/6))", "z=2*sqrt(3)+2*i", "z=4*exp(i*pi/6)"),
        ("(1+i)^8", "z=16", "z=16*exp(i*0)"),
        ("(1-i)^-2", "z=i/2", "z=1/2*exp(i*pi/2)"),
        ("-3i", "z=-3*i", "z=3*exp(-i*pi/2)"),
        ("abs(3+4i)", "z=5", "z=5*exp(i*0)"),
        ("|3+4i|", "z=5", "z=5*exp(i*0)"),
        ("3+4i", "z=3+4*i", "z~5*exp(0.9272952*i)"),
        ("-sqrt(3)-i", "z=-sqrt(3)-i", "z=2*exp(-5*i*pi/6)"),
        ("sqrt(2)/2-i*sqrt(2)/2", "z=sqrt(2)/2-i*sqrt(2)/2", "z=exp(-i*pi/4)"),
        ("exp(i*pi)+1", "z=0", ""),
        ("5", "z=5", "z=5*exp(i*0)"),
        ("exp(1+i*pi/2)", "z=i*exp(1)", ""),
        ("cos(1)+i*sin(1)", "z~0.5403023+0.841471*i", "z=exp(i)"),
    ] {
        let forms = forms(text).unwrap();
        assert_eq!(forms[0], algebraic, "{text}");
        if !exponential.is_empty() {
            assert_eq!(forms.last().unwrap(), exponential, "{text}");
        }
    }
}

#[test]
fn erreurs() {
    for (text, expected) in [
        ("1/(i-i)", Error::Zero),
        ("(i^2+1)^-1", Error::Zero),
        ("ln(i)", Error::Domain),
        ("sqrt(-4)", Error::Domain),
        ("2^i", Error::Domain),
        ("1+x", Error::Syntax),
        ("(1+i)^1000", Error::TooLong),
    ] {
        assert_eq!(forms(text), Err(expected), "{text}");
    }
    let mut memory = Box::new(Memory::new());
    let work = memory.new_workspace();
    assert_eq!(work.complex_mistake(b"1+i"), None);
    assert_eq!(work.complex_mistake(b"1+x").unwrap().at, 2);
    // Hors des complexes, i n'a pas de sens.
    assert!(work.mistake(b"1+i").is_some());
}

/// Chaque forme écrite, relue, redonne le même nombre.
#[test]
fn relecture() {
    let units = ["1", "(2i)", "(1+i)", "(2-3i)", "sqrt(3)", "(1/2-i)", "i*sqrt(2)", "exp(i*pi/6)"];
    let mut checked = 0;
    for a in units {
        for b in units {
            for shape in ["A+B", "A*B", "A/B", "A-B", "(A)^2*B", "(A/B)^3", "1/(A+B)"] {
                let text = shape.replace('A', a).replace('B', b);
                let Ok(forms) = forms(&text) else { continue };
                let expected = value(&text);
                for form in forms {
                    let (re, im) = value(form.trim_start_matches(['z', '=', '~']));
                    let gap = (re - expected.0).hypot(im - expected.1);
                    assert!(gap < 1e-6 * (1.0 + expected.0.hypot(expected.1)), "{text} : {form}");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 1000, "{checked}");
}

/// Calcul indépendant, avec un petit lecteur de formules.
fn value(text: &str) -> (f64, f64) {
    type C = (f64, f64);
    fn mul(a: C, b: C) -> C {
        (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
    }
    fn sum(t: &mut &[u8]) -> C {
        let mut total = (0.0, 0.0);
        let mut sign = 1.0;
        loop {
            while let [c @ (b'+' | b'-'), rest @ ..] = *t {
                sign *= if *c == b'-' { -1.0 } else { 1.0 };
                *t = rest;
            }
            let term = product(t);
            total = (total.0 + sign * term.0, total.1 + sign * term.1);
            sign = 1.0;
            if !matches!(t.first(), Some(b'+' | b'-')) {
                return total;
            }
        }
    }
    fn product(t: &mut &[u8]) -> C {
        let mut total = power(t);
        loop {
            match t.first() {
                Some(b'/') => {
                    *t = &t[1..];
                    let d = power(t);
                    let n = d.0 * d.0 + d.1 * d.1;
                    total = mul(total, (d.0 / n, -d.1 / n));
                }
                Some(b'*') => {
                    *t = &t[1..];
                    total = mul(total, power(t));
                }
                Some(c) if !b"+-)".contains(c) => total = mul(total, power(t)),
                _ => return total,
            }
        }
    }
    fn power(t: &mut &[u8]) -> C {
        let base = atom(t);
        if let [b'^', n, rest @ ..] = *t {
            *t = rest;
            return (0..n - b'0').fold((1.0, 0.0), |p, _| mul(p, base));
        }
        base
    }
    fn atom(t: &mut &[u8]) -> C {
        for name in ["exp(", "sqrt(", "cos(", "sin(", "ln(", "(", "pi", "i"] {
            let Some(rest) = t.strip_prefix(name.as_bytes()) else { continue };
            *t = rest;
            match name {
                "pi" => return (std::f64::consts::PI, 0.0),
                "i" => return (0.0, 1.0),
                _ => {}
            }
            let u = sum(t);
            *t = t.strip_prefix(b")").unwrap_or(t);
            return match name {
                "exp(" => (u.0.exp() * u.1.cos(), u.0.exp() * u.1.sin()),
                "sqrt(" => (u.0.sqrt(), 0.0),
                "cos(" => (u.0.cos(), 0.0),
                "sin(" => (u.0.sin(), 0.0),
                "ln(" => (u.0.ln(), 0.0),
                _ => u,
            };
        }
        let len = t.iter().take_while(|c| c.is_ascii_digit() || **c == b'.').count();
        let (number, rest) = t.split_at(len);
        *t = rest;
        (std::str::from_utf8(number).unwrap().parse().unwrap(), 0.0)
    }
    sum(&mut text.as_bytes())
}

#[test]
fn second_degre() {
    for (expr, answer, expected) in [
        ("x^2+1", "aucune", "-i,i"),
        ("x^2+x+1", "aucune", "-1/2-i*sqrt(3)/2,-1/2+i*sqrt(3)/2"),
        ("x^2-2x+5", "aucune", "1-2*i,1+2*i"),
        ("-2x^2+2x-5", "aucune", "1/2-3*i/2,1/2+3*i/2"),
        ("4x^2+9", "aucune", "-3*i/2,3*i/2"),
        // Du troisième degré : seulement les solutions réelles.
        ("x^3-1", "1", ""),
        ("(x-1)(x^2+1)", "1", ""),
        ("x^2-5x+6", "2,3", ""),
        ("exp(x)+1", "aucune", ""),
        // Ici, X=x^2 : ce ne sont pas les solutions en x.
        ("x^4+x^2+1", "aucune", ""),
        ("ln(x^2+x+2)", "aucune", ""),
    ] {
        let mut memory = Box::new(Memory::new());
        let mut out = Text::<168>::new();
        memory.new_workspace().exact(Task::Solve, expr.as_bytes(), b"", &mut out).unwrap();
        assert_eq!(out.as_str(), answer, "{expr}");
        let work = memory.new_workspace();
        work.explain(Task::Solve, expr.as_bytes(), b"", out.as_bytes());
        show(work, expr);
        assert_eq!(work.complex_roots.as_str(), expected, "{expr}");
    }
}
