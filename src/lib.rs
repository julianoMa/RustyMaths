//! Moteur de RustyMaths, sans dépendance à la calculatrice : il se teste aussi
//! sur ordinateur.
#![no_std]

#[cfg(not(target_arch = "arm"))]
extern crate std;

pub mod expr;
pub mod input;
pub mod label;
pub mod math;
pub mod memory;
pub mod model;
pub mod num;
pub mod pretty;
pub mod query;
pub mod study;
pub mod text;
pub mod tokenizer;
