//! Écrans de l'application : saisie de f(x), choix de la question, résultat.
use core::mem::{discriminant, Discriminant};

use rustymaths::input::Input;
use rustymaths::memory::Memory;
use rustymaths::model::Model;
use rustymaths::query::{self, Task};
use rustymaths::save::{self, Settings};
use rustymaths::study::{Error, Kind, Mark, Mistake, Relation, Sequence, Verdict, Workspace};
use rustymaths::text::Text;

use crate::curve_view::{self, View};
use crate::eadk::{self, Key, Keys};
use crate::ui::{self, frame, rect, small, small_right, BACKGROUND, MUTED, PANEL, SELECTED, TEXT};
use crate::{loading_view, settings_view, steps_view, table_view};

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

/// Ce qu'on peut demander.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Question {
    Ask(Task),
    Study(Kind),
    /// Dérivée, signe, variations et limites à la suite.
    FullStudy,
    Inequality,
    Tangent,
    /// Un calcul avec i, sur son propre écran.
    Complex,
    /// Une suite, sur son propre écran.
    Sequence,
}

/// Champ où se trouve une faute de saisie.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Function,
    Point,
    Interval,
    Bounds,
    Right,
    Complex,
    /// Ceux d'une suite.
    Sequence(Row),
}

/// Ce qu'on règle pour une suite, de haut en bas.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Kind,
    Formula,
    /// Premier terme, seulement pour une récurrence.
    First,
    Threshold,
}

/// Ce qui définit la suite : une formule par sorte, pour passer de l'une à l'autre.
#[derive(Default)]
struct SequenceInput {
    recurrence: bool,
    formulas: [Input<64>; 2],
    first: Input<16>,
    threshold: Input<16>,
}

impl SequenceInput {
    fn formula(&self) -> &Input<64> {
        &self.formulas[self.recurrence as usize]
    }

    /// La ligne voisine de `row`.
    fn next(&self, row: Row, down: bool) -> Row {
        match (row, down) {
            (Row::Kind, true) => Row::Formula,
            (Row::Formula, true) if self.recurrence => Row::First,
            (Row::Formula | Row::First | Row::Threshold, true) => Row::Threshold,
            (Row::Threshold, false) if self.recurrence => Row::First,
            (Row::Threshold | Row::First, false) => Row::Formula,
            (Row::Kind | Row::Formula, false) => Row::Kind,
        }
    }

    /// Applique les touches de saisie à une ligne.
    fn edit(&mut self, row: Row, pressed: Keys) {
        match row {
            Row::Kind => {}
            Row::Formula => {
                let recurrence = self.recurrence;
                let formula = &mut self.formulas[recurrence as usize];
                if pressed.contains(Key::Xnt) {
                    formula.insert(if recurrence { b"u(n)" } else { b"n" });
                } else {
                    edit(formula, pressed);
                }
            }
            Row::First => edit(&mut self.first, pressed),
            Row::Threshold => edit(&mut self.threshold, pressed),
        }
    }

    fn is_empty(&self, row: Row) -> bool {
        match row {
            Row::Kind => true,
            Row::Formula => self.formula().is_empty(),
            Row::First => self.first.is_empty(),
            Row::Threshold => self.threshold.is_empty(),
        }
    }

    fn clear(&mut self, row: Row) {
        match row {
            Row::Kind => {}
            Row::Formula => self.formulas[self.recurrence as usize].clear(),
            Row::First => self.first.clear(),
            Row::Threshold => self.threshold.clear(),
        }
    }

    fn move_to(&mut self, row: Row, at: usize) {
        match row {
            Row::Kind => {}
            Row::Formula => self.formulas[self.recurrence as usize].move_to(at),
            Row::First => self.first.move_to(at),
            Row::Threshold => self.threshold.move_to(at),
        }
    }

    /// Dessine le champ d'une ligne et renvoie l'abscisse du curseur.
    fn field(&self, row: Row, y: i32, focused: bool) -> i32 {
        match row {
            Row::Kind => 0,
            Row::Formula => ui::field(self.formula(), y, focused),
            Row::First => ui::field(&self.first, y, focused),
            Row::Threshold => ui::field(&self.threshold, y, focused),
        }
    }

    fn label(&self, row: Row) -> &'static str {
        match row {
            Row::Kind => "",
            Row::Formula if self.recurrence => "u(n+1) =",
            Row::Formula => "u(n) =",
            Row::First => "Premier terme, u(0) =",
            Row::Threshold => "Seuil à franchir, ou rien",
        }
    }

    /// Ordonnée du champ ; son nom est juste au-dessus.
    fn top(&self, row: Row) -> i32 {
        match row {
            Row::Kind => 24,
            Row::Formula => 66,
            Row::Threshold if self.recurrence => 178,
            Row::First | Row::Threshold => 122,
        }
    }
}

struct Tile {
    question: Question,
    /// Touche qui l'ouvre, et comment elle s'écrit.
    key: Key,
    mark: &'static str,
    /// Au plus 11 caractères.
    name: &'static str,
}

/// Un chapitre : une ligne de l'accueil, d'au plus trois questions.
struct Section {
    name: &'static str,
    /// Ses questions portent sur f(x). Les autres chapitres s'ouvrent même sans fonction.
    uses_f: bool,
    tiles: &'static [Tile],
}

const fn tile(question: Question, key: Key, mark: &'static str, name: &'static str) -> Tile {
    Tile { question, key, mark, name }
}

static SECTIONS: [Section; 4] = [
    Section {
        name: "Dérivation",
        uses_f: true,
        tiles: &[
            tile(Question::Ask(Task::Derive), Key::One, "1", "Dérivée"),
            tile(Question::Tangent, Key::Two, "2", "Tangente"),
            tile(Question::Study(Kind::Variation), Key::Three, "3", "Variations"),
        ],
    },
    Section {
        name: "Équations et signe",
        uses_f: true,
        tiles: &[
            tile(Question::Ask(Task::Solve), Key::Four, "4", "Équation"),
            tile(Question::Inequality, Key::Five, "5", "Inéquation"),
            tile(Question::Study(Kind::Sign), Key::Six, "6", "Signe"),
        ],
    },
    Section {
        name: "Limites et intégrales",
        uses_f: true,
        tiles: &[
            tile(Question::Ask(Task::Limit), Key::Seven, "7", "Limite"),
            tile(Question::Ask(Task::Primitive), Key::Eight, "8", "Primitive"),
            tile(Question::FullStudy, Key::Nine, "9", "Étude"),
        ],
    },
    Section {
        name: "Autres chapitres",
        uses_f: false,
        tiles: &[
            tile(Question::Sequence, Key::Zero, "0", "Suites"),
            tile(Question::Complex, Key::Imaginary, "i", "Complexes"),
        ],
    },
];

/// Une question : son chapitre, puis sa place dedans.
type Place = (usize, usize);

/// La question qu'ouvre une des touches enfoncées.
fn shortcut(pressed: Keys) -> Option<Place> {
    let tiles = |section: &Section| section.tiles.iter().position(|t| pressed.contains(t.key));
    SECTIONS.iter().enumerate().find_map(|(i, section)| Some((i, tiles(section)?)))
}

#[derive(Clone, Copy)]
enum Screen {
    /// Logo et barre au lancement, avec le nombre de tours de boucle déjà passés.
    Loading(i32),
    /// Saisie de f(x) et grille des questions.
    Home,
    /// Dernières fonctions, et celle qui est choisie.
    History(usize),
    /// Saisie du point, de l'intervalle d'étude ou du second membre.
    Detail,
    /// Saisie d'un calcul avec i, et ce qui empêche de le faire.
    Complex(&'static str),
    /// Ses étapes et ses écritures, à partir de la ligne donnée.
    Forms(usize),
    /// Saisie d'une suite, sur la ligne choisie, puis son étude à partir de la ligne donnée.
    Sequence(Row),
    Terms(usize),
    Computing,
    /// Sans verdict quand l'IA n'a pas pu répondre.
    Answer(Text<168>, Option<Verdict>),
    /// Aucune réponse : celle de l'IA est fausse, ou `impossible` dit pourquoi.
    NoAnswer,
    /// Faute de primitive : saisie des bornes d'une intégrale, puis sa valeur approchée ou
    /// ce qui empêche de la calculer.
    Bounds,
    Integral(Result<Text<16>, &'static str>),
    /// Étapes de la réponse, à partir de la ligne donnée. Elles sont dans `memory`.
    Steps(usize, Text<168>, Option<Verdict>),
    /// Réponse et méthode sur le même écran, à partir de la ligne donnée.
    Report(usize),
    /// Faute de saisie : le curseur du champ la montre.
    Mistake(Field, &'static str),
    Error(&'static str),
    /// L'étude est dans `memory` ; on retient la colonne choisie.
    Table(usize),
    Curve(usize),
}

/// Un résultat et ce qui l'a donné, pour l'ouvrir sans le recalculer.
struct Kept {
    tile: Place,
    expr: Text<64>,
    /// Le point, l'intervalle ou le second membre, selon la question.
    detail: Text<32>,
    relation: usize,
    screen: Screen,
    /// Voir `App::impossible`.
    impossible: bool,
    /// Numéro du calcul : le tableau et les étapes sont dans `memory`, tant qu'elle les garde.
    id: u32,
}

/// Ce qui cache l'écran, et le laisse revenir en se fermant.
#[derive(Clone, Copy)]
enum Overlay {
    /// Aide des touches.
    Help,
    /// Réglages, et la ligne choisie.
    Settings(usize),
}

/// Touches et ce qu'elles font, trois lignes par écran concerné.
static HELP: [(&str, &str); 12] = [
    ("shift", "Ouvrir ou fermer cette aide"),
    ("Outils", "Paramètres : thème, couleur"),
    ("Retour", "Revenir, effacer, stopper, quitter"),
    ("Haut", "Accueil : historique"),
    ("0 à 9", "Accueil, après EXE : une question"),
    ("i", "Accueil : nombres complexes"),
    ("EXE", "Résultat : étapes, tableau, courbe"),
    ("Var", "Résultat : autre point ou bornes"),
    ("Var", "Point ou bornes : écrire ∞"),
    ("+ et -", "Courbe : zoomer, dézoomer"),
    ("OK", "Courbe : curseur libre"),
    ("Haut, Bas", "Courbe : déplacer la vue"),
];

/// Attente entre deux lectures du clavier : assez courte pour ne pas rater un appui bref.
/// La page de la version PC attend autant.
#[cfg(target_os = "none")]
const LOOP_MS: u32 = 20;
/// Répétition des flèches et de l'effacement, en tours de boucle : après 0,4 seconde, puis
/// tous les dixièmes de seconde.
const REPEAT_DELAY: u32 = 20;
const REPEAT_PERIOD: u32 = 5;
/// Tours de boucle sans toucher à rien avant de calculer d'avance la question choisie.
const AHEAD_DELAY: u32 = 5;
/// Dans le navigateur, une touche ne peut pas arrêter un calcul, d'ailleurs bien plus court.
const CAN_PREPARE: bool = cfg!(target_os = "none");
/// Temps laissé au système pour fermer l'application.
const HOME_TIMEOUT_MS: u32 = 3000;

pub struct App<'a> {
    model: Model<'a>,
    memory: &'a mut Memory,
    screen: Screen,
    /// Le dernier résultat ouvert.
    last: Option<Kept>,
    /// Celui qui a été calculé d'avance, ou l'avant-dernier.
    ahead: Option<Kept>,
    /// Tours de boucle depuis la dernière touche.
    idle: u32,
    /// Ce qui arrête le calcul en cours : Retour, ou n'importe quelle touche s'il est fait
    /// d'avance.
    stop: fn() -> bool,
    settings: Settings,
    overlay: Option<Overlay>,
    /// Écran déjà dessiné, pour n'effacer que quand il change.
    drawn: Option<Discriminant<Screen>>,
    /// Ce qu'il y avait autour du champ de saisie : voir `around_field`.
    around: Option<u32>,
    /// Partie visible de la courbe.
    view: View,
    /// Colonne et cadrage de la courbe déjà dessinée.
    shown: (usize, View),
    /// Durée d'appui sur la touche, en tours de boucle ; 0 au premier.
    held: u32,
    /// Touches enfoncées au tour précédent.
    previous: Keys,
    /// Nombre d'étapes découvertes de la dernière réponse ; 0 avant de les ouvrir.
    revealed: usize,
    /// Retour vient d'arrêter un calcul.
    stopped: bool,
    tile: Place,
    /// Sur l'accueil : la grille est active, et non le champ f(x).
    choosing: bool,
    expr: Input<64>,
    point: Input<16>,
    interval: Input<24>,
    /// Bornes d'une intégrale.
    bounds: Input<24>,
    /// Il est démontré que la primitive ne s'écrit pas avec les fonctions usuelles.
    impossible: bool,
    /// Signe et second membre d'une inéquation ; vide, il vaut 0.
    relation: usize,
    right: Input<32>,
    complex: Input<64>,
    sequence: SequenceInput,
}

impl<'a> App<'a> {
    pub fn new(model: Model<'a>, memory: &'a mut Memory) -> Self {
        Self {
            model,
            memory,
            screen: Screen::Loading(0),
            last: None,
            ahead: None,
            idle: 0,
            stop: eadk::wants_stop,
            settings: Settings::default(),
            overlay: None,
            drawn: None,
            around: None,
            view: View::EMPTY,
            shown: (0, View::EMPTY),
            held: 0,
            previous: Keys::default(),
            revealed: 0,
            stopped: false,
            tile: (0, 0),
            choosing: false,
            expr: Input::default(),
            point: Input::default(),
            interval: Input::default(),
            bounds: Input::default(),
            impossible: false,
            relation: 0,
            right: Input::default(),
            complex: Input::default(),
            sequence: SequenceInput::default(),
        }
    }

    /// Boucle principale, jusqu'à l'appui sur Home, ou sur Retour quand il n'y a
    /// plus rien à effacer.
    #[cfg(target_os = "none")]
    pub fn run(&mut self) {
        self.start();
        while self.step() {
            eadk::sleep_ms(LOOP_MS);
        }
    }

    /// Écrit aussitôt ce qui change : Home ferme l'application sans prévenir.
    fn save(&self) {
        if let Some(data) = eadk::saved_data() {
            save::write(data, &self.settings, &self.memory.history);
        }
    }

    /// Reprend les réglages et l'historique, choisit une astuce, puis dessine.
    pub fn start(&mut self) {
        let saved = eadk::saved_data().and_then(|d| save::read(d, &mut self.memory.history));
        self.settings = saved.unwrap_or_default();
        self.settings.tip = loading_view::pick_tip(saved.map(|s| s.tip), eadk::random());
        ui::set_colors(self.settings.dark, self.settings.color);
        // Pour ne pas revoir la même au prochain lancement.
        self.save();
        self.draw();
        // Une touche encore enfoncée au lancement ne compte pas.
        self.previous = Keys::scan();
    }

    /// Un tour de boucle ; faux quand l'application doit se fermer.
    pub fn step(&mut self) -> bool {
        let mut keys = Keys::scan();
        self.idle = if keys.is_empty() { self.idle.saturating_add(1) } else { 0 };
        if self.idle == AHEAD_DELAY && self.can_prepare() {
            // La touche qui l'arrête agit dès maintenant, comme si elle venait d'être lue.
            keys = self.prepare();
            self.idle = if keys.is_empty() { self.idle } else { 0 };
        }
        let mut pressed = keys.newly_pressed(self.previous);
        self.held = if pressed.is_empty() && !keys.is_empty() { self.held + 1 } else { 0 };
        if self.held >= REPEAT_DELAY && self.held % REPEAT_PERIOD == 0 {
            pressed = keys.repeatable();
        }
        if let Screen::Loading(step) = self.screen {
            let done = step >= loading_view::STEPS;
            // Une touche passe cet écran et agit aussitôt sur l'accueil.
            let skipped = !pressed.is_empty();
            self.screen = if done || skipped { Screen::Home } else { Screen::Loading(step + 1) };
            if done || (!skipped && (step + 1) % loading_view::DRAW_PERIOD == 0) {
                self.draw();
            }
        }
        if pressed.contains(Key::Home) {
            // Le système intercepte Home : il interrompt l'application et
            // remet en état sa propre mémoire, que la nôtre recouvre.
            // Revenir de nous-mêmes au même moment peut le faire planter,
            // donc on le laisse faire. Le retour n'est qu'un secours.
            eadk::sleep_ms(HOME_TIMEOUT_MS);
            return false;
        }
        // Le système n'intercepte pas Retour : on peut rendre la main aussitôt.
        if pressed.contains(Key::Back) && self.can_quit() {
            return false;
        }
        if !pressed.is_empty() {
            self.handle(pressed);
            self.draw();
        }
        // Retour, encore enfoncée après avoir arrêté un calcul, ne doit pas agir deux fois.
        let stopped = core::mem::take(&mut self.stopped);
        self.previous = if stopped { Keys::scan() } else { keys };
        true
    }

    /// Sur le champ f(x) vide, Retour quitte l'application.
    fn can_quit(&self) -> bool {
        matches!(self.screen, Screen::Home)
            && self.overlay.is_none()
            && !self.choosing
            && self.expr.is_empty()
    }

    fn tile(&self) -> &'static Tile {
        &SECTIONS[self.tile.0].tiles[self.tile.1]
    }

    /// Le premier chapitre qu'on peut ouvrir : sans fonction, certains n'ont pas de sens.
    fn first_section(&self) -> usize {
        let usable = |section: &Section| !section.uses_f || !self.expr.is_empty();
        SECTIONS.iter().position(usable).unwrap_or(0)
    }

    fn question(&self) -> Question {
        self.tile().question
    }

    /// La question a-t-elle un point, un intervalle ou un second membre ?
    fn has_detail(&self) -> bool {
        self.asks_first() || self.has_interval()
    }

    /// Peut-on choisir l'intervalle de l'étude ?
    fn has_interval(&self) -> bool {
        matches!(self.question(), Question::Study(_) | Question::FullStudy)
    }

    /// Faut-il le demander avant de calculer ?
    fn asks_first(&self) -> bool {
        self.needs_point() || self.question() == Question::Inequality
    }

    /// Sans primitive, on propose une valeur approchée de l'intégrale.
    fn has_integral(&self) -> bool {
        self.question() == Question::Ask(Task::Primitive)
    }

    fn needs_point(&self) -> bool {
        matches!(self.question(), Question::Ask(Task::Limit) | Question::Tangent)
    }

    // --- Clavier ---

    fn handle(&mut self, pressed: Keys) {
        let enter = pressed.contains(Key::Exe) || pressed.contains(Key::Ok);
        let toolbox = pressed.contains(Key::Toolbox);
        if self.overlay.is_some() || toolbox || pressed.contains(Key::Shift) {
            self.overlay = match self.overlay {
                Some(Overlay::Settings(row)) => self.handle_settings(row, pressed, enter),
                _ if toolbox => Some(Overlay::Settings(0)),
                Some(Overlay::Help) => None,
                None => Some(Overlay::Help),
            };
            // L'écran caché est à redessiner en entier, peut-être dans d'autres couleurs.
            self.drawn = None;
            return;
        }
        let has_steps = self.has_steps();
        match self.screen {
            Screen::Home => self.handle_home(pressed, enter),
            Screen::History(row) => self.handle_history(row, pressed, enter),
            Screen::Detail => self.handle_detail(pressed, enter),
            Screen::Complex(_) => self.handle_complex(pressed, enter),
            Screen::Sequence(row) => self.handle_sequence(row, pressed, enter),
            Screen::Terms(top) => {
                if enter || pressed.contains(Key::Back) {
                    self.screen = Screen::Sequence(Row::Formula);
                } else if let Some(top) = self.scroll(top, pressed) {
                    self.screen = Screen::Terms(top);
                } else {
                    self.handle_sequence(Row::Formula, pressed, false);
                }
            }
            Screen::Forms(top) => {
                if enter || pressed.contains(Key::Back) {
                    self.screen = Screen::Complex("");
                } else if let Some(top) = self.scroll(top, pressed) {
                    self.screen = Screen::Forms(top);
                } else {
                    self.handle_complex(pressed, false);
                }
            }
            Screen::Loading(_) | Screen::Computing => {}
            Screen::Answer(answer, verdict) if enter && has_steps => {
                self.revealed = self.revealed.max(1);
                self.screen = Screen::Steps(0, answer, verdict);
            }
            Screen::Steps(top, answer, verdict) => {
                let hidden = self.has_hidden_steps();
                if hidden && pressed.contains(Key::Ok) {
                    self.revealed = usize::MAX;
                } else if hidden && enter {
                    self.screen = Screen::Steps(self.reveal(top), answer, verdict);
                } else if enter || pressed.contains(Key::Back) {
                    self.screen = Screen::Answer(answer, verdict);
                } else if let Some(next) = self.scroll(top, pressed) {
                    // En bas, un nouvel appui montre la suite ; pas une touche gardée enfoncée.
                    let end = pressed.contains(Key::Down) && next == top && self.held == 0;
                    let next = if hidden && end { self.reveal(top) } else { next };
                    self.screen = Screen::Steps(next, answer, verdict);
                } else {
                    self.leave(pressed);
                }
            }
            Screen::Report(top) => {
                if enter && self.question() == Question::Tangent {
                    self.open_tangent();
                } else if enter {
                    self.open_table();
                } else if pressed.contains(Key::Back) {
                    self.screen = Screen::Home;
                } else if let Some(top) = self.scroll(top, pressed) {
                    self.screen = Screen::Report(top);
                } else {
                    self.leave(pressed);
                }
            }
            // Les autres touches corrigent aussitôt.
            Screen::Mistake(field, _) => {
                self.choosing &= field != Field::Function;
                self.screen = match field {
                    Field::Function => Screen::Home,
                    Field::Complex => Screen::Complex(""),
                    Field::Sequence(row) => Screen::Sequence(row),
                    Field::Bounds => Screen::Bounds,
                    _ => Screen::Detail,
                };
                if !enter && !pressed.contains(Key::Back) {
                    self.handle(pressed);
                }
            }
            Screen::NoAnswer if self.has_integral() && (enter || pressed.contains(Key::Var)) => {
                self.screen = Screen::Bounds;
            }
            Screen::Bounds => {
                if pressed.contains(Key::Back) {
                    self.screen = Screen::NoAnswer;
                } else if !enter {
                    edit(&mut self.bounds, pressed);
                } else if !self.bounds.is_empty() {
                    self.compute_integral();
                }
            }
            Screen::Integral(_) if pressed.contains(Key::Var) => self.screen = Screen::Bounds,
            Screen::Answer(..) | Screen::NoAnswer | Screen::Integral(_) | Screen::Error(_) => {
                if enter || pressed.contains(Key::Back) {
                    self.screen = Screen::Home;
                } else {
                    self.leave(pressed);
                }
            }
            Screen::Table(column) => match self.browse(column, pressed) {
                Some(column) => self.screen = Screen::Table(column),
                None if enter => self.open_curve(column),
                None if pressed.contains(Key::Back) => {
                    let report =
                        matches!(self.question(), Question::Inequality | Question::FullStudy);
                    self.screen = if report { Screen::Report(0) } else { Screen::Home };
                }
                None => self.leave(pressed),
            },
            Screen::Curve(column) => self.handle_curve(column, pressed),
        }
    }

    /// La ligne choisie ensuite, ou l'aide, ou rien pour revenir à l'écran.
    fn handle_settings(&mut self, row: usize, pressed: Keys, enter: bool) -> Option<Overlay> {
        if pressed.contains(Key::Back) || pressed.contains(Key::Toolbox) {
            return None;
        }
        if pressed.contains(Key::Shift) {
            return Some(Overlay::Help);
        }
        if pressed.contains(Key::Up) {
            return Some(Overlay::Settings(row.saturating_sub(1)));
        }
        if pressed.contains(Key::Down) {
            return Some(Overlay::Settings((row + 1).min(settings_view::ROWS - 1)));
        }
        let (count, choice) = settings_view::choice(&self.settings, row);
        let next = if enter {
            (choice + 1) % count
        } else if pressed.contains(Key::Left) {
            choice.saturating_sub(1)
        } else if pressed.contains(Key::Right) {
            (choice + 1).min(count - 1)
        } else {
            choice
        };
        if next != choice {
            settings_view::choose(&mut self.settings, row, next);
            ui::set_colors(self.settings.dark, self.settings.color);
            self.save();
        }
        Some(Overlay::Settings(row))
    }

    fn handle_home(&mut self, pressed: Keys, enter: bool) {
        if pressed.contains(Key::Imaginary) {
            self.continue_with_i();
            return;
        }
        let first = self.first_section();
        if !self.choosing {
            if enter || pressed.contains(Key::Down) {
                self.choosing = true;
                // Avec une fonction, on part des questions qui portent dessus.
                if SECTIONS[self.tile.0].uses_f != SECTIONS[first].uses_f {
                    self.tile = (first, 0);
                }
            } else if pressed.contains(Key::Up) {
                if !self.memory.history.items().is_empty() {
                    self.screen = Screen::History(0);
                }
            } else if pressed.contains(Key::Back) {
                self.expr.clear();
            } else {
                edit(&mut self.expr, pressed);
            }
            return;
        }
        let (section, column) = self.tile;
        let last = |section: usize| SECTIONS[section].tiles.len() - 1;
        if let Some(tile) = shortcut(pressed).filter(|tile| tile.0 >= first) {
            self.tile = tile;
            self.open();
        } else if enter {
            self.open();
        } else if pressed.contains(Key::Back) || (pressed.contains(Key::Up) && section <= first) {
            self.choosing = false;
        } else if pressed.contains(Key::Up) {
            self.tile = (section - 1, column.min(last(section - 1)));
        } else if pressed.contains(Key::Down) {
            let next = (section + 1).min(SECTIONS.len() - 1);
            self.tile = (next, column.min(last(next)));
        } else if pressed.contains(Key::Left) {
            self.tile.1 = column.saturating_sub(1);
        } else if pressed.contains(Key::Right) {
            self.tile.1 = (column + 1).min(last(section));
        } else {
            self.type_in(pressed);
        }
    }

    /// Ouvre la question choisie.
    fn open(&mut self) {
        if self.question() == Question::Complex {
            self.choosing = false;
            self.screen = Screen::Complex("");
        } else if self.question() == Question::Sequence {
            self.choosing = false;
            self.screen = Screen::Sequence(Row::Kind);
        } else if self.asks_first() {
            self.screen = Screen::Detail;
        } else {
            self.compute();
        }
    }

    /// Un calcul commencé dans le champ f(x), sans x, continue avec i.
    fn continue_with_i(&mut self) {
        let expr = self.expr.as_bytes();
        let has_x = (0..expr.len()).any(|i| expr[i] == b'x' && !expr[..i].ends_with(b"e"));
        if !expr.is_empty() && !has_x {
            self.complex.set(expr);
            self.complex.insert(b"i");
            self.expr.clear();
        } else if self.complex.is_empty() {
            self.complex.insert(b"i");
        }
        self.choosing = false;
        self.screen = Screen::Complex("");
    }

    fn handle_complex(&mut self, pressed: Keys, enter: bool) {
        if enter {
            if !self.complex.is_empty() {
                self.compute_complex();
            }
            return;
        }
        self.screen = Screen::Complex("");
        if !pressed.contains(Key::Back) {
            edit(&mut self.complex, pressed);
            if pressed.contains(Key::Imaginary) {
                self.complex.insert(b"i");
            }
        } else if self.complex.is_empty() {
            self.screen = Screen::Home;
        } else {
            self.complex.clear();
        }
    }

    fn handle_sequence(&mut self, row: Row, pressed: Keys, enter: bool) {
        self.screen = Screen::Sequence(row);
        let sequence = &mut self.sequence;
        if enter {
            if sequence.is_empty(Row::Formula) {
                self.screen = Screen::Sequence(Row::Formula);
            } else if sequence.recurrence && sequence.is_empty(Row::First) {
                self.screen = Screen::Sequence(Row::First);
            } else {
                self.compute_sequence(row);
            }
        } else if pressed.contains(Key::Up) || pressed.contains(Key::Down) {
            self.screen = Screen::Sequence(sequence.next(row, pressed.contains(Key::Down)));
        } else if pressed.contains(Key::Back) {
            if sequence.is_empty(row) {
                self.screen = Screen::Home;
            }
            sequence.clear(row);
        } else if row != Row::Kind {
            sequence.edit(row, pressed);
        } else if pressed.contains(Key::Left) || pressed.contains(Key::Right) {
            sequence.recurrence = pressed.contains(Key::Right);
        } else {
            // Une touche de saisie commence la formule.
            sequence.edit(Row::Formula, pressed);
            self.screen = Screen::Sequence(Row::Formula);
        }
    }

    fn handle_detail(&mut self, pressed: Keys, enter: bool) {
        let question = self.question();
        if enter {
            if !self.needs_point() || !self.point.is_empty() {
                self.compute();
            }
        } else if pressed.contains(Key::Back) {
            self.screen = Screen::Home;
        } else if question == Question::Inequality {
            let count = Relation::ALL.len();
            if pressed.contains(Key::Down) {
                self.relation = (self.relation + 1) % count;
            } else if pressed.contains(Key::Up) {
                self.relation = (self.relation + count - 1) % count;
            } else {
                edit(&mut self.right, pressed);
            }
        } else if self.has_interval() {
            edit(&mut self.interval, pressed);
        } else {
            edit(&mut self.point, pressed);
        }
    }

    /// Nombre d'étapes à montrer sous une réponse.
    fn steps_shown(&self) -> usize {
        if self.settings.all_steps {
            usize::MAX
        } else {
            self.revealed
        }
    }

    fn has_hidden_steps(&self) -> bool {
        self.memory.current().is_some_and(|work| self.steps_shown() < work.steps.count())
    }

    /// Découvre une étape de plus, et renvoie la première ligne à montrer pour la voir.
    fn reveal(&mut self, top: usize) -> usize {
        let Some(work) = self.memory.current() else { return top };
        let new = work.steps.lines_of(self.revealed);
        self.revealed += 1;
        steps_view::follow(work, top, new, work.steps.lines_of(self.revealed))
    }

    /// Première ligne à montrer après l'appui sur une flèche.
    fn scroll(&self, top: usize, pressed: Keys) -> Option<usize> {
        if pressed.contains(Key::Up) {
            Some(top.saturating_sub(1))
        } else if pressed.contains(Key::Down) {
            // Seules les étapes sous une réponse se découvrent.
            let steps = matches!(self.screen, Screen::Steps(..));
            let count = if steps { self.steps_shown() } else { usize::MAX };
            let more = self
                .memory
                .current()
                .is_some_and(|work| steps_view::overflows(work, top, work.steps.lines_of(count)));
            Some(top + more as usize)
        } else {
            None
        }
    }

    fn handle_history(&mut self, row: usize, pressed: Keys, enter: bool) {
        let items = self.memory.history.items();
        if enter {
            self.expr.set(items[row].as_bytes());
            self.screen = Screen::Home;
        } else if pressed.contains(Key::Back) {
            self.screen = Screen::Home;
        } else if pressed.contains(Key::Up) {
            self.screen = Screen::History(row.saturating_sub(1));
        } else if pressed.contains(Key::Down) {
            self.screen = Screen::History((row + 1).min(items.len() - 1));
        } else {
            self.type_in(pressed);
        }
    }

    /// Depuis un résultat : Var règle le point ou l'intervalle, et une touche de
    /// saisie reprend l'expression.
    fn leave(&mut self, pressed: Keys) {
        if pressed.contains(Key::Var) && self.has_detail() {
            self.screen = Screen::Detail;
        } else {
            self.type_in(pressed);
        }
    }

    fn type_in(&mut self, pressed: Keys) {
        let typing = INPUT_KEYS.iter().any(|&(key, _)| pressed.contains(key));
        if typing || pressed.contains(Key::Backspace) {
            self.screen = Screen::Home;
            self.choosing = false;
            edit(&mut self.expr, pressed);
        }
    }

    /// Ouvre le tableau de l'inéquation.
    fn open_table(&mut self) {
        if let Some(work) = self.memory.workspace() {
            self.screen = table_screen(work);
        }
    }

    fn open_curve(&mut self, column: usize) {
        if let Some(work) = self.memory.workspace() {
            self.view = View::new(work.table());
            self.screen = Screen::Curve(column);
        }
    }

    fn open_tangent(&mut self) {
        if let Some(work) = self.memory.workspace() {
            if let Some(line) = work.line {
                self.view = View::around(work, line);
                self.screen = Screen::Curve(0);
            }
        }
    }

    fn handle_curve(&mut self, column: usize, pressed: Keys) {
        let moved = self.browse(column, pressed);
        let tangent = self.question() == Question::Tangent;
        let Some(work) = self.memory.workspace() else { return };
        let view = &mut self.view;
        if pressed.contains(Key::Exe) || (pressed.contains(Key::Back) && !view.moved) {
            view.reset(work);
            self.screen = if tangent { Screen::Report(0) } else { Screen::Table(column) };
        } else if pressed.contains(Key::Back) {
            view.reset(work);
        } else if pressed.contains(Key::Ok) {
            view.toggle_free(work, column);
        } else if pressed.contains(Key::Plus) || pressed.contains(Key::Minus) {
            view.zoom(work, column, pressed.contains(Key::Plus));
        } else if pressed.contains(Key::Up) || pressed.contains(Key::Down) {
            view.pan(work, pressed.contains(Key::Up));
        } else if let Some(next) = moved {
            if view.free.is_some() {
                // De plus en plus vite quand la touche reste enfoncée.
                let periods =
                    self.held.saturating_sub(REPEAT_DELAY - REPEAT_PERIOD) / REPEAT_PERIOD;
                let step = (1 + periods).min(12) as i32;
                view.slide(work, if pressed.contains(Key::Left) { -step } else { step });
            } else {
                view.show_column(work, next);
                self.screen = Screen::Curve(next);
            }
        } else {
            self.leave(pressed);
        }
    }

    /// Colonne choisie après l'appui sur une flèche.
    fn browse(&mut self, column: usize, pressed: Keys) -> Option<usize> {
        let last = self.memory.workspace()?.table().columns().len() - 1;
        if pressed.contains(Key::Left) {
            Some(column.saturating_sub(1))
        } else if pressed.contains(Key::Right) {
            Some((column + 1).min(last))
        } else {
            None
        }
    }

    // --- Calcul ---

    /// Cherche une faute de saisie.
    fn mistake(&mut self) -> Option<(Field, Mistake)> {
        let question = self.question();
        let work = self.memory.new_workspace();
        if let Some(mistake) = work.mistake(self.expr.as_bytes()) {
            return Some((Field::Function, mistake));
        }
        let (field, mistake) = match question {
            Question::Ask(Task::Limit) => (Field::Point, work.point_mistake(self.point.as_bytes())),
            Question::Tangent => (Field::Point, work.number_mistake(self.point.as_bytes())),
            Question::Study(_) | Question::FullStudy => {
                (Field::Interval, work.interval_mistake(self.interval.as_bytes()))
            }
            Question::Inequality if !self.right.is_empty() => {
                (Field::Right, work.mistake(self.right.as_bytes()))
            }
            _ => return None,
        };
        Some((field, mistake?))
    }

    /// Cherche une faute de saisie et place le curseur dessus.
    fn find_mistake(&mut self) -> Option<Screen> {
        let (field, Mistake { at, message }) = self.mistake()?;
        match field {
            Field::Function => self.expr.move_to(at),
            Field::Point => self.point.move_to(at),
            Field::Interval => self.interval.move_to(at),
            _ => self.right.move_to(at),
        }
        Some(Screen::Mistake(field, message))
    }

    fn compute_complex(&mut self) {
        let work = self.memory.new_workspace();
        if let Some(Mistake { at, message }) = work.complex_mistake(self.complex.as_bytes()) {
            self.complex.move_to(at);
            self.screen = Screen::Mistake(Field::Complex, message);
            return;
        }
        let work = self.memory.new_workspace();
        self.screen = match work.complex(self.complex.as_bytes()) {
            Ok(()) => Screen::Forms(0),
            Err(error) => Screen::Complex(error.message()),
        };
    }

    fn compute_sequence(&mut self, row: Row) {
        let input = &self.sequence;
        let recurrence = input.recurrence;
        let (formula, threshold) = (input.formula().as_bytes(), input.threshold.as_bytes());
        // Caché pour une suite explicite, le premier terme garde sa valeur.
        let first = if recurrence { input.first.as_bytes() } else { b"" };
        let work = self.memory.new_workspace();
        let number = |work: &mut Workspace, text: &[u8]| match text {
            b"" => None,
            text => work.number_mistake(text),
        };
        let mistake = work
            .sequence_mistake(formula, recurrence)
            .map(|m| (Row::Formula, m))
            .or_else(|| Some((Row::First, number(work, first)?)))
            .or_else(|| Some((Row::Threshold, number(work, threshold)?)));
        if let Some((row, Mistake { at, message })) = mistake {
            self.sequence.move_to(row, at);
            self.screen = Screen::Mistake(Field::Sequence(row), message);
            return;
        }
        self.screen = Screen::Computing;
        self.draw();
        let input = &self.sequence;
        let kind = if recurrence { Sequence::Recurrence } else { Sequence::Explicit };
        let first = if recurrence { input.first.as_bytes() } else { b"" };
        let work = self.memory.new_workspace().stop_when(eadk::wants_stop);
        let done =
            work.sequence(kind, input.formula().as_bytes(), first, input.threshold.as_bytes());
        self.stopped = work.is_stopped();
        self.screen = match done {
            _ if self.stopped => Screen::Sequence(row),
            Ok(()) => Screen::Terms(0),
            Err(error) => Screen::Mistake(Field::Sequence(Row::Formula), error.message()),
        };
    }

    fn compute_integral(&mut self) {
        let work = self.memory.new_workspace();
        if let Some(Mistake { at, message }) = work.bounds_mistake(self.bounds.as_bytes()) {
            self.bounds.move_to(at);
            self.screen = Screen::Mistake(Field::Bounds, message);
            return;
        }
        self.screen = Screen::Computing;
        self.draw();
        let work = self.memory.new_workspace().stop_when(eadk::wants_stop);
        let value = work.integral(self.expr.as_bytes(), self.bounds.as_bytes());
        self.stopped = work.is_stopped();
        self.screen = match self.stopped {
            true => Screen::Bounds,
            false => Screen::Integral(value.map_err(Error::message)),
        };
    }

    /// Le champ dont dépend la réponse, en plus de f(x).
    fn detail(&self) -> &[u8] {
        match self.question() {
            Question::Study(_) | Question::FullStudy => self.interval.as_bytes(),
            Question::Inequality => self.right.as_bytes(),
            _ if self.needs_point() => self.point.as_bytes(),
            _ => b"",
        }
    }

    /// Ce résultat est-il en mémoire, et répond-il à la même question avec la même saisie ?
    fn fits(&self, kept: &Option<Kept>) -> bool {
        kept.as_ref().is_some_and(|kept| {
            self.memory.holds(kept.id)
                && kept.tile == self.tile
                && kept.expr.as_bytes() == self.expr.as_bytes()
                && kept.detail.as_bytes() == self.detail()
                && (kept.relation == self.relation || self.question() != Question::Inequality)
        })
    }

    /// Le résultat demandé, s'il est déjà connu.
    fn reopen(&mut self) -> Option<Screen> {
        if !self.fits(&self.last) {
            if !self.fits(&self.ahead) {
                return None;
            }
            core::mem::swap(&mut self.last, &mut self.ahead);
            self.revealed = 0;
        }
        let last = self.last.as_ref()?;
        self.impossible = last.impossible;
        self.memory.show(last.id);
        Some(last.screen)
    }

    /// De quoi rouvrir `screen`, que le dernier calcul vient de donner.
    fn kept(&self, screen: Screen) -> Option<Kept> {
        let (mut expr, mut detail) = (Text::new(), Text::new());
        let whole = expr.push(self.expr.as_bytes()) && detail.push(self.detail());
        let (tile, relation, impossible) = (self.tile, self.relation, self.impossible);
        let id = self.memory.id();
        whole.then_some(Kept { tile, expr, detail, relation, screen, impossible, id })
    }

    /// La question choisie sur l'accueil peut-elle se calculer d'avance ? Seulement si elle
    /// n'attend rien d'autre que f(x), et si on n'a pas déjà la réponse.
    fn can_prepare(&self) -> bool {
        CAN_PREPARE
            && matches!(self.screen, Screen::Home)
            && self.overlay.is_none()
            && self.choosing
            && SECTIONS[self.tile.0].uses_f
            && !self.asks_first()
            && !self.fits(&self.last)
            && !self.fits(&self.ahead)
    }

    /// Calcule d'avance la réponse à la question choisie, sans rien montrer. Une touche
    /// arrête tout aussitôt, et elle est renvoyée. Le dernier résultat reste en mémoire.
    fn prepare(&mut self) -> Keys {
        if let Some(last) = &self.last {
            self.memory.set_aside(last.id);
        }
        let impossible = self.impossible;
        self.stop = eadk::wants_key;
        // Une faute de saisie ne se montre que si on ouvre la question.
        let screen = if self.mistake().is_some() { None } else { self.result() };
        self.stop = eadk::wants_stop;
        let pressed = eadk::take_pressed();
        // Un calcul arrêté ne vaut rien.
        self.ahead = screen.filter(|_| pressed.is_empty()).and_then(|screen| self.kept(screen));
        self.impossible = impossible;
        pressed
    }

    /// Met f(x) en tête de l'historique.
    fn remember(&mut self) {
        self.memory.history.push(self.expr.as_bytes());
        self.save();
    }

    fn compute(&mut self) {
        // Avant de chercher une faute, ce qui efface la mémoire.
        if let Some(screen) = self.reopen() {
            self.screen = screen;
            self.remember();
            return;
        }
        let detail = matches!(self.screen, Screen::Detail);
        if let Some(screen) = self.find_mistake() {
            self.screen = screen;
            return;
        }
        self.remember();
        self.screen = Screen::Computing;
        self.draw();

        let result = self.result();
        self.stopped = result.is_none();
        self.screen = match result {
            Some(screen) => {
                self.revealed = 0;
                self.last = self.kept(screen);
                screen
            }
            // Là où le calcul a été demandé.
            None if detail => Screen::Detail,
            None => Screen::Home,
        };
    }

    /// L'écran qui répond à la question, ou `None` si `stop` a arrêté le calcul.
    fn result(&mut self) -> Option<Screen> {
        let question = self.question();
        if let Question::Ask(task) = question {
            let screen = self.answer(task)?;
            self.explain(task, &screen)?;
            return Some(screen);
        }
        let expr = self.expr.as_bytes();
        let work = self.memory.new_workspace().stop_when(self.stop);
        let done = match question {
            Question::Study(kind) => work.study(kind, expr, self.interval.as_bytes()),
            Question::FullStudy => work.full_study(expr, self.interval.as_bytes()),
            Question::Inequality => {
                work.inequality(expr, Relation::ALL[self.relation], self.right.as_bytes())
            }
            _ => work.tangent(expr, self.point.as_bytes()),
        };
        if work.is_stopped() {
            return None;
        }
        // Les courbes se dessinent sans interruption.
        work.stop_when(|| false);
        Some(match (done, question) {
            (Err(error), _) => Screen::Error(error.message()),
            (Ok(()), Question::Study(_)) => table_screen(work),
            _ => Screen::Report(0),
        })
    }

    /// Prépare les étapes d'une réponse sûre, s'il y a une méthode à montrer. `None` si
    /// `stop` a arrêté le calcul.
    fn explain(&mut self, task: Task, screen: &Screen) -> Option<()> {
        let work = self.memory.new_workspace().stop_when(self.stop);
        let Screen::Answer(answer, Some(verdict)) = screen else { return Some(()) };
        if matches!(verdict, Verdict::Exact | Verdict::Rounded | Verdict::Right) {
            work.explain(task, self.expr.as_bytes(), self.point.as_bytes(), answer.as_bytes());
        }
        (!work.is_stopped()).then_some(())
    }

    fn has_steps(&mut self) -> bool {
        self.memory.workspace().is_some_and(|work| !work.steps.is_empty())
    }

    /// Réponse calculée sans l'IA si possible. Sinon, réponse de l'IA suivie de sa
    /// vérification. L'IA et les calculs se partagent la même mémoire, l'un après
    /// l'autre. `None` si `stop` a arrêté le calcul.
    fn answer(&mut self, task: Task) -> Option<Screen> {
        let mut answer = Text::new();
        let expr = self.expr.as_bytes();
        let point = if task == Task::Limit { self.point.as_bytes() } else { b"" };
        let work = self.memory.new_workspace().stop_when(self.stop);
        let exact = work.exact(task, expr, point, &mut answer);
        if work.is_stopped() {
            return None;
        }
        let rounded = match exact {
            Ok(Verdict::Rounded) => {
                let work = self.memory.new_workspace().stop_when(self.stop);
                let hard = task == Task::Solve && work.has_hard_roots(expr);
                if work.is_stopped() {
                    return None;
                }
                if hard {
                    return Some(Screen::Answer(answer, Some(Verdict::Rounded)));
                }
                Some(answer)
            }
            Ok(verdict) => return Some(Screen::Answer(answer, Some(verdict))),
            Err(error @ Error::Syntax) => return Some(Screen::Error(error.message())),
            // Trop compliqué pour le calcul.
            Err(_) => None,
        };
        self.impossible = false;
        if task == Task::Primitive {
            // L'IA ne trouverait rien de juste.
            let work = self.memory.new_workspace().stop_when(self.stop);
            self.impossible = work.has_no_primitive(expr);
            if work.is_stopped() {
                return None;
            }
            if self.impossible {
                return Some(Screen::NoAnswer);
            }
        }
        // L'IA connaît peut-être une forme exacte.
        let spaced = query::space_operators(expr);
        let state = self.memory.state();
        if !query::ask(&self.model, state, task, spaced.as_bytes(), point, &mut answer, self.stop) {
            return None;
        }
        let mut verdict = None;
        if !answer.as_bytes().starts_with(b"Trop long") {
            let work = self.memory.new_workspace().stop_when(self.stop);
            verdict = Some(work.check(task, expr, point, answer.as_bytes()));
            if work.is_stopped() {
                return None;
            }
        }
        Some(match rounded {
            Some(rounded) if verdict != Some(Verdict::Right) => {
                Screen::Answer(rounded, Some(Verdict::Rounded))
            }
            // Une réponse fausse ne sert à rien.
            _ if verdict == Some(Verdict::Wrong) => Screen::NoAnswer,
            // Trop long pour l'IA, mais pas pour une intégrale.
            _ if verdict.is_none() && task == Task::Primitive => Screen::NoAnswer,
            _ => Screen::Answer(answer, verdict),
        })
    }

    // --- Dessin ---

    fn draw(&mut self) {
        eadk::wait_for_vblank();
        match self.overlay {
            Some(Overlay::Help) => return draw_keys(),
            Some(Overlay::Settings(row)) => return settings_view::draw(&self.settings, row),
            None => {}
        }
        let screen = discriminant(&self.screen);
        let changed = self.drawn.replace(screen) != Some(screen);
        if let Screen::Loading(step) = self.screen {
            loading_view::draw(step, self.settings.tip, changed);
            return;
        }
        if let Screen::Curve(column) = self.screen {
            let previous = core::mem::replace(&mut self.shown, (column, self.view));
            if !changed {
                // Le titre et l'expression ne bougent pas.
                if let Some(work) = self.memory.workspace() {
                    curve_view::update(work, previous, column, &self.view);
                }
                let mode = |view: &View| (view.moved, view.free.is_some());
                if mode(&previous.1) != mode(&self.view) {
                    self.draw_curve_help();
                }
                return;
            }
        }
        let around = self.around_field();
        let steady = core::mem::replace(&mut self.around, around) == around;
        if !changed && steady && around.is_some() {
            self.draw_field();
            return;
        }
        // Le tableau et la courbe couvrent eux-mêmes tout l'écran.
        let scrolled = matches!(
            self.screen,
            Screen::Steps(..)
                | Screen::Report(_)
                | Screen::Forms(_)
                | Screen::Terms(_)
                // Une suite par récurrence a un champ de plus.
                | Screen::Sequence(_)
        );
        if scrolled || changed && !matches!(self.screen, Screen::Table(_) | Screen::Curve(_)) {
            ui::clear();
        }
        let name = self.tile().name;
        ui::title(match self.screen {
            Screen::Home => "rad",
            Screen::History(_) => "Historique",
            Screen::Curve(_) => "Courbe",
            Screen::Steps(..) => "Étapes",
            Screen::Mistake(..) => "À corriger",
            Screen::Complex(_) | Screen::Forms(_) => "Complexes",
            Screen::Sequence(_) | Screen::Terms(_) => "Suites",
            _ if self.question() == Question::FullStudy => "Étude complète",
            _ => name,
        });

        let has_steps = self.has_steps();
        let shown = self.steps_shown();
        let expr = self.expr.as_bytes();
        match &self.screen {
            // Dessiné plus haut.
            Screen::Loading(_) => {}
            Screen::Home => self.draw_home(),
            &Screen::History(row) => self.draw_history(row),
            Screen::Detail => self.draw_detail(),
            Screen::Complex(message) => self.draw_complex(message),
            &Screen::Sequence(row) => self.draw_sequence(row),
            Screen::Computing => {
                // Une suite reste sans formule : f n'a rien à voir avec elle.
                if self.question() != Question::Sequence {
                    ui::formula("f(x)=", expr, ui::TOP + 1, 55, ui::WIDTH - 8);
                }
                small("Calcul en cours...", 97, 112, MUTED, BACKGROUND);
                ui::help("", "", "Retour : stopper");
            }
            Screen::Answer(answer, verdict) => {
                ui::formula("f(x)=", expr, ui::TOP + 1, 55, ui::WIDTH - 8);
                self.draw_answer(answer.as_bytes());
                if let Some(verdict) = verdict {
                    draw_verdict(*verdict);
                }
                self.draw_result_help(has_steps);
            }
            Screen::NoAnswer => {
                ui::formula("f(x)=", expr, ui::TOP + 1, 55, ui::WIDTH - 8);
                self.draw_no_answer();
                if self.has_integral() {
                    ui::help("EXE : intégrale", "", "Retour : fermer");
                } else {
                    self.draw_result_help(false);
                }
            }
            Screen::Bounds => self.draw_bounds(),
            Screen::Integral(value) => self.draw_integral(value),
            &Screen::Steps(top, ..) => {
                if let Some(work) = self.memory.workspace() {
                    steps_view::draw_first(work, top, shown);
                }
            }
            &Screen::Report(top) => {
                let (enter, var) = match self.question() {
                    Question::Tangent => ("EXE : courbe", "Var : point"),
                    Question::FullStudy => ("EXE : tableau", "Var : bornes"),
                    _ => ("EXE : tableau", "Var : modifier"),
                };
                if let Some(work) = self.memory.workspace() {
                    steps_view::draw(work, top, enter, var);
                }
            }
            &Screen::Forms(top) => {
                if let Some(work) = self.memory.workspace() {
                    steps_view::draw(work, top, "", "Retour : calcul");
                }
            }
            &Screen::Terms(top) => {
                if let Some(work) = self.memory.workspace() {
                    steps_view::draw(work, top, "", "Retour : suite");
                }
            }
            &Screen::Mistake(field, message) => self.draw_mistake(field, message),
            Screen::Error(message) => {
                ui::formula("f(x)=", expr, ui::TOP + 1, 55, ui::WIDTH - 8);
                rect(8, 56, ui::WIDTH - 16, 40, SELECTED);
                small(message, 16, 69, TEXT, SELECTED);
                self.draw_result_help(false);
            }
            &Screen::Table(column) => {
                if let Some(work) = self.memory.workspace() {
                    table_view::draw(work, expr, self.interval.as_bytes(), column);
                }
                let right = match self.question() {
                    Question::Inequality => "Retour : solutions",
                    Question::FullStudy => "Retour : étude",
                    _ => "Var : bornes",
                };
                ui::help("<> : colonne", "EXE : courbe", right);
            }
            &Screen::Curve(column) => {
                if let Some(work) = self.memory.workspace() {
                    curve_view::draw(work, expr, column, &self.view);
                }
                self.draw_curve_help();
            }
        }
    }

    /// Pendant la saisie, ce dont dépend tout l'écran sauf le champ : tant que ce nombre
    /// reste le même, seul le champ est à redessiner.
    fn around_field(&self) -> Option<u32> {
        match self.screen {
            Screen::Home if !self.choosing => Some(self.expr.is_empty() as u32),
            Screen::Detail => Some(self.relation as u32),
            Screen::Bounds => Some(0),
            Screen::Complex("") => Some(self.complex.is_empty() as u32),
            Screen::Sequence(row) if row != Row::Kind => {
                let empty = self.sequence.is_empty(row);
                Some(row as u32 * 4 + self.sequence.recurrence as u32 * 2 + empty as u32)
            }
            _ => None,
        }
    }

    /// Le champ où l'on écrit, seul.
    fn draw_field(&self) {
        match self.screen {
            Screen::Home => ui::field(&self.expr, 41, !self.choosing),
            Screen::Complex(_) => ui::field(&self.complex, 41, true),
            Screen::Sequence(row) => self.sequence.field(row, self.sequence.top(row), true),
            Screen::Bounds => ui::field(&self.bounds, 76, true),
            Screen::Detail => match self.question() {
                Question::Inequality => ui::field(&self.right, 116, true),
                Question::Study(_) | Question::FullStudy => ui::field(&self.interval, 76, true),
                _ => ui::field(&self.point, 76, true),
            },
            _ => return,
        };
    }

    fn draw_curve_help(&self) {
        let left = if self.view.free.is_some() { "OK : points" } else { "OK : libre" };
        let right = match self.view.tangent {
            _ if self.view.moved => "Retour : tout",
            Some(_) => "EXE : équation",
            None => "EXE : tableau",
        };
        ui::help(left, "+/- : zoom", right);
    }

    fn draw_home(&self) {
        small("f(x) =", 10, 25, MUTED, BACKGROUND);
        if !self.memory.history.items().is_empty() {
            let color = if self.choosing { MUTED } else { ui::ACCENT };
            small_right("historique", ui::WIDTH - 10, 25, color, BACKGROUND);
            ui::arrow(ui::WIDTH - 88, 36, ui::WIDTH - 88, 27, 5, color);
        }
        self.draw_field();
        for (i, section) in SECTIONS.iter().enumerate() {
            let y = 80 + 35 * i as i32;
            small(section.name, 10, y, MUTED, BACKGROUND);
            for (j, tile) in section.tiles.iter().enumerate() {
                self.draw_tile(tile, (i, j), 8 + 103 * j as i32, y + 15);
            }
        }
        if self.choosing && self.expr.is_empty() {
            ui::help("EXE : ouvrir", "", "Retour : écrire f(x)");
        } else if self.choosing {
            ui::help("EXE ou 0-9 : ouvrir", "", "Retour : modifier f(x)");
        } else if self.can_quit() {
            ui::help("shift : aide", "", "Retour : quitter");
        } else {
            ui::help("EXE : choisir", "", "Retour : effacer");
        }
    }

    fn draw_tile(&self, tile: &Tile, place: Place, x: i32, y: i32) {
        const WIDTH: i32 = 98;
        const HEIGHT: i32 = 19;
        let usable = place.0 >= self.first_section();
        let selected = self.choosing && place == self.tile;
        let bg = if selected { SELECTED } else { PANEL };
        rect(x, y, WIDTH, HEIGHT, bg);
        frame(x, y, WIDTH, HEIGHT, if selected { ui::ACCENT } else { ui::LINE });
        if selected {
            frame(x + 1, y + 1, WIDTH - 2, HEIGHT - 2, ui::ACCENT);
        }
        // Pendant la saisie, un chiffre s'écrit dans f(x) ; `i` marche toujours.
        if usable && (self.choosing || tile.key as u8 == Key::Imaginary as u8) {
            small(tile.mark, x + 6, y + 3, ui::ACCENT, bg);
        }
        small(tile.name, x + 18, y + 3, if usable { TEXT } else { MUTED }, bg);
    }

    fn draw_history(&self, selected: usize) {
        const ROW: i32 = 28;
        for (i, item) in self.memory.history.items().iter().enumerate() {
            let y = ui::TOP + 1 + i as i32 * ROW;
            let bg = if i == selected { SELECTED } else { BACKGROUND };
            rect(0, y, ui::WIDTH, ROW, bg);
            rect(0, y, if i == selected { 4 } else { 0 }, ROW, ui::ACCENT);
            if !ui::fit("", item.as_bytes(), 12, (y + 2, ui::WIDTH - 8, y + ROW - 1), bg) {
                // Trop longue : le bord de l'écran la coupe.
                ui::math(item.as_bytes(), 12, y + 7, false, TEXT, bg);
            }
        }
        ui::help("EXE : reprendre", "", "Retour : fermer");
    }

    fn draw_detail(&self) {
        ui::formula("f(x)=", self.expr.as_bytes(), ui::TOP + 1, 55, ui::WIDTH - 8);
        if self.question() == Question::Inequality {
            self.draw_inequality();
            return;
        }
        if self.has_interval() {
            small("Bornes de l'intervalle, a,b", 10, 58, MUTED, BACKGROUND);
            self.draw_field();
            small("Exemples : 0,5 ou -π,π ou 1,∞", 10, 138, MUTED, BACKGROUND);
            small("Laisse vide pour étudier partout.", 10, 156, MUTED, BACKGROUND);
        } else {
            small(self.point_label(), 10, 58, MUTED, BACKGROUND);
            self.draw_field();
        }
        if self.question() != Question::Tangent {
            small("La touche Var écrit ∞.", 10, 120, MUTED, BACKGROUND);
        }
        ui::help("EXE : calculer", "", "Retour : annuler");
    }

    /// Sous le champ, un mode d'emploi ou ce qui empêche le calcul.
    fn draw_complex(&self, message: &str) {
        small("z =", 10, 25, MUTED, BACKGROUND);
        self.draw_field();
        if message.is_empty() {
            rect(8, 92, ui::WIDTH - 16, 30, BACKGROUND);
            small("Exemples : (1+2i)(3-i)", 10, 92, MUTED, BACKGROUND);
        } else {
            rect(8, 92, ui::WIDTH - 16, 30, ui::DOWN_TINT);
            rect(8, 92, 4, 30, ui::DOWN);
            small(message, 18, 100, TEXT, ui::DOWN_TINT);
        }
        let lines = [
            "On obtient le calcul détaillé,",
            "le conjugué, le module, l'argument",
            "et les formes algébrique,",
            "trigonométrique et exponentielle.",
        ];
        for (i, line) in lines.into_iter().enumerate() {
            small(line, 10, 134 + 18 * i as i32, MUTED, BACKGROUND);
        }
        let back = if self.complex.is_empty() { "Retour : fermer" } else { "Retour : effacer" };
        ui::help("EXE : calculer", "", back);
    }

    fn draw_sequence(&self, selected: Row) {
        let sequence = &self.sequence;
        let top = sequence.top(Row::Kind);
        for (i, name) in ["Selon n", "Récurrence"].into_iter().enumerate() {
            let x = 8 + 154 * i as i32;
            let chosen = (i == 1) == sequence.recurrence;
            let bg = if chosen { SELECTED } else { PANEL };
            rect(x, top, 150, 22, bg);
            let focused = chosen && selected == Row::Kind;
            frame(x, top, 150, 22, if focused { ui::ACCENT } else { ui::LINE });
            if focused {
                frame(x + 1, top + 1, 148, 20, ui::ACCENT);
            }
            small(name, x + 10, top + 4, if chosen { TEXT } else { MUTED }, bg);
        }
        for row in [Row::Formula, Row::First, Row::Threshold] {
            if row == Row::First && !sequence.recurrence {
                continue;
            }
            let y = sequence.top(row);
            small(sequence.label(row), 10, y - 16, MUTED, BACKGROUND);
            sequence.field(row, y, row == selected);
        }
        let key = if sequence.recurrence { "x,n,t : u(n)" } else { "x,n,t : n" };
        small_right(key, ui::WIDTH - 10, 50, MUTED, BACKGROUND);
        if !sequence.recurrence {
            small("On obtient les premiers termes, le", 10, 170, MUTED, BACKGROUND);
            small("sens de variation et la limite.", 10, 188, MUTED, BACKGROUND);
        }
        let middle = if selected == Row::Kind { "<> : choisir" } else { "" };
        let back = match sequence.is_empty(selected) {
            true => "Retour : fermer",
            false => "Retour : effacer",
        };
        ui::help("EXE : étudier", middle, back);
    }

    /// Le champ, une flèche sous la faute, puis l'explication.
    fn draw_mistake(&self, field: Field, message: &str) {
        let label = match field {
            Field::Function => "f(x) =",
            Field::Point => self.point_label(),
            Field::Interval => "Bornes de l'intervalle, a,b",
            Field::Bounds => "Bornes de l'intégrale, a,b",
            Field::Right => "Second membre",
            Field::Complex => "z =",
            Field::Sequence(row) => self.sequence.label(row),
        };
        small(label, 10, 25, MUTED, BACKGROUND);
        const TOP: i32 = 41;
        let x = match field {
            Field::Function => ui::field(&self.expr, TOP, true),
            Field::Point => ui::field(&self.point, TOP, true),
            Field::Interval => ui::field(&self.interval, TOP, true),
            Field::Bounds => ui::field(&self.bounds, TOP, true),
            Field::Right => ui::field(&self.right, TOP, true),
            Field::Complex => ui::field(&self.complex, TOP, true),
            Field::Sequence(row) => self.sequence.field(row, TOP, true),
        };
        ui::arrow(x, 98, x, 80, 7, ui::DOWN);
        rect(8, 104, ui::WIDTH - 16, 30, ui::DOWN_TINT);
        rect(8, 104, 4, 30, ui::DOWN);
        small(message, 18, 112, TEXT, ui::DOWN_TINT);
        ui::help("EXE : corriger", "", "");
    }

    fn point_label(&self) -> &'static str {
        match self.question() {
            Question::Tangent => "Tangente au point d'abscisse a =",
            _ => "x tend vers",
        }
    }

    fn draw_inequality(&self) {
        small("f(x)", 10, 66, TEXT, BACKGROUND);
        for (i, relation) in Relation::ALL.into_iter().enumerate() {
            let x = 48 + i as i32 * 36;
            let selected = i == self.relation;
            let bg = if selected { SELECTED } else { PANEL };
            rect(x, 60, 30, 26, bg);
            frame(x, 60, 30, 26, if selected { ui::ACCENT } else { ui::LINE });
            let symbol = match relation {
                Relation::Less => "<",
                Relation::LessOrEqual => "≤",
                Relation::Greater => ">",
                Relation::GreaterOrEqual => "≥",
            };
            ui::text(symbol, x + 10, 64, true, TEXT, bg);
        }
        small("Haut ou Bas", 198, 66, MUTED, BACKGROUND);
        small("Second membre, avec ou sans x", 10, 98, MUTED, BACKGROUND);
        self.draw_field();
        small("Laisse vide pour comparer à 0.", 10, 160, MUTED, BACKGROUND);
        ui::help("EXE : résoudre", "", "Retour : annuler");
    }

    fn draw_answer(&self, answer: &[u8]) {
        rect(8, 56, ui::WIDTH - 16, 116, PANEL);
        frame(8, 56, ui::WIDTH - 16, 116, ui::LINE);
        let Question::Ask(task) = self.question() else { return };
        let label = match task {
            Task::Derive => "f'(x) =",
            Task::Primitive => "F(x) =",
            Task::Solve => "f(x) = 0 pour x =",
            Task::Limit => "Limite en ",
        };
        let end = small(label, 16, 64, MUTED, PANEL);
        if task == Task::Limit {
            let end = ui::math(self.point.as_bytes(), end, 64, false, MUTED, PANEL);
            small(" :", end, 64, MUTED, PANEL);
        }
        if answer.starts_with(b"Trop long") {
            small("Trop long pour ma mémoire", 16, 90, TEXT, PANEL);
        } else {
            ui::paragraph(answer, 86, 168, PANEL);
        }
        let Some(work) = self.memory.current() else { return };
        if task == Task::Solve && !work.complex_roots.is_empty() {
            small("Dans les complexes, x =", 16, 112, MUTED, PANEL);
            ui::paragraph(work.complex_roots.as_bytes(), 130, 170, PANEL);
        }
    }

    fn draw_no_answer(&self) {
        let Question::Ask(task) = self.question() else { return };
        if self.has_integral() {
            small("À la place, EXE donne une valeur", 16, 142, MUTED, BACKGROUND);
            small("approchée de l'intégrale de f entre", 16, 160, MUTED, BACKGROUND);
            small("deux nombres.", 16, 178, MUTED, BACKGROUND);
        }
        if self.impossible && task == Task::Primitive {
            let lines = [
                "Elle existe, mais ne s'écrit pas avec",
                "les fonctions usuelles : ln, exp, sin,",
                "cos, racines, puissances...",
            ];
            rect(8, 56, ui::WIDTH - 16, 70, SELECTED);
            for (i, line) in lines.into_iter().enumerate() {
                small(line, 16, 66 + 18 * i as i32, TEXT, SELECTED);
            }
            return;
        }
        let message = match task {
            Task::Derive => "Je n'ai pas trouvé la dérivée.",
            Task::Primitive => "Je n'ai pas trouvé de primitive.",
            Task::Solve => "Je n'ai pas trouvé les solutions.",
            Task::Limit => "Je n'ai pas trouvé la limite.",
        };
        rect(8, 56, ui::WIDTH - 16, 40, SELECTED);
        small(message, 16, 69, TEXT, SELECTED);
    }

    fn draw_bounds(&self) {
        ui::formula("f(x)=", self.expr.as_bytes(), ui::TOP + 1, 55, ui::WIDTH - 8);
        small("Bornes de l'intégrale, a,b", 10, 58, MUTED, BACKGROUND);
        self.draw_field();
        small("Exemples : 0,1 ou -1,π/4", 10, 120, MUTED, BACKGROUND);
        small("f doit être définie entre a et b.", 10, 138, MUTED, BACKGROUND);
        ui::help("EXE : calculer", "", "Retour : annuler");
    }

    fn draw_integral(&self, value: &Result<Text<16>, &'static str>) {
        ui::formula("f(x)=", self.expr.as_bytes(), ui::TOP + 1, 55, ui::WIDTH - 8);
        rect(8, 56, ui::WIDTH - 16, 116, PANEL);
        frame(8, 56, ui::WIDTH - 16, 116, ui::LINE);
        small("Intégrale de f entre", 16, 64, MUTED, PANEL);
        let bounds = self.bounds.as_bytes();
        let comma = bounds.iter().position(|&c| c == b',').unwrap_or(0);
        let end = ui::math(&bounds[..comma], 16, 84, false, TEXT, PANEL);
        let end = small(" et ", end, 84, MUTED, PANEL);
        ui::math(bounds.get(comma + 1..).unwrap_or(b""), end, 84, false, TEXT, PANEL);
        let (message, color, tint) = match value {
            Ok(value) => {
                let mut text = Text::<17>::new();
                text.push(b"~");
                text.push(value.as_bytes());
                ui::paragraph(text.as_bytes(), 116, 168, PANEL);
                ("Valeur approchée, sans l'IA", ui::UP, ui::UP_TINT)
            }
            Err(message) => (*message, ui::DOWN, ui::DOWN_TINT),
        };
        rect(8, 180, ui::WIDTH - 16, 32, tint);
        rect(8, 180, 4, 32, color);
        small(message, 20, 189, color, tint);
        ui::help("Var : bornes", "", "Retour : fermer");
    }

    fn draw_result_help(&self, has_steps: bool) {
        let detail = match self.question() {
            Question::Ask(Task::Limit) | Question::Tangent => "Var : point",
            Question::Study(_) | Question::FullStudy => "Var : bornes",
            Question::Inequality => "Var : modifier",
            _ => "",
        };
        let steps = if has_steps { "EXE : étapes" } else { "" };
        // Sans autre touche à gauche, la plus utile prend sa place.
        let (left, middle) = if detail.is_empty() { (steps, "") } else { (detail, steps) };
        ui::help(left, middle, "Retour : fermer");
    }
}

/// Le tableau, sur sa première colonne remarquable.
fn table_screen(work: &Workspace) -> Screen {
    let mut columns = work.table().columns().iter();
    Screen::Table(columns.position(|c| c.mark != Mark::Plain).unwrap_or(0))
}

/// Aide des touches, sur un seul écran.
fn draw_keys() {
    const GROUP: i32 = 50;
    ui::clear();
    ui::title("Aide");
    for (group, lines) in HELP.chunks(3).enumerate() {
        let top = ui::TOP + 1 + GROUP * group as i32;
        let bg = if group % 2 == 0 { PANEL } else { BACKGROUND };
        rect(0, top, ui::WIDTH, GROUP, bg);
        for (i, &(key, effect)) in lines.iter().enumerate() {
            let y = top + 2 + 16 * i as i32;
            small(key, 10, y, ui::ACCENT, bg);
            small(effect, 80, y, TEXT, bg);
        }
    }
    ui::help("", "Une touche pour fermer", "");
}

/// Bandeau sous la réponse : peut-on s'y fier ?
fn draw_verdict(verdict: Verdict) {
    let (message, color, tint) = match verdict {
        Verdict::Exact => ("Calculée et vérifiée, sans l'IA", ui::UP, ui::UP_TINT),
        Verdict::Rounded => ("Valeurs arrondies, sans l'IA", ui::UP, ui::UP_TINT),
        Verdict::Right => ("Réponse vérifiée par le calcul", ui::UP, ui::UP_TINT),
        // Jamais affichée : voir `Screen::NoAnswer`.
        Verdict::Wrong => return,
        Verdict::Missing => ("Incomplet : il manque une solution", ui::DOWN, ui::DOWN_TINT),
        Verdict::Unsure => ("Non vérifiée : l'IA peut se tromper", TEXT, SELECTED),
    };
    rect(8, 180, ui::WIDTH - 16, 32, tint);
    rect(8, 180, 4, 32, color);
    small(message, 20, 189, color, tint);
}

/// Applique les touches de saisie à un champ.
fn edit<const N: usize>(input: &mut Input<N>, pressed: Keys) {
    if pressed.contains(Key::Left) {
        input.left();
    }
    if pressed.contains(Key::Right) {
        input.right();
    }
    if pressed.contains(Key::Backspace) {
        input.delete();
    }
    for &(key, text) in &INPUT_KEYS {
        if pressed.contains(key) {
            input.insert(text.as_bytes());
        }
    }
}
