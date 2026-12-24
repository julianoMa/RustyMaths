//! Fonctions flottantes absentes de `core`. Les approximations sont celles de
//! l'application d'origine, pour retrouver exactement les mêmes résultats.
#![allow(clippy::excessive_precision, clippy::approx_constant)]

const LN_2: f32 = 0.69314718;
const FRAC_PI_2: f32 = 1.57079633;
const FRAC_2_PI: f32 = 0.63661977;

#[cfg(target_arch = "arm")]
#[inline(always)]
pub fn sqrt(x: f32) -> f32 {
    let y: f32;
    // SAFETY: instruction purement arithmétique, présente sur le FPU du Cortex-M7.
    unsafe {
        core::arch::asm!("vsqrt.f32 {}, {}", out(sreg) y, in(sreg) x,
                         options(pure, nomem, nostack));
    }
    y
}

#[cfg(not(target_arch = "arm"))]
pub fn sqrt(x: f32) -> f32 {
    x.sqrt()
}

pub fn exp(x: f32) -> f32 {
    if x > 88.0 {
        return f32::INFINITY;
    }
    if x < -88.0 {
        return 0.0;
    }
    let n = (x * 1.44269504 + if x >= 0.0 { 0.5 } else { -0.5 }) as i32;
    let r = x - n as f32 * LN_2;
    let r2 = r * r;
    let y = 1.0
        + r
        + r2 * 0.5
        + r2 * (1.0 / 6.0) * r
        + r2 * (1.0 / 24.0) * r2
        + r2 * (1.0 / 120.0) * r2 * r;
    // Multiplie par 2^n en ajoutant n à l'exposant.
    f32::from_bits(y.to_bits().wrapping_add((n << 23) as u32))
}

/// Logarithme népérien, pour `x` strictement positif.
fn ln(x: f32) -> f32 {
    let bits = x.to_bits();
    let e = (bits >> 23) as i32 - 127;
    let m = f32::from_bits((bits & 0x7F_FFFF) | 0x3F80_0000);
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    e as f32 * LN_2 + 2.0 * s * (1.0 + s2 * (1.0 / 3.0 + s2 * (1.0 / 5.0 + s2 / 7.0)))
}

/// `x` puissance `y`, pour `x` strictement positif.
pub fn pow(x: f32, y: f32) -> f32 {
    if y == 0.0 {
        1.0
    } else {
        exp(y * ln(x))
    }
}

fn sin_kernel(x: f32) -> f32 {
    let x2 = x * x;
    x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0 - x2 / 362880.0))))
}

fn cos_kernel(x: f32) -> f32 {
    let x2 = x * x;
    1.0 - x2 * (0.5 - x2 * (1.0 / 24.0 - x2 * (1.0 / 720.0 - x2 / 40320.0)))
}

/// Sinus et cosinus d'un angle positif.
pub fn sin_cos(angle: f32) -> (f32, f32) {
    let n = (angle * FRAC_2_PI) as i32;
    let x = angle - n as f32 * FRAC_PI_2;
    let (s, c) = (sin_kernel(x), cos_kernel(x));
    match n & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// Demi-précision IEEE vers `f32` (exact).
#[inline]
pub fn f16_to_f32(h: u16) -> f32 {
    let sign = (h as u32 & 0x8000) << 16;
    let mag = h as u32 & 0x7FFF;
    let abs = if mag >= 0x7C00 {
        f32::from_bits(0x7F80_0000 | (mag & 0x3FF) << 13)
    } else if mag >= 0x0400 {
        f32::from_bits((mag << 13) + (112 << 23))
    } else {
        mag as f32 * (1.0 / 16_777_216.0) // dénormalisé : mag * 2^-24
    };
    f32::from_bits(sign | abs.to_bits())
}

/// `f32` vers demi-précision IEEE, arrondi au plus proche (pair si égalité).
pub fn f32_to_f16(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let mag = bits & 0x7FFF_FFFF;
    let abs = if mag > 0x7F80_0000 {
        0x7E00
    } else if mag >= 0x477F_F000 {
        0x7C00 // dépasse le plus grand nombre représentable
    } else if mag >= 0x3880_0000 {
        round_shift(mag - (112 << 23), 13)
    } else if mag >= 0x3300_0000 {
        round_shift((mag & 0x7F_FFFF) | 0x80_0000, 126 - (mag >> 23))
    } else {
        0
    };
    sign | abs as u16
}

fn round_shift(v: u32, shift: u32) -> u32 {
    let q = v >> shift;
    let rest = v & ((1 << shift) - 1);
    let half = 1 << (shift - 1);
    q + (rest > half || (rest == half && q & 1 == 1)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f16_aller_retour() {
        for h in 0..=u16::MAX {
            let x = f16_to_f32(h);
            if !x.is_nan() {
                assert_eq!(f32_to_f16(x), h);
            }
        }
    }

    /// Entre deux voisins, l'arrondi bascule au milieu, qui va vers le pair.
    #[test]
    fn f16_arrondi() {
        for h in 0..0x7BFFu16 {
            let mid = (f16_to_f32(h) + f16_to_f32(h + 1)) / 2.0;
            assert_eq!(f32_to_f16(mid), h + (h & 1));
            assert_eq!(f32_to_f16(f32::from_bits(mid.to_bits() - 1)), h);
            assert_eq!(f32_to_f16(f32::from_bits(mid.to_bits() + 1)), h + 1);
        }
    }

    #[test]
    fn approximations() {
        for i in 0..1000 {
            let x = i as f32 * 0.07;
            let (s, c) = sin_cos(x);
            assert!((s - x.sin()).abs() < 1e-4 && (c - x.cos()).abs() < 1e-4);
            assert!((exp(-x) / (-x).exp() - 1.0).abs() < 1e-4);
        }
    }
}
