#![no_std]
//! `mtsc-resident`: the on-device MTSC-TS compiler (SYS-SPEC §2.1, §4.3).
//!
//! Compiles a Core-dialect subset of TypeScript source directly to MTSC-1
//! bytecode within bounded memory, so the device can run edited `.ts` with no
//! host toolchain. It shares the exact `.mtb`/bytecode output and runtime
//! semantics with the host front-end.
//!
//! Supported subset (v1): `number`/`boolean`/`undefined` values; `let`/`const`
//! with erased type annotations; assignment; `+ - * / % **`, comparisons
//! (`< <= > >= == === != !==`), `! && ||`, unary `-`; `if`/`else`, `while`,
//! blocks, and `return`. Type annotations are parsed and erased (DIALECT §2).
//! Out-of-subset syntax produces a named [`CompileError`], never silent
//! acceptance.

extern crate alloc;

mod ast;
mod error;
mod lexer;
mod lower;
mod parser;

pub use error::{CompileError, Pos};
pub use lexer::{Lexer, Tok, Token};

use alloc::string::String;
use alloc::vec::Vec;

use ast::Stmt;
use mtsc_core::module::Module;

/// Compile a single MTSC-TS source string (no imports resolved).
pub fn compile(src: &str) -> Result<Module, CompileError> {
    compile_with_resolver(src, &mut |_| None)
}

/// Compile MTSC-TS with a module resolver for `import { X } from "path"`.
///
/// The resolver returns the source of an imported module by its path. Imported
/// **declarations** (functions/classes) are compiled together with the main
/// program, so a class defined in one file is usable from another (one level of
/// imports; SYS-SPEC §3.2).
pub fn compile_with_resolver(
    main_src: &str,
    resolver: &mut dyn FnMut(&str) -> Option<String>,
) -> Result<Module, CompileError> {
    let main_prog = parser::Parser::new(main_src)?.parse_program()?;
    let mut decls: Vec<Stmt> = Vec::new();
    for s in &main_prog {
        if let Stmt::Import { path, .. } = s {
            let src = resolver(path).ok_or_else(|| {
                CompileError::new_owned(
                    alloc::format!("cannot resolve import '{path}'"),
                    Pos::default(),
                )
            })?;
            let prog = parser::Parser::new(&src)?.parse_program()?;
            for st in prog {
                if matches!(st, Stmt::Function { .. } | Stmt::Class { .. }) {
                    decls.push(st);
                }
            }
        }
    }
    decls.extend(main_prog);
    lower::lower_program(&decls)
}
