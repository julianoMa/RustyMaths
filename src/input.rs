//! Champ de saisie : un texte et un curseur.
use crate::pretty;
use crate::text::Text;

/// Le curseur saute les symboles d'un bloc : `sin(` compte pour une touche.
#[derive(Default)]
pub struct Input<const N: usize> {
    text: Text<N>,
    cursor: usize,
}

impl<const N: usize> Input<N> {
    pub fn as_bytes(&self) -> &[u8] {
        self.text.as_bytes()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn move_to(&mut self, at: usize) {
        self.cursor = at.min(self.text.len());
    }

    pub fn left(&mut self) {
        self.cursor = pretty::previous(self.as_bytes(), self.cursor);
    }

    pub fn right(&mut self) {
        self.cursor = pretty::next(self.as_bytes(), self.cursor);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Remplace tout par `s`, curseur à la fin.
    pub fn set(&mut self, s: &[u8]) {
        self.clear();
        self.insert(s);
    }

    /// Insère `s` en entier au curseur, ou rien s'il manque de la place.
    pub fn insert(&mut self, s: &[u8]) {
        let old = self.text;
        let (before, after) = old.as_bytes().split_at(self.cursor);
        let mut text = Text::new();
        if text.push(before) && text.push(s) && text.push(after) {
            self.text = text;
            self.cursor += s.len();
        }
    }

    /// Efface le symbole qui précède le curseur.
    pub fn delete(&mut self) {
        let old = self.text;
        let start = pretty::previous(old.as_bytes(), self.cursor);
        self.text.clear();
        self.text.push(&old.as_bytes()[..start]);
        self.text.push(&old.as_bytes()[self.cursor..]);
        self.cursor = start;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edition() {
        let mut input = Input::<8>::default();
        input.right();
        input.delete();
        input.insert(b"x+1");
        input.left();
        input.left();
        input.insert(b"^2");
        assert_eq!((input.as_bytes(), input.cursor()), (&b"x^2+1"[..], 3));
        // Plus assez de place : rien ne change.
        input.insert(b"sin(");
        assert_eq!((input.as_bytes(), input.cursor()), (&b"x^2+1"[..], 3));
        input.delete();
        input.delete();
        input.insert(b"ln(");
        assert_eq!(input.as_bytes(), b"xln(+1");
        input.delete();
        assert_eq!((input.as_bytes(), input.cursor()), (&b"x+1"[..], 1));
    }
}
