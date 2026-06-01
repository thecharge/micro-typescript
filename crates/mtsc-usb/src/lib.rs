#![no_std]
//! Board-agnostic USB device core for MTSC-1 (SYS-SPEC §5.4).
//!
//! The device exposes a **composite MSC + CDC** interface: a mass-storage drive
//! (edit-and-run workflow) plus a serial console (logs / REPL). The same core
//! serves every board — RP2040, STM32F4, future families — because the parts
//! that differ per silicon are confined to two seams:
//!
//! - the [`UsbStack`] trait (init / poll / mounted state), implemented by the
//!   board's transport (here, the TinyUSB device controller driver), and
//! - the [`Storage`] trait, which the MSC class calls to serve SCSI READ(10) /
//!   WRITE(10). [`mtsc_fs::Volume`] implements it, so MSC traffic lands in the
//!   exact same RAM image the on-chip compiler reads and the flash backend
//!   persists — one source of truth, no second copy of the disk.
//!
//! Everything here is portable `no_std` Rust and host-testable: [`desc`] emits
//! the descriptor bytes, [`Storage`] is exercised against a `RamDisk`-backed
//! `Volume`, and [`cdc::Console`] is a plain ring buffer. The C transport lives
//! behind the `tinyusb` feature in [`tusb`]; it is the only part that needs an
//! ARM C compiler, and it routes its `tud_*` callbacks straight into this core.

extern crate alloc;

pub mod cdc;
pub mod desc;
pub mod msc;

#[cfg(feature = "tinyusb")]
pub mod tusb;

pub use cdc::Console;
pub use desc::Descriptors;
pub use msc::Storage;

/// USB Vendor/Product the device enumerates as. Shared by every board so the
/// host sees one consistent MTSC-1 device regardless of silicon.
pub const VID: u16 = 0x1209; // pid.codes community VID
pub const PID: u16 = 0x4d54; // "MT" — MTSC-1 composite MSC+CDC

/// The pluggable USB transport for a board (SYS-SPEC §5.4).
///
/// A port implements this over its device-controller driver. With the
/// `tinyusb` feature the implementation is [`tusb::TinyUsb`], which drives the
/// bundled TinyUSB stack; a board only has to call [`UsbStack::init`] once and
/// [`UsbStack::poll`] from its run loop.
pub trait UsbStack {
    /// Bring up the device controller and enumerate (non-blocking).
    fn init(&mut self);
    /// Service pending USB work. Call frequently from the cooperative loop;
    /// never blocks longer than one transfer.
    fn poll(&mut self);
    /// `true` once the host has configured the device (drive + serial live).
    fn mounted(&self) -> bool;
}
