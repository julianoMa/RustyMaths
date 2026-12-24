"""Dit si une réponse est juste, quelle que soit la façon de l'écrire."""
import math

from maths import MathError, derivative, parse, value

NONE = "aucune"
POINTS = (-23.6, -12.4, -7.3, -4.1, -2.6, -1.7, -0.83, -0.37, 0.21, 0.58, 0.91, 1.3, 2.2, 3.7, 5.9, 8.4, 11.7, 27.2)


def close(a, b):
    if math.isinf(a) or math.isinf(b):
        return a == b
    return abs(a - b) <= 1e-6 * max(1.0, abs(a), abs(b))


def same_function(a, b):
    """`a` vaut-elle `b` partout où `b` est définie ?"""
    checked = 0
    for x in POINTS:
        try:
            expected = value(b, x)
        except MathError:
            continue
        if abs(expected) > 1e12:
            continue
        try:
            if not close(value(a, x), expected):
                return False
        except MathError:
            return False
        checked += 1
    return checked >= 3


def solutions(text):
    """Solutions entre -20 et 20 ; `k` parcourt les entiers."""
    found = []
    if text.strip() == NONE:
        return found
    for part in text.split(","):
        e = parse(part)
        for k in range(-45, 46) if "k" in part else (0,):
            v = value(e, 0.0, k)
            if "x" in part.replace("exp", "") or math.isinf(v):
                raise MathError("ce n'est pas un nombre")
            if ("k" not in part or abs(v) <= 20) and not any(close(v, f) for f in found):
                found.append(v)
    return sorted(found)


def is_correct(task, expr, answer, expected):
    if answer is None or not answer.strip():
        return False
    try:
        if task == "derive":
            return same_function(parse(answer), derivative(parse(expr)))
        if task == "primitive":
            return same_function(derivative(parse(answer)), parse(expr))
        if task == "solve":
            a, b = solutions(answer), solutions(expected)
            return len(a) == len(b) and all(map(close, a, b))
        if NONE in (answer.strip(), expected):
            return answer.strip() == expected
        limit = parse(answer)
        return "x" not in answer.replace("exp", "") and close(value(limit), value(parse(expected)))
    except (MathError, RecursionError):
        return False
