# Work breakdown — what's left, what's blocked, what to start

A triage of everything still open in `openspec/`, in plain terms, so you can pick
up work without re-reading every spec. Done **2026-05-30** after finishing the
Pico bus HAL. Last updated after completing the dialect-enforcement cluster (§7).

## Recently completed (this session)

- **`rp2040-peripheral-hal` — DONE & ARCHIVED, verified on real silicon.** Pico
  I2C/SPI/UART register-level buses (configurable pins, no-hang timeouts) plus
  GPIO in/out, ADC, `temperatureC`, `now`/`delay`, and the two-way control demo
  were all confirmed on a physical Pico (2026-05-30). Specs merged into
  `openspec/specs/`. Only open Pico item: a real external bus device (sensor/
  analyzer) — `hardware-acceptance` 2.9.
- **`now()` built-in fix** — HIL revealed `now()` was missing from the resident
  compiler's built-in table (op + firmware handler existed); added it + the
  `.d.ts` + a regression test.
- **STM32 first HIL run — PARTIAL.** Flashes over DFU, runs (LED on), MSC drive
  enumerates (`BlackPill Disk`) but **intermittently**; F411 is MSC-or-CDC. See
  the `hardware-acceptance` STATUS note — needs an interactive bench session.
- **Foundation §7 (dialect enforcement), complete (7.1/7.2/7.3/7.4)** —
  conformance-tier classification + named, reasoned diagnostics for every
  out-of-tier / unsupported feature (`for`, `try`, arrays, `window`, `Map`,
  `eval`, `var`, template literals, …), with a 13-case fixture suite
  (`crates/mtsc-resident/{src/dialect.rs,tests/dialect_tiers.rs}`). The resident
  compiler emits `Tier::Core` modules only. Foundation is now **51/114**.

**How to read this**
- **Start now** = host-only, no special hardware or tools; you (or I) can begin today.
- **Blocked: hardware** = needs a physical board / bus device / analyzer.
- **Blocked: decision** = a choice has to be made first, or it'll be done wrong.
- **Blocked: resource** = needs a tool/runtime installed (Node+tsc, wasm target…).

Each open task in OpenSpec now carries the matching tag inline, so the change
files and this doc agree.

## Status snapshot

| Change | Tasks | What's left, in one line |
|--------|-------|--------------------------|
| `rp2040-peripheral-hal` | ✅ archived | Verified on real silicon 2026-05-30; specs merged. |
| `hardware-acceptance` | 12/22 | Pico half DONE on silicon; STM32 half partial (USB enumeration not yet stable). |
| `mtsc1-vm-foundation` | 51/114 | The big build-out. ~47 host-startable, ~12 hardware/decision-blocked. |

The archived `stm32-blackpill-port` had one orphaned item (on-silicon acceptance,
old task 8.2); it now lives in the `hardware-acceptance` change so it isn't lost.

---

## 1. Start now — no blockers (host-only)

These need nothing but the repo and a Rust/TS toolchain. Ordered roughly by
dependency and leverage. The first few are small and self-contained — good
warm-ups; §8 is the big critical-path item.

### 1a. Small, self-contained (best first picks)

- **Foundation 2.5 — upvalues.** Add upvalue descriptors + the open/closed
  upvalue mechanism in `crates/mtsc-core` (the ISA already has CALL/RETURN and
  the register window from 2.4). Atomic steps:
  1. Define an `Upvalue` descriptor (capture: parent slot vs. enclosing upvalue).
  2. Add open-upvalue tracking on the frame stack; close them on frame return.
  3. Bytecode: emit capture lists when lowering a closure (resident compiler).
  4. Test: a counter closure keeps state across calls; nested closures share one cell.
- **Foundation 4.6 — exception unwinding.** On a thrown value, reset each frame's
  arena and run `finally` before releasing the frame.
  1. Walk frames to the matching handler, resetting each frame arena (4.2 already resets on RETURN).
  2. Run pending `finally` blocks in order before release.
  3. Test (emulator): `try/catch/finally` ordering + that arena high-water returns to baseline after a throw (no leak).
- **Foundation §7 — dialect tiers + named diagnostics — ✅ DONE this session**
  (`mtsc-resident/src/dialect.rs` + `tests/dialect_tiers.rs`). Left as a worked
  example of the pattern for the next picks.

### 1b. Compiler front-end finish (§6)

- **6.3** bounded window buffer (`MAX_NEST`, clean over-depth error, panic-mode recovery).
- **6.4** persistent symbol/declaration + string-intern tables surviving across windows.
- **6.6** layout lowering (field order/count/per-field repr tag) + generic erasure to layout.
  (6.5 tsc oracle is **[RESOURCE]** — see §4.)

### 1c. Middle-end IR & optimizer (§8) — the critical path (0/9, all host-only)

This unblocks the `-O` profiles and the Tier-2 JIT. Suggested atomic order:
1. **8.1** Define the SSA-lite, register IR: basic blocks, block parameters,
   explicit control flow. (New crate `crates/mtsc-ir` already stubbed.)
2. **8.9** IR → bytecode lowering/assembler (near-1:1), proven equal to the
   unoptimized interpreter output — do this early so the IR is testable end-to-end.
3. **8.2** `Pass` trait + analysis cache + declarative `requires`/`invalidates`.
4. **8.3** Build profiles `-O0`/`-Os`/`-O2` as ordered pass lists.
5. **8.4** Const-fold/algebraic simplification (IEEE-correct), smi/int-range, IC shape specialization.
6. **8.5** Escape analysis (frame-local / block-local / escaping) + conservative promotion.
7. **8.6** DCE/DSE/CSE/copy-prop, LICM + induction-variable simplification, scope-arena placement.
8. **8.7** Linear-scan register allocation into the ISA window (spills → frame slots).
9. **8.8** Late async lowering (labeled suspend points + live-sets) — pairs with 5.6/5.8.
   Each pass must be **droppable without changing results** (golden rule: semantics preservation).

### 1d. Host-side JIT pieces (§9, the non-device parts)

- **9.1** `Backend` trait + hot-counter promotion (threshold at gas checks) — host side.
- **9.2** Host-side stencil construction + per-ISA stencil library packaging (Thumb-2 first) — `crates/mtsc-stencils`.
- **9.7** Tier-2 optimizing path reusing §8 — **host-AOT first** (no device needed).
- **9.8** Cross-tier differential tests: interpret vs. host-AOT identical output + safepoint-coverage assertion.
  (On-device JIT 9.3/9.6 is **[HW][DECIDE]** — see §3.)

### 1e. Async (§5)

- **5.6** async/await as a resumable state machine (persistent slots, AWAIT/RESUME, `Awaiting` future).
- **5.8** the **host/`unix` step-driver** equivalent of the VM loop is host-startable;
  the Embassy task-loop side is exercised by firmware but the logic lives in shared code.

### 1f. Facades & modules (§10–§11) — mostly TS + host Rust

- **10.3** CircuitPython facades (`board`/`digitalio`/`busio`/`analogio`/`pwmio`/`microcontroller`) as TS → bytecode.
- **10.4** MicroPython `machine` facade over the same trait.
- **10.5** compile-time pin aliasing + runtime `pin_alias` fallback.
- **11.1** deterministic module resolution (relative/alias/reserved/bare), identical host & device.
- **11.2** `.mtb` loader/linker (header validation, prototype mapping, cross-module reloc, native-section mapping, top-level init).
- **11.3** `mtsc.json` + drop-in `/lib` distribution. **11.4** frozen-library baking + frozen-first lookup.
- **11.5** module aliases + import cycles (live bindings, partial records). **11.6** capability-gated dynamic `import()` (both boards have it off, so this is the gate + degrade path).

### 1g. Storage / supervisor / capability / ports / emulator / test / CI (host parts)

- **12.1** FAT over a `BlockDevice` trait (transactional, wear-leveled, mount-time rollback) — testable with a mock block device; today's `fat12.rs` is a per-board copy to generalize. **12.2** single-writer invariant + `@mtsc/storage.remount` flip.
- **13.1** supervisor lifecycle (`boot.ts` once, `main.ts` per reload, fresh-VM reinit). **13.4** safe-mode logic (crash/crash-loop detection, `safemode.ts`, `safeModeReason`) — brown-out detection is the only hardware bit. **13.5** output streaming part (the LED-code part is [HW]).
- **14.3** runtime capability descriptor (in `INFO_UF2.TXT` + `microcontroller`). **14.4** `OptimizerAdapter`/`Backend` adapter contracts + version negotiation. **14.5** graceful-degradation matrix + fallback tests.
- **15.1** shared-bindings/shared-module/ports topology + first-class `unix` port. **15.2** the `#[mtsc_binding]`/`#[mtsc_opcode_ext]`/`#[mtsc_pass]`/`#[mtsc_stencil]`/`#[mtsc_intrinsic]` proc-macros (Rust→TS type map; un-mappable = build error). **15.3** `pins.csv` parsing → `board` module + `pin_alias`. **15.4** `mtsc gen` → deterministic `capset.json` + reserved-name conflict detection. **15.5** projection of the five artifacts.
- **16.2** `Vm` snapshot/restore + free-run/slice/single-step modes. **16.4** virtual USB/MSC/FAT (write `.ts` → resident compile → auto-reload) + virtual bootloader/UF2 (incl. A/B rollback **modelling** — pairs with 12.5). **16.5** virtual display/inputs + selectable Class-A/Class-B board models.
- **17.1** `Device` transport abstraction + `@mtsc/test` (vitest/bun/jest/node:test adapters). **17.6** fuzzers (`.mtb`/UF2/FAT/bytecode) with "trap cleanly or match oracle, never UB" + snapshot fuzzing. **17.8** coverage tooling (cargo-llvm-cov, vitest v8) + the opcode/deopt/fallback/stencil checklist.
- **18.1** merge gate (build all profiles; emulator unit/conformance/differential/property/workflow; fmt/lint/spell; full `tsc`; coverage; size; acyclicity; unsafe-review; spec-sync). **18.4** reproducibility/provenance records (`.mtb` producer metadata; per-release pinned versions + capability profiles).

### Which of these I can start immediately

All of §1 is host-only. §7 is now done; the next cleanest small tickets are
**2.5 (upvalues)** and **4.6 (exception unwinding)**, then **8.1 → 8.9** as the
critical path. Say the word and I'll start on any of them.

---

## 2. Blocked — needs hardware

All captured atomically in the **`hardware-acceptance`** change (23 tasks). None
are doable on the emulator (which already covers the functional behavior).

| Item | Needs | Where |
|------|-------|-------|
| Black Pill on-silicon acceptance (flash, edit-run, LED, PWM, ADC/temp, NaN-box) | 1 Black Pill + USB cable | `hardware-acceptance` §1 |
| Pico GPIO/ADC/timing/bus checks | 1 Pico + USB cable; LED+resistor or meter | `hardware-acceptance` §2.1–2.8 |
| Real I2C/SPI/UART transfer (both boards) | an I2C sensor, **or** SPI/UART loopback jumper, **or** a logic analyzer | `hardware-acceptance` §1.9, §2.9 |
| Foundation 9.6 W^X / exec-region | a board with an executable region (see §3) | foundation 9.6 |
| Foundation 12.5/12.6 A/B OTA + boot-mode entry | a board (real flash banks, hold-pin) | foundation 12.5/12.6 |
| Foundation 13.6 hardware watchdog / brown-out | a board | foundation 13.6 |
| Foundation 17.2 `device` backend, 17.3 attach/discovery | a board on USB | foundation 17.2/17.3 |
| Foundation 18.3 release gate (HIL farm, 24 h soak, OTA-on-hardware) | boards + a soak rig | foundation 18.3 |

**Minimum to unblock the most:** one Pico **and** one Black Pill on a bench, plus
a cheap I2C sensor (or just jumper wires for SPI/UART loopback). That clears the
entire `hardware-acceptance` change.

---

## 3. Blocked — needs your decision

These aren't "hard", they need a call from you so they're not built wrong.

### D1. What is the first real JIT target? (blocks foundation 9.3, 9.6, and the [HW] half of 18.2)
**Finding (falsification):** the on-device JIT tasks assume a board with an
executable region, but **neither existing board has one** — `board.toml` says
`exec_region = "none"` and `jit = "none"` for both the Pico (Class-A) and the
Black Pill (Class-B). So 9.3/9.6 cannot be exercised on anything we can flash today.
Options:
- **(a) Make the Black Pill the Thumb-2 JIT target.** It's Cortex-M4F with RAM to
  spare; give it a small executable RAM region + the W^X cache-maintenance
  sequence. Pro: hardware already in the plan; matches "Thumb-2 first" (9.2).
  Con: real work on a real MCU.
- **(b) Add an RP2350 port.** The foundation already *defines* RP2350 as the
  Class-B baseline-JIT board (task 15.6). Pro: it's the intended target. Con: new
  silicon + new port + you need the board.
- **(c) Emulator-only JIT for now.** Validate the copy-and-patch JIT against a
  *simulated* executable region in the host emulator. Pro: no hardware. Con:
  doesn't prove W^X / cache maintenance on real silicon (golden rule W^X stays unproven).
- **Recommended:** do the **host-side** JIT work now regardless (9.1/9.2/9.7/9.8 in §1d),
  then pick (a) or (b) for the on-device step. Until then 9.3/9.6 stay tagged [HW][DECIDE].

### D2. WASM emulator harness (blocks foundation 16.6)
Decide the toolchain: `wasm32-unknown-unknown` + hand-written JS glue, or
`wasm-pack`/`wasm-bindgen`. Affects how `@mtsc/board-<board>-host` is packaged.
Low stakes; just needs picking before starting.

### D3. Bus acceptance depth (affects `hardware-acceptance` sign-off)
Do you have a logic analyzer / a real I2C device, or only loopback jumpers? With
only jumpers we can prove SPI/UART loopback + the no-hang guarantee, but not a
real multi-device I2C bus. Determines whether §1.9/§2.9 fully close or stay partial.

---

## 4. Blocked — needs a tool/resource

- **Foundation 6.5 — full `tsc` type-check oracle.** Needs a pinned `tsc` on the
  host. Node is already used by the differential oracle (17.4, done), so this is
  **setup, not a hard blocker** — pin the `tsc` version and wire it in.
- **Foundation 16.6 — WASM core.** Needs the `wasm32-unknown-unknown` target
  installed and the harness from D2.
- **`spell` gate locally.** `typos` and `cspell` aren't installed in this
  environment, so `mtsc spell` / `make spell` skip. Install them (or rely on CI)
  before claiming the full gate is green locally.

---

## 5. Suggested order

1. **Warm up + de-risk:** foundation 2.5, 4.6, 7.1, 7.2, 7.4 (small, host-only).
2. **Critical path:** §8 IR & optimizer (8.1 → 8.9), then §1d host-JIT pieces.
3. **In parallel (independent):** §11 modules, §10 facades, §15 ports tooling,
   §16 emulator, §17 test harness — all host-only.
4. **When a board arrives:** run the whole `hardware-acceptance` change; then
   tick `rp2040-peripheral-hal` 3.3/5.2/6.6 and archive it.
5. **Decide D1** (JIT target) before foundation 9.3/9.6/18.2(W^X).

## 6. Where things live

- `openspec/changes/mtsc1-vm-foundation/tasks.md` — every task now tagged
  `[HW]`/`[DECIDE]`/`[RESOURCE]`/`[DEP]` inline; untagged = startable.
- `openspec/changes/rp2040-peripheral-hal/tasks.md` — 32/35; the 3 open tasks
  point here and to `hardware-acceptance`.
- `openspec/changes/hardware-acceptance/` — the atomic on-silicon checklist for
  both boards (+ the acceptance spec and result-recording requirement).
- Run `openspec list` for live counts; `openspec validate <change> --strict` to check a change.
