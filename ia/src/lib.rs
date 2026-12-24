//! Le modèle de RustyMaths, à part pour être compilé pour la vitesse alors que
//! le reste de l'application l'est pour la taille (voir `Cargo.toml`).
#![no_std]

#[cfg(not(target_arch = "arm"))]
extern crate std;

pub mod math;
pub mod model;
