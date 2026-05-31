# Debugging a board (with an ST-Link)

When a board acts up — it does not show up, it freezes, or the drive will not
read — you need to **see inside the chip while it runs.** A small USB gadget
called an **ST-Link** lets you do that. This page is the simple how-to.

## What you need

- An **ST-Link** (a cheap USB dongle, often "ST-Link V2"). It plugs into your PC.
- **Four jumper wires** to connect the ST-Link to the board.
- The debug tool on your PC. Install it **once**:

```bash
make debug-tools
```

(That installs `probe-rs`, the program that talks to the ST-Link. You may also
need to give your user permission to use USB probes — the command prints a link
for that.)

## Plug the ST-Link into the board (4 wires)

Connect **like to like**. Same names on both sides.

```mermaid
flowchart LR
    subgraph ST-Link
      A[SWDIO]
      B[SWCLK]
      C[GND]
      D[3V3]
    end
    subgraph Board
      A2[SWDIO / DIO]
      B2[SWCLK / CLK]
      C2[GND]
      D2[3V3]
    end
    A --- A2
    B --- B2
    C --- C2
    D --- D2
```

| ST-Link pin | Black Pill pin | Pico pin |
|-------------|----------------|----------|
| SWDIO | **DIO** (PA13) | **SWDIO** (debug pads at the board edge) |
| SWCLK | **CLK** (PA14) | **SWCLK** |
| GND | **GND** | **GND** |
| 3V3 | **3V3** | 3V3 (or power the Pico by USB) |

The Black Pill has a row of 4 pins labelled `3V3 DIO CLK GND` next to the chip —
that is the one.

## The one command

Once the ST-Link is wired up:

```bash
make blackpill-debug      # for the Black Pill (STM32)
make pico-debug           # for the Pico (RP2040)
```

This does three things in one go:
1. Puts the firmware on the chip through the ST-Link (no buttons needed).
2. Starts it running.
3. **Watches** — if the chip crashes (a "hard fault") or resets, it tells you,
   instead of the board silently dying.

To stop watching, press **Ctrl-C**.

```mermaid
flowchart LR
    A["make blackpill-debug"] --> B[ST-Link loads the firmware]
    B --> C[Chip runs]
    C --> D{Crash or reset?}
    D -- yes --> E[probe-rs prints where it stopped]
    D -- no --> F[Keeps running; Ctrl-C to stop]
```

> The ST-Link also flashes **without** any BOOT0/NRST button dance. So even when
> the USB on the board is broken, you can still load and run firmware:
> `make blackpill-flash-stlink`.

## The Black Pill USB problem (what to look for)

Right now the Black Pill's **drive** firmware has a bug: the drive shows up, but
the computer cannot read it — the kernel log shows `Hardware Error` and the board
keeps resetting. The reading happens over USB, and that read is failing on the
real chip.

When you debug it, watch for:

- Does it **crash** (hard fault) right when the computer tries to read the drive?
  `make blackpill-debug` will print that.
- Or does it just **stall** (no crash, but the read never finishes)?

Both point at the USB "FIFO" (the small memory the USB uses to send data). The
likely fix is in `ports/stm32/boards/blackpill/src/main.rs` around the USB setup.

**Tip:** to test the *engine* (not the drive) on the real chip today, use the
serial firmware, which does not use the broken read path:

```bash
make blackpill-flash-cdc    # then tap NRST, then:
make blackpill-monitor
```

You should see the program's `console.log` messages. That proves the chip, the
clock, and the engine all work — only the drive's USB read is broken.

## Seeing messages from inside the firmware (next step)

Right now the firmware does not print its own debug messages. To get live
messages over the ST-Link (called **defmt** logging), the firmware needs a small
amount of logging code added. That is a follow-up task; once it is in,
`make blackpill-debug` will show those messages too.

## Quick checklist when a board misbehaves

1. `make devices` — is the board even seen?
2. Wire the ST-Link (4 wires) and run `make blackpill-debug` (or `make pico-debug`).
3. Read what it prints when the problem happens (crash vs stall).
4. For the engine only, use `make blackpill-flash-cdc` + `make blackpill-monitor`.
