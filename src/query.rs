//! Pose une question au modèle : mise en forme du prompt, génération, décodage.
use crate::model::{Failure, Model, State, MAX_NEW};
use crate::text::Text;
use crate::tokenizer::{self, SOS};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Derive,
    Primitive,
    Solve,
    Limit,
}

impl Task {
    pub const ALL: [Task; 4] = [Task::Derive, Task::Primitive, Task::Solve, Task::Limit];

    fn tag(self) -> &'static [u8] {
        match self {
            Task::Derive => b"<derive><input>",
            Task::Primitive => b"<primitive><input>",
            Task::Solve => b"<solve><input>",
            Task::Limit => b"<limit><input>",
        }
    }
}

/// Insère une espace avant chaque + ou - binaire ("x^2+1" devient "x^2 +1"),
/// sans doute le format vu à l'entraînement.
pub fn space_operators(expr: &[u8]) -> Text<64> {
    let mut out = Text::new();
    let mut prev = None;
    for &c in expr {
        if out.len() >= 62 {
            break;
        }
        let binary = matches!(c, b'+' | b'-') && !matches!(prev, None | Some(b'(' | b'^' | b' '));
        if binary {
            out.push(b" ");
        }
        out.push(&[c]);
        prev = Some(c);
    }
    out
}

/// Écrit la réponse du modèle dans `out`. Un `point` vide est ignoré. Faux si `stop` a
/// demandé d'arrêter.
// À part, pour que ses tampons ne restent pas sur la pile pendant la vérification.
#[inline(never)]
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn ask<const N: usize>(
    model: &Model,
    state: &mut State,
    task: Task,
    expr: &[u8],
    point: &[u8],
    out: &mut Text<N>,
    stop: fn() -> bool,
) -> bool {
    let mut prompt = Text::<256>::new();
    prompt.push(task.tag());
    prompt.push(expr);
    if point.is_empty() {
        prompt.push(b"</input><output>");
    } else {
        prompt.push(b"</input><point>");
        prompt.push(point);
        prompt.push(b"</point><output>");
    }

    let mut tokens = [SOS; 127];
    let n = 1 + tokenizer::tokenize(prompt.as_bytes(), &mut tokens[1..]);

    out.clear();
    let mut answer = [0; MAX_NEW];
    match model.generate(state, &tokens[..n], &mut answer, stop) {
        Ok(len) => tokenizer::decode(&answer[..len], out),
        Err(Failure::TooLong) => {
            out.push(b"Trop long pour ma memoire");
        }
        Err(Failure::Stopped) => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn espaces() {
        for (from, to) in [("x^2+1", "x^2 +1"), ("-x-(-2)", "-x -(-2)"), ("x^-1+-2", "x^-1 + -2")] {
            assert_eq!(space_operators(from.as_bytes()).as_str(), to);
        }
    }
}
