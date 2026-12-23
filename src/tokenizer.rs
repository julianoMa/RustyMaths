//! Conversion entre texte et identifiants de tokens.
use crate::text::Text;

pub const SOS: u8 = 1;
pub const EOS: u8 = 2;
pub const UNK: u8 = 3;
pub const OUTPUT_END: u8 = 77;
const FIRST_TEXT: u8 = 4;

#[rustfmt::skip]
static TOKENS: [&str; 86] = [
    "<pad>", "<sos>", "<eos>", "<unk>",
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m",
    "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z",
    "+", "-", "*", "/", "^", "=", "(", ")", "[", "]", "{", "}",
    ",", ".", "!", "|",
    "sin", "cos", "tan", "arcsin", "arccos", "arctan",
    "ln", "log", "exp", "sqrt", "abs", "pi", "inf", "C",
    "<derive>", "<primitive>", "<solve>", "<limit>",
    "<input>", "</input>", "<output>", "</output>",
    "<var>", "</var>", "<point>", "</point>",
    " ", "\n", "/", "_",
];

/// Plus longue correspondance d'abord. Remplit `out` et renvoie le nombre de
/// tokens écrits ; le texte qui ne tient pas est ignoré.
pub fn tokenize(mut text: &[u8], out: &mut [u8]) -> usize {
    let mut n = 0;
    while !text.is_empty() && n < out.len() {
        let (mut best, mut best_len) = (UNK, 0);
        for (id, token) in TOKENS.iter().enumerate() {
            // >= : à longueur égale le dernier gagne, donc "/" donne 84 et non 43
            if token.len() >= best_len && text.starts_with(token.as_bytes()) {
                (best, best_len) = (id as u8, token.len());
            }
        }
        out[n] = best;
        n += 1;
        text = &text[best_len.max(1)..];
    }
    n
}

/// Écrit le texte des tokens dans `out`, en ignorant les tokens spéciaux.
pub fn decode<const N: usize>(tokens: &[u8], out: &mut Text<N>) {
    for &id in tokens.iter().filter(|&&id| id >= FIRST_TEXT) {
        let Some(token) = TOKENS.get(id as usize) else { continue };
        // L'original garde un caractère de marge en plus du zéro final.
        if out.len() + token.len() >= N - 1 {
            break;
        }
        out.push(token.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plus_longue_correspondance() {
        let mut ids = [0; 16];
        let n = tokenize(b"<derive>arcsin(x)/2?", &mut ids);
        assert_eq!(ids[..n], [70, 59, 46, 37, 47, 84, 6, UNK]);

        let mut text = Text::<32>::new();
        decode(&ids[1..n], &mut text);
        assert_eq!(text.as_str(), "arcsin(x)/2");
    }
}
