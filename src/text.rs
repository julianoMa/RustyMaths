//! Petite chaîne ASCII de capacité fixe.

/// Au plus `N - 1` caractères : le reste du tampon vaut toujours zéro, ce qui
/// permet de le passer tel quel aux fonctions C de la calculatrice.
#[derive(Clone, Copy)]
pub struct Text<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> Text<N> {
    pub const fn new() -> Self {
        Self { buf: [0; N], len: 0 }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }

    /// Le texte suivi de son zéro final.
    pub fn as_bytes_with_nul(&self) -> &[u8] {
        &self.buf[..self.len + 1]
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }

    pub fn pop(&mut self) {
        if self.len > 0 {
            self.len -= 1;
            self.buf[self.len] = 0;
        }
    }

    /// Ajoute `s` en entier, ou rien s'il manque de la place.
    pub fn push(&mut self, s: &[u8]) -> bool {
        let end = self.len + s.len();
        if end >= N {
            return false;
        }
        self.buf[self.len..end].copy_from_slice(s);
        self.len = end;
        true
    }
}

impl<const N: usize> core::fmt::Debug for Text<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        self.as_str().fmt(f)
    }
}

impl<const N: usize> Default for Text<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacite() {
        let mut t = Text::<4>::new();
        assert!(t.push(b"ab"));
        assert!(!t.push(b"cd"));
        assert!(t.push(b"c"));
        assert_eq!(t.as_bytes_with_nul(), b"abc\0");
        t.pop();
        assert_eq!(t.as_str(), "ab");
    }
}
