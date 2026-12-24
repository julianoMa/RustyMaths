"""Réentraîne le modèle, à taille égale ou avec moins de couches.

    python entrainer.py --heures 6
    python entrainer.py --heures 3 --couches 5

On peut arrêter avec Ctrl+C et relancer la même commande : l'entraînement reprend où il
en était. Le résultat est dans resultats/weights.bin, ou resultats/5-couches/weights.bin
pour un modèle à 5 couches ; celui de l'application n'est
jamais modifié.
"""
import argparse
import itertools
import math
import multiprocessing
import os
import random
import sys
import time

import numpy as np
import torch
import torch.nn.functional as F

from exercices import exercise, key
from modele import N_LAYERS, Model, load_weights, save_weights
from noter import HERE, full_score, read, score, show_scores, total
from vocabulaire import MAX_LEN, OUTPUT_END, PAD, TASKS, prompt, tokenize

ORIGINAL = HERE.parent / "assets" / "weights.bin"
RESULTS = HERE / "resultats"
BLOCK = 2000  # exercices préparés d'un coup par un processus
BASE_SHARE = 0.02  # part des calculs de base dans chaque lot


# --- Exercices ---


def encode(task, expr, point, answer):
    """Tokens de la question et de la réponse, puis longueurs des deux."""
    question = prompt(task, expr, point)
    tokens = question + tokenize(answer) + [OUTPUT_END]
    row = np.zeros(MAX_LEN + 3, np.uint8)
    row[: len(tokens)] = tokens
    row[-2:] = len(question), len(tokens)
    return row


def control_questions():
    """Toujours les mêmes 400 exercices, pour suivre les progrès sans toucher au grand test."""
    rng = random.Random(987654321)
    return [exercise(rng, task) for task in TASKS for _ in range(100)]


def forbidden():
    """Questions du grand test et du contrôle, à ne pas apprendre."""
    test = [q for part in read("test.txt") for q in part]
    return {key(*q[:3]) for q in test + control_questions()}


def make_block(seed):
    rng, banned, rows = random.Random(seed), forbidden(), []
    while len(rows) < BLOCK:
        q = exercise(rng)
        if key(*q[:3]) not in banned:
            rows.append(encode(*q))
    return np.stack(rows)


def exercises(count):
    """Prépare les exercices sur tous les cœurs, ou relit ceux déjà préparés."""
    path = RESULTS / "exercices.npy"
    blocks = max(1, math.ceil(count / BLOCK))
    if path.exists():
        data = np.load(path)
        if len(data) >= blocks * BLOCK:
            return data
    workers = max(1, (os.cpu_count() or 2) - 1)
    print(f"Préparation de {blocks * BLOCK} exercices sur {workers} cœurs...", flush=True)
    start, done = time.time(), []
    with multiprocessing.Pool(workers) as pool:
        for block in pool.imap_unordered(make_block, range(blocks)):
            done.append(block)
            if len(done) % max(1, blocks // 20) == 0:
                left = (time.time() - start) / len(done) * (blocks - len(done))
                print(f"  {100 * len(done) // blocks} %, encore {left / 60:.0f} min", flush=True)
    data = np.concatenate(done)
    replace(path, lambda temporary: np.save(temporary, data))
    return data


def batches(data, base, size, rng):
    """Lots sans fin, de questions de longueurs proches pour limiter le remplissage."""
    n_base = max(1, round(size * BASE_SHARE))
    while True:
        order = rng.permutation(len(data))
        for start in range(0, len(order), 50 * size):
            group = order[start : start + 50 * size]
            group = group[np.argsort(data[group, -1], kind="stable")]
            lots = [group[i : i + size - n_base] for i in range(0, len(group), size - n_base)]
            rng.shuffle(lots)
            for lot in lots:
                yield np.concatenate([data[lot], base[rng.integers(len(base), size=n_base)]])


# --- Entraînement ---


def results_of(layers):
    """Un dossier par taille de modèle, pour ne pas mélanger les entraînements."""
    return RESULTS if layers == N_LAYERS else RESULTS / f"{layers}-couches"


@torch.no_grad()
def keep_best_layers(model, count, rows, device):
    """Ne garde que `count` couches : celles qui, ensemble, se trompent le moins."""
    layers, best = list(model.layers), (math.inf, ())
    for kept in itertools.combinations(range(len(layers)), count):
        model.layers = torch.nn.ModuleList(layers[i] for i in kept)
        parts = [loss_of(model, rows[i : i + 250], device).item() for i in range(0, len(rows), 250)]
        best = min(best, (sum(parts) / len(parts), kept))
    model.layers = torch.nn.ModuleList(layers[i] for i in best[1])
    print("Couches gardées :", ", ".join(str(i + 1) for i in best[1]), f"(erreur {best[0]:.2f})")


def loss_of(model, rows, device):
    rows = torch.from_numpy(rows).to(device, torch.int64)
    asked, length = rows[:, -2:-1], rows[:, -1:]
    tokens = rows[:, : int(length.max())]
    logits = model(tokens[:, :-1])
    place = torch.arange(1, tokens.shape[1], device=device)
    target = torch.where((place >= asked) & (place < length), tokens[:, 1:], -100)
    return F.cross_entropy(logits.float().flatten(0, 1), target.flatten(), ignore_index=-100)


def replace(path, write):
    """Écrit à côté puis renomme : une coupure ne peut pas abîmer le fichier."""
    temporary = path.with_name("temp-" + path.name)
    write(temporary)
    os.replace(temporary, path)


def keep_awake():
    """Empêche la mise en veille de Windows tant que le programme tourne."""
    if sys.platform == "win32":
        import ctypes

        ctypes.windll.kernel32.SetThreadExecutionState(0x80000000 | 0x00000001)


def train(args, device):
    data = exercises(args.exemples)
    base = np.stack([encode(*q) for q in read("bases.txt")[0]])
    control = control_questions()

    folder = results_of(args.couches)
    folder.mkdir(exist_ok=True)
    checkpoint, best_path = folder / "reprise.pt", folder / "weights.bin"

    model, header = load_weights(ORIGINAL)
    if checkpoint.exists():
        model = Model(args.couches)  # rempli plus bas
    model.to(device).train()
    if len(model.layers) > args.couches:
        keep_best_layers(model, args.couches, data[:1000], device)
    named = list(model.named_parameters())
    weights = [p for n, p in named if n.endswith("weight") and p.dim() == 2]
    norms = [p for n, p in named if n.endswith("weight") and p.dim() == 1]
    scales = [p for n, p in named if n.endswith("scale")]
    optimizer = torch.optim.AdamW(
        [
            {"params": weights, "weight_decay": 0.01, "factor": 1.0},
            {"params": norms, "weight_decay": 0.0, "factor": 1.0},
            # Une échelle vaut environ 0,02 et règle des centaines de poids.
            {"params": scales, "weight_decay": 0.0, "factor": 0.05},
        ],
        betas=(0.9, 0.98),
    )
    step, spent, best = 0, 0.0, -1
    if checkpoint.exists():
        state = torch.load(checkpoint, map_location=device, weights_only=True)
        model.load_state_dict(state["model"])
        optimizer.load_state_dict(state["optimizer"])
        step, spent, best = state["step"], state["spent"], state["best"]
        print(f"Reprise après {spent / 3600:.1f} h d'entraînement.")

    def save():
        state = {"model": model.state_dict(), "optimizer": optimizer.state_dict()}
        state |= {"step": step, "spent": spent, "best": best}
        replace(checkpoint, lambda path: torch.save(state, path))

    def check():
        """Note le modèle sur des exercices à part, et garde le meilleur."""
        nonlocal best
        good, _ = score(model, control)
        model.train()
        result = sum(good.values())
        if result >= best:
            best = result
            replace(best_path, lambda path: save_weights(model, header, path))
        details = ", ".join(f"{n} {c}" for n, c in good.items())
        print(f"  contrôle : {result}/{len(control)} ({details}), record {best}", flush=True)

    limit = args.heures * 3600
    stream = batches(data, base, args.lot, np.random.default_rng(step))
    shown = saved = checked = time.time()
    mean, seconds = None, time.time()
    try:
        while spent < limit:
            progress = spent / limit
            rate = args.vitesse * min(1, (step + 1) / 500)
            rate *= 0.02 + 0.98 * 0.5 * (1 + math.cos(math.pi * progress))
            for group in optimizer.param_groups:
                group["lr"] = rate * group["factor"]
            with torch.autocast(device, torch.bfloat16, enabled=device == "cuda"):
                loss = loss_of(model, next(stream), device)
            optimizer.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            optimizer.step()
            step += 1
            if step % 20 == 0:
                current = loss.item()
                if not math.isfinite(current):
                    raise RuntimeError("l'entraînement a divergé : relancez avec --vitesse 0.0003")
                mean = current if mean is None else 0.9 * mean + 0.1 * current
            now = time.time()
            spent, seconds = spent + now - seconds, now
            if step % 20 == 0 and now - shown > args.affichage:
                shown = now
                print(
                    f"{100 * spent / limit:5.1f} %  étape {step}  erreur {mean:.4f}  "
                    f"reste {(limit - spent) / 3600:.1f} h",
                    flush=True,
                )
            if now - checked > args.controle * 60:
                check()
                save()
                checked = saved = time.time()
            elif now - saved > 300:
                save()
                saved = time.time()
            seconds = max(seconds, checked, saved)
    except KeyboardInterrupt:
        save()
        print("\nArrêté et enregistré. Relancez la même commande pour continuer.")
        return False
    check()
    save()
    return True


def main():
    parser = argparse.ArgumentParser(description="Réentraîne le modèle de RustyMaths.")
    parser.add_argument("--heures", type=float, default=6, help="durée totale (6 par défaut)")
    parser.add_argument(
        "--couches", type=int, default=N_LAYERS, choices=range(1, N_LAYERS + 1), metavar="N",
        help="couches du modèle, 7 au plus (7 par défaut) ; chacune pèse 0,28 Mo",
    )  # fmt: skip
    parser.add_argument("--exemples", type=int, default=6_000_000, help="exercices à préparer")
    parser.add_argument("--lot", type=int, default=512, help="questions par étape ; à baisser si la mémoire manque")
    parser.add_argument("--vitesse", type=float, default=7e-4, help="taux d'apprentissage")
    parser.add_argument("--controle", type=float, default=15, help="minutes entre deux contrôles")
    parser.add_argument("--affichage", type=float, default=30, help="secondes entre deux lignes")
    parser.add_argument("--processeur", action="store_true", help="sans carte graphique (très lent)")
    args = parser.parse_args()

    if not torch.cuda.is_available() and not args.processeur:
        sys.exit("Carte graphique NVIDIA introuvable. Mettez son pilote à jour, puis relancez installer.bat.")
    device = "cpu" if args.processeur else "cuda"
    if device == "cuda":
        print("Carte graphique :", torch.cuda.get_device_name())
        torch.backends.cuda.matmul.allow_tf32 = True
    torch.manual_seed(0)
    RESULTS.mkdir(exist_ok=True)
    keep_awake()
    if not train(args, device):
        return

    print("\nModèle actuel de l'application :")
    before, _ = full_score(load_weights(ORIGINAL)[0].to(device))
    show_scores(before)
    print("\nNouveau modèle :")
    path = results_of(args.couches) / "weights.bin"
    after, _ = full_score(load_weights(path)[0].to(device))
    show_scores(after)
    old_size, new_size = ORIGINAL.stat().st_size, path.stat().st_size
    print(f"\nGrand test : {total(before)} avant, {total(after)} maintenant.")
    print(f"Taille du fichier : {old_size} octets avant, {new_size} maintenant.")
    print("Nouveau modèle :", path)


if __name__ == "__main__":
    main()
