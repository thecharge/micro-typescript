## Context

`synopsys-usb-otg` 0.4 sizes the OTG FIFOs minimally (bulk-IN = 16 words, RX ≈ 46)
and re-applies that sizing in `configure_all` on every USB bus reset. The crate
exposes no public API to set FIFO sizes. The WeAct C/HAL reference, known to work
on this exact board, uses RX=128 / EP0-TX=64 / bulk-IN-TX=128 words.

## Goals / Non-Goals

**Goals:** match the WeAct FIFO layout so bulk-IN transfers are reliable and the
drive mounts promptly; survive re-enumeration.

**Non-Goals:** vendoring/patching the USB crate; changing the Pico; reworking the
SCSI handlers (the data-phase fix is the separate `fix-msc-read-overrun` change).

## Decisions

### D1. Size the FIFOs in the USB crate's reset path (vendored patch) — NOT a post-config register poke
**First attempt (rejected, reverted):** write the FIFO registers from the
firmware once the device reports `Configured`, with a FIFO flush. This **broke
enumeration** (`can't set config #1, error -110`): `state() == Configured`
becomes true *during* the SET_CONFIGURATION control transfer, so flushing the
FIFOs there corrupts the EP0 status stage. FIFOs cannot be safely resized/flushed
mid-operation.

**Chosen:** vendor `synopsys-usb-otg` 0.4.0 (`ports/stm32/vendor/synopsys-usb-otg`)
and change one line in `endpoint_memory.rs::allocate_tx_buffer`: full-size
(>=64-byte) IN endpoints get a **128-word** TX FIFO (the WeAct value) instead of
the crate's 16-word minimum; small interrupt endpoints keep 16. The crate then
programs these sizes in `configure_all` **at USB reset** — the correct moment,
before any transfer, with the crate's own flush sequence — so there is no EP0
corruption and it automatically survives re-enumeration. Wired with
`[patch.crates-io]` in the blackpill `Cargo.toml`. Fits both MSC
(RX 46 + EP0 128 + bulk 128 = 302) and CDC (46 + 128 + 16 + 128 = 318) within the
320-word budget.

## Risks / Trade-offs

- [Resizing FIFOs after endpoints are active] → done once, immediately on the
  `Configured` transition, before any bulk transfer, with a FIFO flush; safe in
  that window. If a bus reset re-shrinks them, the flag re-applies on re-config.
- [Bulk-IN assumed to be EP1] → matches the WeAct reference and usb-device's
  allocation order (first bulk IN after EP0). Verified on hardware.

## Migration Plan

Add `apply_usb_fifo()` + the `Configured`-transition hook in the MSC loop;
`make blackpill-flash`; confirm fast enumerate/mount and clean reads.

## Open Questions

- Does enumeration speed up too, or only the probe? (Measured on hardware.)
