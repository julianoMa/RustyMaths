"""Le modèle de ia/src/model.rs en PyTorch, avec les mêmes arrondis.

Les poids restent en virgule flottante pendant l'entraînement, mais chaque calcul
utilise leur version arrondie en 3 ou 4 bits : le modèle apprend donc avec la
précision qu'il aura sur la calculatrice.
"""
import math
import struct

import numpy as np
import torch
import torch.nn.functional as F
from torch import nn

from vocabulaire import EOS, MAX_LEN, OUTPUT_END, PAD, VOCAB_SIZE

DIM, N_LAYERS, N_HEADS, HIDDEN_DIM = 256, 7, 8, 512
HEAD_DIM = DIM // N_HEADS
NORM_EPS = 1e-6
# Octets du fichier de poids : une couche, puis tout le reste.
LAYER_BYTES = 282137
OTHER_BYTES = 11413


def round_ste(x):
    """Arrondi dont le gradient est celui de l'identité."""
    return x + (x.round() - x).detach()


def half_ste(x):
    """Passage en demi-précision, le format du fichier."""
    return x + (x.detach().half().float() - x.detach())


class QuantLinear(nn.Module):
    """Matrice arrondie sur `bits` bits, avec une échelle apprise, par ligne ou globale."""

    def __init__(self, rows, cols, bits, per_row):
        super().__init__()
        self.bits, self.per_row = bits, per_row
        self.low, self.high = -(1 << bits - 1), (1 << bits - 1) - 1
        self.weight = nn.Parameter(torch.randn(rows, cols) * 0.02)
        self.scale = nn.Parameter(torch.full((rows if per_row else 1, 1), 0.01))

    def step(self):
        scale = self.scale.clamp(min=1e-5)
        return half_ste(scale) if self.per_row else scale

    def quantized(self):
        # Gradient de l'échelle réduit selon le nombre de poids qu'elle règle (LSQ).
        step = self.step()
        n = self.weight.shape[1] * (1 if self.per_row else self.weight.shape[0])
        g = 1 / math.sqrt(n * self.high)
        step = step.detach() + (step - step.detach()) * g
        return round_ste((self.weight / step).clamp(self.low, self.high)) * step

    def levels(self):
        return (self.weight / self.step()).clamp(self.low, self.high).round().to(torch.int64)

    def forward(self, x):
        return F.linear(x, self.quantized())


class RmsNorm(nn.Module):
    def __init__(self):
        super().__init__()
        self.weight = nn.Parameter(torch.ones(DIM))

    def forward(self, x):
        return x * torch.rsqrt(x.pow(2).mean(-1, keepdim=True) + NORM_EPS) * half_ste(self.weight)


def quantize_kv(x):
    """Cache K/V en 4 bits : une échelle par tête et par token."""
    with torch.no_grad():
        largest = x.abs().amax(-1, keepdim=True).clamp(min=1e-6)
        rounded = torch.trunc(x * (7 / largest) + torch.where(x >= 0, 0.5, -0.5))
        value = rounded * (largest / 7).half().float()
    return x + (value - x).detach()


class Layer(nn.Module):
    def __init__(self):
        super().__init__()
        self.attn_norm = RmsNorm()
        self.qkv = QuantLinear(3 * DIM, DIM, 4, False)
        self.attn_out = QuantLinear(DIM, DIM, 4, False)
        self.ffn_norm = RmsNorm()
        self.gate = QuantLinear(HIDDEN_DIM, DIM, 3, True)
        self.up = QuantLinear(HIDDEN_DIM, DIM, 3, True)
        self.down = QuantLinear(DIM, HIDDEN_DIM, 3, True)

    def forward(self, x, rope):
        b, t, _ = x.shape
        qkv = self.qkv(self.attn_norm(x)).float().view(b, t, 3, N_HEADS, HEAD_DIM)
        q, k, v = qkv.permute(2, 0, 3, 1, 4)
        q, k, v = rotate(q, rope), quantize_kv(rotate(k, rope)), quantize_kv(v)
        a = F.scaled_dot_product_attention(q, k, v, is_causal=True)
        x = x + self.attn_out(a.transpose(1, 2).reshape(b, t, DIM))
        y = self.ffn_norm(x)
        return x + self.down(F.silu(self.gate(y)) * self.up(y))


def rotate(x, rope):
    """Tourne chaque paire (i, i + 16) d'une tête."""
    cos, sin = rope
    a, b = x.chunk(2, -1)
    return torch.cat([a * cos - b * sin, a * sin + b * cos], -1)


class Model(nn.Module):
    def __init__(self, n_layers=N_LAYERS):
        super().__init__()
        self.embed = QuantLinear(VOCAB_SIZE, DIM, 4, False)
        self.layers = nn.ModuleList(Layer() for _ in range(n_layers))
        self.final_norm = RmsNorm()
        angle = torch.arange(MAX_LEN)[:, None] / 10000 ** (torch.arange(0, HEAD_DIM, 2) / HEAD_DIM)
        self.register_buffer("cos", angle.cos(), persistent=False)
        self.register_buffer("sin", angle.sin(), persistent=False)

    def forward(self, tokens):
        t = tokens.shape[1]
        embed = self.embed.quantized()
        x = F.embedding(tokens, embed)
        for layer in self.layers:
            x = layer(x, (self.cos[:t], self.sin[:t]))
        return F.linear(self.final_norm(x), embed)

    @torch.no_grad()
    def answer(self, prompts, batch=256):
        """Réponse la plus probable à chaque question ; `None` si elle est trop longue."""
        device = self.cos.device
        answers = [None] * len(prompts)
        order = sorted(range(len(prompts)), key=lambda i: len(prompts[i]))
        for start in range(0, len(order), batch):
            rows = order[start : start + batch]
            tokens = torch.full((len(rows), MAX_LEN), PAD, device=device)
            for r, i in enumerate(rows):
                tokens[r, : len(prompts[i])] = torch.tensor(prompts[i], device=device)
            begin = torch.tensor([len(prompts[i]) for i in rows], device=device)
            done = torch.zeros(len(rows), dtype=torch.bool, device=device)
            length = begin.clone()
            for t in range(int(begin.min()), MAX_LEN + 1):
                live = (length == t) & ~done
                if live.any():
                    logits = self(tokens[live, :t])[:, -1].float()
                    token = logits.argmax(-1)
                    end = (token == EOS) | (token == OUTPUT_END)
                    index = live.nonzero()[:, 0]
                    done[index[end]] = True
                    if t < MAX_LEN:
                        tokens[index[~end], t] = token[~end]
                        length[index[~end]] += 1
                if done.all():
                    break
            for r, i in enumerate(rows):
                if done[r]:
                    answers[i] = tokens[r, begin[r] : length[r]].tolist()
        return answers


# --- Fichier de poids "MLM4" ---


def _matrices(model):
    """Les matrices et les normes, dans l'ordre du fichier."""
    yield model.embed
    for layer in model.layers:
        yield from (layer.attn_norm, layer.qkv, layer.attn_out)
        yield from (layer.ffn_norm, layer.gate, layer.up, layer.down)
    yield model.final_norm


def load_weights(path):
    """Lit un weights.bin, quel que soit son nombre de couches.

    Renvoie le modèle et l'en-tête, à garder tel quel.
    """
    with open(path, "rb") as file:
        data = file.read()
    if data[:4] != b"MLM4":
        raise ValueError(f"{path} n'est pas un fichier de poids MLM4")
    model, at = Model(max(1, (len(data) - OTHER_BYTES) // LAYER_BYTES)), 16

    def take(n):
        nonlocal at
        at += n
        if at > len(data):
            raise ValueError(f"{path} est tronqué")
        return data[at - n : at]

    with torch.no_grad():
        for m in _matrices(model):
            if isinstance(m, RmsNorm):
                m.weight.copy_(torch.from_numpy(np.frombuffer(take(2 * DIM), "<f2").astype("f4")))
                continue
            rows, cols = m.weight.shape
            if take(1)[0] != m.bits:
                raise ValueError(f"{path} : nombre de bits inattendu")
            if m.per_row:
                if struct.unpack("<HH", take(4)) != (rows, cols):
                    raise ValueError(f"{path} : dimensions inattendues")
                scale = np.frombuffer(take(2 * rows), "<f2").astype("f4")
            else:
                scale = np.frombuffer(take(4), "<f4")
            packed = np.frombuffer(take(rows * cols * m.bits // 8), np.uint8)
            bits = np.unpackbits(packed, bitorder="little").reshape(rows, cols, m.bits)
            levels = bits @ (1 << np.arange(m.bits)) + m.low
            m.scale.copy_(torch.from_numpy(scale.copy())[:, None])
            m.weight.copy_(torch.from_numpy(levels.astype("f4")) * m.scale)
    if at != len(data):
        raise ValueError(f"{path} est trop long")
    return model, data[:16]


def save_weights(model, header, path):
    """Écrit un weights.bin, dont la taille ne dépend que du nombre de couches."""
    out = bytearray(header)
    with torch.no_grad():
        for m in _matrices(model):
            if isinstance(m, RmsNorm):
                out += m.weight.cpu().numpy().astype("<f2").tobytes()
                continue
            rows, cols = m.weight.shape
            out.append(m.bits)
            step = m.step().cpu().numpy()
            if m.per_row:
                out += struct.pack("<HH", rows, cols) + step.astype("<f2").tobytes()
            else:
                out += step.astype("<f4").tobytes()
            levels = m.levels().cpu().numpy() - m.low
            bits = (levels[..., None] >> np.arange(m.bits)) & 1
            out += np.packbits(bits.astype(np.uint8), bitorder="little").tobytes()
    with open(path, "wb") as file:
        file.write(out)
