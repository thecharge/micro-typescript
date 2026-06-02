//! The execution engine (VM-SPEC §7).
//!
//! A register-based interpreter over a sliding register window, with gas
//! metering that bounds work between cooperative yields. `run_slice` executes up
//! to a gas budget and returns a [`Slice`]; suspension is *returning from the
//! function* (the state is the [`Vm`] struct), not stack unwinding (§7.1).
//!
//! Implemented core opcodes: data movement, IEEE arithmetic, typed integer fast
//! paths with overflow fallback, comparison/logic, control flow, sliding-window
//! call/return, slot-based object/array ops, block scoping, `typeof`, closures
//! (closed-by-value baseline), `await` suspension plumbing, and host dispatch.
//! Dynamic prototype walks (`GetProp`/`SetProp`), generators (`Yield`/`Resume`),
//! and `instanceof` report a clean [`Trap::Unsupported`] pending their tasks.

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use mtsc_mem::{Handle, HandleTable, MemError, MemStats, RegionId};
use mtsc_value::{Tag, ValueRepr};

use crate::gas::{cost, DEFAULT_GAS_BUDGET, EXT_DEFAULT_COST};
use crate::isa::{Instr, Op, RK_B_CONST, RK_C_CONST};
use crate::module::{Const, Module};
use crate::trap::Trap;

/// Objects live in the handle table; the language sees only handles (§8.4).
#[derive(Clone, Debug)]
pub enum HeapObject<V> {
    /// `fields` is the slot-based layout store (`GET_FIELD`/`SET_FIELD`);
    /// `props` is the dynamic name-keyed store (`GET_PROP`/`SET_PROP`), keyed by
    /// interned string id from the module's string table.
    Object {
        layout: u16,
        fields: Vec<V>,
        props: Vec<(u32, V)>,
    },
    Array(Vec<V>),
    Str(String),
    Closure {
        proto: u32,
        upvals: Vec<V>,
    },
}

/// The result of running one slice (§7.1).
#[derive(Debug)]
pub enum Slice<V> {
    /// Gas budget exhausted; the executor may run other tasks and resume.
    Yielded,
    /// The script awaited a pending host future; resume with [`Vm::resume`].
    Awaiting(u64),
    /// The entry frame returned this value.
    Done(V),
    /// A clean VM trap.
    Trap(Trap),
}

/// The host bridge for `HALCALL` and async resumption (VM-SPEC §9.1).
pub trait Host<V: ValueRepr> {
    /// Dispatch HAL operation `op` with `arg`, returning the result value.
    fn hal_call(&mut self, op: u16, arg: V) -> V {
        let _ = (op, arg);
        V::undefined()
    }
    /// Receive a `console.log` of a string value (the VM resolves the text from
    /// its heap, which the host cannot see).
    fn console_str(&mut self, s: &str) {
        let _ = s;
    }
    /// Dispatch a HAL operation whose argument is a **string** (e.g.
    /// `wifiSsid("x")`). The VM resolves the text from its heap and passes it
    /// here; the default treats it as a no-op returning `undefined`.
    fn hal_call_str(&mut self, op: u16, arg: &str) -> V {
        let _ = (op, arg);
        V::undefined()
    }
}

/// A host that does nothing (for pure-compute scripts/tests).
pub struct NullHost;
impl<V: ValueRepr> Host<V> for NullHost {}

struct Frame {
    proto: u32,
    pc: usize,
    base: usize,
    ret_abs: usize,
    nresults: usize,
    region: RegionId,
    alloc_log: Vec<Handle>,
    scope_marks: Vec<usize>,
}

/// Engine configuration (pool sizes, budgets) — from the board profile (§6.1).
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub gas_budget: u32,
    pub max_frames: usize,
    pub handle_capacity: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { gas_budget: DEFAULT_GAS_BUDGET, max_frames: 256, handle_capacity: 4096 }
    }
}

/// The virtual machine.
pub struct Vm<V: ValueRepr, H: Host<V>> {
    module: Module,
    regs: Vec<V>,
    frames: Vec<Frame>,
    closure_upvals: Vec<Vec<V>>, // parallel to frames: captured values per frame
    heap: HandleTable<HeapObject<V>>,
    host: H,
    cfg: Config,
    pending_resume: Option<usize>,
    stats: MemStats,
    ops_this_slice: u64,
    /// Per-instruction trace `(proto, pc, opcode)`, recorded when enabled and
    /// bounded by `trace_cap` (emulator/debugger support, VM-SPEC §10.2.3).
    trace: Vec<(u32, u32, u8)>,
    trace_cap: usize,
}

impl<V: ValueRepr, H: Host<V>> Vm<V, H> {
    /// Create a VM and prime the entry frame for prototype `entry`.
    pub fn new(module: Module, host: H, cfg: Config) -> Result<Self, Trap> {
        let num_regions = cfg.max_frames + 1;
        let mut vm = Vm {
            module,
            regs: Vec::new(),
            frames: Vec::new(),
            closure_upvals: Vec::new(),
            heap: HandleTable::new(cfg.handle_capacity, num_regions),
            host,
            cfg,
            pending_resume: None,
            stats: MemStats::default(),
            ops_this_slice: 0,
            trace: Vec::new(),
            trace_cap: 0,
        };
        let _ = &mut vm.host;
        Ok(vm)
    }

    /// Begin executing prototype `entry` as the top-level frame.
    pub fn start(&mut self, entry: u32) -> Result<(), Trap> {
        let proto = self.module.protos.get(entry as usize).ok_or(Trap::PcOutOfRange)?;
        let num_regs = proto.num_regs as usize;
        self.regs.clear();
        self.regs.resize(num_regs.max(1), V::undefined());
        self.frames.clear();
        self.closure_upvals.clear();
        self.push_frame(entry, 0, 0, 0, Vec::new())?;
        Ok(())
    }

    fn push_frame(
        &mut self,
        proto: u32,
        base: usize,
        ret_abs: usize,
        nresults: usize,
        upvals: Vec<V>,
    ) -> Result<(), Trap> {
        if self.frames.len() >= self.cfg.max_frames {
            return Err(Trap::StackOverflow);
        }
        let region = RegionId(self.frames.len() as u16);
        self.frames.push(Frame {
            proto,
            pc: 0,
            base,
            ret_abs,
            nresults,
            region,
            alloc_log: Vec::new(),
            scope_marks: Vec::new(),
        });
        self.closure_upvals.push(upvals);
        Ok(())
    }

    /// Resume a suspended VM, placing `result` into the awaiting register (§7.6).
    pub fn resume(&mut self, result: V) {
        if let Some(abs) = self.pending_resume.take() {
            if abs < self.regs.len() {
                self.regs[abs] = result;
            }
        }
    }

    /// Borrow the host bridge (e.g. to read a MockHal's recorded trace).
    pub fn host(&self) -> &H {
        &self.host
    }
    /// Mutably borrow the host bridge.
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }
    /// Consume the VM and return its host (e.g. to reuse owned peripherals when
    /// rebuilding the VM after a recompile).
    pub fn into_host(self) -> H {
        self.host
    }

    /// Enable per-instruction tracing, recording up to `cap` entries.
    pub fn enable_trace(&mut self, cap: usize) {
        self.trace_cap = cap;
        self.trace.clear();
    }
    /// The recorded trace `(proto, pc, opcode)` (empty unless tracing enabled).
    pub fn trace(&self) -> &[(u32, u32, u8)] {
        &self.trace
    }

    /// Memory instrumentation snapshot (§10.2.6).
    pub fn stats(&self) -> MemStats {
        let mut s = self.stats;
        s.handle_live = self.heap.live();
        s.handle_high_water = self.heap.high_water();
        s
    }

    /// Borrow a heap object by handle, mapping a stale handle to a clean trap.
    pub fn heap_get(&self, h: Handle) -> Result<&HeapObject<V>, Trap> {
        self.heap.get(h).map_err(map_mem)
    }

    #[inline]
    fn reg(&self, abs: usize) -> V {
        self.regs.get(abs).copied().unwrap_or_else(V::undefined)
    }
    #[inline]
    fn set_reg(&mut self, abs: usize, v: V) {
        if abs >= self.regs.len() {
            self.regs.resize(abs + 1, V::undefined());
        }
        self.regs[abs] = v;
    }

    /// Resolve an RK operand: register or constant-pool number.
    fn rk(&self, base: usize, field: u16, const_flag: u16) -> V {
        if field & const_flag != 0 {
            let idx = (field & !const_flag) as usize;
            match self.module.constants.get(idx) {
                Some(Const::Number(n)) => V::from_number(*n),
                _ => V::undefined(),
            }
        } else {
            self.reg(base + field as usize)
        }
    }

    /// Run up to one gas budget of work, then yield (§7.5).
    pub fn run_slice(&mut self) -> Slice<V> {
        let mut gas_left: i64 = self.cfg.gas_budget as i64;
        self.ops_this_slice = 0;
        loop {
            let (proto_idx, pc, base) = {
                let Some(f) = self.frames.last() else {
                    return Slice::Done(V::undefined());
                };
                (f.proto, f.pc, f.base)
            };
            let instr =
                match self.module.protos.get(proto_idx as usize).and_then(|p| p.code.get(pc)) {
                    Some(i) => *i,
                    None => return Slice::Trap(Trap::PcOutOfRange),
                };
            // Advance pc past this instruction (jumps overwrite below).
            self.frames.last_mut().expect("frame exists").pc = pc + 1;

            if self.trace.len() < self.trace_cap {
                self.trace.push((proto_idx, pc as u32, instr.raw_op()));
            }

            match self.exec(instr, base) {
                Ok(Step::Next) => {}
                Ok(Step::Done(v)) => return Slice::Done(v),
                Ok(Step::Await(token, abs)) => {
                    self.pending_resume = Some(abs);
                    return Slice::Awaiting(token);
                }
                Err(t) => return Slice::Trap(t),
            }

            self.ops_this_slice += 1;
            let g = match instr.op() {
                Some(op) => cost(op) as i64,
                None => EXT_DEFAULT_COST as i64,
            };
            gas_left -= g;
            if gas_left <= 0 {
                return Slice::Yielded; // §7.5 budget yield
            }
        }
    }

    /// Number of opcodes executed in the last slice (for real-time assertions).
    pub fn ops_last_slice(&self) -> u64 {
        self.ops_this_slice
    }

    fn exec(&mut self, instr: Instr, base: usize) -> Result<Step<V>, Trap> {
        let Some(op) = instr.op() else {
            // Extension range with no registered handler → clean trap (§5.8).
            return Err(Trap::UnknownOpcode(instr.raw_op()));
        };
        let a = instr.a() as usize;
        match op {
            Op::Move => {
                let v = self.reg(base + instr.b() as usize);
                self.set_reg(base + a, v);
            }
            Op::LoadK => {
                let v = self.load_const(instr.bx() as usize)?;
                self.set_reg(base + a, v);
            }
            Op::LoadBool => self.set_reg(base + a, V::from_bool(instr.b() != 0)),
            Op::LoadUndef => self.set_reg(base + a, V::undefined()),
            Op::LoadNil => {
                let n = instr.b() as usize;
                for i in 0..=n {
                    self.set_reg(base + a + i, V::undefined());
                }
            }
            Op::Add => {
                let x = self.rk(base, instr.b(), RK_B_CONST);
                let y = self.rk(base, instr.c(), RK_C_CONST);
                if self.is_str(x) || self.is_str(y) {
                    // String concatenation with coercion (ECMAScript `+`).
                    let mut s = self.to_str_lossy(x);
                    s.push_str(&self.to_str_lossy(y));
                    let region = self.frames.last().expect("frame").region;
                    let h = self.heap.alloc(region, HeapObject::Str(s)).map_err(map_mem)?;
                    self.frames.last_mut().expect("frame").alloc_log.push(h);
                    self.set_reg(base + a, V::from_handle(h));
                } else {
                    self.set_reg(base + a, V::from_number(x.as_number() + y.as_number()));
                }
            }
            Op::Sub | Op::Mul | Op::Div | Op::Mod | Op::Pow => {
                let x = self.rk(base, instr.b(), RK_B_CONST).as_number();
                let y = self.rk(base, instr.c(), RK_C_CONST).as_number();
                let r = match op {
                    Op::Sub => x - y,
                    Op::Mul => x * y,
                    Op::Div => x / y,
                    Op::Mod => libm::fmod(x, y),
                    Op::Pow => libm::pow(x, y),
                    _ => unreachable!(),
                };
                self.set_reg(base + a, V::from_number(r));
            }
            Op::Neg => {
                let x = self.reg(base + instr.b() as usize).as_number();
                self.set_reg(base + a, V::from_number(-x));
            }
            Op::IAdd | Op::ISub | Op::IMul => {
                let x = self.rk(base, instr.b(), RK_B_CONST).as_number();
                let y = self.rk(base, instr.c(), RK_C_CONST).as_number();
                let r = int_fast_path(op, x, y);
                self.set_reg(base + a, V::from_number(r));
            }
            Op::Eq => {
                let x = self.rk(base, instr.b(), RK_B_CONST);
                let y = self.rk(base, instr.c(), RK_C_CONST);
                self.set_reg(base + a, V::from_bool(x.strict_eq(y)));
            }
            Op::LooseEq => {
                let x = self.rk(base, instr.b(), RK_B_CONST);
                let y = self.rk(base, instr.c(), RK_C_CONST);
                self.set_reg(base + a, V::from_bool(loose_eq(x, y)));
            }
            Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let x = self.rk(base, instr.b(), RK_B_CONST).as_number();
                let y = self.rk(base, instr.c(), RK_C_CONST).as_number();
                let r = match op {
                    Op::Lt => x < y,
                    Op::Le => x <= y,
                    Op::Gt => x > y,
                    Op::Ge => x >= y,
                    _ => unreachable!(),
                };
                self.set_reg(base + a, V::from_bool(r));
            }
            Op::Not => {
                let t = self.reg(base + instr.b() as usize).is_truthy();
                self.set_reg(base + a, V::from_bool(!t));
            }
            Op::Typeof => {
                let v = self.reg(base + instr.b() as usize);
                let s = self.typeof_str(v);
                let h = self.alloc(base, HeapObject::Str(String::from(s)))?;
                self.set_reg(base + a, V::from_handle(h));
            }
            Op::Jmp => {
                let sbx = instr.sbx();
                let f = self.frames.last_mut().expect("frame");
                // pc already advanced by 1; apply the relative jump.
                f.pc = (f.pc as i64 + sbx as i64) as usize;
            }
            Op::Test => {
                let truthy = self.reg(base + a).is_truthy();
                if truthy != (instr.c() != 0) {
                    let f = self.frames.last_mut().expect("frame");
                    f.pc += 1; // skip the next instruction (branch pairing)
                }
            }
            Op::Call | Op::TailCall => return self.do_call(instr, base),
            Op::Return => return self.do_return(instr, base),
            Op::Closure => {
                let proto = instr.bx();
                let upvals = self.capture_upvals(proto, base)?;
                let h = self.alloc(base, HeapObject::Closure { proto, upvals })?;
                self.set_reg(base + a, V::from_handle(h));
            }
            Op::NewObj => {
                let nfields = self.layout_field_count(instr.bx() as usize);
                let layout = instr.bx() as u16;
                let obj = HeapObject::Object {
                    layout,
                    fields: alloc::vec![V::undefined(); nfields],
                    props: Vec::new(),
                };
                let h = self.alloc(base, obj)?;
                self.set_reg(base + a, V::from_handle(h));
            }
            Op::NewArr => {
                let len = instr.b() as usize;
                let h = self.alloc(base, HeapObject::Array(alloc::vec![V::undefined(); len]))?;
                self.set_reg(base + a, V::from_handle(h));
            }
            Op::GetField => {
                let obj = self.reg(base + instr.b() as usize);
                let slot = instr.c() as usize;
                let v = self.read_field(obj, slot)?;
                self.set_reg(base + a, v);
            }
            Op::SetField => {
                let obj = self.reg(base + a);
                let slot = instr.b() as usize;
                let val = self.rk(base, instr.c(), RK_C_CONST);
                self.write_field(obj, slot, val)?;
            }
            Op::GetIdx => {
                let arr = self.reg(base + instr.b() as usize);
                let idx = self.rk(base, instr.c(), RK_C_CONST).as_number();
                let v = self.read_index(arr, idx)?;
                self.set_reg(base + a, v);
            }
            Op::SetIdx => {
                let arr = self.reg(base + a);
                let idx = self.rk(base, instr.b(), RK_B_CONST).as_number();
                let val = self.rk(base, instr.c(), RK_C_CONST);
                self.write_index(arr, idx, val)?;
            }
            Op::GetUpval => {
                let idx = instr.b() as usize;
                let v = self
                    .closure_upvals
                    .last()
                    .and_then(|u| u.get(idx))
                    .copied()
                    .unwrap_or_else(V::undefined);
                self.set_reg(base + a, v);
            }
            Op::SetUpval => {
                let idx = instr.b() as usize;
                let v = self.reg(base + a);
                if let Some(u) = self.closure_upvals.last_mut() {
                    if idx < u.len() {
                        u[idx] = v;
                    }
                }
            }
            Op::EnterScope => {
                let mark = self.frames.last().expect("frame").alloc_log.len();
                self.frames.last_mut().expect("frame").scope_marks.push(mark);
            }
            Op::LeaveScope => {
                let mark = self.frames.last_mut().expect("frame").scope_marks.pop().unwrap_or(0);
                self.reclaim_scope(mark);
            }
            Op::HalCall => {
                let op_id = instr.b();
                let arg = self.reg(base + instr.c() as usize);
                // A string argument is resolved from the heap and routed to the
                // host as text: `console.log` prints it; any other op goes to
                // `hal_call_str` (e.g. `wifiSsid`, `bleSendText`).
                if self.is_str(arg) {
                    let s = self.to_str_lossy(arg);
                    if op_id == crate::halop::CONSOLE_LOG {
                        self.host.console_str(&s);
                        self.set_reg(base + a, V::undefined());
                    } else {
                        let r = self.host.hal_call_str(op_id, &s);
                        self.set_reg(base + a, r);
                    }
                } else {
                    let r = self.host.hal_call(op_id, arg);
                    self.set_reg(base + a, r);
                }
            }
            Op::Await => {
                // Suspend: token is the awaited value's identity; result lands
                // back in R(A) on resume (§7.6).
                let awaited = self.reg(base + a);
                let token = awaited.as_handle() as u64;
                return Ok(Step::Await(token, base + a));
            }
            Op::GetProp => {
                let objv = self.reg(base + instr.b() as usize);
                let name = self.str_const_id(instr.c() as usize).ok_or(Trap::TypeMismatch)?;
                let v = self.read_prop(objv, name)?;
                self.set_reg(base + a, v);
            }
            Op::SetProp => {
                let objv = self.reg(base + a);
                let name = self.str_const_id(instr.b() as usize).ok_or(Trap::TypeMismatch)?;
                let val = self.rk(base, instr.c(), RK_C_CONST);
                self.write_prop(objv, name, val)?;
            }
            // Deferred to their dedicated tasks; report cleanly, never UB.
            Op::Instanceof | Op::Yield | Op::Resume => return Err(Trap::Unsupported),
        }
        Ok(Step::Next)
    }

    fn do_call(&mut self, instr: Instr, base: usize) -> Result<Step<V>, Trap> {
        let a = instr.a() as usize;
        let nargs = instr.b().saturating_sub(1) as usize;
        let nresults = instr.c().saturating_sub(1) as usize;
        let callee = self.reg(base + a);
        if callee.tag() != Tag::Handle {
            return Err(Trap::TypeMismatch);
        }
        let (proto, upvals) = match self.heap.get(callee.as_handle()).map_err(map_mem)? {
            HeapObject::Closure { proto, upvals } => (*proto, upvals.clone()),
            _ => return Err(Trap::TypeMismatch),
        };
        let new_base = base + a + 1;
        let p = self.module.protos.get(proto as usize).ok_or(Trap::PcOutOfRange)?;
        let need = new_base + (p.num_regs as usize).max(nargs);
        if need > self.regs.len() {
            self.regs.resize(need, V::undefined());
        }
        let ret_abs = base + a;
        let _ = nargs;
        self.push_frame(proto, new_base, ret_abs, nresults, upvals)?;
        Ok(Step::Next)
    }

    fn do_return(&mut self, instr: Instr, base: usize) -> Result<Step<V>, Trap> {
        let a = instr.a() as usize;
        let nret = instr.b().saturating_sub(1) as usize;
        // Collect return values from R(A..A+nret).
        let mut rets: Vec<V> = Vec::with_capacity(nret);
        for i in 0..nret {
            rets.push(self.reg(base + a + i));
        }
        let frame = self.frames.pop().expect("return needs a frame");
        self.closure_upvals.pop();

        if self.frames.is_empty() {
            // Entry frame: its region holds the program's result; keep it alive
            // for the host to inspect. (Escape promotion of nested returns is
            // task 8.5; until then a nested function returning a frame-local
            // object handle is a known limitation.)
            let v = rets.into_iter().next().unwrap_or_else(V::undefined);
            return Ok(Step::Done(v));
        }
        // Reclaim the returning frame's region (arena reset, §8.2): the
        // generation bump makes any surviving handle into it stale (§8.4).
        self.heap.reset_region(frame.region);
        // Place results at the caller's ret slot.
        for (i, v) in rets.into_iter().enumerate().take(frame.nresults) {
            self.set_reg(frame.ret_abs + i, v);
        }
        Ok(Step::Next)
    }

    fn capture_upvals(&mut self, proto: u32, base: usize) -> Result<Vec<V>, Trap> {
        let descs =
            self.module.protos.get(proto as usize).ok_or(Trap::PcOutOfRange)?.upvals.clone();
        let mut out = Vec::with_capacity(descs.len());
        for d in descs {
            // Closed-by-value baseline (full open/closed sharing is task 2.5).
            let v = if d.in_stack {
                self.reg(base + d.index as usize)
            } else {
                self.closure_upvals
                    .last()
                    .and_then(|u| u.get(d.index as usize))
                    .copied()
                    .unwrap_or_else(V::undefined)
            };
            out.push(v);
        }
        Ok(out)
    }

    fn load_const(&mut self, idx: usize) -> Result<V, Trap> {
        match self.module.constants.get(idx).cloned() {
            Some(Const::Number(n)) => Ok(V::from_number(n)),
            Some(Const::Str(id)) => {
                let s = self.module.strings.get(id as usize).cloned().unwrap_or_default();
                // String literals are interned in a module; model as a heap Str.
                let base = self.frames.last().map(|f| f.base).unwrap_or(0);
                let h = self.alloc(base, HeapObject::Str(s))?;
                Ok(V::from_handle(h))
            }
            Some(Const::Layout(_)) | None => Ok(V::undefined()),
        }
    }

    fn layout_field_count(&self, idx: usize) -> usize {
        match self.module.constants.get(idx) {
            Some(Const::Layout(l)) => l.field_reprs.len(),
            _ => 0,
        }
    }

    fn alloc(&mut self, base: usize, obj: HeapObject<V>) -> Result<Handle, Trap> {
        let _ = base;
        let region = self.frames.last().expect("frame").region;
        let h = self.heap.alloc(region, obj).map_err(map_mem)?;
        self.frames.last_mut().expect("frame").alloc_log.push(h);
        Ok(h)
    }

    fn reclaim_scope(&mut self, mark: usize) {
        // Free handles allocated since the scope mark (LEAVE_SCOPE, §8.3).
        let drained: Vec<Handle> = {
            let log = &mut self.frames.last_mut().expect("frame").alloc_log;
            if mark >= log.len() {
                return;
            }
            log.split_off(mark)
        };
        for h in drained {
            let _ = self.heap.free(h);
        }
    }

    /// Whether `v` is a handle to a heap string.
    fn is_str(&self, v: V) -> bool {
        v.tag() == Tag::Handle && matches!(self.heap.get(v.as_handle()), Ok(HeapObject::Str(_)))
    }

    /// Coerce a value to a string (ECMAScript-ish): numbers/bools/undefined/null
    /// to their text, strings to their content, other objects to `[object]`.
    fn to_str_lossy(&self, v: V) -> String {
        use core::fmt::Write as _;
        match v.tag() {
            Tag::Number => {
                let mut s = String::new();
                let _ = write!(s, "{}", v.as_number());
                s
            }
            Tag::Bool => String::from(if v.as_bool() { "true" } else { "false" }),
            Tag::Undef => String::from("undefined"),
            Tag::Null => String::from("null"),
            Tag::Handle => match self.heap.get(v.as_handle()) {
                Ok(HeapObject::Str(s)) => s.clone(),
                _ => String::from("[object]"),
            },
        }
    }

    /// Intern id for a `Const::Str` at constant index `k`.
    fn str_const_id(&self, k: usize) -> Option<u32> {
        match self.module.constants.get(k) {
            Some(Const::Str(id)) => Some(*id),
            _ => None,
        }
    }

    /// Dynamic property read by interned name (`GET_PROP`, §8.4).
    fn read_prop(&self, obj: V, name: u32) -> Result<V, Trap> {
        if obj.tag() != Tag::Handle {
            return Err(Trap::TypeMismatch);
        }
        match self.heap.get(obj.as_handle()).map_err(map_mem)? {
            HeapObject::Object { props, .. } => Ok(props
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| *v)
                .unwrap_or_else(V::undefined)),
            _ => Err(Trap::TypeMismatch),
        }
    }

    /// Dynamic property write by interned name (`SET_PROP`, §8.4).
    fn write_prop(&mut self, obj: V, name: u32, val: V) -> Result<(), Trap> {
        if obj.tag() != Tag::Handle {
            return Err(Trap::TypeMismatch);
        }
        match self.heap.get_mut(obj.as_handle()).map_err(map_mem)? {
            HeapObject::Object { props, .. } => {
                if let Some(e) = props.iter_mut().find(|(k, _)| *k == name) {
                    e.1 = val;
                } else {
                    props.push((name, val));
                }
                Ok(())
            }
            _ => Err(Trap::TypeMismatch),
        }
    }

    fn read_field(&self, obj: V, slot: usize) -> Result<V, Trap> {
        if obj.tag() != Tag::Handle {
            return Err(Trap::TypeMismatch);
        }
        match self.heap.get(obj.as_handle()).map_err(map_mem)? {
            HeapObject::Object { fields, .. } => {
                Ok(fields.get(slot).copied().unwrap_or_else(V::undefined))
            }
            _ => Err(Trap::TypeMismatch),
        }
    }
    fn write_field(&mut self, obj: V, slot: usize, val: V) -> Result<(), Trap> {
        if obj.tag() != Tag::Handle {
            return Err(Trap::TypeMismatch);
        }
        match self.heap.get_mut(obj.as_handle()).map_err(map_mem)? {
            HeapObject::Object { fields, .. } => {
                if slot < fields.len() {
                    fields[slot] = val;
                    Ok(())
                } else {
                    Err(Trap::TypeMismatch)
                }
            }
            _ => Err(Trap::TypeMismatch),
        }
    }
    fn read_index(&self, arr: V, idx: f64) -> Result<V, Trap> {
        if arr.tag() != Tag::Handle {
            return Err(Trap::TypeMismatch);
        }
        match self.heap.get(arr.as_handle()).map_err(map_mem)? {
            HeapObject::Array(elems) => {
                let i = idx as usize;
                // JS semantics: out-of-range read yields undefined.
                Ok(elems.get(i).copied().unwrap_or_else(V::undefined))
            }
            _ => Err(Trap::TypeMismatch),
        }
    }
    fn write_index(&mut self, arr: V, idx: f64, val: V) -> Result<(), Trap> {
        if arr.tag() != Tag::Handle {
            return Err(Trap::TypeMismatch);
        }
        match self.heap.get_mut(arr.as_handle()).map_err(map_mem)? {
            HeapObject::Array(elems) => {
                let i = idx as usize;
                if i >= elems.len() {
                    elems.resize(i + 1, V::undefined()); // JS arrays extend
                }
                elems[i] = val;
                Ok(())
            }
            _ => Err(Trap::TypeMismatch),
        }
    }

    fn typeof_str(&self, v: V) -> &'static str {
        match v.tag() {
            Tag::Number => "number",
            Tag::Bool => "boolean",
            Tag::Undef => "undefined",
            Tag::Null => "object", // typeof null === "object" (DIALECT §9)
            Tag::Handle => match self.heap.get(v.as_handle()) {
                Ok(HeapObject::Closure { .. }) => "function",
                Ok(HeapObject::Str(_)) => "string",
                _ => "object",
            },
        }
    }
}

enum Step<V> {
    Next,
    Done(V),
    Await(u64, usize),
}

#[inline]
fn map_mem(e: MemError) -> Trap {
    match e {
        MemError::StaleHandle => Trap::BadHandle,
        MemError::StackOverflow => Trap::StackOverflow,
        MemError::OutOfMemory | MemError::HandleTableFull => Trap::OutOfMemory,
    }
}

/// Integer fast path with f64 overflow fallback (VM-SPEC §7.4). The result is
/// always the Number the spec mandates.
#[inline]
fn int_fast_path(op: Op, x: f64, y: f64) -> f64 {
    let (xi, yi) = (x as i64, y as i64);
    let in_range = xi as f64 == x && yi as f64 == y;
    if in_range {
        let r = match op {
            Op::IAdd => (xi as i32).checked_add(yi as i32),
            Op::ISub => (xi as i32).checked_sub(yi as i32),
            Op::IMul => (xi as i32).checked_mul(yi as i32),
            _ => None,
        };
        if let Some(v) = r {
            return v as f64;
        }
    }
    // Overflow / non-integer: fall back to float semantics.
    match op {
        Op::IAdd => x + y,
        Op::ISub => x - y,
        Op::IMul => x * y,
        _ => f64::NAN,
    }
}

/// A pragmatic subset of ECMAScript `==` (loose equality) over the value tags
/// the interpreter currently produces (DIALECT §9). Same-tag cases match `===`;
/// `null == undefined` is true; number/bool coerce.
fn loose_eq<V: ValueRepr>(x: V, y: V) -> bool {
    match (x.tag(), y.tag()) {
        (Tag::Null, Tag::Undef) | (Tag::Undef, Tag::Null) => true,
        (Tag::Number, Tag::Number) => x.as_number() == y.as_number(),
        (Tag::Bool, Tag::Number) => (x.as_bool() as i32 as f64) == y.as_number(),
        (Tag::Number, Tag::Bool) => x.as_number() == (y.as_bool() as i32 as f64),
        (Tag::Bool, Tag::Bool) => x.as_bool() == y.as_bool(),
        _ => x.strict_eq(y),
    }
}
