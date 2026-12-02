//! FIR, the Fogu intermediate representation: a prototype
//! (docs/architecture/fir.md, step 0; docs/architecture/fir-prototype.md).
//!
//! Not part of the `fogu` executable. It reuses the parser and the
//! interpreter's own functions of `fogu-core`; it adds one representation that
//! engines can consume instead of each walking the AST.

pub mod aot;
pub mod codegen;
pub mod effects;
pub mod eval;
pub mod ir;
pub mod lower;
pub mod num;
pub mod passes;
pub mod print;
pub mod ranges;
pub mod runtime;
pub mod scan;
pub mod sem;
pub mod verify;

use fogu_core::runtime::ast::Stmt;

/// Parses a source text with Fogu's own lexer and parser.
pub fn parse(source: &str) -> Result<Vec<Stmt>, String> {
    let tokens = fogu_core::runtime::Lexer::new(source).tokenize()?;
    let program = fogu_core::runtime::Parser::new(tokens).parse_program()?;
    Ok(program)
}
