//! Fractions, racines et exposants dessinés comme sur papier, à partir du texte ASCII.
//!
//! Le texte peut être mal formé, comme une réponse de l'IA : il est toujours affiché,
//! au pire sur une ligne. Les priorités sont celles de `expr` : `1/2x` a `2x` au
//! dénominateur, et `1/3*x` seulement `3`.
use crate::pretty::{self, Piece, Style, LARGE, SMALL};

/// Au-delà, le contenu est écrit sur une ligne : la pile est petite.
const MAX_DEPTH: usize = 7;

/// Où dessiner. Les coordonnées d'un texte sont celles de son coin en haut à gauche.
pub trait Canvas {
    fn text(&mut self, text: &str, x: i32, y: i32, large: bool);
    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32);
    /// Place du curseur quand il est juste avant l'octet `at` du texte. Appelée pendant la
    /// saisie seulement ; à la fin d'une fraction, d'abord pour le dénominateur.
    fn caret(&mut self, _at: *const u8, _caret: Caret) {}
}

/// Trait vertical du curseur.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Caret {
    pub x: i32,
    pub top: i32,
    pub height: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub large: bool,
    /// Garde les fractions sur une ligne, comme `1/2`.
    pub flat: bool,
    /// Pendant la saisie : toutes les parenthèses restent, et une case montre ce qui manque.
    pub edit: bool,
}

/// Place prise par l'encre, de part et d'autre de l'axe : la hauteur du signe moins
/// et des barres de fraction.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Size {
    pub width: i32,
    pub up: i32,
    pub down: i32,
}

impl Size {
    pub fn height(&self) -> i32 {
        self.up + self.down
    }

    fn include(&mut self, up: i32, down: i32) {
        self.up = self.up.max(up);
        self.down = self.down.max(down);
    }
}

impl Look {
    pub const fn new(large: bool, flat: bool) -> Self {
        Self { large, flat, edit: false }
    }

    fn style(self) -> Style {
        if self.edit {
            Style::Edit
        } else {
            Style::Read
        }
    }

    fn step(self) -> i32 {
        if self.large {
            LARGE
        } else {
            SMALL
        }
    }

    /// Distance entre le haut d'un caractère et l'axe.
    pub fn axis(self) -> i32 {
        if self.large {
            8
        } else {
            7
        }
    }

    /// Hauteur d'une ligne de texte simple.
    pub fn line(self) -> Size {
        let (up, down) = if self.large { (6, 9) } else { (5, 6) };
        Size { width: 0, up, down }
    }
}

struct Nothing;

impl Canvas for Nothing {
    fn text(&mut self, _: &str, _: i32, _: i32, _: bool) {}
    fn rect(&mut self, _: i32, _: i32, _: i32, _: i32) {}
}

pub fn measure(text: &[u8], look: Look) -> Size {
    sum(text, look, MAX_DEPTH, 0, 0, &mut Nothing)
}

/// Dessine `text` à partir de `x`, centré sur la ligne `axis`.
pub fn draw(text: &[u8], look: Look, x: i32, axis: i32, canvas: &mut dyn Canvas) -> Size {
    sum(text, look, MAX_DEPTH, x, axis, canvas)
}

/// Cherche la place du curseur.
struct Locate {
    start: usize,
    cursor: usize,
    found: Option<(usize, Caret)>,
}

impl Canvas for Locate {
    fn text(&mut self, _: &str, _: i32, _: i32, _: bool) {}
    fn rect(&mut self, _: i32, _: i32, _: i32, _: i32) {}
    fn caret(&mut self, at: *const u8, caret: Caret) {
        let at = (at as usize).wrapping_sub(self.start);
        // La plus proche, et la première si plusieurs places conviennent.
        if at <= self.cursor && self.found.is_none_or(|(best, _)| best < at) {
            self.found = Some((at, caret));
        }
    }
}

/// Le curseur avant l'octet `cursor` de `text`, qui est dessiné à partir de `x = 0` et
/// centré sur la ligne 0. `look` doit être celui d'une saisie.
pub fn locate(text: &[u8], look: Look, cursor: usize) -> Caret {
    let mut canvas = Locate { start: text.as_ptr() as usize, cursor, found: None };
    let size = sum(text, look, MAX_DEPTH, 0, 0, &mut canvas);
    let line = look.line();
    let end = Caret { x: size.width, top: -line.up - 1, height: line.height() + 3 };
    canvas.found.map_or(end, |(_, caret)| caret)
}

/// Fin du plus petit morceau qui commence en `from` et après lequel on peut aller à la
/// ligne : avant un signe, ou après une virgule. Un intervalle n'est pas coupé.
pub fn next_break(text: &[u8], from: usize) -> usize {
    let mut at = from;
    let (mut started, mut inside) = (false, false);
    while at < text.len() {
        if is_bracket(text[at]) {
            inside = !inside;
            started = true;
        } else if inside {
            at = skip(text, at);
            continue;
        } else if is_separator(text, at) {
            if text[at] == b',' {
                return at + 1;
            }
            if started {
                return at;
            }
        } else if text[at] != b' ' {
            started = true;
        }
        at = skip(text, at);
    }
    text.len()
}

/// Position après le caractère ou le groupe entre parenthèses qui commence en `at`.
fn skip(text: &[u8], at: usize) -> usize {
    let bar = text[at] == b'|';
    if !bar && text[at] != b'(' {
        return at + 1;
    }
    let mut depth = 0;
    for (i, &c) in text.iter().enumerate().skip(at + 1) {
        match c {
            b'|' if bar && depth == 0 => return i + 1,
            b'(' => depth += 1,
            b')' if depth == 0 => return if bar { i } else { i + 1 },
            b')' => depth -= 1,
            _ => {}
        }
    }
    text.len()
}

/// Bord d'un intervalle ou d'un ensemble.
fn is_bracket(c: u8) -> bool {
    matches!(c, b'[' | b']' | b'{' | b'}')
}

/// Un signe ou une ponctuation entre deux termes, et non le signe d'un facteur, comme
/// dans `2*-3`, `x^-2` ou `1E-7`.
fn is_separator(text: &[u8], at: usize) -> bool {
    match text[at] {
        b'=' | b',' | b'~' | b'<' | b'>' | b'U' => true,
        c if is_bracket(c) => true,
        b'+' | b'-' => match trim(&text[..at]) {
            [.., b'*' | b'/' | b'^'] => false,
            [.., digit, b'E'] => !digit.is_ascii_digit(),
            _ => true,
        },
        _ => false,
    }
}

fn trim(text: &[u8]) -> &[u8] {
    text.trim_ascii()
}

/// Contenu sans les parenthèses qui l'entourent, inutiles dans une fraction.
fn strip(text: &[u8]) -> &[u8] {
    let text = trim(text);
    match text {
        [b'(', inner @ .., b')'] if skip(text, 0) == text.len() => inner,
        _ => text,
    }
}

/// Fin de l'exposant qui commence en `at`.
fn exponent_end(text: &[u8], mut at: usize) -> usize {
    loop {
        while at < text.len() && matches!(text[at], b' ' | b'+' | b'-') {
            at += 1;
        }
        let Some(&c) = text.get(at) else { return text.len() };
        if matches!(c, b'*' | b'/' | b')' | b',') {
            // Il manque l'exposant.
            return at;
        }
        if c.is_ascii_digit() || c == b'.' {
            while at < text.len() && matches!(text[at], b'0'..=b'9' | b'.') {
                at += 1;
            }
        } else if c == b'(' || c == b'|' {
            at = skip(text, at);
        } else {
            // Une fonction garde son argument.
            at = pretty::next(text, at);
            if text[at - 1] == b'(' {
                at = skip(text, at - 1);
            }
        }
        if text.get(at) != Some(&b'^') {
            return at;
        }
        at += 1;
    }
}

/// Éléments posés l'un après l'autre sur le même axe.
struct Row<'c> {
    look: Look,
    depth: usize,
    x: i32,
    axis: i32,
    size: Size,
    /// Hauteur du dernier élément, qui porte l'exposant suivant.
    last: Size,
    canvas: &'c mut dyn Canvas,
}

#[inline(never)]
fn sum(text: &[u8], look: Look, depth: usize, x: i32, axis: i32, canvas: &mut dyn Canvas) -> Size {
    let line = look.line();
    let mut row = Row { look, depth, x, axis, size: line, last: line, canvas };
    if depth == 0 {
        for piece in pretty::pieces(text, look.style()) {
            row.caret(&text[piece.at..]);
            row.piece(&piece, if piece.raised { 4 } else { 0 });
        }
        row.caret(&text[text.len()..]);
        return row.size;
    }
    let (mut start, mut at) = (0, 0);
    while at < text.len() {
        if !is_separator(text, at) {
            at = skip(text, at);
            continue;
        }
        row.term(&text[start..at]);
        row.caret(&text[at..]);
        let long = [b"->", b"<=", b">="].iter().any(|s| text[at..].starts_with(*s));
        row.word(match text[at] {
            b'-' if long => "→",
            b'<' if long => " ≤ ",
            b'>' if long => " ≥ ",
            b'<' => " < ",
            b'>' => " > ",
            b'U' => " U ",
            b'[' => "[",
            b']' => "]",
            b'{' => "{",
            b'}' => "}",
            b'+' => "+",
            b'-' => "-",
            b'=' => "=",
            b',' if look.edit => ",",
            b',' => " ; ",
            _ => "≈",
        });
        at += 1 + long as usize;
        start = at;
    }
    row.term(&text[start..]);
    row.size
}

impl Row<'_> {
    fn end(&self) -> i32 {
        self.x + self.size.width
    }

    /// Le curseur peut être ici, avant le début de `rest`.
    fn caret(&mut self, rest: &[u8]) {
        if self.look.edit {
            let line = self.look.line();
            let top = self.axis - line.up - 1;
            let caret = Caret { x: self.end(), top, height: line.height() + 3 };
            self.canvas.caret(rest.as_ptr(), caret);
        }
    }

    fn word(&mut self, text: &str) {
        self.canvas.text(text, self.end(), self.axis - self.look.axis(), self.look.large);
        self.size.width += pretty::length(text) * self.look.step();
        self.last = self.look.line();
    }

    fn piece(&mut self, piece: &Piece, raise: i32) {
        let large = self.look.large && !piece.raised;
        let y = self.axis - self.look.axis() - raise;
        self.canvas.text(piece.text, self.end(), y, large);
        self.size.width += piece.width(large);
        self.size.include(self.look.line().up + raise, 0);
    }

    /// Dessine `text` à la suite.
    fn nested(&mut self, text: &[u8], depth: usize) {
        let size = sum(text, self.look, depth, self.end(), self.axis, self.canvas);
        self.size.width += size.width;
        self.size.include(size.up, size.down);
    }

    fn measure(&self, text: &[u8]) -> Size {
        sum(text, self.look, self.depth - 1, 0, 0, &mut Nothing)
    }

    /// Produits et quotients.
    fn term(&mut self, text: &[u8]) {
        let text = trim(text);
        let (mut slash, mut at) = (None, 0);
        while !self.look.flat && at < text.len() {
            if text[at] == b'/' {
                slash = Some(at);
            }
            at = skip(text, at);
        }
        // Tout ce qui précède la dernière barre est au numérateur.
        if let Some(slash) = slash {
            let mut end = slash + 1;
            while end < text.len() && text[end] != b'*' {
                end = skip(text, end);
            }
            let (mut num, mut den) = (&text[..slash], &text[slash + 1..end]);
            if !self.look.edit {
                (num, den) = (strip(num), strip(den));
            }
            if self.look.edit || !num.is_empty() && !den.is_empty() {
                self.fraction(num, den);
                let mut rest = trim(&text[end..]);
                if self.look.edit {
                    self.factors(rest);
                    return;
                }
                if let [b'*', after @ ..] = rest {
                    if matches!(trim(after), [c, ..] if c.is_ascii_alphabetic() || *c == b'(') {
                        self.size.width += 2;
                        rest = after;
                    }
                }
                self.factors(rest);
                return;
            }
        }
        self.factors(text);
    }

    /// Taille d'un côté d'une fraction, ou de la case qui le remplace.
    fn measure_part(&self, text: &[u8]) -> Size {
        let size = self.measure(text);
        Size { width: if text.is_empty() { self.look.step() } else { size.width }, ..size }
    }

    /// Case à remplir, à la place d'un caractère.
    fn empty(&mut self, x: i32, axis: i32, look: Look) {
        let line = look.line();
        let (x, y) = (x + 1, axis - line.up + 1);
        let (width, height) = (look.step() - 2, line.height() - 2);
        self.canvas.rect(x, y, width, 1);
        self.canvas.rect(x, y + height - 1, width, 1);
        self.canvas.rect(x, y, 1, height);
        self.canvas.rect(x + width - 1, y, 1, height);
    }

    #[inline(never)]
    fn fraction(&mut self, num: &[u8], den: &[u8]) {
        let (n, d) = (self.measure_part(num), self.measure_part(den));
        let width = n.width.max(d.width) + 4;
        let (x, axis, depth) = (self.end(), self.axis, self.depth - 1);
        let center = |size: Size| x + (width - size.width) / 2;
        for (part, size, axis) in [(num, n, axis - 1 - n.down), (den, d, axis + 2 + d.up)] {
            if self.look.edit && part.is_empty() {
                self.empty(center(size), axis, self.look);
            }
            sum(part, self.look, depth, center(size), axis, self.canvas);
        }
        // En dernier : le fond des caractères déborde sur la barre.
        self.canvas.rect(x + 1, axis, width - 2, 1);
        self.last = Size { width, up: 1 + n.height(), down: 2 + d.height() };
        self.size.width += width;
        self.size.include(self.last.up, self.last.down);
    }

    /// Facteurs sans barre de fraction au premier niveau, sauf en écriture plate.
    fn factors(&mut self, text: &[u8]) {
        let mut at = 0;
        while at < text.len() {
            let c = text[at];
            self.caret(&text[at..]);
            match c {
                b' ' => at += 1,
                b'^' => {
                    let end = exponent_end(text, at + 1);
                    let exponent = &text[at + 1..end];
                    self.exponent(if self.look.edit { exponent } else { strip(exponent) });
                    at = end;
                }
                b'*' => {
                    if self.look.edit {
                        self.word("×");
                    } else if !pretty::hides_product(text, at) {
                        self.word("·");
                    }
                    at += 1;
                }
                b'(' | b'|' => {
                    let end = skip(text, at);
                    let close = if c == b'(' { b')' } else { c };
                    let closed = end > at + 1 && text[end - 1] == close;
                    self.group(c == b'|', &text[at + 1..end - closed as usize], closed);
                    at = end;
                }
                b'0'..=b'9' | b'.' => {
                    let number = &text[at..];
                    let len = number.iter().take_while(|c| matches!(c, b'0'..=b'9' | b'.'));
                    let len = len.count();
                    self.number(&number[..len]);
                    at += len;
                }
                _ => {
                    let end = pretty::next(text, at);
                    let symbol = pretty::symbol(&text[at..]);
                    if text[end - 1] != b'(' {
                        self.word(symbol.unwrap_or_else(|| {
                            core::str::from_utf8(&text[at..end]).unwrap_or("?")
                        }));
                        at = end;
                        continue;
                    }
                    // Une fonction : son argument commence à la parenthèse.
                    at = end - 1;
                    let name = symbol.unwrap_or("").trim_end_matches('(');
                    if name != "√" || self.look.edit {
                        self.word(name);
                        continue;
                    }
                    let end = skip(text, at);
                    let closed = end > at + 1 && text[end - 1] == b')';
                    self.root(&text[at + 1..end - closed as usize]);
                    at = end;
                }
            }
        }
        self.caret(&text[text.len()..]);
    }

    fn number(&mut self, text: &[u8]) {
        let digits = |text| core::str::from_utf8(text).unwrap_or("?");
        if self.look.edit {
            // Le curseur peut se placer entre deux chiffres, et le point reste celui de la
            // touche : la virgule sépare les bornes d'un intervalle.
            for i in 0..text.len() {
                self.caret(&text[i..]);
                self.word(digits(&text[i..i + 1]));
            }
            return;
        }
        for (i, part) in text.split(|&c| c == b'.').enumerate() {
            if i > 0 {
                self.word(",");
            }
            if !part.is_empty() {
                self.word(digits(part));
            }
        }
    }

    fn exponent(&mut self, text: &[u8]) {
        let y = self.axis - self.last.up - 6;
        let edit = self.look.edit;
        for piece in pretty::raised(text, self.look.style()) {
            if edit {
                let caret = Caret { x: self.end(), top: y, height: 14 };
                self.canvas.caret(text[piece.at..].as_ptr(), caret);
            }
            self.canvas.text(piece.text, self.end(), y, false);
            self.size.width += piece.width(false);
            self.size.include(self.last.up + 4, 0);
        }
        // Après une parenthèse fermante, la suite n'est plus en exposant.
        if edit && !text.ends_with(b")") {
            let caret = Caret { x: self.end(), top: y, height: 14 };
            self.canvas.caret(text[text.len()..].as_ptr(), caret);
        }
        if edit && text.is_empty() {
            let look = Look { large: false, ..self.look };
            self.empty(self.end(), y + look.axis(), look);
            self.size.width += SMALL;
            self.size.include(self.last.up + 4, 0);
        }
    }

    /// Parenthèses, ou barres de valeur absolue, à la hauteur du contenu.
    #[inline(never)]
    fn group(&mut self, bars: bool, text: &[u8], closed: bool) {
        let (size, line) = (self.measure(text), self.look.line());
        // Un exposant peut dépasser un peu.
        if size.up <= line.up + 4 && size.down <= line.down {
            self.word(if bars { "|" } else { "(" });
            self.nested(text, self.depth - 1);
            if closed {
                self.word(if bars { "|" } else { ")" });
            }
            self.last = line;
            return;
        }
        let size = Size { up: size.up + 1, down: size.down + 1, ..size };
        self.bracket(size, if bars { 0 } else { 1 });
        self.nested(text, self.depth - 1);
        if closed {
            self.bracket(size, if bars { 0 } else { -1 });
        }
        self.size.include(size.up, size.down);
        self.last = size;
    }

    /// Grande parenthèse ouvrante (1) ou fermante (-1), ou barre droite (0).
    fn bracket(&mut self, size: Size, side: i32) {
        let (x, top) = (self.end(), self.axis - size.up);
        let bottom = self.axis + size.down - 1;
        let stem = if side < 0 { x + 4 } else { x + 2 };
        let curve = 2 * side.abs();
        self.canvas.rect(stem, top + curve, 1, size.height() - 2 * curve);
        for i in 0..curve {
            let x = stem + side * (curve - i);
            self.canvas.rect(x, top + i, 1, 1);
            self.canvas.rect(x, bottom - i, 1, 1);
        }
        self.size.width += 7;
    }

    #[inline(never)]
    fn root(&mut self, text: &[u8]) {
        let (size, line) = (self.measure(text), self.look.line());
        let up;
        let bar;
        if size.up <= line.up && size.down <= line.down {
            self.word("√");
            up = if self.look.large { 8 } else { 6 };
            bar = self.end() - 1;
        } else {
            // Un crochet, une descente, puis une montée jusqu'à la barre.
            up = size.up + 3;
            let (x, top, bottom) = (self.end(), self.axis - up, self.axis + size.down - 1);
            self.canvas.rect(x, bottom - 5, 2, 1);
            self.canvas.rect(x + 2, bottom - 4, 1, 3);
            self.canvas.rect(x + 3, bottom - 2, 1, 3);
            let height = bottom - top + 1;
            for i in 0..4 {
                let (from, to) = (bottom + 1 - height * (i + 1) / 4, bottom + 1 - height * i / 4);
                self.canvas.rect(x + 4 + i, from, 1, to - from);
            }
            self.size.width += 9;
            bar = x + 7;
        }
        self.nested(text, self.depth - 1);
        // En dernier : le fond des caractères déborde sur la barre.
        self.size.width += 1;
        self.canvas.rect(bar, self.axis - up, self.end() - bar, 1);
        self.size.width += 1;
        self.size.include(up, size.down);
        self.last = Size { up, ..size };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::String;
    use std::vec::Vec;

    /// Retient les textes, de gauche à droite puis de haut en bas, et les barres.
    #[derive(Default)]
    struct Page {
        texts: Vec<(i32, i32, String)>,
        bars: Vec<(i32, i32, i32)>,
    }

    impl Canvas for Page {
        fn text(&mut self, text: &str, x: i32, y: i32, _: bool) {
            self.texts.push((x, y, text.into()));
        }
        fn rect(&mut self, x: i32, y: i32, width: i32, height: i32) {
            if height == 1 && width > 2 {
                self.bars.push((x, y, width));
            }
        }
    }

    const SMALL_LOOK: Look = Look::new(false, false);

    #[test]
    fn intervalles() {
        let text = "]-oo,1/2[U[sqrt(2),+oo[U{x<=3}";
        assert_eq!(show(text, Look::new(false, true)), "]-∞ ; 1/2[ U [√2 ; +∞[ U {x ≤ 3}");
        // On va à la ligne entre deux intervalles, jamais dedans.
        let mut breaks = Vec::new();
        while breaks.last() != Some(&text.len()) {
            breaks.push(next_break(text.as_bytes(), breaks.last().copied().unwrap_or(0)));
        }
        assert_eq!(breaks, [9, 23, text.len()]);
    }

    /// Une ligne par hauteur de texte, de haut en bas.
    fn show(text: &str, look: Look) -> String {
        let mut page = Page::default();
        draw(text.as_bytes(), look, 0, 0, &mut page);
        page.texts.sort_by_key(|t| (t.1, t.0));
        let mut out = String::new();
        let mut y = page.texts.first().map_or(0, |t| t.1);
        for t in page.texts {
            if t.1 != y {
                (y, _) = (t.1, out.push('/'));
            }
            out += &t.2;
        }
        out
    }

    #[test]
    fn fractions() {
        for (text, expected) in [
            ("1/2", "1/2"),
            ("1/2x", "1/2x"),
            // Le reste du produit est sur la ligne du milieu.
            ("1/3*x", "1/x/3"),
            ("(x+1)/(x-1)", "x+1/x-1"),
            ("2*x/3", "2x/3"),
            ("-x/2+1", "x/-+1/2"),
            ("1/-2*x", "1/x/-2"),
            ("1/|x-1|", "1/|x-1|"),
            ("k*pi/2", "k·π/2"),
            ("-2.64*x,1/2.5", "1/-2,64x ; /2,5"),
            ("x^1.5", "1,5/x"),
            ("3.", "3,"),
            ("/2", "/2"),
            ("1/", "1/"),
            ("1E-7", "1E-7"),
            ("aucune", "aucune"),
            ("u'*v=3", "u'·v=3"),
            ("1/x->0^+", "1/+/→0/x"),
        ] {
            assert_eq!(show(text, SMALL_LOOK), expected, "{text}");
        }
        assert_eq!(show("(x+1)/2*x", Look::new(false, true)), "(x+1)/2·x");
    }

    #[test]
    fn exposants_et_racines() {
        for (text, expected) in [
            ("x^3-3*x+1", "3/x-3x+1"),
            ("x^(1/2)", "1/2/x"),
            ("x^-12*x", "-12/x·x"),
            ("x^sin(x)+1", "sin(x)/x+1"),
            ("sqrt(2)", "√2"),
            ("sqrt(x+1", "√x+1"),
            ("x^", "x"),
            ("(", "("),
            (")(", ")("),
        ] {
            assert_eq!(show(text, SMALL_LOOK), expected, "{text}");
        }
    }

    const TYPING: Look = Look { large: true, flat: false, edit: true };

    #[test]
    fn saisie() {
        for (text, expected) in [
            // Les parenthèses tapées restent, même inutiles.
            ("(x+1)/(x-1)", "(x+1)/(x-1)"),
            ("1/2x+1", "1/+1/2x"),
            ("2*x^(1/2)", "(1/2)/2×x"),
            // La touche tapée est un point.
            ("sqrt(x)*1.5", "√(x)×1.5"),
            ("0,1/2", "1/0,/2"),
            ("1/", "1"),
            ("/2", "2"),
            ("x^", "x"),
        ] {
            assert_eq!(show(text, TYPING), expected, "{text}");
        }
    }

    #[test]
    fn curseur() {
        let at = |text: &str, cursor| locate(text.as_bytes(), TYPING, cursor);
        // Le curseur avance avec chaque caractère, et change de hauteur dans une fraction.
        assert_eq!((at("12x", 0).x, at("12x", 1).x, at("12x", 3).x), (0, 10, 30));
        let middle = at("12x", 0).top;
        assert!(at("1/2", 1).top < middle && at("1/2", 2).top > middle);
        assert_eq!(at("1/2", 0).x, at("1/2", 2).x);
        // La suite d'un dénominateur ou d'un exposant y reste ; `*` et `+` en sortent.
        assert!(at("1/2", 3).top > middle && at("1/2+x", 3).top > middle);
        assert_eq!(at("1/2+x", 4).top, middle);
        assert_eq!(at("1/2*x", 4).top, middle);
        assert!(at("x^", 2).top < middle && at("x^2", 3).top < middle);
        assert_eq!((at("x^2", 1).top, at("x^(2)", 5).top), (middle, middle));
        assert!(at("1/", 2).top > middle);
        // Un symbole compte pour une touche.
        assert_eq!(at("sin(x)", 4).x, 40);
        assert_eq!(at("", 0), Caret { x: 0, top: middle, height: 18 });
    }

    /// Le curseur ne sort jamais de la formule.
    #[test]
    fn curseur_partout() {
        for text in
            ["((1/2)^x+sqrt(x/(x+1)))/(1/x)", "1/2/3/4/5/6/7/8/9/10", "x^2^(1/2)*3,", "()/^"]
        {
            for flat in [false, true] {
                let look = Look { flat, ..TYPING };
                let size = measure(text.as_bytes(), look);
                let mut at = 0;
                loop {
                    let caret = locate(text.as_bytes(), look, at);
                    assert!((0..=size.width).contains(&caret.x), "{text} {at}");
                    assert!(caret.top >= -size.up - 3, "{text} {at}");
                    assert!(caret.top + caret.height <= size.down + 3, "{text} {at}");
                    if at == text.len() {
                        break;
                    }
                    at = pretty::next(text.as_bytes(), at);
                }
            }
        }
    }

    /// Les textes ne se recouvrent pas, et rien ne sort de la taille annoncée.
    #[test]
    fn taille() {
        for text in [
            "x/2",
            "x^2/(x^2+1)",
            "((1/2)^x+sqrt(x/(x+1)))/(1/x)",
            "sqrt(sqrt(x^2+1))",
            "1/2/3/4/5/6/7/8/9/10",
            "((((((((((1/x))))))))))",
            "|1/x|^2,3",
        ] {
            for large in [false, true] {
                let look = Look::new(large, false);
                let size = measure(text.as_bytes(), look);
                let mut page = Page::default();
                assert_eq!(draw(text.as_bytes(), look, 0, 0, &mut page), size);
                for (x, y, s) in &page.texts {
                    let end = x + pretty::length(s) * SMALL;
                    assert!(*x >= 0 && end <= size.width, "{text}");
                    assert!(*y >= -size.up - 2 && y + 14 <= size.down + 1, "{text} {s} {y}");
                }
                for (x, y, width) in &page.bars {
                    assert!(*x >= 0 && x + width <= size.width, "{text}");
                    assert!(*y >= -size.up && *y < size.down, "{text}");
                }
            }
        }
    }

    #[test]
    fn retours_a_la_ligne() {
        let text = b"-x^2*(x+1)/2+3*-x, 4=1E-7";
        let mut ends = Vec::new();
        let mut at = 0;
        while at < text.len() {
            at = next_break(text, at);
            ends.push(at);
        }
        assert_eq!(ends, [12, 18, 20, text.len()]);
    }

    /// Aucun texte ne fait échouer la mise en page.
    #[test]
    fn textes_quelconques() {
        let alphabet = b"x1(()/*^-+|, =~.Esqrt(pioo'";
        let mut seed = 1u32;
        for _ in 0..20000 {
            let mut text = Vec::new();
            for _ in 0..14 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                text.push(alphabet[(seed >> 16) as usize % alphabet.len()]);
            }
            text.extend_from_slice(b"sqrt(");
            measure(&text, SMALL_LOOK);
            measure(&text, Look::new(true, true));
            locate(&text, TYPING, 9);
            let mut at = 0;
            while at < text.len() {
                let next = next_break(&text, at);
                assert!(next > at);
                at = next;
            }
        }
    }
}
