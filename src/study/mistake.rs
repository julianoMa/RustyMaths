//! Erreurs de saisie : ce qui ne va pas, et où.
use super::check::trim;
use super::Workspace;
use crate::expr::{SyntaxError, Why};

/// Faute dans un champ. `at` est la position du curseur qui la montre.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mistake {
    pub at: usize,
    pub message: &'static str,
}

impl SyntaxError {
    /// Une phrase d'au plus 42 caractères, la largeur de l'écran.
    pub fn message(self) -> &'static str {
        match self.why {
            Why::End => "Il manque la fin : un nombre, x...",
            Why::Missing => "Il manque un nombre ou x ici",
            Why::Empty => "Il n'y a rien dans ces parenthèses",
            Why::Unopened => "Parenthèse fermée mais jamais ouverte",
            Why::Comma => "Virgule en trop. Décimales : 1.5",
            Why::Infinity => "∞ ne peut pas aller ici",
            Why::Dots => "Ce nombre a deux points",
            Why::Digit => "Il manque les chiffres de ce nombre",
            Why::Long => "Ce nombre est trop long",
            Why::Deep => "Trop de parenthèses imbriquées",
            Why::Letter => "Pas de x ici : écris un nombre avec i",
            Why::Other => "Je ne comprends pas ce symbole",
        }
    }
}

impl Workspace {
    /// La faute d'une expression en x, s'il y en a une.
    #[inline(never)]
    pub fn mistake(&mut self, text: &[u8]) -> Option<Mistake> {
        let error = self.exprs.parse(text).err()?;
        Some(Mistake { at: error.at as usize, message: error.message() })
    }

    /// La faute d'une suite, écrite avec `n` ou avec `u(n)`.
    pub fn sequence_mistake(&mut self, text: &[u8], recurrence: bool) -> Option<Mistake> {
        let error = self.exprs.parse_sequence(text, recurrence).err()?;
        Some(Mistake { at: error.at as usize, message: error.message() })
    }

    /// La faute dans le point d'une limite, comme `2`, `0+` ou `-oo`.
    pub fn point_mistake(&mut self, text: &[u8]) -> Option<Mistake> {
        let text = trim(text);
        match text {
            [rest @ .., b'+' | b'-'] if !rest.is_empty() => self.bound_mistake(rest),
            _ => self.bound_mistake(text),
        }
    }

    /// La faute dans un nombre, qui ne peut pas être infini.
    pub fn number_mistake(&mut self, text: &[u8]) -> Option<Mistake> {
        self.mistake(text).or_else(|| self.bound_mistake(text))
    }

    /// La faute dans un intervalle comme `0,5` ; vide, il convient.
    pub fn interval_mistake(&mut self, text: &[u8]) -> Option<Mistake> {
        if text.is_empty() {
            return None;
        }
        let Some(comma) = text.iter().position(|&c| c == b',') else {
            let first = self.bound_mistake(text);
            let message = "Il manque la virgule et l'autre borne";
            return first.or(Some(Mistake { at: text.len(), message }));
        };
        let (low, high) = (&text[..comma], &text[comma + 1..]);
        if let Some(mistake) = self.bound_mistake(low) {
            return Some(mistake);
        }
        if let Some(Mistake { at, message }) = self.bound_mistake(high) {
            return Some(Mistake { at: comma + 1 + at, message });
        }
        let message = "La borne de gauche est trop grande";
        self.interval(text).is_err().then_some(Mistake { at: comma, message })
    }

    /// Un nombre, ou l'infini.
    fn bound_mistake(&mut self, text: &[u8]) -> Option<Mistake> {
        if matches!(text, b"oo" | b"+oo" | b"-oo") {
            return None;
        }
        if let Some(mistake) = self.mistake(text) {
            return Some(mistake);
        }
        let x = text.iter().enumerate().position(|(i, &c)| {
            // Le x de exp( n'en est pas un.
            c == b'x' && !(i > 0 && text[i - 1] == b'e')
        });
        if let Some(at) = x {
            return Some(Mistake { at, message: "Il faut un nombre ici, pas x" });
        }
        let message = "Ce nombre n'existe pas";
        self.bound(text).is_err().then_some(Mistake { at: 0, message })
    }
}
