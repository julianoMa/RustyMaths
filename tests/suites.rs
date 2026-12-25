//! Suites, comparées à des études faites à la main.
use rustymaths::memory::Memory;
use rustymaths::study::{Error, Look, Sequence};

/// Les lignes de l'étude ; les titres commencent par `#` et les conclusions par `=`.
fn lines(expr: &str, first: &str, threshold: &str) -> Result<Vec<String>, Error> {
    let mut memory = Box::new(Memory::new());
    let work = memory.new_workspace();
    let kind = if first.is_empty() { Sequence::Explicit } else { Sequence::Recurrence };
    work.sequence(kind, expr.as_bytes(), first.as_bytes(), threshold.as_bytes())?;
    let lines = work.steps.lines().map(|(look, label, text)| {
        let mark = match look {
            Look::Title => "# ",
            Look::Result => "= ",
            _ => "",
        };
        let text = std::str::from_utf8(text).unwrap();
        format!("{mark}{label} {text}").trim().to_string()
    });
    let lines: Vec<_> = lines.collect();
    if std::env::var("ETAPES").is_ok() {
        println!("=== {expr} [{first}] [{threshold}]\n{}", lines.join("\n"));
    }
    Ok(lines)
}

fn has(expr: &str, first: &str, threshold: &str, expected: &[&str]) {
    let lines = lines(expr, first, threshold).unwrap();
    for line in expected {
        assert!(lines.iter().any(|l| l == line), "{expr} : {line}\n{}", lines.join("\n"));
    }
}

#[test]
fn suites_explicites() {
    let growing = "= La suite est croissante.";
    let mixed = "= La suite n'est pas monotone.";
    has("3n+2", "", "100", &["u(1)=5", growing, "= C'est vrai à partir de n=33"]);
    has("n^2-5n+1", "", "", &["= La suite est croissante à partir du rang 2"]);
    has("2^n", "", "10^6", &["Suite géométrique de raison 2", "= C'est vrai à partir de n=20"]);
    has("5-3*0.8^n", "", "4.9", &[growing, "= La suite tend vers 5", "u(16)~4.915558"]);
    has("1/(n-2)", "", "", &["Définie à partir du rang 3", "= La suite tend vers 0"]);
    has("7", "", "", &["= La suite est constante.", "= La suite tend vers 7"]);
    has("sin(n)/(n+1)", "", "", &[mixed, "= La suite tend vers 0"]);
    // Une base négative : seuls les entiers ont une image.
    has("(-1/2)^n", "", "", &["u(3)=-1/8", mixed, "= La suite tend vers 0"]);
    has("(-1)^n", "", "", &[mixed, "= La suite n'a pas de limite."]);
    has("3+(-1)^n/(n+1)", "", "", &[mixed, "= La suite tend vers 3"]);
    has("2+5*(-3)^n", "", "", &["= La suite n'a pas de limite."]);
    has("(-1)^(2n)+1/(n+1)", "", "", &["u(1)=3/2"]);
    // Le seuil est franchi dans un sens, puis dans l'autre.
    has("n*0.5^n", "", "0.01", &["On cherche à partir de quel rang u(n)<0.01", "u(10)=5/512"]);
    has("(2n+1)/(n+3)", "", "2", &["= Jamais : la suite ne dépasse pas ce seuil."]);
    // Trop loin pour essayer les rangs un par un.
    has("ln(n)", "", "20", &["= C'est vrai à partir de n=485165196"]);
    has("(1+1/n)^n", "", "", &["= Conjecture : la suite semble tendre vers ~2.718282"]);
}

#[test]
fn suites_recurrentes() {
    has("u(n)+4", "2", "50", &["Donc u(n)=2+4*n", "= C'est vrai à partir de n=13"]);
    has("u(n)-1", "0", "", &["Donc u(n)=-n", "= La suite tend vers -oo"]);
    has("2u(n)", "3", "", &["Donc u(n)=3*2^n", "= La suite tend vers oo"]);
    has(
        "u(n)/2+3",
        "1",
        "5.9",
        &["On trouve l=6", "Donc u(n)=-5*(1/2)^n+6", "= C'est vrai à partir de n=6"],
    );
    has("-2u(n)+3", "0", "", &["Donc u(n)=-(-2)^n+1", "= La suite n'a pas de limite."]);
    has("u(n)/2-1", "-2", "", &["= La suite est constante."]);
    has(
        "sqrt(u(n)+2)",
        "0",
        "",
        &[
            "On pose u(n+1)=f(u(n)). f est croissante sur [0,2]",
            "et la seule solution de f(x)=x dans cet intervalle est 2",
            "= La suite est croissante.",
            "= La suite tend vers 2",
        ],
    );
    has("u(n)^2", "-1/2", "", &["= La suite est décroissante à partir du rang 1"]);
    has("u(n)^2", "-1", "", &["= La suite est constante à partir du rang 1"]);
    has(
        "cos(u(n))",
        "1",
        "",
        &[
            "= La suite n'est pas monotone.",
            "= Conjecture : la suite semble tendre vers ~0.7390851",
        ],
    );
    has("ln(u(n))", "2", "", &["= La suite s'interrompt : ce terme n'existe pas, u(3)"]);
}

#[test]
fn suites_refusees() {
    for (expr, first, threshold, error) in [
        ("n+", "", "", Error::Syntax),
        ("x", "", "", Error::Syntax),
        ("n", "1", "", Error::Syntax),
        ("u(n)", "", "", Error::Syntax),
        ("sqrt(-1-n)", "", "", Error::Broken),
        ("u(n)", "oo", "", Error::Interval),
        ("n", "", "oo", Error::Interval),
    ] {
        assert_eq!(lines(expr, first, threshold), Err(error), "{expr}");
    }
}

/// Le texte qui suit `label`, dans une des lignes.
fn after<'a>(lines: &'a [String], label: &str) -> Option<&'a str> {
    lines.iter().find_map(|l| l.strip_prefix(label)).map(str::trim)
}

/// Compare tout ce qui est affirmé aux termes calculés avec de simples flottants.
fn check(name: &str, lines: &[String], u: &[f64], level: f64) {
    let show = || format!("{name}, seuil {level}\n{}", lines.join("\n"));
    let close = |a: f64| 1e-9 * (1.0 + a.abs());
    for (label, sign) in [("croissante", 1.0), ("décroissante", -1.0), ("constante", 0.0)] {
        let from = match after(lines, &format!("= La suite est {label} à partir du rang")) {
            Some(rank) => rank.parse().unwrap(),
            None if lines.contains(&format!("= La suite est {label}.")) => 0,
            None => continue,
        };
        for (n, pair) in u.windows(2).enumerate().skip(from).filter(|(_, p)| p[1].is_finite()) {
            let gap = pair[1] - pair[0];
            let right =
                if sign == 0.0 { gap.abs() < close(pair[0]) } else { gap * sign > -close(pair[0]) };
            assert!(right, "rang {n} de {}", show());
        }
        // Le rang annoncé est le plus petit.
        if from > 0 && u[from - 1].is_finite() {
            assert!((u[from] - u[from - 1]) * sign <= 0.0, "{}", show());
        }
    }
    let last = *u.last().unwrap();
    let limit = after(lines, "= La suite tend vers")
        .or(after(lines, "= Conjecture : la suite semble tendre vers"));
    match limit {
        Some("oo") => assert!(last > u[50] || last == f64::INFINITY, "{}", show()),
        Some("-oo") => assert!(last < u[50] || last == f64::NEG_INFINITY, "{}", show()),
        Some(text) => {
            let mut memory = Box::new(Memory::new());
            let work = memory.new_workspace();
            let text = text.trim_start_matches('~');
            work.study(rustymaths::study::Kind::Sign, text.as_bytes(), b"").unwrap();
            let limit = work.value_at(0.0).unwrap();
            assert!((last - limit).abs() < 0.03, "{last} et {limit} : {}", show());
        }
        None => {}
    }
    if after(lines, "= La suite n'a pas de limite.").is_some() {
        let tail = &u[u.len() - 10..];
        assert!(!last.is_finite() || tail.iter().any(|x| (x - last).abs() > 1e-3), "{}", show());
    }
    let Some(question) = after(lines, "On cherche à partir de quel rang u(n)") else { return };
    let above = question.starts_with('>');
    let passes = |x: f64| if above { x > level } else { x < level };
    if let Some(n) = after(lines, "= C'est vrai à partir de n=") {
        let n: usize = n.parse().unwrap();
        if n < u.len() {
            assert!(u[n..].iter().all(|&x| x.is_nan() || passes(x)), "{}", show());
            assert!(n == 0 || !passes(u[n - 1]), "{}", show());
        }
    } else if let Some(n) = after(lines, "= Premier rang où c'est vrai : n=") {
        let n: usize = n.parse().unwrap();
        assert!(n >= u.len() || passes(u[n]), "{}", show());
        assert!(u[..n.min(u.len())].iter().all(|&x| !passes(x)), "{}", show());
    } else if lines.iter().any(|l| l.starts_with("= Jamais")) {
        assert!(!u.iter().any(|&x| passes(x)), "{}", show());
    }
}

const LEVELS: [&str; 4] = ["-1.37", "0.013", "0.77", "41.3"];

#[test]
fn recurrences_simulees() {
    let functions: [(&str, fn(f64) -> f64); 24] = [
        ("u(n)/2+3", |u| u / 2.0 + 3.0),
        ("1.1u(n)-2", |u| 1.1 * u - 2.0),
        ("-0.9u(n)+1", |u| -0.9 * u + 1.0),
        ("-1.2u(n)", |u| -1.2 * u),
        ("1-u(n)", |u| 1.0 - u),
        ("u(n)-3/7", |u| u - 3.0 / 7.0),
        ("u(n)^2", |u| u * u),
        ("u(n)^2-1", |u| u * u - 1.0),
        ("u(n)^2+1/4", |u| u * u + 0.25),
        ("u(n)^3", |u| u * u * u),
        ("(u(n)^3+u(n))/2", |u| (u * u * u + u) / 2.0),
        ("sqrt(u(n)+2)", |u| (u + 2.0).sqrt()),
        ("sqrt(u(n))", f64::sqrt),
        ("1/(1+u(n))", |u| 1.0 / (1.0 + u)),
        ("(3u(n)+2)/(u(n)+4)", |u| (3.0 * u + 2.0) / (u + 4.0)),
        ("u(n)/2+1/u(n)", |u| u / 2.0 + 1.0 / u),
        ("2u(n)(1-u(n))", |u| 2.0 * u * (1.0 - u)),
        ("3.2u(n)(1-u(n))", |u| 3.2 * u * (1.0 - u)),
        ("exp(u(n))-1", |u| u.exp() - 1.0),
        ("exp(-u(n))", |u| (-u).exp()),
        ("ln(1+u(n))", |u| (1.0 + u).ln()),
        ("u(n)-ln(u(n))", |u| u - u.ln()),
        ("abs(u(n))-1", |u| u.abs() - 1.0),
        ("cos(u(n))", f64::cos),
    ];
    for (expr, f) in functions {
        for first in ["-3", "-1", "-0.4", "0", "0.3", "1/2", "1", "1.7", "2", "5"] {
            let start = if first == "1/2" { 0.5 } else { first.parse().unwrap() };
            let mut u = vec![start; 1500];
            (1..u.len()).for_each(|n| u[n] = f(u[n - 1]));
            for level in LEVELS {
                let lines = lines(expr, first, level).unwrap();
                check(&format!("{expr}, {first}"), &lines, &u, level.parse().unwrap());
            }
        }
    }
}

#[test]
fn suites_explicites_simulees() {
    let functions: [(&str, fn(f64) -> f64); 20] = [
        ("n^2-20n+3", |n| n * n - 20.0 * n + 3.0),
        ("(n-6)^2*(n-2)", |n| (n - 6.0).powi(2) * (n - 2.0)),
        ("(n+1)/(n+7)", |n| (n + 1.0) / (n + 7.0)),
        ("3-n/4", |n| 3.0 - n / 4.0),
        ("n^3*0.7^n", |n| n.powi(3) * 0.7f64.powf(n)),
        ("2^n-10n", |n| 2f64.powf(n) - 10.0 * n),
        ("40*0.9^n-1", |n| 40.0 * 0.9f64.powf(n) - 1.0),
        ("2-3*(-0.8)^n", |n| 2.0 - 3.0 * (-0.8f64).powi(n as i32)),
        ("n*(-1)^n", |n| n * (-1f64).powi(n as i32)),
        ("(-1)^n+n", |n| (-1f64).powi(n as i32) + n),
        ("(-1)^(n+1)/(n+2)+1", |n| (-1f64).powi(n as i32 + 1) / (n + 2.0) + 1.0),
        ("ln(n+1)", |n| (n + 1.0).ln()),
        ("n-3ln(n+1)", |n| n - 3.0 * (n + 1.0).ln()),
        ("ln(n+1)/(n+1)", |n| (n + 1.0).ln() / (n + 1.0)),
        ("sqrt(n)-n/5", |n| n.sqrt() - n / 5.0),
        ("exp(-n/3)*(n+1)", |n| (-n / 3.0).exp() * (n + 1.0)),
        ("cos(n)/(n+1)", |n| n.cos() / (n + 1.0)),
        ("n+sin(n)", |n| n + n.sin()),
        ("sin(n)", f64::sin),
        ("(3^n+1)/(3^n+2)", |n| 1.0 - 1.0 / (3f64.powf(n) + 2.0)),
    ];
    for (expr, f) in functions {
        let u: Vec<_> = (0..700).map(|n| f(n as f64)).collect();
        for level in LEVELS {
            let lines = lines(expr, "", level).unwrap_or_else(|e| panic!("{expr} : {e:?}"));
            check(expr, &lines, &u, level.parse().unwrap());
        }
    }
}
