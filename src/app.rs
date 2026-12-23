//! Interface : saisie de l'expression, choix du mode, affichage du résultat.
use core::ffi::CStr;

use rustymaths::memory::Memory;
use rustymaths::model::Model;
use rustymaths::query::{self, Task};
use rustymaths::study::Kind;
use rustymaths::text::Text;

use crate::eadk::{self, draw_text, fill_rect, Color, Key, Keys, SCREEN_WIDTH};
use crate::table_view;

const BLACK: Color = Color(0x0000);
const WHITE: Color = Color(0xFFFF);
const TITLE: Color = Color(0x1A33);
const ACCENT: Color = Color(0x4C99);
const BACKGROUND: Color = Color(0xEF5D);
const TAB: Color = Color(0xBDF7);
const GRAY: Color = Color(0x8410);
const RESULT: Color = Color(0xC7F8);
const FOOTER: Color = Color(0x2104);
const GREEN: Color = Color(0x07E0);

/// Caractères par ligne en petite police.
const LINE_CHARS: usize = 42;

/// Texte inséré par chaque touche.
#[rustfmt::skip]
static INPUT_KEYS: [(Key, &str); 31] = [
    (Key::Zero, "0"), (Key::One, "1"), (Key::Two, "2"), (Key::Three, "3"),
    (Key::Four, "4"), (Key::Five, "5"), (Key::Six, "6"), (Key::Seven, "7"),
    (Key::Eight, "8"), (Key::Nine, "9"),
    (Key::Plus, "+"), (Key::Minus, "-"), (Key::Multiplication, "*"),
    (Key::Division, "/"), (Key::Power, "^"), (Key::Dot, "."),
    (Key::LeftParenthesis, "("), (Key::RightParenthesis, ")"), (Key::Comma, ","),
    (Key::Square, "^2"), (Key::Xnt, "x"), (Key::Pi, "pi"), (Key::Ee, "exp("),
    (Key::Var, "oo"), (Key::Sine, "sin("), (Key::Cosine, "cos("),
    (Key::Tangent, "tan("), (Key::Ln, "ln("), (Key::Log, "log("),
    (Key::Exp, "exp("), (Key::Sqrt, "sqrt("),
];

/// Un onglet : une question au modèle ou l'étude d'une fonction.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Ask(Task),
    Study(Kind),
}

static MODES: [(Mode, &CStr); 6] = [
    (Mode::Ask(Task::Derive), c"Deriv"),
    (Mode::Ask(Task::Primitive), c"Prim"),
    (Mode::Ask(Task::Solve), c"Resol"),
    (Mode::Ask(Task::Limit), c"Limite"),
    (Mode::Study(Kind::Sign), c"Signe"),
    (Mode::Study(Kind::Variation), c"Variations"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Expression,
    /// Second champ : point de la limite ou intervalle d'étude.
    Detail,
}

enum Output {
    Empty,
    Computing,
    Ready(Text<80>),
    /// Le tableau est dans `memory` ; on retient la colonne choisie.
    Table(usize),
}

pub struct App<'a> {
    model: Model<'a>,
    memory: &'a mut Memory,
    mode: usize,
    focus: Focus,
    expr: Text<64>,
    point: Text<16>,
    interval: Text<24>,
    output: Output,
}

impl<'a> App<'a> {
    pub fn new(model: Model<'a>, memory: &'a mut Memory) -> Self {
        Self {
            model,
            memory,
            mode: 0,
            focus: Focus::Expression,
            expr: Text::new(),
            point: Text::new(),
            interval: Text::new(),
            output: Output::Empty,
        }
    }

    /// Boucle principale ; rend la main quand on appuie sur Home.
    pub fn run(&mut self) {
        self.draw();
        let mut previous = Keys::default();
        loop {
            let keys = Keys::scan();
            let pressed = keys.newly_pressed(previous);
            if pressed.contains(Key::Home) {
                return;
            }
            if pressed.contains(Key::Exe) {
                if !self.expr.is_empty() {
                    self.compute();
                }
                self.draw();
            } else if !pressed.is_empty() {
                self.handle(pressed);
                self.draw();
            }
            eadk::sleep_ms(50);
            previous = keys;
        }
    }

    fn mode(&self) -> Mode {
        MODES[self.mode].0
    }

    fn has_detail(&self) -> bool {
        matches!(self.mode(), Mode::Ask(Task::Limit) | Mode::Study(_))
    }

    fn push(&mut self, text: &[u8]) {
        match (self.focus, self.mode()) {
            (Focus::Expression, _) => self.expr.push(text),
            (Focus::Detail, Mode::Study(_)) => self.interval.push(text),
            (Focus::Detail, _) => self.point.push(text),
        };
    }

    /// Dans un tableau, les flèches choisissent la colonne.
    fn browse(&mut self, pressed: Keys) -> bool {
        let (Output::Table(column), Some(table)) = (&mut self.output, self.memory.table()) else {
            return false;
        };
        if pressed.contains(Key::Left) {
            *column = column.saturating_sub(1);
        } else if pressed.contains(Key::Right) {
            *column = (*column + 1).min(table.columns().len() - 1);
        } else {
            return pressed.contains(Key::Up) || pressed.contains(Key::Down);
        }
        true
    }

    fn handle(&mut self, pressed: Keys) {
        if self.browse(pressed) {
            return;
        }
        if matches!(self.output, Output::Table(_)) {
            // Toute autre touche ferme le tableau ; Back ne fait que cela.
            self.output = Output::Empty;
            if pressed.contains(Key::Back) {
                return;
            }
        }
        if pressed.contains(Key::Left) {
            self.switch_mode(MODES.len() - 1);
        }
        if pressed.contains(Key::Right) {
            self.switch_mode(1);
        }
        if self.has_detail() {
            if pressed.contains(Key::Up) {
                self.focus = Focus::Expression;
            }
            if pressed.contains(Key::Down) {
                self.focus = Focus::Detail;
            }
        }

        for &(key, text) in &INPUT_KEYS {
            if pressed.contains(key) {
                self.push(text.as_bytes());
            }
        }

        if pressed.contains(Key::Backspace) {
            match (self.focus, self.mode()) {
                (Focus::Expression, _) => self.expr.pop(),
                (Focus::Detail, Mode::Study(_)) => self.interval.pop(),
                (Focus::Detail, _) => self.point.pop(),
            }
        }
        // Premier appui : efface le résultat. Second appui : efface la saisie.
        if pressed.contains(Key::Back) {
            if matches!(self.output, Output::Ready(_)) {
                self.output = Output::Empty;
            } else {
                self.expr.clear();
                self.point.clear();
                self.interval.clear();
                self.focus = Focus::Expression;
            }
        }
    }

    fn switch_mode(&mut self, step: usize) {
        self.mode = (self.mode + step) % MODES.len();
        self.output = Output::Empty;
        if !self.has_detail() {
            self.focus = Focus::Expression;
        }
    }

    fn compute(&mut self) {
        self.output = Output::Computing;
        self.draw();

        let mut result = Text::new();
        match self.mode() {
            Mode::Ask(task) => {
                let expr = query::space_operators(self.expr.as_bytes());
                let point = if task == Task::Limit { self.point.as_bytes() } else { b"" };
                let state = self.memory.state();
                query::ask(&self.model, state, task, expr.as_bytes(), point, &mut result);
            }
            Mode::Study(kind) => {
                let workspace = self.memory.new_workspace();
                match workspace.study(kind, self.expr.as_bytes(), self.interval.as_bytes()) {
                    Ok(()) => {
                        self.output = Output::Table(0);
                        return;
                    }
                    Err(error) => result.push(error.message()),
                };
            }
        }
        self.output = Output::Ready(result);
    }

    fn draw(&self) {
        eadk::wait_for_vblank();

        fill_rect(0, 0, SCREEN_WIDTH, 22, TITLE);
        draw_text(c"RustyMaths", 110, 3, true, WHITE, TITLE);

        if let (Output::Table(column), Some(table)) = (&self.output, self.memory.table()) {
            table_view::draw(table, self.expr.as_bytes(), *column);
            fill_rect(0, 222, SCREEN_WIDTH, 18, FOOTER);
            draw_text(c"<>:colonne", 4, 224, false, WHITE, FOOTER);
            draw_text(c"Retour:fermer", 225, 224, false, WHITE, FOOTER);
            return;
        }

        // Marges et interlignes, que les champs ne recouvrent pas.
        for (x, y, width, height) in [
            (0, 49, 6, 173),
            (314, 49, 6, 173),
            (6, 88, 308, 2),
            (6, 128, 308, 2),
            (6, 220, 308, 2),
        ] {
            fill_rect(x, y, width, height, BACKGROUND);
        }
        fill_rect(0, 49, SCREEN_WIDTH, 1, BACKGROUND);
        self.draw_tabs();
        self.draw_expression();
        let focused = self.focus == Focus::Detail;
        match self.mode() {
            Mode::Ask(Task::Limit) => {
                draw_field(90, c"Point (oo=infini):", self.point.as_bytes(), focused);
            }
            Mode::Study(_) => {
                let label = c"Intervalle a,b (vide = tout R):";
                draw_field(90, label, self.interval.as_bytes(), focused);
            }
            _ => fill_rect(0, 90, SCREEN_WIDTH, 40, BACKGROUND),
        }
        self.draw_output();
        self.draw_help();
    }

    fn draw_tabs(&self) {
        fill_rect(0, 22, SCREEN_WIDTH, 26, BACKGROUND);
        fill_rect(0, 22, SCREEN_WIDTH, 1, GRAY);
        let mut x = 8;
        for (i, &(_, name)) in MODES.iter().enumerate() {
            let (fg, bg) = if i == self.mode { (WHITE, ACCENT) } else { (BLACK, TAB) };
            let width = name.count_bytes() as u16 * 7 + 6;
            fill_rect(x, 25, width, 18, bg);
            draw_text(name, x + 3, 27, false, fg, bg);
            x += width + 5;
        }
        fill_rect(0, 48, SCREEN_WIDTH, 1, GRAY);
    }

    fn draw_expression(&self) {
        let text = self.expr.as_bytes();
        // Une expression trop longue défile : on montre la fin.
        let visible = &text[text.len().saturating_sub(LINE_CHARS)..];
        draw_field(50, c"Expression:", visible, self.focus == Focus::Expression);
    }

    fn draw_output(&self) {
        fill_rect(0, 130, SCREEN_WIDTH, 16, BACKGROUND);
        draw_text(c"Resultat:", 8, 131, false, BLACK, BACKGROUND);
        fill_rect(6, 146, 308, 74, RESULT);
        draw_border(146, 74, GRAY);
        match &self.output {
            Output::Empty | Output::Table(_) => {}
            Output::Computing => {
                draw_text(c"Calcul en cours...", 20, 156, true, BLACK, RESULT);
            }
            Output::Ready(text) => {
                let mut y = 152;
                for line in text.as_bytes().chunks(LINE_CHARS) {
                    draw_line(line, false, y, RESULT);
                    y += 16;
                }
            }
        }
    }

    fn draw_help(&self) {
        fill_rect(0, 222, SCREEN_WIDTH, 18, FOOTER);
        draw_text(c"EXE:calc", 4, 224, false, WHITE, FOOTER);
        draw_text(c"DEL:suppr", 72, 224, false, WHITE, FOOTER);
        draw_text(c"<>:mode", 152, 224, false, WHITE, FOOTER);
        if self.has_detail() {
            draw_text(c"Var:oo", 220, 224, false, GREEN, FOOTER);
        }
        draw_text(c"XNT:x", 275, 224, false, WHITE, FOOTER);
    }
}

/// Champ de saisie avec son étiquette.
fn draw_field(y: u16, label: &CStr, text: &[u8], focused: bool) {
    fill_rect(0, y, SCREEN_WIDTH, 16, BACKGROUND);
    draw_text(label, 8, y + 1, false, if focused { BLACK } else { GRAY }, BACKGROUND);
    fill_rect(6, y + 16, 308, 22, WHITE);
    draw_border(y + 16, 22, if focused { ACCENT } else { GRAY });
    draw_line(text, focused, y + 20, WHITE);
}

fn draw_border(y: u16, height: u16, color: Color) {
    fill_rect(6, y, 308, 1, color);
    fill_rect(6, y + height - 1, 308, 1, color);
    fill_rect(6, y, 1, height, color);
    fill_rect(313, y, 1, height, color);
}

/// Ligne de texte en petite police, suivie du curseur si demandé.
fn draw_line(text: &[u8], cursor: bool, y: u16, background: Color) {
    let mut line = Text::<48>::new();
    line.push(text);
    if cursor {
        line.push(b"|");
    }
    if let Ok(line) = CStr::from_bytes_with_nul(line.as_bytes_with_nul()) {
        draw_text(line, 10, y, false, BLACK, background);
    }
}
