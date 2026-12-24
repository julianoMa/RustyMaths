"""Tokens et mise en forme des questions, comme dans src/tokenizer.rs et src/query.rs."""
import re

TOKENS = (
    ["<pad>", "<sos>", "<eos>", "<unk>"]
    + list("0123456789")
    + list("abcdefghijklmnopqrstuvwxyz")
    + ["+", "-", "*", "/", "^", "=", "(", ")", "[", "]", "{", "}", ",", ".", "!", "|"]
    + ["sin", "cos", "tan", "arcsin", "arccos", "arctan"]
    + ["ln", "log", "exp", "sqrt", "abs", "pi", "inf", "C"]
    + ["<derive>", "<primitive>", "<solve>", "<limit>"]
    + ["<input>", "</input>", "<output>", "</output>"]
    + ["<var>", "</var>", "<point>", "</point>"]
    + [" ", "\n", "/", "_"]
)
PAD, SOS, EOS, UNK, OUTPUT_END = 0, 1, 2, 3, TOKENS.index("</output>")
VOCAB_SIZE = 85  # "_" n'a pas de poids
MAX_PROMPT = 51
MAX_LEN = 71  # au-delà, le cache de la calculatrice oublie des tokens
TASKS = ("derive", "primitive", "solve", "limit")

# À longueur égale le dernier token gagne : "/" donne 84.
_IDS = {token: i for i, token in enumerate(TOKENS)}
_PATTERN = re.compile("|".join(re.escape(t) for t in sorted(_IDS, key=len, reverse=True)) + "|.", re.S)


def tokenize(text):
    return [_IDS.get(t, UNK) for t in _PATTERN.findall(text)]


def decode(ids):
    return "".join(TOKENS[i] for i in ids if i > UNK)


def space_operators(expr):
    """Une espace avant chaque + ou - binaire, comme le fait l'application."""
    out = ""
    for i, c in enumerate(expr):
        if c in "+-" and i > 0 and expr[i - 1] not in "(^ ":
            out += " "
        out += c
    return out


def prompt(task, expr, point=""):
    point = f"<point>{point}</point>" if point else ""
    text = f"<{task}><input>{space_operators(expr)}</input>{point}<output>"
    return [SOS] + tokenize(text)
