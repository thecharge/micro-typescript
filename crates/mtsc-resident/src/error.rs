//! Compile diagnostics (SYS-SPEC §2.3: named, never silent).

extern crate alloc;
use alloc::borrow::Cow;
use alloc::string::String;

/// Source position (1-based).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

/// A compile-time diagnostic with a message and position.
#[derive(Clone, Debug, PartialEq)]
pub struct CompileError {
    pub message: Cow<'static, str>,
    pub pos: Pos,
}

impl CompileError {
    pub fn new(message: &'static str, pos: Pos) -> Self {
        CompileError { message: Cow::Borrowed(message), pos }
    }
    pub fn new_owned(message: String, pos: Pos) -> Self {
        CompileError { message: Cow::Owned(message), pos }
    }
}

impl core::fmt::Display for CompileError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}:{}: {}", self.pos.line, self.pos.col, self.message)
    }
}
