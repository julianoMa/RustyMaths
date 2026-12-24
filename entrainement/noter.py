"""Note un fichier de poids sur le grand test.

    python noter.py ../assets/weights.bin
"""
import sys
from pathlib import Path

import torch

from correction import is_correct
from exercices import MAX_ANSWER
from modele import load_weights
from vocabulaire import TASKS, decode, prompt

HERE = Path(__file__).resolve().parent
NAMES = {"derive": "Dérivées", "primitive": "Primitives", "solve": "Équations", "limit": "Limites"}


def read(name):
    """Questions d'un fichier : listes de (tâche, f(x), point, réponse) par partie."""
    parts = []
    for line in (HERE / name).read_text(encoding="utf8").splitlines():
        if line.startswith("#"):
            parts.append([])
        elif line.strip():
            parts[-1].append(tuple(c.strip() for c in line.split("|", 3)))
    return [p for p in parts if p]


def answers(model, questions):
    """Le texte affiché par l'application pour chaque question."""
    model.eval()
    with torch.autocast(model.cos.device.type, enabled=False):
        found = model.answer([prompt(*q[:3]) for q in questions])
    return [None if a is None else decode(a)[:MAX_ANSWER] for a in found]


def score(model, questions):
    """Nombre de bonnes réponses par tâche, et liste des erreurs."""
    good, wrong = dict.fromkeys(TASKS, 0), []
    for q, a in zip(questions, answers(model, questions)):
        if is_correct(q[0], q[1], a, q[3]):
            good[q[0]] += 1
        else:
            wrong.append((*q, a))
    return good, wrong


def full_score(model):
    """Notes sur le grand test : {(partie, tâche): (bonnes, total)}, et erreurs."""
    by_hand, drawn = read("test.txt")
    out, errors = {}, []
    for part, questions in (("main", by_hand), ("hasard", drawn), ("base", read("bases.txt")[0])):
        good, wrong = score(model, questions)
        errors += wrong
        for task in TASKS:
            out[part, task] = (good[task], sum(q[0] == task for q in questions))
    return out, errors


def total(notes, task=None):
    """Bonnes réponses du grand test ; les calculs de base sont comptés à part."""
    return sum(n for (part, t), (n, _) in notes.items() if part != "base" and task in (None, t))


def show_scores(notes):
    print(f"{'':12}{'à la main':>12}{'au hasard':>12}{'de base':>12}")
    for task in TASKS:
        cells = ("{}/{}".format(*notes[part, task]) for part in ("main", "hasard", "base"))
        print(f"{NAMES[task]:12}" + "".join(f"{c:>12}" for c in cells))
    count = sum(n for (part, _), (_, n) in notes.items() if part != "base")
    print(f"Grand test : {total(notes)}/{count}")


if __name__ == "__main__":
    path = sys.argv[1] if len(sys.argv) > 1 else HERE.parent / "assets" / "weights.bin"
    notes, errors = full_score(load_weights(path)[0].to("cuda" if torch.cuda.is_available() else "cpu"))
    show_scores(notes)
    if "--erreurs" in sys.argv:
        for task, expr, point, expected, answer in errors:
            print(f"{task} | {expr} | {point} | attendu {expected} | obtenu {answer}")
