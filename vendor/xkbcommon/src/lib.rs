// Upstream code, kept as published apart from src/dl.rs: its lints are upstream's business.
#![allow(warnings, clippy::all)]

extern crate libc;
#[cfg(feature = "wayland")]
extern crate memmap2;

#[macro_use]
mod dl;

pub mod xkb;
