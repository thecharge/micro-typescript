//! Streaming-ish lexer for the MTSC-TS Core subset (VM-SPEC §3.2).
//!
//! Pull-based `next()` over the source with single-token lookahead in the
//! parser. Numeric literals are parsed to `f64` here; identifiers/keywords are
//! distinguished. Line/column are tracked for diagnostics.

extern crate alloc;
use alloc::string::String;

use crate::error::{CompileError, Pos};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    // literals / names
    Num(f64),
    Str(String),
    Ident(String),
    // keywords
    Let,
    Const,
    Return,
    If,
    Else,
    While,
    True,
    False,
    Undefined,
    Function,
    Class,
    New,
    This,
    Constructor,
    Import,
    From,
    Export,
    // punctuation / operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    StarStar,
    Assign,  // =
    EqEq,    // ==
    EqEqEq,  // ===
    NotEq,   // !=
    NotEqEq, // !==
    Lt,
    Le,
    Gt,
    Ge,
    Bang,     // !
    AmpAmp,   // &&
    PipePipe, // ||
    LParen,
    RParen,
    LBrace,
    RBrace,
    Semi,
    Comma,
    Colon,
    Dot,
    Pipe, // | (type unions)
    Amp,  // & (type intersections)
    LBracket,
    RBracket,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub pos: Pos,
}

pub struct Lexer<'a> {
    src: &'a [u8],
    i: usize,
    line: u32,
    col: u32,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Lexer { src: src.as_bytes(), i: 0, line: 1, col: 1 }
    }

    fn pos(&self) -> Pos {
        Pos { line: self.line, col: self.col }
    }

    fn peek_byte(&self) -> u8 {
        *self.src.get(self.i).unwrap_or(&0)
    }
    fn peek2(&self) -> u8 {
        *self.src.get(self.i + 1).unwrap_or(&0)
    }
    fn bump(&mut self) -> u8 {
        let b = self.peek_byte();
        self.i += 1;
        if b == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        b
    }

    fn skip_trivia(&mut self) -> Result<(), CompileError> {
        loop {
            let b = self.peek_byte();
            match b {
                b' ' | b'\t' | b'\r' | b'\n' => {
                    self.bump();
                }
                b'/' if self.peek2() == b'/' => {
                    while self.peek_byte() != b'\n' && self.peek_byte() != 0 {
                        self.bump();
                    }
                }
                b'/' if self.peek2() == b'*' => {
                    let start = self.pos();
                    self.bump();
                    self.bump();
                    loop {
                        if self.peek_byte() == 0 {
                            return Err(CompileError::new("unterminated block comment", start));
                        }
                        if self.peek_byte() == b'*' && self.peek2() == b'/' {
                            self.bump();
                            self.bump();
                            break;
                        }
                        self.bump();
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    /// Produce the next token.
    pub fn next_token(&mut self) -> Result<Token, CompileError> {
        self.skip_trivia()?;
        let pos = self.pos();
        let b = self.peek_byte();
        if b == 0 {
            return Ok(Token { tok: Tok::Eof, pos });
        }
        if b.is_ascii_digit() || (b == b'.' && self.peek2().is_ascii_digit()) {
            return self.lex_number(pos);
        }
        if b == b'_' || b.is_ascii_alphabetic() {
            return Ok(self.lex_ident(pos));
        }
        if b == b'"' || b == b'\'' {
            return self.lex_string(pos);
        }
        if b == b'`' {
            // Named diagnostic: template literals are an Extended-tier feature.
            return Err(CompileError::new(
                "template literals (`...`) are an Extended-tier feature, not in the Core dialect yet: use string '+' concatenation",
                pos,
            ));
        }
        self.lex_punct(pos)
    }

    fn lex_number(&mut self, pos: Pos) -> Result<Token, CompileError> {
        // Accumulate the integer mantissa and a fractional digit count, then
        // divide once (more accurate than iterative *0.1). Supports optional
        // decimal point and `e`/`E` exponent.
        let mut mantissa: f64 = 0.0;
        let mut frac_digits: i32 = 0;
        let mut seen_dot = false;
        let mut seen_digit = false;
        loop {
            let c = self.peek_byte();
            if c.is_ascii_digit() {
                mantissa = mantissa * 10.0 + (c - b'0') as f64;
                if seen_dot {
                    frac_digits += 1;
                }
                seen_digit = true;
                self.bump();
            } else if c == b'.' && !seen_dot {
                seen_dot = true;
                self.bump();
            } else {
                break;
            }
        }
        if !seen_digit {
            return Err(CompileError::new("malformed number", pos));
        }
        let mut exp: i32 = -frac_digits;
        if self.peek_byte() | 0x20 == b'e' {
            self.bump();
            let mut esign = 1i32;
            if self.peek_byte() == b'+' {
                self.bump();
            } else if self.peek_byte() == b'-' {
                esign = -1;
                self.bump();
            }
            let mut eval = 0i32;
            let mut any = false;
            while self.peek_byte().is_ascii_digit() {
                eval = eval * 10 + (self.bump() - b'0') as i32;
                any = true;
            }
            if !any {
                return Err(CompileError::new("malformed exponent", pos));
            }
            exp += esign * eval;
        }
        let value = apply_pow10(mantissa, exp);
        Ok(Token { tok: Tok::Num(value), pos })
    }

    fn lex_string(&mut self, pos: Pos) -> Result<Token, CompileError> {
        let quote = self.bump();
        let mut s = String::new();
        loop {
            let c = self.peek_byte();
            if c == 0 {
                return Err(CompileError::new("unterminated string literal", pos));
            }
            if c == quote {
                self.bump();
                break;
            }
            if c == b'\\' {
                self.bump();
                let e = self.bump();
                s.push(match e {
                    b'n' => '\n',
                    b't' => '\t',
                    b'r' => '\r',
                    b'\\' => '\\',
                    b'\'' => '\'',
                    b'"' => '"',
                    b'0' => '\0',
                    other => other as char,
                });
            } else {
                s.push(self.bump() as char);
            }
        }
        Ok(Token { tok: Tok::Str(s), pos })
    }

    fn lex_ident(&mut self, pos: Pos) -> Token {
        let start = self.i;
        while {
            let c = self.peek_byte();
            c == b'_' || c == b'$' || c.is_ascii_alphanumeric()
        } {
            self.bump();
        }
        let s = core::str::from_utf8(&self.src[start..self.i]).unwrap_or("");
        let tok = match s {
            "let" => Tok::Let,
            "const" => Tok::Const,
            "return" => Tok::Return,
            "if" => Tok::If,
            "else" => Tok::Else,
            "while" => Tok::While,
            "true" => Tok::True,
            "false" => Tok::False,
            "undefined" => Tok::Undefined,
            "function" => Tok::Function,
            "class" => Tok::Class,
            "new" => Tok::New,
            "this" => Tok::This,
            "constructor" => Tok::Constructor,
            "import" => Tok::Import,
            "from" => Tok::From,
            "export" => Tok::Export,
            _ => Tok::Ident(String::from(s)),
        };
        Token { tok, pos }
    }

    fn lex_punct(&mut self, pos: Pos) -> Result<Token, CompileError> {
        let b = self.bump();
        let tok = match b {
            b'+' => Tok::Plus,
            b'-' => Tok::Minus,
            b'*' => {
                if self.peek_byte() == b'*' {
                    self.bump();
                    Tok::StarStar
                } else {
                    Tok::Star
                }
            }
            b'/' => Tok::Slash,
            b'%' => Tok::Percent,
            b'=' => {
                if self.peek_byte() == b'=' {
                    self.bump();
                    if self.peek_byte() == b'=' {
                        self.bump();
                        Tok::EqEqEq
                    } else {
                        Tok::EqEq
                    }
                } else {
                    Tok::Assign
                }
            }
            b'!' => {
                if self.peek_byte() == b'=' {
                    self.bump();
                    if self.peek_byte() == b'=' {
                        self.bump();
                        Tok::NotEqEq
                    } else {
                        Tok::NotEq
                    }
                } else {
                    Tok::Bang
                }
            }
            b'<' => {
                if self.peek_byte() == b'=' {
                    self.bump();
                    Tok::Le
                } else {
                    Tok::Lt
                }
            }
            b'>' => {
                if self.peek_byte() == b'=' {
                    self.bump();
                    Tok::Ge
                } else {
                    Tok::Gt
                }
            }
            b'&' => {
                if self.peek_byte() == b'&' {
                    self.bump();
                    Tok::AmpAmp
                } else {
                    Tok::Amp
                }
            }
            b'|' => {
                if self.peek_byte() == b'|' {
                    self.bump();
                    Tok::PipePipe
                } else {
                    Tok::Pipe
                }
            }
            b'(' => Tok::LParen,
            b')' => Tok::RParen,
            b'{' => Tok::LBrace,
            b'}' => Tok::RBrace,
            b'[' => Tok::LBracket,
            b']' => Tok::RBracket,
            b';' => Tok::Semi,
            b',' => Tok::Comma,
            b':' => Tok::Colon,
            b'.' => Tok::Dot,
            other => {
                return Err(CompileError::new_owned(
                    alloc::format!("unexpected character '{}'", other as char),
                    pos,
                ))
            }
        };
        Ok(Token { tok, pos })
    }
}

/// Multiply `mantissa` by `10^exp` using repeated multiply/divide (no libm).
fn apply_pow10(mantissa: f64, exp: i32) -> f64 {
    let mut v = mantissa;
    let mut e = exp;
    while e > 0 {
        v *= 10.0;
        e -= 1;
    }
    while e < 0 {
        v /= 10.0;
        e += 1;
    }
    v
}
