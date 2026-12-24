//! Moteur de RustyMaths, sans dépendance à la calculatrice : il se teste aussi
//! sur ordinateur.
#![no_std]

#[cfg(not(target_arch = "arm"))]
extern crate std;

pub use ia::model;

pub mod expr;
pub mod history;
pub mod input;
pub mod label;
pub mod layout;
pub mod memory;
pub mod num;
pub mod pretty;
pub mod query;
pub mod save;
pub mod study;
pub mod text;
pub mod tokenizer;
