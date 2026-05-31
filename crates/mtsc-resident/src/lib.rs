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
mod dialect;
mod error;
mod lexer;
mod lower;
mod parser;

pub use dialect::{Availability, Unsupported};
pub use error::{CompileError, Pos};
pub use lexer::{Lexer, Tok, Token};

use alloc::string::String;
use alloc::vec::Vec;

use ast::Stmt;
use mtsc_core::module::Module;

/// A board's pin-name constants: names like `LED` or `PC13` usable in source
/// without declaration, each mapping to the number the HAL encodes a pin as.
///
/// The map is passed in at compile time (see [`compile_with_board`]) so pin
/// names are *per-board*, not hard-coded to one chip. An empty map means "no
/// board names" — numeric literals still work, and an unknown name is the usual
/// `undefined variable '<name>'` error (never a silent default).
#[derive(Clone, Default)]
pub struct BoardPins {
    pairs: Vec<(String, f64)>,
}

impl BoardPins {
    /// An empty map (the default for [`compile`]/[`compile_with_resolver`]).
    pub fn empty() -> Self {
        BoardPins { pairs: Vec::new() }
    }

    /// Build from `(name, value)` pairs.
    pub fn from_pairs(pairs: &[(&str, f64)]) -> Self {
        BoardPins { pairs: pairs.iter().map(|(n, v)| (String::from(*n), *v)).collect() }
    }

    /// Resolve a pin name to its number, if present.
    pub fn get(&self, name: &str) -> Option<f64> {
        self.pairs.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }
}

/// Built-in per-board pin maps.
///
/// Pins encode as `port * 16 + pin` on chips with lettered GPIO ports (STM32),
/// and as the raw GPIO number on the RP2040.
pub mod pins {
    use super::{BoardPins, String, Vec};

    /// Raspberry Pi Pico (RP2040): GPIO numbers directly.
    pub fn pico() -> BoardPins {
        BoardPins::from_pairs(&[("LED", 25.0), ("A0", 26.0), ("A1", 27.0), ("A2", 28.0)])
    }

    /// STM32F411 "Black Pill": ports A–H encoded as `port*16 + pin`
    /// (PA0=0…PA15=15, PB0=16…, PC0=32…, **PC13=45**, …, PH0=112, PH1=113).
    /// `LED` is the on-board PC13 (active-low); `A0` aliases PA0 for ADC.
    pub fn blackpill() -> BoardPins {
        let mut pairs: Vec<(String, f64)> = Vec::new();
        const PORTS: [char; 8] = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'];
        for (pi, &p) in PORTS.iter().enumerate() {
            for pin in 0..16u32 {
                pairs.push((alloc::format!("P{p}{pin}"), (pi as u32 * 16 + pin) as f64));
            }
        }
        for (name, val) in [("LED", 45.0), ("A0", 0.0), ("A1", 1.0), ("A2", 2.0)] {
            pairs.push((String::from(name), val));
        }
        BoardPins { pairs }
    }
}

/// Collect imported declarations followed by the main program's statements.
fn collect_decls(
    main_src: &str,
    resolver: &mut dyn FnMut(&str) -> Option<String>,
) -> Result<Vec<Stmt>, CompileError> {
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
    Ok(decls)
}

/// Compile a single MTSC-TS source string (no imports resolved, no board pins).
pub fn compile(src: &str) -> Result<Module, CompileError> {
    compile_with_resolver(src, &mut |_| None)
}

/// Compile MTSC-TS with a module resolver for `import { X } from "path"`.
///
/// The resolver returns the source of an imported module by its path. Imported
/// **declarations** (functions/classes) are compiled together with the main
/// program, so a class defined in one file is usable from another (one level of
/// imports; SYS-SPEC §3.2). Uses an empty board-pin map.
pub fn compile_with_resolver(
    main_src: &str,
    resolver: &mut dyn FnMut(&str) -> Option<String>,
) -> Result<Module, CompileError> {
    let decls = collect_decls(main_src, resolver)?;
    lower::lower_program(&decls, &BoardPins::empty())
}

/// Compile with a chosen board's pin map (and a module resolver).
///
/// This is the entry point firmwares use so that names like `LED`/`PC13`
/// resolve to *that board's* pin encoding. `compile`/`compile_with_resolver`
/// are the same call with [`BoardPins::empty`].
pub fn compile_with_board(
    main_src: &str,
    resolver: &mut dyn FnMut(&str) -> Option<String>,
    board: &BoardPins,
) -> Result<Module, CompileError> {
    let decls = collect_decls(main_src, resolver)?;
    lower::lower_program(&decls, board)
}
