//! Nombre flottant accompagné d'une borne d'erreur et d'un exposant étendu.
//!
//! La borne dit quand un signe est certain et quand une valeur peut être nulle ;
//! l'exposant étendu évite que `exp(1000)` ou `exp(-1000)` ne débordent.
use core::f64::consts::{LN_2, LOG2_E};

/// Erreur relative d'une opération sur f64 (arrondi compris).
const EPS: f32 = 1.2e-16;
const MAX_EXPONENT: i64 = 1 << 58;

/// `(m ± err) * 2^e`, avec `1 <= |m| < 2` ou `m == 0`.
///
/// `err` infini : valeur inconnue. `err` NaN : expression non définie.
#[derive(Clone, Copy, Debug)]
pub struct Num {
    m: f64,
    e: i64,
    err: f32,
}

/// 2^e, ramené à 0 ou à l'infini hors des bornes des f64.
fn pow2(e: i64) -> f64 {
    match e {
        ..=-1023 => 0.0,
        -1022..=1023 => f64::from_bits(((e + 1023) as u64) << 52),
        _ => f64::INFINITY,
    }
}

// Des méthodes plutôt que des opérateurs : chacune propage l'erreur.
#[allow(clippy::should_implement_trait)]
impl Num {
    pub const ZERO: Self = Self { m: 0.0, e: 0, err: 0.0 };
    pub const ONE: Self = Self { m: 1.0, e: 0, err: 0.0 };
    pub const UNKNOWN: Self = Self { m: 0.0, e: 0, err: f32::INFINITY };
    pub const UNDEFINED: Self = Self { m: 0.0, e: 0, err: f32::NAN };

    fn normalized(m: f64, e: i64, err: f32) -> Self {
        if err.is_nan() || !m.is_finite() || err.is_infinite() {
            return Self::UNKNOWN;
        }
        if m == 0.0 {
            return if err == 0.0 { Self::ZERO } else { Self { m, e, err } };
        }
        let shift = ((m.to_bits() >> 52) & 0x7FF) as i64 - 1023;
        let e = e + shift;
        if !(-MAX_EXPONENT..=MAX_EXPONENT).contains(&e) {
            return Self::UNKNOWN;
        }
        let scale = pow2(-shift);
        Self { m: m * scale, e, err: (err as f64 * scale) as f32 }
    }

    /// `x ± err`.
    pub fn new(x: f64, err: f64) -> Self {
        if x == 0.0 || !x.is_finite() {
            if err == 0.0 || !x.is_finite() {
                return if x == 0.0 { Self::ZERO } else { Self::UNKNOWN };
            }
            // L'erreur donne l'échelle.
            let scale = Self::new(err, 0.0);
            return Self { m: 0.0, e: scale.e, err: scale.m as f32 };
        }
        let mut num = Self::normalized(x, 0, 0.0);
        num.err = (err * pow2(-num.e)) as f32;
        if num.err.is_finite() {
            num
        } else {
            Self::UNKNOWN
        }
    }

    pub fn ratio(p: i64, q: i64) -> Self {
        let exact = p.unsigned_abs() < 1 << 53 && (q as u64).is_power_of_two();
        let x = p as f64 / q as f64;
        let err = if exact { 0.0 } else { abs(x) * 2.0 * EPS as f64 };
        Self::new(x, err)
    }

    pub fn is_defined(self) -> bool {
        !self.err.is_nan()
    }

    pub fn is_known(self) -> bool {
        self.err.is_finite()
    }

    /// La valeur peut-elle être nulle ?
    pub fn maybe_zero(self) -> bool {
        self.is_defined() && abs(self.m) <= self.err as f64
    }

    /// 1 ou -1 si le signe est certain, 0 sinon.
    pub fn sign(self) -> i8 {
        match self.is_defined() && !self.maybe_zero() {
            true if self.m > 0.0 => 1,
            true => -1,
            false => 0,
        }
    }

    /// L'erreur est-elle petite devant la valeur ?
    pub fn is_precise(self) -> bool {
        self.is_known() && (self.err as f64) <= 1e-3 * abs(self.m)
    }

    pub fn value(self) -> f64 {
        // En deux temps, pour les résultats proches des bornes des f64.
        let half = self.e / 2;
        self.m * pow2(half) * pow2(self.e - half)
    }

    pub fn error(self) -> f64 {
        self.err as f64 * pow2(self.e)
    }

    /// log2 de la valeur absolue (la valeur ne doit pas être nulle).
    pub fn log2(self) -> f64 {
        self.e as f64 + libm::log2(abs(self.m))
    }

    /// Range les valeurs absolues comme `log2`, mais sans calcul (aucune ne doit être nulle).
    pub fn magnitude(self) -> (i64, u64) {
        // `m` est entre 1 et 2 : ses bits sont dans le même ordre que sa valeur.
        (self.e, abs(self.m).to_bits())
    }

    pub fn neg(self) -> Self {
        Self { m: -self.m, ..self }
    }

    pub fn abs(self) -> Self {
        Self { m: abs(self.m), ..self }
    }

    /// Réponse à donner quand un des opérandes n'a pas de valeur.
    fn missing(self, other: Self) -> Option<Self> {
        if !self.is_defined() || !other.is_defined() {
            Some(Self::UNDEFINED)
        } else if !self.is_known() || !other.is_known() {
            Some(Self::UNKNOWN)
        } else {
            None
        }
    }

    fn is_exact_zero(self) -> bool {
        self.m == 0.0 && self.err == 0.0
    }

    pub fn add(self, other: Self) -> Self {
        if let Some(missing) = self.missing(other) {
            return missing;
        }
        if self.is_exact_zero() {
            return other;
        }
        if other.is_exact_zero() {
            return self;
        }
        let (a, b) = if self.e >= other.e { (self, other) } else { (other, self) };
        let scale = pow2((b.e - a.e).max(-120));
        let m = a.m + b.m * scale;
        let err = a.err + b.err * scale as f32 + EPS * abs(m) as f32;
        Self::normalized(m, a.e, err)
    }

    pub fn mul(self, other: Self) -> Self {
        if let Some(missing) = self.missing(other) {
            return missing;
        }
        if self.is_exact_zero() || other.is_exact_zero() {
            return Self::ZERO;
        }
        // Un facteur 2^n exact ne change que l'exposant (et le signe).
        let exact = |x: Self| abs(x.m) == 1.0 && x.err == 0.0;
        let rounding = if exact(self) || exact(other) { 0.0 } else { EPS };
        let m = self.m * other.m;
        let err = abs(self.m) as f32 * other.err
            + abs(other.m) as f32 * self.err
            + self.err * other.err
            + rounding * abs(m) as f32;
        Self::normalized(m, self.e + other.e, err)
    }

    pub fn div(self, other: Self) -> Self {
        if let Some(missing) = self.missing(other) {
            return missing;
        }
        if other.maybe_zero() {
            return Self::UNDEFINED;
        }
        if self.is_exact_zero() {
            return Self::ZERO;
        }
        let m = self.m / other.m;
        let size = abs(m) as f32;
        let err = (self.err + size * other.err) / (abs(other.m) as f32 - other.err) + EPS * size;
        Self::normalized(m, self.e - other.e, err)
    }

    pub fn powi(self, n: i64) -> Self {
        let (mut base, mut n, inverse) = (self, n.unsigned_abs(), n < 0);
        let mut out = Self::ONE;
        if !self.is_defined() {
            return Self::UNDEFINED;
        }
        while n > 0 {
            if n & 1 == 1 {
                out = out.mul(base);
            }
            n >>= 1;
            if n > 0 {
                base = base.mul(base);
            }
        }
        if inverse {
            Self::ONE.div(out)
        } else {
            out
        }
    }

    /// L'entier que la valeur représente sûrement, à l'arrondi près.
    pub fn whole(self) -> Option<i64> {
        let (x, err) = (self.value(), self.error());
        let near = libm::round(x);
        let sure = err < 1e-6 && abs(x) < 9e15 && abs(x - near) <= err;
        sure.then_some(near as i64)
    }

    /// Puissance d'exposant non entier : la base doit être positive.
    pub fn pow(self, exponent: Self) -> Self {
        if let Some(missing) = self.missing(exponent) {
            return missing;
        }
        if !self.maybe_zero() {
            return exponent.mul(self.ln()).exp();
        }
        match exponent.sign() {
            1 if self.err == 0.0 => Self::ZERO,
            1 => {
                let bound = Self::normalized(self.err as f64, self.e, 0.0);
                let bound = exponent.mul(bound.ln()).exp();
                Self { m: 0.0, e: bound.e, err: 2.0 * bound.m as f32 }
            }
            _ => Self::UNDEFINED,
        }
    }

    pub fn exp(self) -> Self {
        if !self.is_known() {
            return self;
        }
        let (x, err) = (self.value(), self.error());
        if abs(x) > 1e15 || err > 0.5 {
            return Self::UNKNOWN;
        }
        let k = libm::round(x * LOG2_E);
        // ln(2) en deux morceaux, pour ne pas perdre de précision.
        const HIGH: f64 = 0.693_147_180_369_123_8;
        const LOW: f64 = 1.908_214_929_270_587_7e-10;
        let m = libm::exp(x - k * HIGH - k * LOW);
        let relative = 2.0 * err as f32 + EPS * (2.0 + abs(x) as f32);
        Self::normalized(m, k as i64, m as f32 * relative)
    }

    pub fn ln(self) -> Self {
        if !self.is_known() {
            return self;
        }
        if self.maybe_zero() || self.m < 0.0 {
            return Self::UNDEFINED;
        }
        let y = if (-1..=1).contains(&self.e) {
            libm::log(self.value())
        } else {
            libm::log(self.m) + self.e as f64 * LN_2
        };
        let err = self.err / (self.m as f32 - self.err) + 2.0 * EPS * abs(y) as f32;
        Self::new(y, err as f64)
    }

    pub fn sqrt(self) -> Self {
        if !self.is_known() {
            return self;
        }
        if self.is_exact_zero() {
            return self;
        }
        let odd = self.e & 1;
        let (scale, e) = ((1 + odd) as f64, (self.e - odd) / 2);
        let (m, err) = (self.m * scale, self.err * scale as f32);
        if self.maybe_zero() {
            return Self { m: 0.0, e, err: libm::sqrtf(2.0 * err) };
        }
        if m < 0.0 {
            return Self::UNDEFINED;
        }
        let y = libm::sqrt(m);
        Self::normalized(y, e, err / y as f32 + EPS * y as f32)
    }

    /// Trop petit pour que sin(x), arctan(x) ou arcsin(x) diffèrent de x. À
    /// traiter à part : en f64, un tel nombre peut devenir nul.
    fn is_tiny(self) -> bool {
        self.is_known() && !self.maybe_zero() && self.e < -30
    }

    /// x, avec l'erreur d'un développement limité.
    fn first_order(self) -> Self {
        Self::normalized(self.m, self.e, self.err + EPS * abs(self.m) as f32)
    }

    pub fn sin(self) -> Self {
        if self.is_tiny() {
            return self.first_order();
        }
        self.periodic(libm::sin)
    }

    pub fn cos(self) -> Self {
        self.periodic(libm::cos)
    }

    pub fn atan(self) -> Self {
        if self.is_tiny() {
            return self.first_order();
        }
        if !self.is_known() {
            return self;
        }
        let y = libm::atan(self.value());
        Self::new(y, self.error().min(4.0) + 2.0 * EPS as f64 * abs(y))
    }

    pub fn asin(self) -> Self {
        if self.is_tiny() {
            return self.first_order();
        }
        if !self.is_known() {
            return self;
        }
        let (x, err) = (self.value(), self.error());
        if abs(x) > 1.0 + err {
            return Self::UNDEFINED;
        }
        let x = x.clamp(-1.0, 1.0);
        // La pente devient infinie au bord.
        let gap = 1.0 - (abs(x) + err).min(1.0);
        let slope = err / libm::sqrt(gap).max(libm::sqrt(err));
        let y = libm::asin(x);
        Self::new(y, 2.0 * if err > 0.0 { slope } else { 0.0 } + 2.0 * EPS as f64 * abs(y))
    }

    fn periodic(self, f: fn(f64) -> f64) -> Self {
        if !self.is_known() {
            return self;
        }
        let x = self.value();
        if abs(x) > 1e9 {
            return Self::UNKNOWN;
        }
        let y = f(x);
        Self::new(y, self.error() + 2.0 * EPS as f64 * abs(y))
    }
}

pub fn abs(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & !(1 << 63))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposants_etendus() {
        let big = Num::new(1e6, 0.0).exp();
        assert!((big.log2() - 1e6 * LOG2_E).abs() < 1e-6);
        assert!((big.div(big).value() - 1.0).abs() < 1e-9);
        assert_eq!(Num::new(-1e6, 0.0).exp().sign(), 1);
    }

    #[test]
    fn ordre_des_grandeurs() {
        let sorted = [1e-300, 0.3, 0.999, 1.0, 1.5, 2.0, 3.0, 1e6, 1e300];
        for (i, a) in sorted.into_iter().enumerate() {
            for (j, b) in sorted.into_iter().enumerate() {
                let (a, b) = (Num::new(a, 0.0), Num::new(-b, 0.0));
                assert_eq!(a.magnitude().cmp(&b.magnitude()), i.cmp(&j));
            }
        }
        let big = Num::new(1e6, 0.0).exp();
        assert!(big.magnitude() > Num::new(1e300, 0.0).magnitude());
    }

    #[test]
    fn signes_et_erreurs() {
        let third = Num::ratio(1, 3);
        let zero = third.mul(Num::new(3.0, 0.0)).add(Num::ONE.neg());
        assert!(zero.maybe_zero() && zero.sign() == 0);
        assert!(!Num::ONE.div(zero).is_defined());
        assert!(!zero.ln().is_defined());
        assert!(zero.sqrt().maybe_zero());
        assert!(!Num::ONE.neg().sqrt().is_defined());
        assert_eq!(Num::new(8.0, 0.0).pow(third).value().round(), 2.0);
        assert_eq!(Num::new(-2.0, 0.0).powi(-3).value(), -0.125);
    }
}
