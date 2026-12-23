//! Moteur de RustyMaths, sans dépendance à la calculatrice : il se teste aussi
//! sur ordinateur.
#![no_std]

#[cfg(not(target_arch = "arm"))]
extern crate std;

pub mod math;
pub mod model;
pub mod query;
pub mod text;
pub mod tokenizer;
