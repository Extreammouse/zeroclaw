//! zeroclaw-halc — HAL DSL compiler for ZeroClaw hardware configuration.
//!
//! Pipeline: source text → [`lexer`] → [`parser`] → [`analyzer`] → [`codegen`]

#![allow(clippy::module_name_repetitions)]

pub mod analyzer;
pub mod ast;
pub mod codegen;
pub mod lexer;
pub mod parser;
