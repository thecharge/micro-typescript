//! Lowering: MTSC-TS AST → MTSC-1 bytecode (VM-SPEC §3.5, §4 lowering).
//!
//! A [`Compiler`] owns the shared constant/string pool and the prototype table;
//! each function, method, constructor, and the top-level `main` body is lowered
//! by a per-prototype [`Lower`]. Functions become prototypes called via the
//! sliding-window `CALL`/`CLOSURE`; classes lower to dynamic objects whose
//! methods are per-instance closures stored as properties (`GET_PROP`/
//! `SET_PROP`), so member access needs no static type map.

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;

use mtsc_core::halop;
use mtsc_core::isa::{Instr, Op};
use mtsc_core::module::{Const, Module, Proto, ReprMode, Tier};

use crate::ast::{BinOp, Expr, LogicOp, Method, Stmt, UnOp};
use crate::error::{CompileError, Pos};
use crate::BoardPins;

/// Register addressing limit: an `RK` C-operand uses a 7-bit register index, so
/// keep all registers below 128 (a program needing more is rejected cleanly).
const REG_LIMIT: u16 = 128;

#[derive(Clone)]
struct ClassInfo {
    name: String,
    ctor: Option<u32>,
    methods: Vec<(String, u32)>,
}

/// Shared compilation state across all prototypes.
struct Compiler<'b> {
    consts: Vec<Const>,
    strings: Vec<String>,
    protos: Vec<Option<Proto>>,
    funcs: Vec<(String, u32)>,
    classes: Vec<ClassInfo>,
    board: &'b BoardPins,
}

impl<'b> Compiler<'b> {
    fn new(board: &'b BoardPins) -> Self {
        Compiler {
            consts: Vec::new(),
            strings: Vec::new(),
            protos: Vec::new(),
            funcs: Vec::new(),
            classes: Vec::new(),
            board,
        }
    }

    fn intern(&mut self, s: &str) -> u32 {
        if let Some(i) = self.strings.iter().position(|x| x == s) {
            return i as u32;
        }
        let i = self.strings.len() as u32;
        self.strings.push(String::from(s));
        i
    }

    fn konst_number(&mut self, n: f64) -> u32 {
        for (i, c) in self.consts.iter().enumerate() {
            if let Const::Number(m) = c {
                if m.to_bits() == n.to_bits() {
                    return i as u32;
                }
            }
        }
        let i = self.consts.len() as u32;
        self.consts.push(Const::Number(n));
        i
    }

    /// Constant-pool index of a `Str` const for `s` (interning the string).
    fn str_const(&mut self, s: &str) -> u32 {
        let id = self.intern(s);
        for (i, c) in self.consts.iter().enumerate() {
            if let Const::Str(d) = c {
                if *d == id {
                    return i as u32;
                }
            }
        }
        let i = self.consts.len() as u32;
        self.consts.push(Const::Str(id));
        i
    }

    fn reserve_proto(&mut self) -> u32 {
        let i = self.protos.len() as u32;
        self.protos.push(None);
        i
    }
    fn find_func(&self, name: &str) -> Option<u32> {
        self.funcs.iter().find(|(n, _)| n == name).map(|(_, i)| *i)
    }
    fn find_class(&self, name: &str) -> Option<ClassInfo> {
        self.classes.iter().find(|c| c.name == name).cloned()
    }
}

/// Per-prototype lowerer.
struct Lower<'a, 'b> {
    c: &'a mut Compiler<'b>,
    code: Vec<Instr>,
    scopes: Vec<Vec<(String, u8)>>,
    locals_top: u16,
    temp: u16,
    max_reg: u16,
    has_this: bool,
}

impl<'a, 'b> Lower<'a, 'b> {
    fn new(c: &'a mut Compiler<'b>, has_this: bool) -> Self {
        Lower {
            c,
            code: Vec::new(),
            scopes: alloc::vec![Vec::new()],
            locals_top: 0,
            temp: 0,
            max_reg: 0,
            has_this,
        }
    }

    fn here(&self) -> usize {
        self.code.len()
    }
    fn emit(&mut self, i: Instr) -> usize {
        let idx = self.code.len();
        self.code.push(i);
        idx
    }
    fn konst(&mut self, n: f64) -> u32 {
        self.c.konst_number(n)
    }
    fn strk(&mut self, s: &str) -> Result<u8, CompileError> {
        let idx = self.c.str_const(s);
        if idx >= 256 {
            return Err(CompileError::new("too many string constants", Pos::default()));
        }
        Ok(idx as u8)
    }

    fn note_reg(&mut self, r: u16) {
        if r + 1 > self.max_reg {
            self.max_reg = r + 1;
        }
    }
    fn alloc_local(&mut self, name: String) -> Result<u8, CompileError> {
        if is_reserved(&name) {
            return Err(CompileError::new_owned(
                alloc::format!("'{name}' is a reserved name and cannot be declared"),
                Pos::default(),
            ));
        }
        if self.locals_top >= REG_LIMIT {
            return Err(CompileError::new("too many local variables", Pos::default()));
        }
        let r = self.locals_top as u8;
        self.locals_top += 1;
        self.note_reg(self.locals_top - 1);
        if self.temp < self.locals_top {
            self.temp = self.locals_top;
        }
        self.scopes.last_mut().expect("scope").push((name, r));
        Ok(r)
    }
    fn reset_temps(&mut self) {
        self.temp = self.locals_top;
    }
    fn alloc_temp(&mut self) -> Result<u8, CompileError> {
        if self.temp >= REG_LIMIT {
            return Err(CompileError::new(
                "expression too complex (out of registers)",
                Pos::default(),
            ));
        }
        let r = self.temp as u8;
        self.temp += 1;
        self.note_reg(self.temp - 1);
        Ok(r)
    }
    fn resolve(&self, name: &str) -> Option<u8> {
        for scope in self.scopes.iter().rev() {
            for (n, r) in scope.iter().rev() {
                if n == name {
                    return Some(*r);
                }
            }
        }
        None
    }
    fn patch_jmp(&mut self, idx: usize, target: usize) {
        let sbx = target as i32 - (idx as i32 + 1);
        self.code[idx] = Instr::asbx(Op::Jmp, 0, sbx);
    }

    fn stmt(&mut self, s: &Stmt) -> Result<(), CompileError> {
        self.reset_temps();
        match s {
            Stmt::Let { name, init } => {
                let reg = self.alloc_local(name.clone())?;
                self.expr_into(init, reg)?;
            }
            Stmt::Return(Some(e)) => {
                let t = self.alloc_temp()?;
                self.expr_into(e, t)?;
                self.emit(Instr::abc(Op::Return, t, 2, 0));
            }
            Stmt::Return(None) => {
                self.emit(Instr::abc(Op::Return, 0, 1, 0));
            }
            Stmt::ExprStmt(e) => {
                let t = self.alloc_temp()?;
                self.expr_into(e, t)?;
            }
            Stmt::Block(stmts) => {
                self.scopes.push(Vec::new());
                for s in stmts {
                    self.stmt(s)?;
                }
                self.scopes.pop();
            }
            Stmt::If { cond, then_branch, else_branch } => {
                let t = self.alloc_temp()?;
                self.expr_into(cond, t)?;
                self.emit(Instr::abc(Op::Test, t, 0, 0));
                let jelse = self.emit(Instr::asbx(Op::Jmp, 0, 0));
                self.stmt(then_branch)?;
                if let Some(eb) = else_branch {
                    let jend = self.emit(Instr::asbx(Op::Jmp, 0, 0));
                    let here = self.here();
                    self.patch_jmp(jelse, here);
                    self.stmt(eb)?;
                    let here2 = self.here();
                    self.patch_jmp(jend, here2);
                } else {
                    let here = self.here();
                    self.patch_jmp(jelse, here);
                }
            }
            Stmt::While { cond, body } => {
                let start = self.here();
                let t = self.alloc_temp()?;
                self.expr_into(cond, t)?;
                self.emit(Instr::abc(Op::Test, t, 0, 0));
                let jend = self.emit(Instr::asbx(Op::Jmp, 0, 0));
                self.stmt(body)?;
                let jback = self.emit(Instr::asbx(Op::Jmp, 0, 0));
                self.patch_jmp(jback, start);
                let here = self.here();
                self.patch_jmp(jend, here);
            }
            Stmt::Function { .. } | Stmt::Class { .. } | Stmt::Import { .. } => {
                return Err(CompileError::new(
                    "functions, classes, and imports must be at the top level",
                    Pos::default(),
                ));
            }
        }
        Ok(())
    }

    fn expr_into(&mut self, e: &Expr, dst: u8) -> Result<(), CompileError> {
        match e {
            Expr::Num(n) => {
                let k = self.konst(*n);
                self.emit(Instr::abx(Op::LoadK, dst, k));
            }
            Expr::Str(s) => {
                let k = self.c.str_const(s);
                self.emit(Instr::abx(Op::LoadK, dst, k));
            }
            Expr::Bool(b) => {
                self.emit(Instr::abc(Op::LoadBool, dst, *b as u16, 0));
            }
            Expr::Undefined => {
                self.emit(Instr::abc(Op::LoadUndef, dst, 0, 0));
            }
            Expr::This => {
                if !self.has_this {
                    return Err(CompileError::new(
                        "'this' is only valid inside a method",
                        Pos::default(),
                    ));
                }
                if dst != 0 {
                    self.emit(Instr::abc(Op::Move, dst, 0, 0));
                }
            }
            Expr::Ident(name) => {
                if let Some(r) = self.resolve(name) {
                    if r != dst {
                        self.emit(Instr::abc(Op::Move, dst, r as u16, 0));
                    }
                } else if let Some(n) = self.c.board.get(name) {
                    // Board pin constants (e.g. LED) usable without declaration.
                    let k = self.konst(n);
                    self.emit(Instr::abx(Op::LoadK, dst, k));
                } else if let Some(u) = crate::dialect::classify_global(name) {
                    return Err(u.error_named(name, Pos::default()));
                } else {
                    return Err(CompileError::new_owned(
                        alloc::format!("undefined variable '{name}'"),
                        Pos::default(),
                    ));
                }
            }
            Expr::Unary(op, x) => {
                self.expr_into(x, dst)?;
                let o = match op {
                    UnOp::Neg => Op::Neg,
                    UnOp::Not => Op::Not,
                };
                self.emit(Instr::abc(o, dst, dst as u16, 0));
            }
            Expr::Binary(op, l, r) => {
                self.expr_into(l, dst)?;
                let rt = self.alloc_temp()?;
                self.expr_into(r, rt)?;
                self.emit_binary(*op, dst, dst, rt);
            }
            Expr::Logic(op, l, r) => {
                self.expr_into(l, dst)?;
                let test_c = match op {
                    LogicOp::And => 0,
                    LogicOp::Or => 1,
                };
                self.emit(Instr::abc(Op::Test, dst, 0, test_c));
                let j = self.emit(Instr::asbx(Op::Jmp, 0, 0));
                self.expr_into(r, dst)?;
                let here = self.here();
                self.patch_jmp(j, here);
            }
            Expr::Assign(name, val) => {
                let r = self.resolve(name).ok_or_else(|| {
                    CompileError::new_owned(
                        alloc::format!("assignment to undefined variable '{name}'"),
                        Pos::default(),
                    )
                })?;
                self.expr_into(val, r)?;
                if r != dst {
                    self.emit(Instr::abc(Op::Move, dst, r as u16, 0));
                }
            }
            Expr::Member(obj, name) => {
                let oreg = self.alloc_temp()?;
                self.expr_into(obj, oreg)?;
                let k = self.strk(name)?;
                self.emit(Instr::abc(Op::GetProp, dst, oreg as u16, k as u16));
            }
            Expr::AssignMember(obj, name, val) => {
                let oreg = self.alloc_temp()?;
                self.expr_into(obj, oreg)?;
                let vreg = self.alloc_temp()?;
                self.expr_into(val, vreg)?;
                let k = self.strk(name)?;
                self.emit(Instr::abc(Op::SetProp, oreg, k as u16, vreg as u16));
                if dst != vreg {
                    self.emit(Instr::abc(Op::Move, dst, vreg as u16, 0));
                }
            }
            Expr::New(cname, args) => {
                self.lower_new(cname, args, dst)?;
            }
            Expr::Call(callee, args) => {
                self.lower_call(callee, args, dst)?;
            }
        }
        Ok(())
    }

    fn lower_new(&mut self, cname: &str, args: &[Expr], dst: u8) -> Result<(), CompileError> {
        let info = match self.c.find_class(cname) {
            Some(i) => i,
            None => {
                if let Some(u) = crate::dialect::classify_global(cname) {
                    return Err(u.error_named(cname, Pos::default()));
                }
                return Err(CompileError::new_owned(
                    alloc::format!("unknown class '{cname}'"),
                    Pos::default(),
                ));
            }
        };
        let obj = self.alloc_temp()?;
        self.emit(Instr::abx(Op::NewObj, obj, 0));
        // Install each method as a per-instance closure property.
        for (mname, midx) in &info.methods {
            let creg = self.alloc_temp()?;
            self.emit(Instr::abx(Op::Closure, creg, *midx));
            let k = self.strk(mname)?;
            self.emit(Instr::abc(Op::SetProp, obj, k as u16, creg as u16));
        }
        // Run the constructor with `this` = obj.
        if let Some(ctor_idx) = info.ctor {
            let rbase = self.alloc_temp()?;
            self.emit(Instr::abx(Op::Closure, rbase, ctor_idx));
            let rthis = self.alloc_temp()?;
            self.emit(Instr::abc(Op::Move, rthis, obj as u16, 0));
            for a in args {
                let rt = self.alloc_temp()?;
                self.expr_into(a, rt)?;
            }
            let nargs_total = 1 + args.len();
            self.emit(Instr::abc(Op::Call, rbase, (nargs_total + 1) as u16, 1));
            // 0 results
        }
        if dst != obj {
            self.emit(Instr::abc(Op::Move, dst, obj as u16, 0));
        }
        Ok(())
    }

    fn lower_call(&mut self, callee: &Expr, args: &[Expr], dst: u8) -> Result<(), CompileError> {
        // Built-in console.log
        if let Expr::Member(obj, method) = callee {
            if let Expr::Ident(ns) = obj.as_ref() {
                if ns == "console" && method == "log" {
                    if args.is_empty() {
                        self.emit(Instr::abc(Op::HalCall, dst, halop::CONSOLE_LOG, 0));
                    }
                    for a in args {
                        let t = self.alloc_temp()?;
                        self.expr_into(a, t)?;
                        self.emit(Instr::abc(Op::HalCall, dst, halop::CONSOLE_LOG, t as u16));
                    }
                    return Ok(());
                }
            }
        }
        // Built-in HAL functions: lower to a HALCALL whose single argument
        // encodes the TS arguments as `sum(arg[i] * multiplier[i])`.
        if let Expr::Ident(name) = callee {
            if let Some((op, encoders)) = hal_builtin(name) {
                if args.len() != encoders.len() {
                    return Err(CompileError::new_owned(
                        alloc::format!("{name} takes {} argument(s)", encoders.len()),
                        Pos::default(),
                    ));
                }
                let acc = self.alloc_temp()?;
                let zero = self.konst(0.0);
                self.emit(Instr::abx(Op::LoadK, acc, zero));
                for (idx, mult) in encoders {
                    let t = self.alloc_temp()?;
                    self.expr_into(&args[*idx], t)?;
                    if *mult != 1.0 {
                        let k = self.alloc_temp()?;
                        let kidx = self.konst(*mult);
                        self.emit(Instr::abx(Op::LoadK, k, kidx));
                        self.emit(Instr::abc(Op::Mul, t, t as u16, k as u16));
                    }
                    self.emit(Instr::abc(Op::Add, acc, acc as u16, t as u16));
                }
                self.emit(Instr::abc(Op::HalCall, dst, op, acc as u16));
                return Ok(());
            }
            // String-argument HAL built-ins: the single argument is a string,
            // emitted as the HALCALL argument directly (a heap handle) — the VM
            // resolves it and routes to `Host::hal_call_str`.
            if let Some(op) = hal_str_builtin(name) {
                if args.len() != 1 {
                    return Err(CompileError::new_owned(
                        alloc::format!("{name} takes 1 string argument"),
                        Pos::default(),
                    ));
                }
                let t = self.alloc_temp()?;
                self.expr_into(&args[0], t)?;
                self.emit(Instr::abc(Op::HalCall, dst, op, t as u16));
                return Ok(());
            }
        }
        self.lower_user_call(callee, args, dst)
    }

    fn lower_user_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        dst: u8,
    ) -> Result<(), CompileError> {
        match callee {
            Expr::Ident(name) => {
                let idx = match self.c.find_func(name) {
                    Some(i) => i,
                    None => {
                        if let Some(u) = crate::dialect::classify_global(name) {
                            return Err(u.error_named(name, Pos::default()));
                        }
                        return Err(CompileError::new_owned(
                            alloc::format!("unknown function '{name}'"),
                            Pos::default(),
                        ));
                    }
                };
                let rbase = self.alloc_temp()?;
                self.emit(Instr::abx(Op::Closure, rbase, idx));
                for a in args {
                    let rt = self.alloc_temp()?;
                    self.expr_into(a, rt)?;
                }
                self.emit(Instr::abc(Op::Call, rbase, (args.len() + 1) as u16, 2));
                if dst != rbase {
                    self.emit(Instr::abc(Op::Move, dst, rbase as u16, 0));
                }
                Ok(())
            }
            Expr::Member(obj, mname) => {
                // Method call: load the method closure property, pass `this`.
                let oreg = self.alloc_temp()?;
                self.expr_into(obj, oreg)?;
                let rbase = self.alloc_temp()?;
                let k = self.strk(mname)?;
                self.emit(Instr::abc(Op::GetProp, rbase, oreg as u16, k as u16));
                let rthis = self.alloc_temp()?;
                self.emit(Instr::abc(Op::Move, rthis, oreg as u16, 0));
                for a in args {
                    let rt = self.alloc_temp()?;
                    self.expr_into(a, rt)?;
                }
                let nargs_total = 1 + args.len();
                self.emit(Instr::abc(Op::Call, rbase, (nargs_total + 1) as u16, 2));
                if dst != rbase {
                    self.emit(Instr::abc(Op::Move, dst, rbase as u16, 0));
                }
                Ok(())
            }
            _ => Err(CompileError::new("unsupported call target", Pos::default())),
        }
    }

    fn emit_binary(&mut self, op: BinOp, dst: u8, b: u8, c: u8) {
        let (o, negate) = match op {
            BinOp::Add => (Op::Add, false),
            BinOp::Sub => (Op::Sub, false),
            BinOp::Mul => (Op::Mul, false),
            BinOp::Div => (Op::Div, false),
            BinOp::Mod => (Op::Mod, false),
            BinOp::Pow => (Op::Pow, false),
            BinOp::StrictEq => (Op::Eq, false),
            BinOp::StrictNe => (Op::Eq, true),
            BinOp::LooseEq => (Op::LooseEq, false),
            BinOp::LooseNe => (Op::LooseEq, true),
            BinOp::Lt => (Op::Lt, false),
            BinOp::Le => (Op::Le, false),
            BinOp::Gt => (Op::Gt, false),
            BinOp::Ge => (Op::Ge, false),
        };
        self.emit(Instr::abc(o, dst, b as u16, c as u16));
        if negate {
            self.emit(Instr::abc(Op::Not, dst, dst as u16, 0));
        }
    }

    fn finish(mut self, num_params: u8) -> Proto {
        self.emit(Instr::abc(Op::Return, 0, 1, 0)); // terminator: return undefined
        let num_regs = self.max_reg.clamp(2, 255) as u8;
        let mut p = Proto::new(num_params, num_regs.max(num_params));
        p.code = self.code;
        p
    }
}

/// Lower a merged statement list (imported declarations followed by the main
/// program) to a runnable [`Module`] whose entry prototype is index 0.
pub fn lower_program(stmts: &[Stmt], board: &BoardPins) -> Result<Module, CompileError> {
    let mut c = Compiler::new(board);
    let _main = c.reserve_proto(); // proto 0 = main

    // Hoist function and class prototype indices.
    for s in stmts {
        match s {
            Stmt::Function { name, .. } | Stmt::Class { name, .. } if is_reserved(name) => {
                return Err(CompileError::new_owned(
                    alloc::format!("'{name}' is a reserved name and cannot be declared"),
                    Pos::default(),
                ));
            }
            Stmt::Function { name, .. } => {
                let idx = c.reserve_proto();
                c.funcs.push((name.clone(), idx));
            }
            Stmt::Class { name, ctor, methods, .. } => {
                let ctor_idx = if ctor.is_some() { Some(c.reserve_proto()) } else { None };
                let mut m = Vec::new();
                for meth in methods {
                    let idx = c.reserve_proto();
                    m.push((meth.name.clone(), idx));
                }
                c.classes.push(ClassInfo { name: name.clone(), ctor: ctor_idx, methods: m });
            }
            _ => {}
        }
    }

    // Lower the top-level main body (skip declarations and imports).
    {
        let mut lo = Lower::new(&mut c, false);
        for s in stmts {
            match s {
                Stmt::Function { .. } | Stmt::Class { .. } | Stmt::Import { .. } => {}
                other => lo.stmt(other)?,
            }
        }
        let proto = lo.finish(0);
        c.protos[0] = Some(proto);
    }

    // Lower functions.
    for s in stmts {
        if let Stmt::Function { name, params, body } = s {
            let idx = c.find_func(name).expect("hoisted") as usize;
            let mut lo = Lower::new(&mut c, false);
            for p in params {
                lo.alloc_local(p.clone())?;
            }
            for st in body {
                lo.stmt(st)?;
            }
            let proto = lo.finish(params.len() as u8);
            c.protos[idx] = Some(proto);
        }
    }

    // Lower class constructors and methods (param 0 = `this`).
    for s in stmts {
        if let Stmt::Class { name, ctor, methods, .. } = s {
            let info = c.find_class(name).expect("hoisted");
            if let (Some(ctor_idx), Some(ctor_m)) = (info.ctor, ctor.as_ref()) {
                lower_method(&mut c, ctor_idx as usize, ctor_m)?;
            }
            for (mi, meth) in methods.iter().enumerate() {
                let idx = info.methods[mi].1 as usize;
                lower_method(&mut c, idx, meth)?;
            }
        }
    }

    let mut module = Module::new(Tier::Core, ReprMode::Either);
    module.constants = c.consts;
    module.strings = c.strings;
    for p in c.protos {
        module.protos.push(p.expect("every reserved prototype is lowered"));
    }
    Ok(module)
}

/// Reserved module/namespace names a program may import but MUST NOT declare or
/// shadow (SYS-SPEC §2.5).
fn is_reserved(name: &str) -> bool {
    matches!(
        name,
        "board"
            | "digitalio"
            | "busio"
            | "analogio"
            | "pwmio"
            | "microcontroller"
            | "machine"
            | "os"
            | "time"
            | "random"
            | "json"
            | "struct"
    )
}

/// The HAL built-in functions and how their arguments encode into the single
/// `HALCALL` argument: `sum(arg[index] * multiplier)`.
/// HAL built-ins whose single argument is a **string** (lowered as a string
/// handle, dispatched via `Host::hal_call_str`).
fn hal_str_builtin(name: &str) -> Option<u16> {
    Some(match name {
        "wifiSsid" => halop::WIFI_SSID,
        "wifiPassword" => halop::WIFI_PASSWORD,
        "bleKeyboard" => halop::BLE_HID_START,
        "bleSendText" => halop::BLE_SEND_TEXT,
        "httpServe" => halop::HTTP_SERVE,
        _ => return None,
    })
}

fn hal_builtin(name: &str) -> Option<(u16, &'static [(usize, f64)])> {
    Some(match name {
        "pinMode" => (halop::PIN_MODE, &[(0, 8.0), (1, 1.0)]),
        "digitalWrite" => (halop::GPIO_SET, &[(0, 2.0), (1, 1.0)]),
        "digitalRead" => (halop::GPIO_GET, &[(0, 1.0)]),
        "analogWrite" => (halop::PWM_SET, &[(0, 65536.0), (1, 1.0)]),
        "analogRead" => (halop::ADC_READ, &[(0, 1.0)]),
        "delay" => (halop::DELAY, &[(0, 1.0)]),
        "now" => (halop::NOW, &[]),
        "i2cWriteByte" => (halop::I2C_WRITE, &[(0, 65536.0), (1, 256.0), (2, 1.0)]),
        "i2cReadByte" => (halop::I2C_READ, &[(0, 256.0), (1, 1.0)]),
        "spiTransfer" => (halop::SPI_XFER, &[(0, 256.0), (1, 1.0)]),
        "uartWriteByte" => (halop::UART_WRITE, &[(0, 256.0), (1, 1.0)]),
        // Addressable RGB LED (WS2812): neopixel(r, g, b) → 0xRRGGBB.
        "neopixel" => (halop::WS2812, &[(0, 65536.0), (1, 256.0), (2, 1.0)]),
        "temperatureC" => (halop::TEMP_READ, &[]),
        "serialReadByte" => (halop::SERIAL_READ, &[]),
        // Radio (numeric/no-arg ops; the string ops are in `hal_str_builtin`).
        "wifiConnect" => (halop::WIFI_CONNECT, &[]),
        "wifiStatus" => (halop::WIFI_STATUS, &[]),
        "wifiIp" => (halop::WIFI_IP, &[]),
        "bleSendKey" => (halop::BLE_SEND_KEY, &[(0, 1.0)]),
        "httpParam" => (halop::HTTP_PARAM, &[]),
        // Configurable bus pins, packed into the single HALCALL argument (design D7).
        "i2cConfig" => (
            halop::I2C_CONFIG,
            &[(0, 1_099_511_627_776.0), (1, 4_294_967_296.0), (2, 16_777_216.0), (3, 1.0)],
        ),
        "spiConfig" => (
            halop::SPI_CONFIG,
            &[
                (0, 549_755_813_888.0),
                (1, 17_179_869_184.0),
                (2, 536_870_912.0),
                (3, 16_777_216.0),
                (4, 1.0),
            ],
        ),
        "uartConfig" => (
            halop::UART_CONFIG,
            &[(0, 1_099_511_627_776.0), (1, 4_294_967_296.0), (2, 16_777_216.0), (3, 1.0)],
        ),
        _ => return None,
    })
}

fn lower_method(c: &mut Compiler, idx: usize, m: &Method) -> Result<(), CompileError> {
    let mut lo = Lower::new(c, true);
    lo.alloc_local(String::from("this"))?; // register 0
    for p in &m.params {
        lo.alloc_local(p.clone())?;
    }
    for st in &m.body {
        lo.stmt(st)?;
    }
    let proto = lo.finish((1 + m.params.len()) as u8);
    c.protos[idx] = Some(proto);
    Ok(())
}
