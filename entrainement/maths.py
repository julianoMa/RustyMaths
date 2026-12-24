"""Calcul formel minimal : lire, écrire, dériver et évaluer une expression en x.

Une expression est un tuple :
    ("n", 3/2)                   nombre rationnel
    ("s", "x")                   symbole : x, pi, C, k ou oo
    ("+", (terme, ...))          somme
    ("*", 3/2, ((base, 2), ...)) coefficient et facteurs avec leur puissance
    ("f", "sin", u)              fonction
    ("^", 2, u)                  puissance dont l'exposant dépend de x
"""
import math
from fractions import Fraction
from functools import lru_cache

F = Fraction
HALF = F(1, 2)
FUNCTIONS = ("arcsin", "arccos", "arctan", "sqrt", "sin", "cos", "tan", "exp", "abs", "log", "ln")


class MathError(ValueError):
    pass


def num(value):
    return ("n", F(value))


ZERO, ONE = num(0), num(1)
X, PI, C, K, OO = (("s", name) for name in ("x", "pi", "C", "k", "oo"))


# --- Construction ---


def _split(e):
    """Coefficient et facteurs d'un terme."""
    if e[0] == "n":
        return e[1], ()
    if e[0] == "*":
        return e[1], e[2]
    return F(1), ((e, F(1)),)


def _join(coef, factors):
    if coef == 0:
        return ZERO
    if not factors:
        return ("n", coef)
    if coef == 1 and len(factors) == 1 and factors[0][1] == 1:
        return factors[0][0]
    return ("*", coef, factors)


def add(*terms):
    """Somme, termes semblables regroupés ; un polynôme est trié par degré."""
    found = {}
    for term in terms:
        for t in term[1] if term[0] == "+" else (term,):
            coef, factors = _split(t)
            found[factors] = found.get(factors, 0) + coef
    items = [(factors, coef) for factors, coef in found.items() if coef]
    if len(items) > 1 and all(_degree(factors) is not None for factors, _ in items):
        items.sort(key=lambda item: -_degree(item[0]))
    if len(items) < 2:
        return _join(items[0][1], items[0][0]) if items else ZERO
    return ("+", tuple(_join(coef, factors) for factors, coef in items))


def _degree(factors):
    if not factors:
        return F(0)
    if len(factors) == 1 and factors[0][0] == X and factors[0][1] > 0 and factors[0][1].denominator == 1:
        return factors[0][1]
    return None


@lru_cache(4096)
def _square(n):
    """n = a²b avec b sans carré : renvoie (a, b)."""
    a, d = 1, 2
    while d * d <= n:
        while n % (d * d) == 0:
            n //= d * d
            a *= d
        d += 1
    return a, n


_RANK = {"ln": 5, "log": 5, "sin": 6, "cos": 7, "exp": 10}


def _rank(factor):
    base = factor[0]
    if base[0] == "n":
        return 0
    if base[0] == "s":
        return 3 if base == X else 1
    if base[0] == "+":
        return 4
    if base[0] == "f":
        return _RANK.get(base[1], 8) if has_x(base) else 2
    return 9


def mul(*items):
    coef, found, exps = F(1), {}, []
    for item in items:
        c, factors = _split(item)
        coef *= c
        for base, power in factors:
            if base[0] == "f" and base[1] == "exp":
                exps.append(mul(("n", power), base[2]))
            else:
                found[base] = found.get(base, 0) + power
    if coef == 0:
        return ZERO
    if exps:
        inner = add(*exps)
        if inner != ZERO:
            found[("f", "exp", inner)] = F(1)
    radicand, out = 1, []
    for base, power in found.items():
        if power == 0:
            continue
        if base[0] == "n" and power.denominator <= 2:
            value = base[1]
            coef *= value ** math.floor(power)
            if power.denominator == 2:  # sqrt(p/q) = sqrt(pq)/q
                coef /= value.denominator
                radicand *= value.numerator * value.denominator
        else:
            out.append((base, power))
    if radicand != 1:
        if radicand < 0:
            raise MathError("racine d'un nombre négatif")
        a, b = _square(radicand)
        coef *= a
        if b != 1:
            out.append((num(b), HALF))
    out.sort(key=_rank)
    return _join(coef, tuple(out))


def power(base, n):
    """base^n, avec n rationnel."""
    n = F(n)
    if n == 0:
        return ONE
    if n == 1:
        return base
    if base[0] == "n":
        if base[1] == 0:
            if n < 0:
                raise MathError("division par zéro")
            return ZERO
        if base == ONE:
            return ONE
        if n.denominator == 1:
            if abs(n) > 40:
                raise MathError("puissance trop grande")
            return ("n", base[1] ** int(n))
        if base[1] < 0:
            raise MathError("racine d'un nombre négatif")
        return mul(("*", F(1), ((base, n),)))
    coef, factors = _split(base)
    if n.denominator != 1 and (len(factors) > 1 or factors[0][1] != 1 or coef != 1):
        # sqrt(x^2) n'est pas x : on ne touche pas à l'intérieur.
        return ("*", F(1), ((base, n),))
    return mul(power(("n", coef), n), ("*", F(1), tuple((b, p * n) for b, p in factors)))


def neg(e):
    return mul(num(-1), e)


def sub(a, b):
    return add(a, neg(b))


def div(a, b):
    return mul(a, power(b, -1))


def fn(name, u):
    if name == "sqrt":
        return power(u, HALF)
    if name == "log":
        return div(fn("ln", u), fn("ln", num(10)))
    if name == "exp" and u == ZERO or name == "cos" and u == ZERO:
        return ONE
    if name in ("sin", "tan", "arctan", "arcsin") and u == ZERO or name == "ln" and u == ONE:
        return ZERO
    if name == "abs" and u[0] == "n":
        return ("n", abs(u[1]))
    return ("f", name, u)


def sqrt(u):
    return power(u, HALF)


def poly(*coefs):
    """Polynôme, du plus haut degré au terme constant."""
    top = len(coefs) - 1
    return add(*(mul(num(c), power(X, top - i)) for i, c in enumerate(coefs)))


@lru_cache(65536)
def has_x(e):
    if e[0] == "s":
        return e == X
    if e[0] == "+":
        return any(map(has_x, e[1]))
    if e[0] == "*":
        return any(has_x(base) for base, _ in e[2])
    if e[0] == "f":
        return has_x(e[2])
    return e[0] == "^" and (has_x(e[1]) or has_x(e[2]))


# --- Lecture ---


def parse(text):
    """Mêmes priorités que src/expr.rs : 1/2x vaut 1/(2x)."""
    e, rest = _expression(text.replace(" ", ""), 0)
    if rest:
        raise MathError(f"texte en trop : {rest}")
    return e


def _expression(text, least):
    if text[:1] in ("-", "+") and text:
        left, rest = _expression(text[1:], 2)
        if text[0] == "-":
            left = neg(left)
    else:
        left, rest = _primary(text)
    while rest and rest[0] not in "),|":
        c = rest[0]
        priority = {"+": 0, "-": 0, "*": 1, "/": 1, "^": 4}.get(c, 3)
        if priority < least:
            break
        right, rest = _expression(rest if priority == 3 else rest[1:], 4 if c == "^" else priority + 1)
        if c == "+":
            left = add(left, right)
        elif c == "-":
            left = sub(left, right)
        elif c == "/":
            left = div(left, right)
        elif c == "^":
            left = power(left, right[1]) if right[0] == "n" else ("^", left, right)
        else:
            left = mul(left, right)
    return left, rest


def _group(text, close=")"):
    e, rest = _expression(text, 0)
    if rest and rest[0] != close:
        raise MathError("parenthèse attendue")
    return e, rest[1:]


def _primary(text):
    if not text:
        raise MathError("expression incomplète")
    if text[0].isdigit() or text[0] == ".":
        n = 0
        while n < len(text) and (text[n].isdigit() or text[n] == "."):
            n += 1
        try:
            return num(text[:n]), text[n:]
        except ValueError:
            raise MathError("nombre invalide") from None
    if text[0] == "(":
        return _group(text[1:])
    if text[0] == "|":
        u, rest = _group(text[1:], "|")
        return fn("abs", u), rest
    for name in FUNCTIONS:
        if text.startswith(name + "("):
            u, rest = _group(text[len(name) + 1 :])
            return fn(name, u), rest
    for name, e in (("inf", OO), ("pi", PI), ("oo", OO), ("x", X), ("C", C), ("k", K)):
        if text.startswith(name):
            return e, text[len(name) :]
    raise MathError(f"symbole inconnu : {text}")


# --- Écriture ---


class Style:
    """Variantes d'écriture d'une même expression. Par défaut, celle des réponses."""

    implicit = False  # 2x au lieu de 2*x
    fraction = False  # 1/2*x au lieu de x/2
    root = True  # sqrt(x) au lieu de x^(1/2)
    shuffle = None  # générateur aléatoire pour changer l'ordre des termes


def show(e, style=Style):
    if e[0] == "+":
        terms = list(e[1])
        if style.shuffle and all(_degree(_split(t)[1]) is not None for t in terms):
            style.shuffle.shuffle(terms)
        elif len(terms) == 2 and has_x(e) and terms[1] != C and _split(terms[0])[0] < 0 < _split(terms[1])[0]:
            terms.reverse()  # 1-x plutôt que -x+1
        out = ""
        for t in terms:
            s = show(t, style)
            out += s if not out or s[0] == "-" else "+" + s
        return out
    if e[0] == "n":
        return str(e[1])
    if e[0] == "s":
        return e[1]
    if e[0] == "f":
        if e[1] == "abs":
            return f"|{show(e[2], style)}|"
        return f"{e[1]}({show(e[2], style)})"
    if e[0] == "^":
        return f"{_atom(e[1], style)}^{_exponent(show(e[2], style))}"

    coef, factors = e[1], e[2]
    top, bottom = [], []
    for base, p in factors:
        (top if p > 0 else bottom).extend(_power(base, abs(p), style))
    if style.shuffle and style.shuffle.random() < 0.5:
        style.shuffle.shuffle(top)
    sign = "-" if coef < 0 else ""
    p, q = abs(coef.numerator), coef.denominator
    prefix = ""
    if style.fraction and q != 1 and top and not bottom:
        prefix, p, q = f"{p}/{q}*", 1, 1
    if q != 1:
        bottom.insert(0, str(q))
    if p != 1 or not top:
        top.insert(0, str(p))
    upper = _product(top, style)
    if len(top) == 1 and top[0][0] == "(" and not bottom and not prefix and not sign:
        upper = top[0]
    if not bottom:
        return sign + prefix + upper
    lower = _product(bottom, style)
    if len(bottom) > 1:
        lower = f"({lower})"
    return f"{sign}{prefix}{upper}/{lower}"


def _product(parts, style):
    out = parts[0]
    for part in parts[1:]:
        glued = style.implicit and out[-1].isdigit() and out.isdigit() and not part[0].isdigit()
        out += part if glued else "*" + part
    return out


def _atom(e, style):
    s = show(e, style)
    simple = e[0] in ("s", "f") or e[0] == "n" and e[1] >= 0 and e[1].denominator == 1
    return s if simple else f"({s})"


def _exponent(s):
    return s if s.isdigit() or s == "x" else f"({s})"


def _power(base, p, style):
    whole, rest = divmod(p, 1)
    if rest == HALF and (style.root or whole):
        out = [] if whole == 0 else _power(base, whole, style)
        return out + [f"sqrt({show(base, style)})"]
    atom = show(base, style) if base[0] == "^" and p == 1 else _atom(base, style)
    return [atom if p == 1 else f"{atom}^{_exponent(str(p))}"]


# --- Dérivation ---


def expand(e):
    """Développe les produits de sommes."""
    if e[0] == "+":
        return add(*map(expand, e[1]))
    if e[0] != "*":
        return e
    parts = [("n", e[1])]
    for base, p in e[2]:
        if base[0] == "+" and p.denominator == 1 and 0 < p <= 4:
            for _ in range(int(p)):
                parts = [mul(a, b) for a in parts for b in base[1]]
        else:
            parts = [mul(a, ("*", F(1), ((base, p),))) for a in parts]
    return add(*parts)


def _pythagoras(e):
    """sin² + cos² = 1."""
    if e[0] == "+" and len(e[1]) == 2:
        (a, f), (b, g) = map(_split, e[1])
        if a == b and len(f) == len(g) == 1 and f[0][1] == g[0][1] == 2:
            (_, *f), (_, *g) = f[0][0], g[0][0]
            if {f[0], g[0]} == {"sin", "cos"} and f[1:] == g[1:]:
                return ("n", a)
    return e


def content(e):
    """Met en facteur le pgcd des coefficients et l'exponentielle commune."""
    if e[0] != "+":
        return e
    exps = set()
    for t in e[1]:
        exps.add(next((b for b, _ in _split(t)[1] if b[0] == "f" and b[1] == "exp"), None))
    common = exps.pop() if len(exps) == 1 else None
    if common:
        e = add(*(mul(t, ("f", "exp", neg(common[2]))) for t in e[1]))
        if e[0] != "+":
            return mul(e, common)
    coefs = [_split(t)[0] for t in e[1]]
    g = F(math.gcd(*(c.numerator for c in coefs)), math.lcm(*(c.denominator for c in coefs)))
    if all(c < 0 for c in coefs):
        g = -g
    e = add(*(mul(("n", 1 / g), t) for t in e[1]))
    return mul(("n", g), e, common or ONE) if g != 1 or common else e


def is_poly(e):
    """Polynôme à coefficients rationnels, éventuellement non développé."""
    if e[0] == "+":
        return all(map(is_poly, e[1]))
    if e[0] == "*":
        return all(is_poly(b) and b[0] != "n" and p > 0 and p.denominator == 1 for b, p in e[2])
    return e[0] == "n" or e == X


def derivative(e):
    """Dérivée sous une forme simplifiée, toujours la même pour une même fonction."""
    if e[0] == "+":
        terms = [derivative(t) for t in e[1]]
        return add(*terms)
    if not has_x(e):
        return ZERO
    if e == X:
        return ONE
    if e[0] == "^":
        base, u = e[1], e[2]
        if not has_x(base):
            return mul(derivative(u), fn("ln", base), e)
        inner = add(mul(derivative(u), fn("ln", base)), mul(u, derivative(base), power(base, -1)))
        return mul(inner, e)
    if e[0] == "f":
        name, u = e[1], e[2]
        du = derivative(u)
        if name == "exp":
            return mul(du, e)
        if name == "ln":
            inside = u[2] if u[0] == "f" and u[1] == "abs" else u  # ln|u| se dérive comme ln(u)
            return div(derivative(inside), inside)
        if name == "sin":
            return mul(du, ("f", "cos", u))
        if name == "cos":
            return mul(num(-1), du, ("f", "sin", u))
        if name == "tan":
            return mul(du, add(power(e, 2), ONE))
        if name == "abs":
            return mul(du, u, power(e, -1))
        square = power(u, 2)
        if name == "arctan":
            return div(du, add(square, ONE))
        sign = 1 if name == "arcsin" else -1
        return mul(num(sign), du, power(sub(ONE, square), -HALF))

    coef, factors = e[1], e[2]
    if len(factors) == 1:
        base, p = factors[0]
        chained = mul(("n", coef * p), power(base, p - 1), derivative(base))
        return expand(chained) if is_poly(chained) and p <= 2 else chained
    bottom = [(b, -p) for b, p in factors if p < 0 and has_x(b)]
    if len(bottom) == 1:
        v, n = bottom[0]
        u = _join(coef, tuple(f for f in factors if f[0] != v))
        top = sub(mul(derivative(u), v), mul(("n", n), u, derivative(v)))
        return mul(content(_pythagoras(expand(top))), power(v, -n - 1))
    terms = []
    for i, (base, p) in enumerate(factors):
        if has_x(base):
            rest = _join(coef, factors[:i] + factors[i + 1 :])
            terms.append(mul(rest, derivative(_join(F(1), ((base, p),)))))
    total = expand(add(*terms))
    if total[0] == "+" and any("exp" in map(lambda b: b[0][1], _split(t)[1]) for t in total[1]):
        return content(total)
    return total


# --- Évaluation ---


def value(e, x=0.0, k=0):
    """Valeur flottante ; `MathError` hors de l'ensemble de définition."""
    try:
        result = _value(e, x, k)
    except (ZeroDivisionError, OverflowError, ValueError, TypeError) as error:
        raise MathError(str(error)) from None
    if isinstance(result, complex) or math.isnan(result):
        raise MathError("non défini")
    return result


_CALL = {
    "sin": math.sin, "cos": math.cos, "tan": math.tan, "exp": math.exp, "ln": math.log,
    "abs": abs, "arcsin": math.asin, "arccos": math.acos, "arctan": math.atan,
}  # fmt: skip
_SYMBOL = {"pi": math.pi, "C": 0.0, "oo": math.inf}


def _value(e, x, k):
    kind = e[0]
    if kind == "n":
        return float(e[1])
    if kind == "s":
        return x if e == X else k if e == K else _SYMBOL[e[1]]
    if kind == "+":
        return sum(_value(t, x, k) for t in e[1])
    if kind == "f":
        return _CALL[e[1]](_value(e[2], x, k))
    if kind == "^":
        return _value(e[1], x, k) ** _value(e[2], x, k)
    out = float(e[1])
    for base, p in e[2]:
        v = _value(base, x, k)
        if v < 0 and p.denominator % 2 == 1 and p.denominator > 1:  # racine cubique
            out *= (-1) ** p.numerator * (-v) ** float(p)
        else:
            out *= v ** (int(p) if p.denominator == 1 else float(p))
    return out
