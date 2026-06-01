## Why

The Black Pill USB-MSC drive became unreliable (intermittent ~30–40 s
enumeration with `Timeout while waiting for setup device command` /
`device descriptor read … error -110/-62`, and the on-chip program appearing not
to run). Git archaeology found the cause: the **original working firmware**
(commit `a4be232`) presented a **composite MSC + CDC** USB device
(`composite_with_iads()`, polling `[scsi, serial]`). A later refactor
(`392959a`) replaced it with an **MSC-only** device on the assumption that
"composite MSC+CDC breaks EP0 on this silicon" — but the owner confirms the
composite build is the one that worked. That refactor (and the subsequent
FIFO-sizing experiments) is the regression.

## What Changes

- Revert `ports/stm32/boards/blackpill/src/main.rs` and `Cargo.toml` to the
  `a4be232` baseline: **composite MSC + CDC**, default `synopsys-usb-otg` FIFO
  allocation, original SCSI handlers. Default mode = composite (`DIAG_CDC_ONLY = false`).
- Remove the vendored `synopsys-usb-otg` crate and its `[patch.crates-io]`, and
  the `cdc-only` cargo feature added during debugging — none are needed once the
  composite config is restored.
- Engine/host-side changes from this session (the §7 dialect work, the `now()`
  built-in, docs, OpenSpec) are unaffected.

## Capabilities

### Modified Capabilities
- `stm32-blackpill-hal`: the USB presentation is the composite MSC drive + CDC serial (as originally shipped and verified), not MSC-only.

## Impact

- `ports/stm32/boards/blackpill/src/main.rs`, `Cargo.toml` (reverted to a4be232).
- Deleted: `ports/stm32/vendor/synopsys-usb-otg/` (the debugging FIFO fork).
- Supersedes the experimental `fix-msc-read-overrun` and `fix-stm32-usb-fifo`
  changes (kept in history; their fixes are moot on the composite baseline).
