//! AST for the MTSC-TS Core subset. Type annotations are parsed and erased
//! (DIALECT §2): they never appear here.

extern crate alloc;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    StrictEq,
    StrictNe,
    LooseEq,
    LooseNe,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicOp {
    And,
    Or,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Bool(bool),
    Undefined,
    Ident(String),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Logic(LogicOp, Box<Expr>, Box<Expr>),
    /// Assignment to an existing binding: `name = value`.
    Assign(String, Box<Expr>),
    /// Member access `obj.name`.
    Member(Box<Expr>, String),
    /// Member assignment `obj.name = value`.
    AssignMember(Box<Expr>, String, Box<Expr>),
    /// Call `callee(args...)`.
    Call(Box<Expr>, Vec<Expr>),
    /// `new ClassName(args...)`.
    New(String, Vec<Expr>),
    /// The `this` binding (valid inside methods/constructors).
    This,
    /// A string literal.
    Str(String),
}

/// A class method or constructor body.
#[derive(Clone, Debug, PartialEq)]
pub struct Method {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
// `ExprStmt` intentionally echoes the enum name (it is the standard term).
#[allow(clippy::enum_variant_names)]
pub enum Stmt {
    /// `let`/`const name [: T] = init;` — `T` is erased.
    Let {
        name: String,
        init: Expr,
    },
    Return(Option<Expr>),
    ExprStmt(Expr),
    If {
        cond: Expr,
        then_branch: Box<Stmt>,
        else_branch: Option<Box<Stmt>>,
    },
    While {
        cond: Expr,
        body: Box<Stmt>,
    },
    Block(Vec<Stmt>),
    Function {
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
    },
    Class {
        name: String,
        fields: Vec<String>,
        ctor: Option<Method>,
        methods: Vec<Method>,
    },
    Import {
        names: Vec<String>,
        path: String,
    },
}
