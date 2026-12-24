//! Écriture d'un nombre : forme exacte quand on la reconnaît, sinon décimale.
use core::f64::consts::PI;

use crate::num::{abs, Num};
use crate::text::Text;

/// Nombre prêt à afficher.
#[derive(Clone, Copy, Debug)]
pub struct Label {
    /// Forme exacte, vide si elle est inconnue.
    pub exact: Text<24>,
    /// Quatre chiffres significatifs.
    pub short: Text<12>,
    /// Sept chiffres significatifs.
    pub long: Text<16>,
}

impl Label {
    /// Arrondi facile à lire : quatre chiffres, ou la valeur complète quand ils cacheraient
    /// l'écart avec un entier.
    pub fn brief(&self) -> &[u8] {
        let short = self.short.as_bytes();
        if short.contains(&b'.') {
            short
        } else {
            self.long.as_bytes()
        }
    }

    pub fn new(y: Num) -> Self {
        let (x, err) = (y.value(), y.error());
        let mut label = Self { exact: Text::new(), short: Text::new(), long: Text::new() };
        if x.is_finite() {
            exact(x, err.max(4e-16 * abs(x)), &mut label.exact);
            // Un zéro retrouvé malgré l'arrondi : l'écart ne veut rien dire.
            let x = if label.exact.as_bytes() == b"0" { 0.0 } else { x };
            label.short.push(decimal(x, 4).as_bytes());
            label.long = decimal(x, 7);
        } else {
            // Au-delà des f64 : seul l'ordre de grandeur a un sens.
            label.short.push(if y.sign() < 0 { b"-10^" } else { b"10^" });
            push_int((y.log2() * core::f64::consts::LOG10_2) as i64, &mut label.short);
            label.long.push(label.short.as_bytes());
        }
        label
    }
}

/// Chiffres de `n`, à la fin du tableau, et position du premier.
fn digits(n: u64) -> ([u8; 20], usize) {
    let (mut digits, mut at, mut rest) = ([0u8; 20], 20, n);
    loop {
        at -= 1;
        digits[at] = b'0' + (rest % 10) as u8;
        rest /= 10;
        if rest == 0 {
            return (digits, at);
        }
    }
}

pub(crate) fn push_int<const N: usize>(n: i64, out: &mut Text<N>) {
    let (digits, at) = digits(n.unsigned_abs());
    if n < 0 {
        out.push(b"-");
    }
    out.push(&digits[at..]);
}

/// Valeur décimale à sept chiffres significatifs.
pub fn rounded(x: f64) -> Text<16> {
    decimal(x, 7)
}

/// Valeur lue sur une courbe où un pixel vaut `pixel` : au centième, ou plus précise quand
/// on zoome, avec au moins deux chiffres.
pub fn reading(value: f64, pixel: f64) -> Text<16> {
    let exponent = |x: f64| libm::floor(libm::log10(abs(x))) as i32;
    let digits = if value == 0.0 { 1 } else { exponent(value) - exponent(pixel / 2.0).min(-2) + 1 };
    decimal(value, digits.clamp(2, 7))
}

/// Nombre écrit sur un axe gradué tous les `step` : assez de chiffres pour distinguer deux
/// graduations voisines.
pub fn graduation(value: f64, step: f64) -> Text<16> {
    let exponent = |x: f64| libm::floor(libm::log10(abs(x))) as i32;
    let digits = if value == 0.0 { 1 } else { exponent(value) - exponent(step) + 1 };
    decimal(value, digits.clamp(7, 12))
}

/// Écriture décimale arrondie à `digits` chiffres significatifs.
fn decimal(x: f64, digits: i32) -> Text<16> {
    let mut out = Text::new();
    if x == 0.0 {
        out.push(b"0");
        return out;
    }
    let mut exponent = libm::floor(libm::log10(abs(x))) as i32;
    let scaled = |exponent: i32| {
        // En deux temps : 10^-exponent peut sortir des f64.
        let shift = digits - 1 - exponent;
        let half = shift / 2;
        abs(x) * libm::pow(10.0, half as f64) * libm::pow(10.0, (shift - half) as f64)
    };
    let mut n = libm::round(scaled(exponent)) as i64;
    let limit = 10i64.pow(digits as u32);
    if n >= limit {
        exponent += 1;
        n = libm::round(scaled(exponent)) as i64;
    }
    let mut fraction = digits - 1;
    let scientific = exponent < -3 || exponent > digits + 1;
    if !scientific {
        fraction -= exponent;
    }
    while fraction > 0 && n % 10 == 0 {
        n /= 10;
        fraction -= 1;
    }
    for _ in fraction..0 {
        n *= 10;
    }
    if x < 0.0 {
        out.push(b"-");
    }
    let unit = 10i64.pow(fraction.max(0) as u32);
    push_int(n / unit, &mut out);
    if fraction > 0 {
        out.push(b".");
        let mut unit = unit / 10;
        while unit > 0 {
            out.push(&[b'0' + (n / unit % 10) as u8]);
            unit /= 10;
        }
    }
    if scientific {
        out.push(b"E");
        push_int(exponent as i64, &mut out);
    }
    out
}

/// Fraction `p/q` à moins de `err` de x, avec `q <= max_q`.
pub(crate) fn fraction(x: f64, err: f64, max_q: i64) -> Option<(i64, i64)> {
    if abs(x) > 1e12 {
        return None;
    }
    // Développement en fraction continue.
    let (mut p0, mut q0, mut p1, mut q1) = (0i64, 1i64, 1i64, 0i64);
    let mut rest = x;
    for _ in 0..20 {
        let a = libm::floor(rest);
        if abs(a) > 1e13 {
            return None;
        }
        let p = (a as i64).checked_mul(p1)?.checked_add(p0)?;
        let q = (a as i64).checked_mul(q1)?.checked_add(q0)?;
        (p0, q0, p1, q1) = (p1, q1, p, q);
        if q > max_q {
            return None;
        }
        if abs(x - p as f64 / q as f64) <= err {
            return Some((p, q));
        }
        rest = 1.0 / (rest - a);
    }
    None
}

/// Dénominateur au-delà duquel une fraction serait une coïncidence.
fn max_denominator(err: f64) -> i64 {
    libm::sqrt(1e-3 / err.max(1e-13)).min(9999.0) as i64
}

/// La fraction simple que x représente sûrement, s'il y en a une.
pub fn snap(x: f64, err: f64) -> Option<Num> {
    let (p, q) = fraction(x, 4.0 * err, max_denominator(4.0 * err).min(1000))?;
    Some(Num::ratio(p, q))
}

/// Écrit la forme exacte de x (connu à `err` près) ; ne touche pas à `out` si
/// aucune forme simple ne convient.
fn exact(x: f64, err: f64, out: &mut Text<24>) {
    let err = 2.0 * err;
    if abs(x) <= err {
        out.push(b"0");
        return;
    }
    if let Some((p, q)) = fraction(x, err, max_denominator(err)) {
        push_term(p, b"", q, out);
        return;
    }
    if err > 1e-7 * abs(x).max(1.0) {
        return;
    }
    if let Some((p, q)) = fraction(x / PI, err, 24).filter(|f| f.0.abs() <= 1000) {
        push_term(p, b"pi", q, out);
        return;
    }
    if quadratic(x, err, out) || err > 1e-10 * abs(x).max(1.0) {
        return;
    }
    exponential(x, err, out);
}

/// Écrit `p * name / q`.
fn push_term(p: i64, name: &[u8], q: i64, out: &mut Text<24>) {
    let mut text = Text::<48>::new();
    match (p, name.is_empty()) {
        (1, false) => {}
        (-1, false) => {
            text.push(b"-");
        }
        (p, true) => push_int(p, &mut text),
        (p, false) => {
            push_int(p, &mut text);
            text.push(b"*");
        }
    }
    text.push(name);
    if q != 1 {
        text.push(b"/");
        push_int(q, &mut text);
    }
    out.push(text.as_bytes());
}

/// `(p + r*sqrt(s)) / q`
fn quadratic(x: f64, err: f64, out: &mut Text<24>) -> bool {
    for q in 1..=24i64 {
        for i in 0..=120i64 {
            // 0, 1, -1, 2, -2...
            let p = if i % 2 == 1 { (i + 1) / 2 } else { -i / 2 };
            let t = q as f64 * x - p as f64;
            let square = t * t;
            let n = libm::round(square);
            let tolerance = 2.0 * abs(t) * (q as f64 * err + 1e-16 * p.abs() as f64) + 3e-16 * n;
            if !(2.0..=1e6).contains(&n) || tolerance > 1e-6 || abs(square - n) > tolerance {
                continue;
            }
            // n = r^2 * s
            let (mut r, mut s, mut d) = (1i64, n as i64, 2i64);
            while d * d <= s {
                while s % (d * d) == 0 {
                    s /= d * d;
                    r *= d;
                }
                d += 1;
            }
            if s == 1 {
                continue;
            }
            let mut root = Text::<24>::new();
            root.push(b"sqrt(");
            push_int(s, &mut root);
            root.push(b")");
            let r = if t < 0.0 { -r } else { r };
            if p == 0 {
                push_term(r, root.as_bytes(), q, out);
                return true;
            }
            let mut text = Text::<48>::new();
            push_int(p, &mut text);
            if r > 0 {
                text.push(b"+");
            }
            let mut term = Text::new();
            push_term(r, root.as_bytes(), 1, &mut term);
            text.push(term.as_bytes());
            if q == 1 {
                return out.push(text.as_bytes());
            }
            out.push(b"(");
            let fits = out.push(text.as_bytes()) && out.push(b")/");
            if !fits || out.len() > 20 {
                out.clear();
                return false;
            }
            push_int(q, out);
            return true;
        }
    }
    false
}

/// `p*exp(s)/q`, `ln(p/q)`, `ln(p/q)/2` ou `a+ln(p/q)`
fn exponential(x: f64, err: f64, out: &mut Text<24>) {
    // s en demis, des plus simples aux plus compliqués.
    let whole = libm::round(2.0 * libm::log(abs(x))) as i64;
    for half in [2, -2, 1, -1, 4, -4, 3, -3, 6, -6, 8, -8, 10, -10, whole] {
        let factor = libm::exp(-half as f64 / 2.0);
        let found = fraction(x * factor, (err + 4e-16 * abs(x)) * factor, 30);
        if let Some((p, q)) = found.filter(|f| half != 0 && f.0 != 0 && f.0.abs() <= 200) {
            let mut name = Text::<24>::new();
            name.push(b"exp(");
            if half % 2 == 0 {
                push_int(half / 2, &mut name);
            } else {
                push_int(half, &mut name);
                name.push(b"/2");
            }
            name.push(b")");
            push_term(p, name.as_bytes(), q, out);
            return;
        }
    }
    for (a, scale) in [(0, 1), (0, 2), (1, 1), (-1, 1), (2, 1), (-2, 1), (3, 1), (-3, 1)] {
        let y = (x - a as f64) * scale as f64;
        if abs(y) > 12.0 {
            continue;
        }
        // ln d'un nombre plus grand que 1, quitte à changer le signe.
        let power = libm::exp(abs(y));
        let error = power * (scale as f64 * err + 1e-15);
        let Some((p, q)) = fraction(power, error, 20).filter(|f| f.0 <= 1000 && f.0 != f.1) else {
            continue;
        };
        let mut inner = Text::<24>::new();
        push_term(p, b"", q, &mut inner);
        let mut name = Text::<24>::new();
        name.push(b"ln(");
        name.push(inner.as_bytes());
        name.push(b")");
        if a != 0 {
            push_int(a, out);
            if y > 0.0 {
                out.push(b"+");
            }
        }
        push_term(if y < 0.0 { -1 } else { 1 }, name.as_bytes(), scale, out);
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formes_exactes() {
        let root = |x: f64| x.sqrt();
        for (x, expected) in [
            (0.0, "0"),
            (-3.0, "-3"),
            (2.0 / 3.0, "2/3"),
            (-1.25, "-5/4"),
            (root(2.0), "sqrt(2)"),
            (-root(12.0) / 5.0, "-2*sqrt(3)/5"),
            ((1.0 + root(5.0)) / 2.0, "(1+sqrt(5))/2"),
            (3.0 - root(8.0), "3-2*sqrt(2)"),
            (1.0 / root(2.0), "sqrt(2)/2"),
            (PI, "pi"),
            (-3.0 * PI / 4.0, "-3*pi/4"),
            ((1.0f64).exp(), "exp(1)"),
            (-(-1.0f64).exp(), "-exp(-1)"),
            (4.0 * (-2.0f64).exp(), "4*exp(-2)"),
            ((-0.5f64).exp() / 2.0, "exp(-1/2)/2"),
            ((2.0f64).ln(), "ln(2)"),
            (-(2.0f64).ln() / 2.0, "-ln(2)/2"),
            (1.0 - (2.0f64).ln(), "1-ln(2)"),
            ((1.0f64).sin(), ""),
            (2.0f64.powf(0.1), ""),
        ] {
            assert_eq!(Label::new(Num::new(x, 0.0)).exact.as_str(), expected, "{x}");
        }
        // Une valeur mal connue ne donne pas de forme compliquée.
        assert_eq!(Label::new(Num::new(0.333333, 1e-6)).exact.as_str(), "1/3");
        assert_eq!(Label::new(Num::new(1.41421, 1e-5)).exact.as_str(), "");
    }

    #[test]
    fn lectures() {
        for (value, pixel, expected) in [
            (2.639953, 0.06, "2.64"),
            (2.639953, 0.004, "2.64"),
            (2.639953, 0.0004, "2.64"),
            (2.639953, 0.00004, "2.63995"),
            (-12345.678, 300.0, "-12345.68"),
            (0.0000453999, 0.06, "4.5E-5"),
            (0.0, 0.06, "0"),
        ] {
            assert_eq!(reading(value, pixel).as_str(), expected, "{value} {pixel}");
        }
        for (x, expected) in [(2.639953, "2.64"), (2.0004, "2.0004"), (12345.678, "12345.68")] {
            let label = Label::new(Num::new(x, 0.0));
            assert_eq!(core::str::from_utf8(label.brief()), Ok(expected));
        }
    }

    #[test]
    fn graduations() {
        for (value, step, expected) in [
            (0.0, 0.5, "0"),
            (3.0 * 0.1, 0.1, "0.3"),
            (-1.5, 0.5, "-1.5"),
            (4000.0, 1000.0, "4000"),
            (1000.0002, 1e-4, "1000.0002"),
            (-3e9, 1e9, "-3E9"),
        ] {
            assert_eq!(graduation(value, step).as_str(), expected);
        }
    }

    #[test]
    fn decimales() {
        for (x, short, long) in [
            (1.6180339887, "1.618", "1.618034"),
            (-0.0123456789, "-0.01235", "-0.01234568"),
            (9.99996, "10", "9.99996"),
            (123456.0, "123500", "123456"),
            (1e6, "1E6", "1000000"),
            (-2.5e-7, "-2.5E-7", "-2.5E-7"),
            (1.5e300, "1.5E300", "1.5E300"),
        ] {
            let label = Label::new(Num::new(x, 0.0));
            assert_eq!((label.short.as_str(), label.long.as_str()), (short, long));
        }
    }
}
