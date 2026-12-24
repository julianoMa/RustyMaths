//! Valeur approchée d'une intégrale entre deux nombres.
use super::mistake::Mistake;
use super::{abs, add_inside, between, Error, Point, Points, Workspace};
use crate::expr::{Id, Node};
use crate::label::rounded;
use crate::num::Num;
use crate::text::Text;

/// Points et poids de Gauss-Kronrod sur [-1, 1], du bord au centre. Un point sur deux, à
/// partir du deuxième, est aussi un point de Gauss.
#[rustfmt::skip]
const NODES: [f64; 8] = [
    0.991_455_371_120_812_6, 0.949_107_912_342_758_5, 0.864_864_423_359_769_1,
    0.741_531_185_599_394_4, 0.586_087_235_467_691_1, 0.405_845_151_377_397_2,
    0.207_784_955_007_898_47, 0.0,
];
#[rustfmt::skip]
const KRONROD: [f64; 8] = [
    0.022_935_322_010_529_224, 0.063_092_092_629_978_55, 0.104_790_010_322_250_18,
    0.140_653_259_715_525_92, 0.169_004_726_639_267_9, 0.190_350_578_064_785_4,
    0.204_432_940_075_298_9, 0.209_482_141_084_727_82,
];
#[rustfmt::skip]
const GAUSS: [f64; 4] = [
    0.129_484_966_168_869_7, 0.279_705_391_489_276_64, 0.381_830_050_505_118_93,
    0.417_959_183_673_469_4,
];

/// Morceaux calculés au plus, en deux passages.
const MAX_PIECES: usize = 1500;
/// Écart accepté sur un morceau, par rapport à l'intégrale de |f|.
const PIECE_GAP: f64 = 1e-11;
/// Erreur relative qui laisse justes les chiffres affichés.
const PRECISE: f64 = 1e-8;

/// Intégrale sur un morceau, puis sur tous.
#[derive(Clone, Copy, Default)]
struct Area {
    value: f64,
    /// Intégrale de |f|.
    size: f64,
    /// Écart entre les deux formules, bien plus grand que l'erreur.
    gap: f64,
    /// Erreur sur les valeurs de f.
    noise: f64,
}

impl Workspace {
    /// La faute dans des bornes comme `0,1`. Elles sont finies, et dans n'importe quel ordre.
    pub fn bounds_mistake(&mut self, text: &[u8]) -> Option<Mistake> {
        let Some(comma) = text.iter().position(|&c| c == b',') else {
            let message = "Il manque la virgule et l'autre borne";
            let at = text.len();
            return self.number_mistake(text).or(Some(Mistake { at, message }));
        };
        self.number_mistake(&text[..comma]).or_else(|| {
            let Mistake { at, message } = self.number_mistake(&text[comma + 1..])?;
            Some(Mistake { at: comma + 1 + at, message })
        })
    }

    /// Valeur approchée de l'intégrale de `expr` entre les bornes `a,b`. Une erreur si f
    /// n'est pas définie sur tout l'intervalle : les fonctions qu'on peut écrire sont
    /// continues là où elles sont définies. La mémoire doit venir d'être initialisée.
    #[inline(never)]
    pub fn integral(&mut self, expr: &[u8], bounds: &[u8]) -> Result<Text<16>, Error> {
        let f = self.exprs.parse(expr).map_err(|_| Error::Syntax)?;
        let comma = bounds.iter().position(|&c| c == b',').ok_or(Error::Interval)?;
        let (a, b) = (self.bound(&bounds[..comma])?, self.bound(&bounds[comma + 1..])?);
        if a.x.is_infinite() || b.x.is_infinite() {
            return Err(Error::Interval);
        }
        let (lo, hi) = if a.x <= b.x { (a, b) } else { (b, a) };

        let mut points = Points::new();
        self.breaks(f, lo, hi, &mut points)?;
        self.check_size()?;
        for &p in points.as_slice().iter().chain([&lo, &hi]) {
            if !self.exprs.eval(f, p.num()).is_defined() {
                return Err(Error::Gap);
            }
        }
        self.peaks(f, lo, hi, &mut points)?;

        // Un premier passage donne l'ordre de grandeur, le second la précision.
        let size = self.sweep(f, lo.x, hi.x, &points, f64::INFINITY)?.size;
        let area = self.sweep(f, lo.x, hi.x, &points, PIECE_GAP * size)?;
        let error = area.gap + area.noise;
        let value = if a.x <= b.x { area.value } else { -area.value };
        if error <= PRECISE * abs(value) {
            Ok(rounded(value))
        } else if abs(value) <= error && error <= PRECISE * area.size {
            // Les parties positives et négatives se compensent.
            Ok(rounded(0.0))
        } else {
            Err(Error::Imprecise)
        }
    }

    /// Ajoute les sommets de `exp(u)`, si étroits qu'on pourrait passer à côté, quand u est
    /// un polynôme.
    fn peaks(&mut self, f: Id, lo: Point, hi: Point, out: &mut Points) -> Result<(), Error> {
        let set = self.exprs.reachable(f);
        for id in (0..=f).filter(|&id| set.contains(id)) {
            let Node::Exp(u) = self.exprs.node(id) else { continue };
            if self.exprs.polynomial(u).is_some() {
                let slope = self.exprs.derive(u);
                self.zeros(slope, lo, hi, out)?;
            }
        }
        // 0 aussi est souvent un point remarquable.
        add_inside(Point { x: 0.0, err: 0.0 }, lo, hi, out)?;
        self.check_size()
    }

    /// Additionne les morceaux de [lo, hi], coupés en deux tant que l'écart dépasse `limit`.
    #[inline(never)]
    fn sweep(
        &mut self,
        f: Id,
        lo: f64,
        hi: f64,
        points: &Points,
        limit: f64,
    ) -> Result<Area, Error> {
        let mut total = Area::default();
        let (mut start, mut count) = (lo, 0);
        let ends = points.as_slice().iter().map(|p| p.x).chain([hi]);
        for end in ends {
            // Les fins des morceaux en attente, de la plus lointaine à la plus proche.
            let (mut waiting, mut len) = ([end; 64], 1);
            while len > 0 {
                let (a, b) = (start, waiting[len - 1]);
                let middle = between(a, b).filter(|_| len < waiting.len());
                // Des morceaux plus fins près des points remarquables et des bornes.
                let points = points.as_slice().iter().map(|p| p.x).chain([lo, hi]);
                let near = points.map(|x| (a - x).max(x - b).max(0.0));
                let near = near.fold(f64::INFINITY, f64::min);
                if let Some(middle) = middle.filter(|_| b - a > near.max(0.5)) {
                    waiting[len] = middle;
                    len += 1;
                    continue;
                }
                count += 1;
                if count > MAX_PIECES {
                    return Err(Error::Imprecise);
                }
                let area = self.piece(f, a, b)?;
                if let Some(middle) = middle.filter(|_| area.gap > limit.max(2.0 * area.noise)) {
                    waiting[len] = middle;
                    len += 1;
                    continue;
                }
                total.value += area.value;
                total.size += area.size;
                total.gap += area.gap;
                total.noise += area.noise;
                start = b;
                len -= 1;
            }
        }
        Ok(total)
    }

    fn piece(&mut self, f: Id, a: f64, b: f64) -> Result<Area, Error> {
        let (middle, half) = (a + (b - a) / 2.0, (b - a) / 2.0);
        let (mut area, mut gauss) = (Area::default(), 0.0);
        for i in 0..NODES.len() {
            for side in [-1.0, 1.0] {
                if i == NODES.len() - 1 && side > 0.0 {
                    break;
                }
                let y = self.exprs.eval(f, Num::new(middle + side * half * NODES[i], 0.0));
                if !y.is_defined() {
                    return Err(Error::Gap);
                }
                if !y.is_known() || !y.value().is_finite() {
                    return Err(Error::Imprecise);
                }
                let weight = half * KRONROD[i];
                area.value += weight * y.value();
                area.size += weight * abs(y.value());
                area.noise += weight * y.error();
                if i % 2 == 1 {
                    gauss += half * GAUSS[i / 2] * y.value();
                }
            }
        }
        area.gap = abs(area.value - gauss);
        // L'arrondi des additions.
        area.noise += 4e-16 * area.size;
        Ok(area)
    }
}
