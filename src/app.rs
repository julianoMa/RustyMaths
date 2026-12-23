//! Interface : saisie de l'expression, choix du mode, affichage du résultat.
use core::ffi::CStr;

use rustymaths::model::{Model, State};
use rustymaths::query::{self, Task};
use rustymaths::text::Text;

use crate::eadk::{self, draw_text, fill_rect, Color, Key, Keys, SCREEN_WIDTH};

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Expression,
    Point,
}

enum Output {
    Empty,
    Computing,
    Ready(Text<80>),
}

pub struct App<'a> {
    model: Model<'a>,
    state: &'a mut State,
    task: usize,
    focus: Focus,
    expr: Text<64>,
    point: Text<16>,
    output: Output,
}

impl<'a> App<'a> {
    pub fn new(model: Model<'a>, state: &'a mut State) -> Self {
        Self {
            model,
            state,
            task: 0,
            focus: Focus::Expression,
            expr: Text::new(),
            point: Text::new(),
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

    fn task(&self) -> Task {
        Task::ALL[self.task]
    }

    fn handle(&mut self, pressed: Keys) {
        if pressed.contains(Key::Left) {
            self.switch_task(Task::ALL.len() - 1);
        }
        if pressed.contains(Key::Right) {
            self.switch_task(1);
        }
        if self.task() == Task::Limit {
            if pressed.contains(Key::Up) {
                self.focus = Focus::Expression;
            }
            if pressed.contains(Key::Down) {
                self.focus = Focus::Point;
            }
        }

        for &(key, text) in &INPUT_KEYS {
            if pressed.contains(key) {
                match self.focus {
                    Focus::Expression => self.expr.push(text.as_bytes()),
                    Focus::Point => self.point.push(text.as_bytes()),
                };
            }
        }

        if pressed.contains(Key::Backspace) {
            match self.focus {
                Focus::Expression => self.expr.pop(),
                Focus::Point => self.point.pop(),
            }
        }
        // Premier appui : efface le résultat. Second appui : efface la saisie.
        if pressed.contains(Key::Back) {
            if matches!(self.output, Output::Ready(_)) {
                self.output = Output::Empty;
            } else {
                self.expr.clear();
                self.point.clear();
                self.focus = Focus::Expression;
            }
        }
    }

    fn switch_task(&mut self, step: usize) {
        self.task = (self.task + step) % Task::ALL.len();
        self.output = Output::Empty;
        if self.task() != Task::Limit {
            self.focus = Focus::Expression;
        }
    }

    fn compute(&mut self) {
        self.output = Output::Computing;
        self.draw();

        let expr = query::space_operators(self.expr.as_bytes());
        let point: &[u8] = match self.task() {
            Task::Limit => self.point.as_bytes(),
            _ => b"",
        };
        let mut result = Text::new();
        query::ask(&self.model, self.state, self.task(), expr.as_bytes(), point, &mut result);
        self.output = Output::Ready(result);
    }

    fn draw(&self) {
        eadk::wait_for_vblank();

        fill_rect(0, 0, SCREEN_WIDTH, 22, TITLE);
        draw_text(c"RustyMaths", 110, 3, true, WHITE, TITLE);

        self.draw_tabs();
        self.draw_expression();
        if self.task() == Task::Limit {
            self.draw_point();
        } else {
            fill_rect(0, 90, SCREEN_WIDTH, 40, BACKGROUND);
        }
        self.draw_output();
        self.draw_help();
    }

    fn draw_tabs(&self) {
        fill_rect(0, 22, SCREEN_WIDTH, 26, BACKGROUND);
        fill_rect(0, 22, SCREEN_WIDTH, 1, GRAY);
        let mut x = 10;
        for (i, task) in Task::ALL.into_iter().enumerate() {
            let name = match task {
                Task::Derive => c"Deriver",
                Task::Primitive => c"Primitive",
                Task::Solve => c"Resoudre",
                Task::Limit => c"Limite",
            };
            let (fg, bg) = if i == self.task { (WHITE, ACCENT) } else { (BLACK, TAB) };
            let width = name.count_bytes() as u16 * 7 + 10;
            fill_rect(x, 25, width, 18, bg);
            draw_text(name, x + 5, 27, false, fg, bg);
            x += width + 6;
        }
        fill_rect(0, 48, SCREEN_WIDTH, 1, GRAY);
    }

    fn draw_expression(&self) {
        let text = self.expr.as_bytes();
        // Une expression trop longue défile : on montre la fin.
        let visible = &text[text.len().saturating_sub(LINE_CHARS)..];
        draw_field(50, c"Expression:", visible, self.focus == Focus::Expression);
    }

    fn draw_point(&self) {
        draw_field(90, c"Point (oo=infini):", self.point.as_bytes(), self.focus == Focus::Point);
    }

    fn draw_output(&self) {
        fill_rect(0, 130, SCREEN_WIDTH, 16, BACKGROUND);
        draw_text(c"Resultat:", 8, 131, false, BLACK, BACKGROUND);
        fill_rect(6, 146, 308, 74, RESULT);
        draw_border(146, 74, GRAY);
        match &self.output {
            Output::Empty => {}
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
        if self.task() == Task::Limit {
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
