//! # RECIPE
//! High-assurance composition and cryptographic manifest orchestration.
//!
//! This crate provides the "Blueprint" layer for the Honest suite. It defines
//! the exact procedures and ingredient lists required to assemble secure
//! execution environments, ensuring that the combination of `classified`
//! material and `allot`ed resources follows a deterministic, repeatable pattern.
//!
//! ## Core Security Principles
//! * **Repeatability:** Ensures that every secure environment is initialized
//!   from a strictly defined, immutable recipe.
//! * **Composition:** Safely binds disparate primitives (logic, memory, IPC)
//!   into a singular, verified workflow.
//! * **Declarative Security:** Defines the "Desired State" of the system,
//!   allowing `assurance` to perform pre-flight audits.
//!
//! ## Reading, and reading strictly
//!
//! [`Ingredient::parse`](ingredient::Ingredient::parse) is permissive: bytes that no
//! ingredient describes are passed over, and text that is not UTF-8 is replaced.
//! [`Ingredient::losses`](ingredient::Ingredient::losses) lists what the value does not show, and
//! [`Ingredient::parse_lossless`](ingredient::Ingredient::parse_lossless) refuses input that
//! has any. Neither reads outside the data; [`Ingredient::offset`](ingredient::Ingredient::offset)
//! says what counts from where.
//!
//! ## Features
//!
//! Every set of them builds. All are on by default.
//!
//! | feature | formats |
//! | --- | --- |
//! | (none) | `binary`, `string`; [`loss`] |
//! | `signed` | `i8`, `i16`, `i32`, `i64` |
//! | `unsigned` | `u8`, `u16`, `u32`, `u64`; `macros::U32SwizzleParser` |
//! | `float` | `f32`, `f64` |
//! | `composite` | `struct`, `array` |
//! | `network` | `ipv4`, `ipv6`; `parsers::MacParser`, which has no format of its own |
//!
//! `payload` has numbers, text and a list in it, and is there with `unsigned`, `float` and
//! `composite` together. A format whose feature is off is
//! [`UnsupportedFormat`](error::RecipeError::UnsupportedFormat) when it is parsed.
//! A feature that is on somewhere in a build adds variants to
//! [`IngredientValue`](ingredient_value::IngredientValue) for all of it: match with a `_` arm.

pub mod error;
#[macro_use]
pub mod macros;
pub mod traits;
pub mod utils;

pub mod config;

pub mod recipe_builder;

pub mod ingredient;
pub mod ingredient_builder;
pub mod ingredient_value;

pub mod parser_registry;

pub mod parsers;

pub mod loss;

/// The examples in the readme and in MIGRATION.md are tests.
#[cfg(all(doctest, feature = "unsigned", feature = "composite"))]
mod documents {
    #[doc = include_str!("../readme.md")]
    struct Readme;
    #[doc = include_str!("../MIGRATION.md")]
    struct Migration;
}

pub mod safe_slice;

#[cfg(all(feature = "unsigned", feature = "float", feature = "composite"))]
pub mod payload;

pub mod types;
