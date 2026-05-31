//! Recursive-descent parser with operator-precedence expression parsing
//! (VM-SPEC §3.3). Parses the MTSC-TS Core subset and erases type annotations.
//!
//! Nesting depth is bounded by `MAX_NEST` (VM-SPEC §3.3): exceeding it is a
//! clean compile error, not unbounded recursion/OOM.

extern crate alloc;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::{BinOp, Expr, LogicOp, Stmt, UnOp};
use crate::error::{CompileError, Pos};
use crate::lexer::{Lexer, Tok, Token};

/// Maximum nesting depth (VM-SPEC §3.3, default 64).
pub const MAX_NEST: u32 = 64;

pub struct Parser<'a> {
    lexer: Lexer<'a>,
    cur: Token,
    depth: u32,
}

type PResult<T> = Result<T, CompileError>;

impl<'a> Parser<'a> {
    pub fn new(src: &'a str) -> PResult<Self> {
        let mut lexer = Lexer::new(src);
        let cur = lexer.next_token()?;
        Ok(Parser { lexer, cur, depth: 0 })
    }

    fn advance(&mut self) -> PResult<Token> {
        let next = self.lexer.next_token()?;
        Ok(core::mem::replace(&mut self.cur, next))
    }

    fn at(&self, t: &Tok) -> bool {
        &self.cur.tok == t
    }

    fn eat(&mut self, t: &Tok) -> PResult<bool> {
        if self.at(t) {
            self.advance()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn expect(&mut self, t: &Tok, what: &'static str) -> PResult<()> {
        if self.at(t) {
            self.advance()?;
            Ok(())
        } else {
            Err(CompileError::new(what, self.cur.pos))
        }
    }

    fn pos(&self) -> Pos {
        self.cur.pos
    }

    fn enter(&mut self) -> PResult<()> {
        self.depth += 1;
        if self.depth > MAX_NEST {
            return Err(CompileError::new("maximum nesting depth exceeded", self.cur.pos));
        }
        Ok(())
    }
    fn leave(&mut self) {
        self.depth -= 1;
    }

    /// Parse a whole program into a list of statements.
    pub fn parse_program(&mut self) -> PResult<Vec<Stmt>> {
        let mut stmts = Vec::new();
        while !self.at(&Tok::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> PResult<Stmt> {
        self.enter()?;
        let s = self.parse_stmt_inner();
        self.leave();
        s
    }

    fn parse_stmt_inner(&mut self) -> PResult<Stmt> {
        match &self.cur.tok {
            Tok::Let | Tok::Const => self.parse_let(),
            Tok::Return => self.parse_return(),
            Tok::If => self.parse_if(),
            Tok::While => self.parse_while(),
            Tok::LBrace => self.parse_block(),
            Tok::Function => self.parse_function(),
            Tok::Class => self.parse_class(),
            Tok::Import => self.parse_import(),
            Tok::Export => {
                self.advance()?; // `export` is accepted and erased (all top-level decls are visible)
                self.parse_stmt_inner()
            }
            // A reserved/contextual word leading a statement that the Core
            // dialect does not lower (`for`, `try`, `async`, `var`, …) — emit a
            // named diagnostic instead of a confusing "expected an expression".
            Tok::Ident(name) if crate::dialect::classify_keyword(name).is_some() => {
                Err(crate::dialect::classify_keyword(name).unwrap().error(self.cur.pos))
            }
            _ => {
                let e = self.parse_expr()?;
                self.eat(&Tok::Semi)?;
                Ok(Stmt::ExprStmt(e))
            }
        }
    }

    fn parse_let(&mut self) -> PResult<Stmt> {
        self.advance()?; // let/const
        let name = self.parse_ident_name("expected binding name after let/const")?;
        // Optional erased type annotation.
        if self.eat(&Tok::Colon)? {
            self.parse_type()?;
        }
        self.expect(&Tok::Assign, "expected '=' in declaration")?;
        let init = self.parse_expr()?;
        self.eat(&Tok::Semi)?;
        Ok(Stmt::Let { name, init })
    }

    /// `(a, b: T, ...)` — parameter names with erased type annotations.
    fn parse_params(&mut self) -> PResult<Vec<String>> {
        self.expect(&Tok::LParen, "expected '(' for parameters")?;
        let mut params = Vec::new();
        if !self.at(&Tok::RParen) {
            loop {
                let name = self.parse_ident_name("expected parameter name")?;
                if self.eat(&Tok::Colon)? {
                    self.parse_type()?;
                }
                params.push(name);
                if !self.eat(&Tok::Comma)? {
                    break;
                }
            }
        }
        self.expect(&Tok::RParen, "expected ')' after parameters")?;
        Ok(params)
    }

    fn parse_function(&mut self) -> PResult<Stmt> {
        self.advance()?; // function
        let name = self.parse_ident_name("expected function name")?;
        let params = self.parse_params()?;
        // Optional erased return type.
        if self.eat(&Tok::Colon)? {
            self.parse_type()?;
        }
        let body = self.parse_brace_body()?;
        Ok(Stmt::Function { name, params, body })
    }

    fn parse_brace_body(&mut self) -> PResult<Vec<Stmt>> {
        self.expect(&Tok::LBrace, "expected '{'")?;
        let mut body = Vec::new();
        while !self.at(&Tok::RBrace) && !self.at(&Tok::Eof) {
            body.push(self.parse_stmt()?);
        }
        self.expect(&Tok::RBrace, "expected '}'")?;
        Ok(body)
    }

    fn parse_class(&mut self) -> PResult<Stmt> {
        self.advance()?; // class
        let name = self.parse_ident_name("expected class name")?;
        self.expect(&Tok::LBrace, "expected '{' for class body")?;
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        let mut ctor = None;
        while !self.at(&Tok::RBrace) && !self.at(&Tok::Eof) {
            if self.at(&Tok::Constructor) {
                self.advance()?;
                let params = self.parse_params()?;
                let body = self.parse_brace_body()?;
                ctor = Some(crate::ast::Method { name: String::from("constructor"), params, body });
                continue;
            }
            // member name
            let mname = match self.advance()?.tok {
                Tok::Ident(s) => s,
                _ => return Err(CompileError::new("expected class member name", self.pos())),
            };
            if self.at(&Tok::LParen) {
                // method
                let params = self.parse_params()?;
                if self.eat(&Tok::Colon)? {
                    self.parse_type()?;
                }
                let body = self.parse_brace_body()?;
                methods.push(crate::ast::Method { name: mname, params, body });
            } else {
                // field: optional `: T`, optional `= init` (init ignored at decl), `;`
                if self.eat(&Tok::Colon)? {
                    self.parse_type()?;
                }
                if self.eat(&Tok::Assign)? {
                    let _ = self.parse_expr()?; // field initializers run in ctor; declared default ignored
                }
                self.eat(&Tok::Semi)?;
                fields.push(mname);
            }
        }
        self.expect(&Tok::RBrace, "expected '}' to close class")?;
        Ok(Stmt::Class { name, fields, ctor, methods })
    }

    fn parse_import(&mut self) -> PResult<Stmt> {
        self.advance()?; // import
        self.expect(&Tok::LBrace, "expected '{' in import")?;
        let mut names = Vec::new();
        if !self.at(&Tok::RBrace) {
            loop {
                names.push(self.parse_ident_name("expected imported name")?);
                if !self.eat(&Tok::Comma)? {
                    break;
                }
            }
        }
        self.expect(&Tok::RBrace, "expected '}' in import")?;
        if !self.at(&Tok::From) {
            return Err(CompileError::new("expected 'from' in import", self.pos()));
        }
        self.advance()?; // from
        let path = match self.advance()?.tok {
            Tok::Str(s) => s,
            _ => return Err(CompileError::new("expected module path string", self.pos())),
        };
        self.eat(&Tok::Semi)?;
        Ok(Stmt::Import { names, path })
    }

    fn parse_return(&mut self) -> PResult<Stmt> {
        self.advance()?; // return
        if self.at(&Tok::Semi) || self.at(&Tok::RBrace) || self.at(&Tok::Eof) {
            self.eat(&Tok::Semi)?;
            return Ok(Stmt::Return(None));
        }
        let e = self.parse_expr()?;
        self.eat(&Tok::Semi)?;
        Ok(Stmt::Return(Some(e)))
    }

    fn parse_if(&mut self) -> PResult<Stmt> {
        self.advance()?; // if
        self.expect(&Tok::LParen, "expected '(' after if")?;
        let cond = self.parse_expr()?;
        self.expect(&Tok::RParen, "expected ')' after if condition")?;
        let then_branch = Box::new(self.parse_stmt()?);
        let else_branch =
            if self.eat(&Tok::Else)? { Some(Box::new(self.parse_stmt()?)) } else { None };
        Ok(Stmt::If { cond, then_branch, else_branch })
    }

    fn parse_while(&mut self) -> PResult<Stmt> {
        self.advance()?; // while
        self.expect(&Tok::LParen, "expected '(' after while")?;
        let cond = self.parse_expr()?;
        self.expect(&Tok::RParen, "expected ')' after while condition")?;
        let body = Box::new(self.parse_stmt()?);
        Ok(Stmt::While { cond, body })
    }

    fn parse_block(&mut self) -> PResult<Stmt> {
        self.expect(&Tok::LBrace, "expected '{'")?;
        let mut stmts = Vec::new();
        while !self.at(&Tok::RBrace) && !self.at(&Tok::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        self.expect(&Tok::RBrace, "expected '}'")?;
        Ok(Stmt::Block(stmts))
    }

    fn parse_ident_name(&mut self, what: &'static str) -> PResult<String> {
        match self.advance()?.tok {
            Tok::Ident(s) => Ok(s),
            _ => Err(CompileError::new(what, self.pos())),
        }
    }

    // ----- types (parsed then erased) -----

    fn parse_type(&mut self) -> PResult<()> {
        self.parse_type_primary()?;
        loop {
            if self.at(&Tok::Pipe) || self.at(&Tok::Amp) {
                self.advance()?;
                self.parse_type_primary()?;
            } else {
                break;
            }
        }
        Ok(())
    }

    fn parse_type_primary(&mut self) -> PResult<()> {
        if self.eat(&Tok::LParen)? {
            self.parse_type()?;
            self.expect(&Tok::RParen, "expected ')' in type")?;
        } else {
            // A type name: an identifier, or a keyword usable as a type
            // (`undefined`, `true`/`false` literal types). All erased.
            match &self.cur.tok {
                Tok::Ident(_) | Tok::Undefined | Tok::True | Tok::False => {
                    self.advance()?;
                }
                _ => return Err(CompileError::new("expected a type", self.cur.pos)),
            }
        }
        // Array suffixes `T[]`.
        while self.at(&Tok::LBracket) {
            self.advance()?;
            self.expect(&Tok::RBracket, "expected ']' in array type")?;
        }
        Ok(())
    }

    // ----- expressions (precedence climbing) -----

    fn parse_expr(&mut self) -> PResult<Expr> {
        self.parse_assignment()
    }

    fn parse_assignment(&mut self) -> PResult<Expr> {
        let lhs = self.parse_logic_or()?;
        if self.at(&Tok::Assign) {
            self.advance()?;
            let rhs = self.parse_assignment()?;
            return match lhs {
                Expr::Ident(name) => Ok(Expr::Assign(name, Box::new(rhs))),
                Expr::Member(obj, name) => Ok(Expr::AssignMember(obj, name, Box::new(rhs))),
                _ => Err(CompileError::new("invalid assignment target", self.pos())),
            };
        }
        Ok(lhs)
    }

    fn parse_logic_or(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_logic_and()?;
        while self.at(&Tok::PipePipe) {
            self.advance()?;
            let rhs = self.parse_logic_and()?;
            lhs = Expr::Logic(LogicOp::Or, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_logic_and(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_equality()?;
        while self.at(&Tok::AmpAmp) {
            self.advance()?;
            let rhs = self.parse_equality()?;
            lhs = Expr::Logic(LogicOp::And, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_equality(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_relational()?;
        loop {
            let op = match self.cur.tok {
                Tok::EqEqEq => BinOp::StrictEq,
                Tok::NotEqEq => BinOp::StrictNe,
                Tok::EqEq => BinOp::LooseEq,
                Tok::NotEq => BinOp::LooseNe,
                _ => break,
            };
            self.advance()?;
            let rhs = self.parse_relational()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_relational(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_additive()?;
        loop {
            let op = match self.cur.tok {
                Tok::Lt => BinOp::Lt,
                Tok::Le => BinOp::Le,
                Tok::Gt => BinOp::Gt,
                Tok::Ge => BinOp::Ge,
                _ => break,
            };
            self.advance()?;
            let rhs = self.parse_additive()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_additive(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_multiplicative()?;
        loop {
            let op = match self.cur.tok {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance()?;
            let rhs = self.parse_multiplicative()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_multiplicative(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_exponent()?;
        loop {
            let op = match self.cur.tok {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Mod,
                _ => break,
            };
            self.advance()?;
            let rhs = self.parse_exponent()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_exponent(&mut self) -> PResult<Expr> {
        let lhs = self.parse_unary()?;
        if self.at(&Tok::StarStar) {
            self.advance()?;
            // Right-associative.
            let rhs = self.parse_exponent()?;
            return Ok(Expr::Binary(BinOp::Pow, Box::new(lhs), Box::new(rhs)));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> PResult<Expr> {
        match self.cur.tok {
            Tok::Minus => {
                self.advance()?;
                Ok(Expr::Unary(UnOp::Neg, Box::new(self.parse_unary()?)))
            }
            Tok::Bang => {
                self.advance()?;
                Ok(Expr::Unary(UnOp::Not, Box::new(self.parse_unary()?)))
            }
            Tok::Plus => {
                self.advance()?;
                self.parse_unary() // unary plus is a no-op for our numeric subset
            }
            _ => self.parse_postfix(),
        }
    }

    /// Member access (`.name`) and calls (`(args)`), left-associative.
    fn parse_postfix(&mut self) -> PResult<Expr> {
        let mut e = self.parse_primary()?;
        loop {
            if self.eat(&Tok::Dot)? {
                let name = self.parse_ident_name("expected property name after '.'")?;
                e = Expr::Member(Box::new(e), name);
            } else if self.at(&Tok::LParen) {
                self.advance()?;
                let mut args = Vec::new();
                if !self.at(&Tok::RParen) {
                    loop {
                        args.push(self.parse_expr()?);
                        if !self.eat(&Tok::Comma)? {
                            break;
                        }
                    }
                }
                self.expect(&Tok::RParen, "expected ')' to close call")?;
                e = Expr::Call(Box::new(e), args);
            } else {
                break;
            }
        }
        Ok(e)
    }

    fn parse_primary(&mut self) -> PResult<Expr> {
        self.enter()?;
        let r = self.parse_primary_inner();
        self.leave();
        r
    }

    fn parse_primary_inner(&mut self) -> PResult<Expr> {
        let pos = self.cur.pos;
        let tok = self.advance()?.tok;
        match tok {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::True => Ok(Expr::Bool(true)),
            Tok::False => Ok(Expr::Bool(false)),
            Tok::Undefined => Ok(Expr::Undefined),
            Tok::Ident(name) => Ok(Expr::Ident(name)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::This => Ok(Expr::This),
            Tok::New => {
                let cname = self.parse_ident_name("expected class name after 'new'")?;
                self.expect(&Tok::LParen, "expected '(' after class name")?;
                let mut args = Vec::new();
                if !self.at(&Tok::RParen) {
                    loop {
                        args.push(self.parse_expr()?);
                        if !self.eat(&Tok::Comma)? {
                            break;
                        }
                    }
                }
                self.expect(&Tok::RParen, "expected ')' after constructor arguments")?;
                Ok(Expr::New(cname, args))
            }
            Tok::LParen => {
                let e = self.parse_expr()?;
                self.expect(&Tok::RParen, "expected ')'")?;
                Ok(e)
            }
            // Named diagnostics for out-of-tier literal forms (Extended tier).
            Tok::LBracket => Err(crate::dialect::Unsupported {
                feature: "array literals",
                avail: crate::dialect::Availability::Extended,
                reason: "arrays are not in the Core dialect yet",
            }
            .error(pos)),
            Tok::LBrace => Err(crate::dialect::Unsupported {
                feature: "object literals",
                avail: crate::dialect::Availability::Extended,
                reason: "object literals are not in the Core dialect yet (use a class)",
            }
            .error(pos)),
            _ => Err(CompileError::new("expected an expression", pos)),
        }
    }
}
