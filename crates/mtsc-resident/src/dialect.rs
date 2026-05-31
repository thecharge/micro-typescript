//! Conformance-tier classification and named diagnostics (ts-dialect spec §7;
//! foundation tasks 7.1/7.2).
//!
//! The resident compiler implements the **Core** tier only: every module it
//! emits is `Tier::Core` (see `lower::lower_program`) and therefore runs on
//! every target. Any feature outside Core is rejected here with a *named,
//! reasoned* diagnostic — never silently accepted and never a confusing generic
//! parse error (CLAUDE.md golden rule 4 / SYS-SPEC §2.3).
//!
//! Two entry points:
//! - [`classify_keyword`] — a reserved/contextual word that *leads a statement*
//!   (`for`, `try`, `async`, …); used by the parser.
//! - [`classify_global`] — a bare identifier that did not resolve to a local,
//!   parameter, or board pin (`window`, `Map`, `eval`, …); used by lowering.

extern crate alloc;
use alloc::format;

use crate::error::{CompileError, Pos};

/// Where a non-Core feature would be available — i.e. why it is rejected on a
/// Core build. Mirrors `mtsc_core::module::Tier` plus an "always unsupported"
/// case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    /// Planned for the Extended tier (Class-B/C with the capability enabled).
    Extended,
    /// Development-only (host/emulator); never on a device build.
    HostEmu,
    /// Always unsupported in MTSC-TS — no tier enables it.
    Never,
}

impl Availability {
    fn note(self) -> &'static str {
        match self {
            Availability::Extended => "an Extended-tier feature, not in the Core dialect yet",
            Availability::HostEmu => "host/emulator-only, not available on a device build",
            Availability::Never => "not supported in MTSC-TS",
        }
    }
}

/// A recognized non-Core feature: its human name, where it would be available,
/// and a one-line reason.
#[derive(Clone, Copy, Debug)]
pub struct Unsupported {
    pub feature: &'static str,
    pub avail: Availability,
    pub reason: &'static str,
}

impl Unsupported {
    /// Render the named diagnostic, e.g.
    /// `the 'for' loop is an Extended-tier feature, not in the Core dialect yet:
    /// use 'while' in the Core dialect`.
    pub fn error(&self, pos: Pos) -> CompileError {
        CompileError::new_owned(
            format!("{} is {}: {}", self.feature, self.avail.note(), self.reason),
            pos,
        )
    }

    /// Like [`error`](Self::error) but leads with the offending identifier, for
    /// globals/built-ins resolved by name (e.g. `'window' is …`).
    pub fn error_named(&self, name: &str, pos: Pos) -> CompileError {
        CompileError::new_owned(format!("'{name}' is {}: {}", self.avail.note(), self.reason), pos)
    }
}

const fn ext(feature: &'static str, reason: &'static str) -> Unsupported {
    Unsupported { feature, avail: Availability::Extended, reason }
}
const fn host(feature: &'static str, reason: &'static str) -> Unsupported {
    Unsupported { feature, avail: Availability::HostEmu, reason }
}
const fn never(feature: &'static str, reason: &'static str) -> Unsupported {
    Unsupported { feature, avail: Availability::Never, reason }
}

/// Classify a reserved/contextual word that leads a statement. Returns `Some`
/// for words the Core dialect does not lower (the parser turns this into the
/// diagnostic instead of a generic "expected an expression").
pub fn classify_keyword(name: &str) -> Option<Unsupported> {
    Some(match name {
        "for" => ext("the 'for' loop", "use 'while' in the Core dialect"),
        "do" => ext("the 'do' loop", "use 'while' in the Core dialect"),
        "switch" => ext("the 'switch' statement", "use 'if'/'else if' in the Core dialect"),
        "case" | "default" => ext("'case'/'default'", "'switch' is not in the Core dialect"),
        "break" => ext("'break'", "loop control is not lowered in the Core dialect yet"),
        "continue" => ext("'continue'", "loop control is not lowered in the Core dialect yet"),
        "try" | "catch" | "finally" => ext(
            "exception handling (try/catch/finally)",
            "errors are reported as compile diagnostics in the Core dialect",
        ),
        "throw" => ext("'throw'", "exceptions are not lowered in the Core dialect yet"),
        "async" => ext("'async' functions", "async/await is not lowered in the Core dialect yet"),
        "await" => ext("'await'", "async/await is not lowered in the Core dialect yet"),
        "yield" => ext("'yield'", "generators are not supported"),
        "var" => never("'var'", "use 'let' or 'const'"),
        "with" => never("the 'with' statement", "it is forbidden in MTSC-TS"),
        _ => return None,
    })
}

/// Classify a bare global identifier that did not resolve to a binding,
/// parameter, or board pin. Returns `Some` for known globals/built-ins so the
/// diagnostic names the global and the reason instead of "undefined variable".
pub fn classify_global(name: &str) -> Option<Unsupported> {
    Some(match name {
        // DOM / Web / Node globals — never available on a microcontroller.
        "window" | "document" | "navigator" | "location" | "alert" => {
            never("the DOM/Web global", "there is no browser on a microcontroller")
        }
        "process" | "global" | "require" | "module" | "exports" | "__dirname" | "Buffer" => {
            never("the Node.js global", "there is no Node.js runtime on a device")
        }
        "globalThis" => {
            never("'globalThis' as an open namespace", "only reserved globals are exposed")
        }
        // Dynamic code — host/emulator only.
        "eval" => host("'eval'", "dynamic code evaluation is disabled on devices"),
        "Function" => {
            host("the 'Function' constructor", "dynamic code evaluation is disabled on devices")
        }
        // Extended-tier built-ins (planned, not in Core yet).
        "Map" => ext("the 'Map' collection", "use objects in the Core dialect"),
        "Set" => ext("the 'Set' collection", "not in the Core dialect yet"),
        "WeakMap" | "WeakSet" => ext("weak collections", "not in the Core dialect yet"),
        "Promise" => ext("'Promise'", "async is not in the Core dialect yet"),
        "Symbol" => ext("'Symbol'", "not in the Core dialect yet"),
        "Proxy" | "Reflect" => {
            ext("'Proxy'/'Reflect'", "metaprogramming is not in the Core dialect")
        }
        "RegExp" => ext("regular expressions", "not in the Core dialect yet"),
        "BigInt" => ext("'BigInt'", "numbers are IEEE-754 binary64 in the Core dialect"),
        "Date" => ext("'Date'", "use 'now()' for timing in the Core dialect"),
        // Always unsupported.
        "arguments" => never("'arguments'", "name your parameters explicitly"),
        "WeakRef" | "FinalizationRegistry" => {
            never("'WeakRef'/'FinalizationRegistry'", "finalizers are not exposed")
        }
        _ => return None,
    })
}
