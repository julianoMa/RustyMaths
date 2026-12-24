"""Exercices tirés au hasard, avec leur réponse.

Chaque fonction renvoie (f(x), point, réponse) sous forme de texte. Les réponses sont
exactes par construction ; `exercise` vérifie en plus les dérivées et les primitives par
le calcul numérique.
"""
import math
import random
import re

from correction import NONE, is_correct
from maths import (
    C, HALF, K, ONE, OO, PI, X, ZERO, F, MathError, Style, add, content, derivative, div, expand, fn, mul, neg, num,
    parse, poly, power, show, sqrt, sub, value,
)  # fmt: skip
from vocabulaire import MAX_LEN, MAX_PROMPT, TASKS, prompt, tokenize

SHARES = (0.24, 0.36, 0.24, 0.16)  # les primitives sont les plus difficiles
MAX_EXPR, MAX_POINT, MAX_ANSWER = 63, 15, 77  # champs de l'application


class Writing(Style):
    """Une façon d'écrire f(x) : 2x ou 2*x, x/2 ou 1/2*x, termes dans le désordre..."""

    def __init__(self, r):
        self.implicit = r.random() < 0.4
        self.fraction = r.random() < 0.3
        self.root = r.random() < 0.85
        self.shuffle = r if r.random() < 0.2 else None


def write(r, e):
    return show(e, Writing(r))


# --- Nombres et morceaux de fonctions ---


def small(r, top=9):
    """Entier non nul, plus souvent petit."""
    n = min(r.randint(1, top), r.randint(1, top)) if r.random() < 0.6 else r.randint(1, top)
    return n if r.random() < 0.65 else -n


def positive(r, top=9):
    return abs(small(r, top))


def coefficient(r):
    k = r.random()
    if k < 0.45:
        return F(1)
    if k < 0.9:
        return F(small(r))
    return F(small(r, 5), r.randint(2, 5))


def affine(r, simple=0.0):
    """ax+b, ou x tout seul avec la probabilité `simple`."""
    if r.random() < simple:
        return X
    a = F(small(r, 6)) if r.random() < 0.7 else F(1)
    b = small(r) if r.random() < 0.6 else 0
    return poly(a, b)


def polynomial(r, low=1, high=4):
    degree = r.randint(low, high)
    coefs = [coefficient(r)]
    for _ in range(degree):
        coefs.append(small(r) if r.random() < 0.6 else 0)
    return poly(*coefs)


def signed_sum(r, parts):
    r.shuffle(parts)
    return add(*parts)


# --- Dérivées ---


def basic(r, inner=None):
    u = inner or X
    k = r.random()
    if k < 0.22:
        return power(u, r.randint(1, 5))
    if k < 0.36:
        return fn("exp", u)
    if k < 0.50:
        return fn("ln", u)
    if k < 0.62:
        return fn("sin", u)
    if k < 0.74:
        return fn("cos", u)
    if k < 0.86:
        return sqrt(u)
    if k < 0.95:
        return power(u, -r.randint(1, 3))
    return fn("tan", u)


def inner_function(r):
    k = r.random()
    if k < 0.55:
        return affine(r)
    if k < 0.85:
        return polynomial(r, 2, 3)
    return basic(r)


def derive(r):
    k = r.random()
    if k < 0.17:
        f = polynomial(r, 1, 6)
    elif k < 0.32:  # somme
        parts = [mul(num(coefficient(r)), basic(r)) for _ in range(r.randint(2, 3))]
        f = signed_sum(r, parts)
        if r.random() < 0.3:
            f = add(f, num(small(r)))
    elif k < 0.52:  # fonction composée
        f = mul(num(coefficient(r)), basic(r, inner_function(r)))
        if r.random() < 0.25:
            f = add(f, polynomial(r, 1, 2))
    elif k < 0.60:
        f = mul(num(coefficient(r)), power(affine(r), r.randint(2, 7)))
    elif k < 0.80:  # produit
        left = polynomial(r, 1, 2) if r.random() < 0.65 else basic(r)
        f = mul(left, basic(r, affine(r, 0.6)))
    elif k < 0.95:  # quotient
        top = polynomial(r, 1, 2) if r.random() < 0.6 else basic(r)
        if r.random() < 0.25:
            top = num(small(r))
        bottom = polynomial(r, 1, 2) if r.random() < 0.75 else basic(r)
        f = div(top, bottom)
    elif k < 0.97:
        f = mul(num(coefficient(r)), basic(r))
    elif k < 0.985:
        f = mul(num(coefficient(r)), ("^", num(r.randint(2, 9)), X))
    else:
        f = r.choice([fn("log", X), fn("arctan", affine(r, 0.5)), ("^", X, X), power(X, F(1, 3)), power(X, F(2, 3))])
    text = write(r, f)
    return text, "", show(derivative(parse(text)))


# --- Primitives ---


def _parts_exp(p, a, b):
    """p exp(u) : Q exp(u) avec Q = p/a - p'/a² + p''/a³..."""
    q, d, sign, n = ZERO, p, 1, 1
    while d != ZERO:
        q = add(q, mul(num(F(sign, a**n)), d))
        d, sign, n = derivative(d), -sign, n + 1
    return mul(content(q), fn("exp", poly(a, b)))


def _parts_trig(p, a, b, kind):
    """p cos(u) donne p/a sin(u) + p'/a² cos(u) - p''/a³ sin(u)... De même pour sin."""
    u, terms, n = poly(a, b), [], 1
    cycle = [("sin", 1), ("cos", 1), ("sin", -1), ("cos", -1)]
    start = 0 if kind == "cos" else 3
    while p != ZERO:
        name, sign = cycle[(start + n - 1) % 4]
        terms.append(mul(num(F(sign, a**n)), p, fn(name, u)))
        p, n = derivative(p), n + 1
    return add(*terms)


def log_of(u):
    """ln(u) si u est toujours positif, ln|u| sinon."""
    try:
        positive_everywhere = all(value(u, x / 4) > 0 for x in range(-60, 61))
    except MathError:
        positive_everywhere = False
    return fn("ln", u if positive_everywhere else fn("abs", u))


def primitive_of_basic(r, u, a):
    """Une fonction usuelle de u = ax+b et sa primitive."""
    k = r.random()
    over = num(F(1) / a)
    if k < 0.2:
        n = r.randint(1, 6) if u == X else r.randint(2, 6)
        return power(u, n), mul(over, num(F(1, n + 1)), power(u, n + 1))
    if k < 0.36:
        return fn("exp", u), mul(over, fn("exp", u))
    if k < 0.50:
        return fn("sin", u), neg(mul(over, fn("cos", u)))
    if k < 0.64:
        return fn("cos", u), mul(over, fn("sin", u))
    if k < 0.76:
        return power(u, -1), mul(over, log_of(u))
    if k < 0.85:
        n = r.randint(2, 4)
        return power(u, -n), mul(over, num(F(-1, n - 1)), power(u, 1 - n))
    if k < 0.92:
        return sqrt(u), mul(over, num(F(2, 3)), power(u, F(3, 2)))
    if k < 0.97:
        return power(u, -HALF), mul(over, num(2), sqrt(u))
    if u == X:
        return fn("ln", X), sub(mul(X, fn("ln", X)), X)
    return add(ONE, power(fn("tan", u), 2)), mul(over, fn("tan", u))


def chain_rule(r):
    """k u' g(u), avec u non affine."""
    k = r.random()
    if k < 0.6:
        u = polynomial(r, 2, 3) if r.random() < 0.4 else add(power(X, 2), num(small(r)))
        if r.random() < 0.2:
            u = power(X, r.randint(2, 3))
    else:
        u = r.choice([fn("sin", X), fn("cos", X), fn("ln", X), add(fn("exp", X), num(positive(r)))])
    du = derivative(u)
    c = num(F(small(r, 4), r.choice([1, 1, 2])))
    kind = r.random()
    if kind < 0.3:
        g, big = power(u, -1), log_of(u)
    elif kind < 0.6:
        n = r.randint(1, 4) if u[0] == "f" else r.randint(2, 4)
        g, big = power(u, n), mul(num(F(1, n + 1)), power(u, n + 1))
    elif kind < 0.8 and u[0] != "f":
        g, big = fn("exp", u), fn("exp", u)
    elif kind < 0.9:
        g, big = power(u, -2), neg(power(u, -1))
    else:
        g, big = power(u, -HALF), mul(num(2), sqrt(u))
    if du[0] == "+":  # développe k u' pour qu'il ait l'air naturel
        du = add(*(mul(c, t) for t in du[1]))
    else:
        du = mul(c, du)
    return mul(du, g), mul(c, big)


def primitive(r):
    k = r.random()
    if k < 0.24:
        f = polynomial(r, 0, 5)
        coefs = f[1] if f[0] == "+" else (f,)
        big = add(*(_integrate_monomial(t) for t in coefs))
    elif k < 0.42:  # somme de fonctions usuelles
        fs, bigs = [], []
        for _ in range(r.randint(2, 3)):
            a, b = primitive_of_basic(r, X, F(1))
            c = num(coefficient(r))
            fs.append(mul(c, a))
            bigs.append(mul(c, b))
        if r.random() < 0.3:
            c = num(small(r))
            fs.append(c)
            bigs.append(mul(c, X))
        f, big = add(*fs), add(*bigs)
    elif k < 0.62:  # fonction de ax+b
        u = affine(r, 0.12)
        a, b = primitive_of_basic(r, u, slope(u))
        c = num(coefficient(r))
        f, big = mul(c, a), mul(c, b)
        if r.random() < 0.15:
            t = mul(num(coefficient(r)), power(X, r.randint(1, 3)))
            f, big = add(f, t), add(big, _integrate_monomial(t))
    elif k < 0.80:
        f, big = chain_rule(r)
    elif k < 0.96:  # intégration par parties
        a = small(r, 5) if r.random() < 0.6 else 1
        b = small(r, 5) if r.random() < 0.15 else 0
        kind = r.choice(["exp", "exp", "sin", "cos", "ln", "ln"])
        if kind == "ln":
            n = r.randint(0, 4)
            c = coefficient(r)
            m = F(1, n + 1)
            f = mul(num(c), power(X, n), fn("ln", X))
            big = sub(mul(num(c * m), power(X, n + 1), fn("ln", X)), mul(num(c * m * m), power(X, n + 1)))
        else:
            p = polynomial(r, 1, 2) if r.random() < 0.6 else mul(num(coefficient(r)), X)
            f = mul(p, fn(kind, poly(a, b)))
            big = _parts_exp(p, a, b) if kind == "exp" else _parts_trig(p, a, b, kind)
    elif k < 0.98:
        a = r.randint(1, 5)
        c = num(coefficient(r))
        f = mul(c, power(add(power(X, 2), num(a * a)), -1))
        big = mul(c, num(F(1, a)), fn("arctan", div(X, num(a))))
    else:
        f, big = r.choice([
            (fn("tan", X), neg(log_of(fn("cos", X)))),
            (power(fn("cos", X), -2), fn("tan", X)),
            (power(fn("tan", X), 2), sub(fn("tan", X), X)),
            (power(fn("sin", X), 2), sub(div(X, num(2)), div(fn("sin", mul(num(2), X)), num(4)))),
            (power(fn("cos", X), 2), add(div(X, num(2)), div(fn("sin", mul(num(2), X)), num(4)))),
            (power(sub(ONE, power(X, 2)), -HALF), fn("arcsin", X)),
        ])  # fmt: skip
    return write(r, f), "", show(add(big, C))


def slope(u):
    """a, dans u = ax+b."""
    return derivative(u)[1]


def _integrate_monomial(t):
    if t[0] == "n":
        return mul(t, X)
    coef, n = (t[1], t[2][0][1]) if t[0] == "*" else (F(1), F(1))
    return mul(num(coef / (n + 1)), power(X, n + 1))


# --- Équations f(x) = 0 ---


def roots_text(roots):
    if not roots:
        return NONE
    return ",".join(show(e) for e in sorted(set(roots), key=value))


def quadratic_roots(a, b, c):
    delta = b * b - 4 * a * c
    if delta < 0:
        return []
    if delta == 0:
        return [num(F(-b) / (2 * a))]
    root = sqrt(num(delta))
    if root[0] == "n":
        return [num((-b + s * root[1]) / F(2 * a)) for s in (1, -1)]
    k, rest = root[1] if root[0] == "*" else F(1), mul(num(1 / (root[1] if root[0] == "*" else F(1))), root)
    p, q = F(-b) / (2 * a), abs(k / (2 * a))
    if p == 0:
        return [mul(num(q), rest), mul(num(-q), rest)]
    d = p.denominator * q.denominator // math.gcd(p.denominator, q.denominator)
    return [mul(num(1 / F(d)), add(num(p * d), mul(num(s * q * d), rest))) for s in (1, -1)]


def solve(r):
    k = r.random()
    if k < 0.16:
        a, b = small(r), r.randint(-12, 12)
        f, roots = poly(a, b), [num(F(-b, a))]
        if r.random() < 0.15:
            c = small(r)
            text = write(r, f) + ("+" if c > 0 else "") + str(c)
            return text, "", show(num(F(-b - c, a)))
    elif k < 0.36:  # second degré à solutions entières ou rationnelles
        x1, x2 = r.randint(-9, 9), r.randint(-9, 9)
        a = 1 if r.random() < 0.6 else small(r, 4)
        d = 1 if r.random() < 0.8 else r.randint(2, 3)
        f = poly(a * d, -a * (x1 + d * x2), a * x1 * x2)
        roots = [num(F(x1, d)), num(x2)]
    elif k < 0.52:  # second degré quelconque
        a = 1 if r.random() < 0.55 else small(r, 4)
        b, c = r.randint(-8, 8), r.randint(-9, 9)
        f, roots = poly(a, b, c), quadratic_roots(a, b, c)
    elif k < 0.58:
        a, c = positive(r, 4), -r.randint(-9, 30)
        f, roots = poly(a, 0, c), quadratic_roots(a, 0, c)
    elif k < 0.68:  # produit de facteurs
        parts, roots = [], []
        for _ in range(r.randint(2, 3)):
            a, b = r.choice([1, 1, 1, 2, 3, -1]), r.randint(-9, 9)
            parts.append(poly(a, b))
            roots.append(num(F(-b, a)))
        if r.random() < 0.3:
            extra = r.choice([(fn("exp", affine(r, 0.5)), []), (poly(1, 0, positive(r)), [])])
            parts[-1], roots = extra[0], roots[:-1]
        f = mul(*parts)
    elif k < 0.78:  # troisième degré
        if r.random() < 0.6:
            b, c = r.randint(-7, 7), r.randint(-9, 9)
            f, roots = poly(1, b, c, 0), [ZERO] + quadratic_roots(1, b, c)
        elif r.random() < 0.6:
            p, q, s = (r.randint(-4, 4) for _ in range(3))
            f = poly(1, -(p + q + s), p * q + q * s + p * s, -p * q * s)
            roots = [num(p), num(q), num(s)]
        else:
            n, a = r.choice([(3, r.randint(-5, 5)), (4, r.randint(1, 3))])
            f = poly(*([1] + [0] * (n - 1) + [-(a**n)]))
            roots = [num(a)] if n == 3 else [num(a), num(-a)]
    elif k < 0.80:  # bicarrée
        p, q = r.randint(-4, 9), r.randint(-4, 9)
        f, roots = poly(1, 0, -(p + q), 0, p * q), []
        for t in (p, q):
            roots += [sqrt(num(t)), neg(sqrt(num(t)))] if t >= 0 else []
    elif k < 0.92:  # exponentielle, logarithme, racine
        u = affine(r, 0.5)
        a = slope(u)
        b = sub(u, mul(num(a), X))
        c = r.randint(0, 9) if r.random() < 0.7 else -positive(r)
        kind = r.choice(["exp", "exp", "ln", "ln", "sqrt", "two"])
        m = 1 if r.random() < 0.7 else r.randint(2, 5)
        if kind == "two":
            p, q = r.randint(-3, 6), r.randint(-3, 6)
            e = fn("exp", X)
            f = add(power(e, 2), mul(num(-(p + q)), e), num(p * q))
            roots = [fn("ln", num(t)) for t in (p, q) if t > 0]
        else:
            f = add(mul(num(m), fn(kind, u)), num(-c))
            target = F(c, m)
            if kind == "exp":
                back = [fn("ln", num(target))] if target > 0 else []
            elif kind == "ln":
                back = [fn("exp", num(target))]
            else:
                back = [num(target * target)] if target >= 0 else []
            roots = [mul(num(1 / a), sub(t, b)) for t in back]
    elif k < 0.96:  # quotient
        a, b, c, d = small(r, 5), r.randint(-9, 9), small(r, 5), r.randint(-9, 9)
        f = div(poly(a, b), poly(c, d))
        if r.random() < 0.3:
            f, roots = add(div(num(a), X), num(c)), [num(F(-a, c))]
        elif F(-b, a) == F(-d, c):
            raise MathError("quotient constant")
        else:
            roots = [num(F(-b, a))]
    else:  # sinus et cosinus
        name = r.choice(["sin", "cos"])
        m = 1 if r.random() < 0.7 else r.randint(2, 3)
        u = mul(num(m), X)
        angles = {
            ("sin", 0): "k", ("cos", 0): "1/2+k", ("sin", 1): "1/2+2k", ("sin", -1): "-1/2+2k",
            ("cos", 1): "2k", ("cos", -1): "1+2k", ("sin", HALF): "1/6+2k,5/6+2k",
            ("sin", -HALF): "-5/6+2k,-1/6+2k", ("cos", HALF): "-1/3+2k,1/3+2k",
            ("cos", -HALF): "-2/3+2k,2/3+2k", ("sin", 2): "", ("cos", 3): "", ("cos", -2): "",
        }  # fmt: skip
        target = r.choice([t for n, t in angles if n == name])
        found = angles[name, target]
        f = sub(fn(name, u), num(target))
        if F(target).denominator == 2 and r.random() < 0.7:
            f = mul(num(2), fn(name, u))
            f = sub(f, num(2 * target))
        if not found:
            return write(r, f), "", NONE
        out = []
        for part in found.split(","):
            start, turn = re.fullmatch(r"(?:(.*)\+)?(2?)k", part).groups()
            out.append(add(num(F(start or 0) / m) and mul(num(F(start or 0) / m), PI), mul(num(F(int(turn or 1), m)), K, PI)))
        return write(r, f), "", ",".join(map(show, out))
    return write(r, f), "", roots_text(roots)


# --- Limites ---

PLUS, MINUS = "oo", "-oo"


def infinity(sign):
    return PLUS if sign > 0 else MINUS


def limit(r):
    k = r.random()
    if k < 0.14:  # f est continue en ce point
        f = r.choice([polynomial(r, 1, 3), div(affine(r), affine(r)), mul(X, basic(r)), basic(r)])
        a = r.randint(-4, 6)
        try:
            result = _substitute(f, num(a))
        except MathError:
            result = None
        if result is None:
            raise MathError("non défini")
        value(result)
        return write(r, f), str(a), show(result)
    side = r.choice([1, 1, -1])
    if k < 0.24:  # polynôme à l'infini
        f = polynomial(r, 1, 4)
        lead = f[1][0] if f[0] == "+" else f
        coef, n = _leading(lead)
        return write(r, f), infinity(side), infinity(coef * side**n)
    if k < 0.42:  # fraction rationnelle à l'infini
        p, q = polynomial(r, 0, 3), polynomial(r, 1, 3)
        (a, n), (b, m) = (_leading(t[1][0] if t[0] == "+" else t) for t in (p, q))
        ratio = a / b
        out = "0" if n < m else show(num(ratio)) if n == m else infinity(ratio * side ** (n - m))
        return write(r, div(p, q)), infinity(side), out
    if k < 0.56:  # zéro au dénominateur
        a = r.randint(-5, 5) if r.random() < 0.7 else 0
        root = poly(1, -a)
        kind = r.random()
        if kind < 0.5:  # qui se simplifie
            other = poly(small(r, 3), r.randint(-6, 6))
            top = parse(f"({show(root)})*({show(other)})")
            f = div(expand(top), root)
            return write(r, f), str(a), show(_substitute(other, num(a)))
        n = r.randint(1, 3)
        c = small(r)
        f = mul(num(c), power(root, -n))
        point = str(a)
        if n % 2 == 0:
            return write(r, f), point + r.choice(["", "", "+", "-"]), infinity(c)
        if r.random() < 0.35:
            return write(r, f), point, NONE
        s = r.choice([1, -1])
        return write(r, f), point + ("+" if s > 0 else "-"), infinity(c * s)
    if k < 0.74:  # exponentielle et logarithme à l'infini, croissances comparées
        a, n, c = small(r, 4), r.randint(1, 4), coefficient(r)
        kind = r.randint(0, 6)
        e = fn("exp", mul(num(a), X))
        grows = a * side > 0
        if kind == 0:
            f, out = mul(num(c), e), infinity(c) if grows else "0"
        elif kind == 1:
            f, out = mul(num(c), power(X, n), e), infinity(c * side**n) if grows else "0"
        elif kind == 2:
            f, out = mul(num(c), e, power(X, -n)), infinity(c * side**n) if grows else "0"
        elif kind == 3:
            side, f, out = 1, mul(num(c), fn("ln", X), power(X, -n)), "0"
        elif kind == 4:
            side, f, out = 1, mul(num(c), power(X, n), fn("ln", X)), infinity(c)
        elif kind == 5:
            side, f, out = 1, sub(mul(num(abs(c)), power(X, n)), fn("ln", X)), PLUS
        else:
            f = sub(mul(num(abs(c)), power(X, n)), e)
            out = MINUS if grows else infinity(side**n)
        return write(r, f), infinity(side), out
    if k < 0.90:  # limites usuelles en 0
        a, b = small(r, 6), small(r, 6)
        u, v = mul(num(a), X), mul(num(b), X)
        ratio = F(a, b)
        n = r.randint(1, 3)
        f, point, out = r.choice([
            (div(fn("sin", u), v), "0", num(ratio)),
            (div(fn("sin", u), fn("sin", v)), "0", num(ratio)),
            (div(fn("tan", u), v), "0", num(ratio)),
            (div(sub(fn("exp", u), ONE), v), "0", num(ratio)),
            (div(fn("ln", add(ONE, u)), v), "0", num(ratio)),
            (div(sub(fn("cos", u), ONE), v), "0", ZERO),
            (div(sub(ONE, fn("cos", u)), power(X, 2)), "0", num(F(a * a, 2))),
            (mul(power(X, n), fn("ln", X)), r.choice(["0", "0+"]), ZERO),
            (mul(num(a), fn("ln", X)), r.choice(["0", "0+"]), infinity(-a)),
            (div(sub(sqrt(add(X, ONE)), ONE), X), "0", num(HALF)),
        ])  # fmt: skip
        return write(r, f), point, out if isinstance(out, str) else show(out)
    a, n = positive(r), r.randint(1, 3)
    c = small(r)
    f, point, out = r.choice([
        (fn(r.choice(["sin", "cos"]), mul(num(a), X)), infinity(side), NONE),
        (mul(fn(r.choice(["sin", "cos"]), X), power(X, -n)), infinity(side), "0"),
        (fn("ln", poly(a, c)), PLUS, PLUS),
        (sqrt(poly(a, c)), PLUS, PLUS),
        (sub(sqrt(add(X, num(a))), sqrt(X)), PLUS, "0"),
        (("^", add(ONE, div(num(c), X)), X), PLUS, show(fn("exp", num(c)))),
        (fn("exp", div(num(c), X)), infinity(side), "1"),
        (fn("arctan", X), infinity(side), "pi/2" if side > 0 else "-pi/2"),
        (add(num(c), power(X, -n)), infinity(side), str(c)),
        (mul(X, fn("sin", div(num(a), X))), infinity(side), str(a)),
        (sub(sqrt(add(power(X, 2), num(a))), X), PLUS, "0"),
        (add(X, fn("sin", X)), infinity(side), infinity(side)),
    ])  # fmt: skip
    return write(r, f), point, out


def _leading(t):
    if t[0] == "n":
        return t[1], 0
    if t == X:
        return F(1), 1
    if t[0] == "*":
        return t[1], int(t[2][0][1]) if t[2] else 0
    raise MathError("terme inattendu")


def _substitute(e, a):
    """Remplace x par `a`."""
    if e == X:
        return a
    if e[0] == "+":
        return add(*(_substitute(t, a) for t in e[1]))
    if e[0] == "*":
        return mul(num(e[1]), *(power(_substitute(b, a), p) for b, p in e[2]))
    if e[0] == "f":
        return fn(e[1], _substitute(e[2], a))
    return e


# --- Tirage ---

MAKERS = dict(zip(TASKS, (derive, primitive, solve, limit)))


def key(task, expr, point=""):
    """Même clé pour 2x+1 et 2*x + 1 : évite d'apprendre une question du test."""
    expr = re.sub(r"(?<=\d)\*(?=[a-z(])", "", expr.replace(" ", ""))
    return f"{task}|{expr}|{point}"


def fits(task, expr, point, answer):
    if len(expr) > MAX_EXPR or len(point) > MAX_POINT or len(answer) > MAX_ANSWER:
        return False
    n = len(prompt(task, expr, point))
    return n <= MAX_PROMPT and n + len(tokenize(answer)) <= MAX_LEN


def exercise(r, task=None):
    """Un exercice vérifié : (tâche, f(x), point, réponse)."""
    task = task or r.choices(TASKS, SHARES)[0]
    while True:
        try:
            expr, point, answer = MAKERS[task](r)
            if "x" not in expr.replace("exp", "") and task != "primitive":
                continue
            if fits(task, expr, point, answer) and is_correct(task, expr, answer, answer):
                return task, expr, point, answer
        except (MathError, ZeroDivisionError, OverflowError):
            continue


if __name__ == "__main__":
    rng = random.Random()
    for t in TASKS:
        for _ in range(8):
            print("{} | {} | {} | {}".format(*exercise(rng, t)))
