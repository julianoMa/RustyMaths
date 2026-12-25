//! Petit transformer (RMSNorm, RoPE, SwiGLU) quantifié en int4/int3, avec un
//! cache KV en int4.
//!
//! L'ordre des opérations flottantes suit celui de l'original : le changer
//! modifie les arrondis, donc parfois la réponse.
use crate::math::{self, f16_to_f32, f32_to_f16};

const VOCAB_SIZE: usize = 85;
/// Tokens qui terminent une réponse.
pub const EOS: u8 = 2;
pub const OUTPUT_END: u8 = 77;
const DIM: usize = 256;
const N_LAYERS: usize = 4;
const N_HEADS: usize = 8;
const HEAD_DIM: usize = DIM / N_HEADS;
const HALF_HEAD: usize = HEAD_DIM / 2;
const HIDDEN_DIM: usize = 512;
/// Positions gardées dans le cache KV.
const KV_LEN: usize = 71;
const MAX_PROMPT: usize = 51;
/// Nombre maximal de tokens générés.
pub const MAX_NEW: usize = 64;
const NORM_EPS: f32 = 1e-6;

/// Le fichier de poids est tronqué ou n'a pas le format attendu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidWeights;

/// Pourquoi il n'y a pas de réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// La question est trop longue ou invalide, ou la réponse ne tient pas dans `out`.
    TooLong,
    /// Arrêtée à la demande de l'appelant.
    Stopped,
}

/// Avance dans le fichier de poids en vérifiant les longueurs.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], InvalidWeights> {
        let (head, tail) = self.0.split_at_checked(n).ok_or(InvalidWeights)?;
        self.0 = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], InvalidWeights> {
        Ok(self.take(N)?.try_into().unwrap_or([0; N]))
    }

    fn expect(&mut self, bytes: &[u8]) -> Result<(), InvalidWeights> {
        if self.take(bytes.len())? == bytes {
            Ok(())
        } else {
            Err(InvalidWeights)
        }
    }
}

/// Facteurs d'une RMSNorm, en demi-précision.
struct RmsNorm<'a>(&'a [u8]);

impl<'a> RmsNorm<'a> {
    fn read(r: &mut Reader<'a>) -> Result<Self, InvalidWeights> {
        Ok(Self(r.take(DIM * 2)?))
    }

    fn apply(&self, input: &[f32; DIM], out: &mut [f32; DIM]) {
        let mut sum = 0.0;
        for x in input {
            sum += x * x;
        }
        let inv = 1.0 / math::sqrt(sum / DIM as f32 + NORM_EPS);
        for ((o, x), w) in out.iter_mut().zip(input).zip(self.0.chunks_exact(2)) {
            *o = x * inv * f16_at(w);
        }
    }
}

fn f16_at(bytes: &[u8]) -> f32 {
    f16_to_f32(u16::from_le_bytes([bytes[0], bytes[1]]))
}

/// Matrice int4 à `DIM` colonnes : une échelle globale, 2 valeurs par octet,
/// zéro = 8.
struct MatInt4<'a> {
    data: &'a [u8],
    scale: f32,
}

impl<'a> MatInt4<'a> {
    fn read(r: &mut Reader<'a>, rows: usize) -> Result<Self, InvalidWeights> {
        r.expect(&[4])?; // nombre de bits
        let scale = f32::from_le_bytes(r.array()?);
        Ok(Self { data: r.take(rows * DIM / 2)?, scale })
    }

    /// Valeurs d'une ligne, mises à l'échelle.
    fn row(&self, row: usize, out: &mut [f32; DIM]) {
        let bytes = &self.data[row * DIM / 2..][..DIM / 2];
        for (o, &b) in out.chunks_exact_mut(2).zip(bytes) {
            o[0] = (b as i32 % 16 - 8) as f32 * self.scale;
            o[1] = (b as i32 / 16 - 8) as f32 * self.scale;
        }
    }

    /// Produit à partir de la ligne `first` ; `out` donne le nombre de lignes.
    fn mul(&self, first: usize, input: &[f32; DIM], out: &mut [f32]) {
        let scale = self.scale;
        let rows = self.data[first * DIM / 2..].chunks_exact(DIM / 2);
        for (o, row) in out.iter_mut().zip(rows) {
            let mut acc = 0.0;
            for (&b, x) in row.iter().zip(input.chunks_exact(2)) {
                acc += ((b & 15) as i32 - 8) as f32 * x[0] * scale
                    + ((b >> 4) as i32 - 8) as f32 * x[1] * scale;
            }
            *o = acc;
        }
    }
}

/// Matrice int3 : une échelle fp16 par ligne, 8 valeurs dans 3 octets, zéro = 4.
struct MatInt3<'a> {
    scales: &'a [u8],
    data: &'a [u8],
    cols: usize,
}

impl<'a> MatInt3<'a> {
    fn read(r: &mut Reader<'a>, rows: usize, cols: usize) -> Result<Self, InvalidWeights> {
        r.expect(&[3])?; // nombre de bits
        r.expect(&(rows as u16).to_le_bytes())?;
        r.expect(&(cols as u16).to_le_bytes())?;
        Ok(Self { scales: r.take(rows * 2)?, data: r.take(rows * cols * 3 / 8)?, cols })
    }

    /// Appelle `f(sortie, produit)` pour chaque ligne.
    #[inline(always)]
    fn mul(&self, input: &[f32], out: &mut [f32], f: impl Fn(&mut f32, f32)) {
        let rows = self.data.chunks_exact(self.cols * 3 / 8);
        for ((o, row), scale) in out.iter_mut().zip(rows).zip(self.scales.chunks_exact(2)) {
            let s = f16_at(scale);
            let mut acc = 0.0;
            for (b, x) in row.chunks_exact(3).zip(input.chunks_exact(8)) {
                let bits = u32::from_le_bytes([b[0], b[1], b[2], 0]);
                let w = |i: u32| ((bits >> (3 * i) & 7) as i32 - 4) as f32;
                acc += w(0) * x[0] * s
                    + w(1) * x[1] * s
                    + w(2) * x[2] * s
                    + w(3) * x[3] * s
                    + w(4) * x[4] * s
                    + w(5) * x[5] * s
                    + w(6) * x[6] * s
                    + w(7) * x[7] * s;
            }
            f(o, acc);
        }
    }
}

struct Layer<'a> {
    attn_norm: RmsNorm<'a>,
    qkv: MatInt4<'a>,
    attn_out: MatInt4<'a>,
    ffn_norm: RmsNorm<'a>,
    gate: MatInt3<'a>,
    up: MatInt3<'a>,
    down: MatInt3<'a>,
}

impl<'a> Layer<'a> {
    fn read(r: &mut Reader<'a>) -> Result<Self, InvalidWeights> {
        Ok(Self {
            attn_norm: RmsNorm::read(r)?,
            qkv: MatInt4::read(r, 3 * DIM)?,
            attn_out: MatInt4::read(r, DIM)?,
            ffn_norm: RmsNorm::read(r)?,
            gate: MatInt3::read(r, HIDDEN_DIM, DIM)?,
            up: MatInt3::read(r, HIDDEN_DIM, DIM)?,
            down: MatInt3::read(r, DIM, HIDDEN_DIM)?,
        })
    }
}

/// Vecteur K ou V d'une tête : valeurs int4, zéro = 7.
#[derive(Clone, Copy)]
struct KvEntry {
    scale: u16, // fp16
    q: [u8; HALF_HEAD],
}

impl KvEntry {
    const ZERO: Self = Self { scale: 0, q: [0; HALF_HEAD] };

    fn new(src: &[f32]) -> Self {
        let mut max = 1e-6;
        for x in src {
            let a = x.abs();
            if a > max {
                max = a;
            }
        }
        let inv = 7.0 / max;
        let quantize = |x: f32| {
            let v = x * inv;
            ((v + if v >= 0.0 { 0.5 } else { -0.5 }) as i32 + 7) as u8
        };
        let mut q = [0; HALF_HEAD];
        for (b, x) in q.iter_mut().zip(src.chunks_exact(2)) {
            *b = quantize(x[0]) | quantize(x[1]) << 4;
        }
        Self { scale: f32_to_f16(max / 7.0), q }
    }

    /// Les valeurs, avant multiplication par l'échelle.
    #[inline(always)]
    fn pairs(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.q.iter().map(|&b| [((b & 15) as i32 - 7) as f32, ((b >> 4) as i32 - 7) as f32])
    }
}

#[derive(Clone, Copy)]
struct KvLayer {
    k: [[KvEntry; N_HEADS]; KV_LEN],
    v: [[KvEntry; N_HEADS]; KV_LEN],
}

/// Mémoire de travail (environ 89 Ko) : à placer en statique, pas sur la pile.
pub struct State {
    kv: [KvLayer; N_LAYERS],
    /// Vecteur courant, puis sortie normalisée du dernier token.
    x: [f32; DIM],
    normed: [f32; DIM],
    qkv: [[f32; DIM]; 3],
    hidden: [f32; HIDDEN_DIM],
}

impl State {
    pub const fn new() -> Self {
        const KV: [[KvEntry; N_HEADS]; KV_LEN] = [[KvEntry::ZERO; N_HEADS]; KV_LEN];
        Self {
            kv: [KvLayer { k: KV, v: KV }; N_LAYERS],
            x: [0.0; DIM],
            normed: [0.0; DIM],
            qkv: [[0.0; DIM]; 3],
            hidden: [0.0; HIDDEN_DIM],
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

/// Emplacement d'un token pendant la génération.
struct Position {
    /// Position réelle, pour RoPE.
    index: usize,
    /// Case du cache KV à écrire.
    slot: usize,
    /// Nombre de cases du cache à regarder.
    n_valid: usize,
    /// Le token suivant dépend de la sortie ; sinon, seul le cache compte.
    needs_output: bool,
}

/// Le modèle ne fait que pointer dans les poids, qui restent en mémoire flash.
pub struct Model<'a> {
    embed: MatInt4<'a>,
    layers: [Layer<'a>; N_LAYERS],
    final_norm: RmsNorm<'a>,
}

impl<'a> Model<'a> {
    /// Lit un fichier de poids "MLM4". Son en-tête, gardé de l'original, annonce
    /// un autre nombre de couches : seules la signature et la longueur comptent.
    pub fn load(weights: &'a [u8]) -> Result<Self, InvalidWeights> {
        let r = &mut Reader(weights);
        r.expect(b"MLM4")?;
        r.take(12)?;
        let model = Self {
            embed: MatInt4::read(r, VOCAB_SIZE)?,
            layers: [
                Layer::read(r)?,
                Layer::read(r)?,
                Layer::read(r)?,
                Layer::read(r)?,
            ],
            final_norm: RmsNorm::read(r)?,
        };
        // Des octets en trop trahissent un modèle qui a plus de couches.
        r.0.is_empty().then_some(model).ok_or(InvalidWeights)
    }

    /// Génération gloutonne. Renvoie le nombre de tokens écrits dans `out`. `stop` est
    /// appelée souvent, et arrête tout dès qu'elle est vraie.
    pub fn generate(
        &self,
        state: &mut State,
        prompt: &[u8],
        out: &mut [u8],
        stop: fn() -> bool,
    ) -> Result<usize, Failure> {
        if prompt.len() > MAX_PROMPT || prompt.iter().any(|&t| t as usize >= VOCAB_SIZE) {
            return Err(Failure::TooLong);
        }
        for (i, &token) in prompt.iter().enumerate() {
            let needs_output = i + 1 == prompt.len();
            let pos = Position { index: i, slot: i, n_valid: i + 1, needs_output };
            self.forward(state, token, pos, stop)?;
        }

        // Le prompt reste en cache, le reste sert de fenêtre glissante.
        let window = KV_LEN - prompt.len();
        for (i, o) in out.iter_mut().enumerate() {
            let token = self.most_likely(&state.x);
            if token == EOS || token == OUTPUT_END {
                return Ok(i);
            }
            *o = token;
            let index = prompt.len() + i;
            let slot = prompt.len() + i % window;
            let n_valid = KV_LEN.min(index + 1);
            let pos = Position { index, slot, n_valid, needs_output: true };
            self.forward(state, token, pos, stop)?;
        }
        Err(Failure::TooLong)
    }

    /// Passe un token dans le réseau ; le résultat, s'il sert, reste dans `state.x`.
    fn forward(
        &self,
        state: &mut State,
        token: u8,
        pos: Position,
        stop: fn() -> bool,
    ) -> Result<(), Failure> {
        let State { kv, x, normed, qkv, hidden } = state;
        let mut rope = [(0.0, 0.0); HALF_HEAD];
        for (i, r) in rope.iter_mut().enumerate() {
            let exponent = (2 * i) as f32 / HEAD_DIM as f32;
            *r = math::sin_cos(pos.index as f32 / math::pow(10000.0, exponent));
        }

        self.embed.row(token as usize, x);
        for (i, (layer, kv)) in self.layers.iter().zip(kv).enumerate() {
            if stop() {
                return Err(Failure::Stopped);
            }
            let mut delta = [0.0; DIM];

            layer.attn_norm.apply(x, normed);
            let [q, k, v] = qkv;
            layer.qkv.mul(DIM, normed, k);
            layer.qkv.mul(2 * DIM, normed, v);
            remember(kv, k, v, &rope, pos.slot);
            if i + 1 == N_LAYERS && !pos.needs_output {
                return Ok(());
            }
            layer.qkv.mul(0, normed, q);
            attention(kv, q, &rope, pos.n_valid, normed);
            layer.attn_out.mul(0, normed, &mut delta);
            add(x, &delta);
            // Deux fois par couche, pour réagir vite à une touche.
            if stop() {
                return Err(Failure::Stopped);
            }

            layer.ffn_norm.apply(x, normed);
            layer.gate.mul(normed, hidden, |o, y| *o = y);
            layer.up.mul(normed, hidden, |o, y| {
                let g = *o; // silu(g) * y
                *o = y * (g / (1.0 + math::exp(-g)));
            });
            layer.down.mul(hidden, &mut delta, |o, y| *o = y);
            add(x, &delta);
        }
        normed.copy_from_slice(x);
        self.final_norm.apply(normed, x);
        Ok(())
    }

    /// Projection sur les embeddings (poids partagés), puis argmax.
    fn most_likely(&self, x: &[f32; DIM]) -> u8 {
        let mut row = [0.0; DIM];
        let (mut best, mut best_score) = (0, -1e30);
        for token in 0..VOCAB_SIZE {
            self.embed.row(token, &mut row);
            let mut score = 0.0;
            for (a, b) in x.iter().zip(&row) {
                score += a * b;
            }
            if score > best_score {
                (best, best_score) = (token as u8, score);
            }
        }
        best
    }
}

fn add(x: &mut [f32; DIM], delta: &[f32; DIM]) {
    for (x, d) in x.iter_mut().zip(delta) {
        *x += d;
    }
}

/// Encodage de position : tourne chaque paire (i, i + 16) d'une tête.
fn rotate(head: &mut [f32], rope: &[(f32, f32); HALF_HEAD]) {
    let (lo, hi) = head.split_at_mut(HALF_HEAD);
    for ((a, b), &(s, c)) in lo.iter_mut().zip(hi).zip(rope) {
        (*a, *b) = (*a * c - *b * s, *a * s + *b * c);
    }
}

/// Range K et V du token dans la case `slot` du cache.
fn remember(
    kv: &mut KvLayer,
    k: &mut [f32; DIM],
    v: &[f32; DIM],
    rope: &[(f32, f32); HALF_HEAD],
    slot: usize,
) {
    let heads = k.chunks_exact_mut(HEAD_DIM).zip(v.chunks_exact(HEAD_DIM));
    for (h, (k, v)) in heads.enumerate() {
        rotate(k, rope);
        kv.k[slot][h] = KvEntry::new(k);
        kv.v[slot][h] = KvEntry::new(v);
    }
}

/// Écrit l'attention de chaque tête sur les `n_valid` premières cases du cache.
fn attention(
    kv: &KvLayer,
    q: &mut [f32; DIM],
    rope: &[(f32, f32); HALF_HEAD],
    n_valid: usize,
    out: &mut [f32; DIM],
) {
    let heads = q.chunks_exact_mut(HEAD_DIM).zip(out.chunks_exact_mut(HEAD_DIM));
    let inv_sqrt = 1.0 / math::sqrt(HEAD_DIM as f32);

    for (h, (q, out)) in heads.enumerate() {
        rotate(q, rope);
        let mut weights = [0.0; KV_LEN];
        let weights = &mut weights[..n_valid];
        for (w, heads) in weights.iter_mut().zip(&kv.k) {
            let key = &heads[h];
            let mut dot = 0.0;
            for (k, q) in key.pairs().zip(q.chunks_exact(2)) {
                dot += k[0] * q[0];
                dot += k[1] * q[1];
            }
            *w = dot * f16_to_f32(key.scale) * inv_sqrt;
        }
        softmax(weights);

        out.fill(0.0);
        for (w, heads) in weights.iter().zip(&kv.v) {
            let value = &heads[h];
            let w = w * f16_to_f32(value.scale);
            for (o, v) in out.chunks_exact_mut(2).zip(value.pairs()) {
                o[0] += v[0] * w;
                o[1] += v[1] * w;
            }
        }
    }
}

fn softmax(x: &mut [f32]) {
    let mut max = f32::NEG_INFINITY;
    for &v in x.iter() {
        if v > max {
            max = v;
        }
    }
    let mut sum = 0.0;
    for v in x.iter_mut() {
        *v = math::exp(*v - max);
        sum += *v;
    }
    let inv = 1.0 / sum;
    for v in x {
        *v *= inv;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static WEIGHTS: &[u8] = include_bytes!("../../assets/weights.bin");

    #[test]
    fn poids() {
        assert!(Model::load(WEIGHTS).is_ok());
        assert!(Model::load(&WEIGHTS[..WEIGHTS.len() - 1]).is_err());
        assert!(Model::load(b"MLM3").is_err());
    }
}
