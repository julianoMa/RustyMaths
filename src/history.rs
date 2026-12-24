//! Dernières fonctions étudiées, de la plus récente à la plus ancienne.
use crate::text::Text;

pub const CAPACITY: usize = 8;

/// Perdu à la fermeture : une application n'a pas où écrire sur la calculatrice.
pub struct History {
    items: [Text<64>; CAPACITY],
    len: usize,
}

impl History {
    pub const fn new() -> Self {
        Self { items: [Text::new(); CAPACITY], len: 0 }
    }

    pub fn items(&self) -> &[Text<64>] {
        &self.items[..self.len]
    }

    /// Place `expr` en tête, sans doublon ; la plus ancienne laisse sa place.
    pub fn push(&mut self, expr: &[u8]) {
        let mut text = Text::new();
        if expr.is_empty() || !text.push(expr) {
            return;
        }
        let known = self.items().iter().position(|item| item.as_bytes() == expr);
        if known.is_none() && self.len < CAPACITY {
            self.len += 1;
        }
        let end = known.unwrap_or(self.len - 1);
        self.items.copy_within(..end, 1);
        self.items[0] = text;
    }
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    #[test]
    fn ordre() {
        let mut history = History::new();
        for expr in ["x", "", "x^2", "x", "ln(x)"] {
            history.push(expr.as_bytes());
        }
        let items: Vec<_> = history.items().iter().map(|t| t.as_str()).collect();
        assert_eq!(items, ["ln(x)", "x", "x^2"]);
        for i in b'0'..=b'9' {
            history.push(&[i]);
        }
        assert_eq!(history.items().len(), CAPACITY);
        assert_eq!(history.items()[0].as_str(), "9");
        assert_eq!(history.items()[CAPACITY - 1].as_str(), "2");
    }
}
