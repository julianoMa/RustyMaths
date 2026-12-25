//! Écriture mathématique d'une expression saisie en ASCII : exposants surélevés,
//! `π`, `∞`, `√`, produits sans `*` et virgule décimale.
//!
//! Le texte n'est pas modifié : on le découpe en morceaux à dessiner.

use crate::layout::{self, Look};

/// Texte ASCII et symbole affiché.
static SYMBOLS: [(&[u8], &str); 19] = [
    // Dans les étapes de calcul seulement.
    (b"int(", "∫("),
    (b"delta", "Δ"),
    (b"->", "→"),
    (b"<=", "≤"),
    (b">=", "≥"),
    (b"arctan(", "arctan("),
    (b"arcsin(", "arcsin("),
    (b"sqrt(", "√("),
    (b"exp(", "exp("),
    (b"sin(", "sin("),
    (b"cos(", "cos("),
    (b"tan(", "tan("),
    (b"log(", "log("),
    (b"ln(", "ln("),
    (b"inf", "∞"),
    (b"pi", "π"),
    (b"oo", "∞"),
    (b"~", "≈"),
    // Le terme précédent d'une suite.
    (b"u(n)", "u(n)"),
];

/// Longueur du symbole au début de `text`, d'au moins un caractère.
fn token_len(text: &[u8]) -> usize {
    SYMBOLS.iter().find(|(name, _)| text.starts_with(name)).map_or(1, |(name, _)| name.len())
}

/// Symbole affiché pour le début de `text`.
pub(crate) fn symbol(text: &[u8]) -> Option<&'static str> {
    SYMBOLS.iter().find(|(name, _)| text.starts_with(name)).map(|&(_, symbol)| symbol)
}

/// Début du symbole qui suit la position `at`.
pub fn next(text: &[u8], at: usize) -> usize {
    (at + token_len(&text[at..])).min(text.len())
}

/// Début du symbole qui précède la position `at`.
pub fn previous(text: &[u8], at: usize) -> usize {
    let before = &text[..at];
    let len = SYMBOLS.iter().find(|(name, _)| before.ends_with(name)).map_or(1, |(n, _)| n.len());
    at.saturating_sub(len)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Pour lire : sans parenthèses autour des exposants, ni `*` superflus.
    Read,
    /// Pour la saisie : chaque caractère tapé reste visible.
    Edit,
}

/// Morceau à dessiner d'un seul tenant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Piece<'a> {
    /// Position dans le texte d'origine.
    pub at: usize,
    pub text: &'a str,
    pub raised: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Exponent {
    None,
    /// Juste après `^`.
    Start,
    Number,
    /// Nombre de parenthèses ouvertes ; vrai si la première est cachée.
    Group(u8, bool),
}

pub struct Pieces<'a> {
    text: &'a [u8],
    at: usize,
    style: Style,
    exponent: Exponent,
}

pub fn pieces(text: &[u8], style: Style) -> Pieces<'_> {
    Pieces { text, at: 0, style, exponent: Exponent::None }
}

/// Morceaux d'un texte déjà en exposant.
pub fn raised(text: &[u8], style: Style) -> Pieces<'_> {
    Pieces { text, at: 0, style, exponent: Exponent::Group(1, false) }
}

/// Peut-on lire `3x` pour `3*x` ? Pas dans `1/3*x`, qui changerait de sens.
pub(crate) fn hides_product(text: &[u8], at: usize) -> bool {
    let before = &text[..at];
    let digits = before.iter().rev().take_while(|c| matches!(c, b'0'..=b'9' | b'.')).count();
    let mut before = &before[..before.len() - digits];
    if let [rest @ .., b'-'] = before {
        before = rest;
    }
    digits > 0
        && !matches!(before.last(), Some(b'/' | b'^'))
        && text.get(at + 1).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'(')
}

impl Pieces<'_> {
    /// Le prochain caractère tapé serait-il en exposant ?
    pub fn is_raised(&self) -> bool {
        self.exponent != Exponent::None
    }
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Piece<'a>;

    fn next(&mut self) -> Option<Piece<'a>> {
        loop {
            let at = self.at;
            let c = *self.text.get(at)?;
            let reading = self.style == Style::Read;
            let len = token_len(&self.text[at..]);

            // Un nombre en exposant s'arrête au premier autre caractère.
            if self.exponent == Exponent::Number && !matches!(c, b'0'..=b'9' | b'.' | b'^') {
                self.exponent = Exponent::None;
            }
            let raised = self.is_raised();
            let mut hidden = c == b' ' || c == b'*' && reading && hides_product(self.text, at);
            self.at += len;

            if c == b'^' {
                hidden = !raised;
                if !matches!(self.exponent, Exponent::Group(..)) {
                    self.exponent = Exponent::Start;
                }
            } else if c != b' ' {
                let opens = self.text[at + len - 1] == b'(';
                self.exponent = match self.exponent {
                    Exponent::None => Exponent::None,
                    Exponent::Start if opens => {
                        hidden = reading && c == b'(';
                        Exponent::Group(1, hidden)
                    }
                    Exponent::Start if matches!(c, b'+' | b'-') => Exponent::Start,
                    Exponent::Start | Exponent::Number if matches!(c, b'0'..=b'9' | b'.') => {
                        Exponent::Number
                    }
                    Exponent::Start | Exponent::Number => Exponent::None,
                    Exponent::Group(depth, bare) if opens => Exponent::Group(depth + 1, bare),
                    Exponent::Group(1, bare) if c == b')' => {
                        hidden = bare;
                        Exponent::None
                    }
                    Exponent::Group(depth, bare) if c == b')' => Exponent::Group(depth - 1, bare),
                    group => group,
                };
            }
            if hidden {
                continue;
            }

            let text = match c {
                b'*' if reading => "·",
                b'*' => "×",
                b',' if reading => " ; ",
                b'.' if reading => ",",
                _ => match symbol(&self.text[at..]) {
                    Some(symbol) => symbol,
                    None => core::str::from_utf8(&self.text[at..at + len]).unwrap_or("?"),
                },
            };
            return Some(Piece { at, text, raised });
        }
    }
}

/// Largeur d'un caractère de la petite et de la grande police.
pub const SMALL: i32 = 7;
pub const LARGE: i32 = 10;

impl Piece<'_> {
    pub fn width(&self, large: bool) -> i32 {
        length(self.text) * if large && !self.raised { LARGE } else { SMALL }
    }
}

/// Nombre de caractères affichés, sans le compteur optimisé (et long) de `core`.
pub fn length(text: &str) -> i32 {
    text.bytes().filter(|byte| byte & 0xC0 != 0x80).fold(0, |n, _| n + 1)
}

/// Largeur d'une expression écrite sur une ligne.
pub fn width(text: &[u8], large: bool) -> i32 {
    layout::measure(text, Look::new(large, true)).width
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::String;

    /// Les exposants sont écrits entre accolades.
    fn show(text: &str, style: Style) -> String {
        let (mut out, mut raised) = (String::new(), false);
        for p in pieces(text.as_bytes(), style) {
            if p.raised != raised {
                out.push(if p.raised { '{' } else { '}' });
                raised = p.raised;
            }
            out += p.text;
        }
        if raised {
            out.push('}');
        }
        out
    }

    #[test]
    fn lecture() {
        for (text, expected) in [
            ("x^3-3*x+1", "x{3}-3x+1"),
            ("1/3*x^3   + C", "1/3·x{3}+C"),
            ("3*x^2 +2", "3x{2}+2"),
            ("x^(1/2)+1", "x{1/2}+1"),
            ("x^-12*x", "x{-12}·x"),
            ("1/-2*x-2*x", "1/-2·x-2x"),
            ("x^((x+1)*2)-1", "x{(x+1)·2}-1"),
            ("x^sin(x)+1", "x{sin(x)}+1"),
            ("x^x+1", "x{x}+1"),
            ("x^2^3+1", "x{2^3}+1"),
            ("2, 3", "2 ; 3"),
            ("2*(x+1)*exp(x)", "2(x+1)·exp(x)"),
            ("sqrt(2)*pi,-oo", "√(2)·π ; -∞"),
            ("10^2*x", "10{2}·x"),
            ("1.5,2.25", "1,5 ; 2,25"),
        ] {
            assert_eq!(show(text, Style::Read), expected, "{text}");
        }
    }

    #[test]
    fn saisie() {
        for (text, expected) in
            [("x^(1/2)*3", "x{(1/2)}×3"), ("3*x", "3×x"), ("x^", "x"), ("x^(", "x{(}")]
        {
            assert_eq!(show(text, Style::Edit), expected, "{text}");
        }
        let mut end = pieces(b"x^", Style::Edit);
        while end.next().is_some() {}
        assert!(end.is_raised());
    }

    #[test]
    fn deplacements() {
        let text = b"2*sin(pi)";
        assert_eq!(previous(text, 6), 2);
        assert_eq!(next(text, 2), 6);
        assert_eq!(next(text, 6), 8);
        assert_eq!(previous(text, 0), 0);
        assert_eq!(next(text, 9), 9);
    }
}
