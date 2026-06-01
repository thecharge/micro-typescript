//! TinyUSB device transport (the `tinyusb` feature).
//!
//! This is the only board-specific seam: it links the bundled TinyUSB C stack
//! and bridges its callbacks into the portable core. TinyUSB owns the device
//! controller driver (RP2040: `rp2040` DCD; STM32F4: `dwc2` DCD — selected in
//! `build.rs` by target), enumeration, and the BOT/ACM class state machines;
//! we supply descriptors and serve SCSI + CDC bytes.
//!
//! The firmware registers its storage + console once via [`register`], then
//! constructs a [`TinyUsb`] and calls [`UsbStack::init`] / [`UsbStack::poll`].
//!
//! Hardware bring-up note: the Rust core (descriptors, the SCSI bridge, the CDC
//! ring) is unit-tested on the host; this FFI layer is exercised on silicon
//! once the ARM C toolchain is available to compile TinyUSB.

// The `tud_*` callbacks are C-ABI entry points with fixed signatures; TinyUSB
// hands them caller-owned pointers we must dereference. The deref safety is
// documented per-call with `// SAFETY:` notes.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use core::ffi::c_void;
use core::ptr;

use crate::{desc::Descriptors, msc::Storage, Console, UsbStack};

// Registered by the firmware before `init`. Single-core firmware accesses these
// only from the cooperative loop / USB IRQ on the same core.
static mut STORAGE: *mut (dyn Storage + 'static) = ptr::null_mut::<DummyStorage>() as *mut _;
static mut CONSOLE: *mut Console = ptr::null_mut();
static mut DESC: Option<Descriptors> = None;
// Scratch for the UTF-16 string descriptor callback.
const STRBUF_LEN: usize = 32;
static mut STRBUF: [u16; STRBUF_LEN] = [0; STRBUF_LEN];

struct DummyStorage;
impl Storage for DummyStorage {
    fn block_count(&self) -> u32 {
        0
    }
    fn ready(&self) -> bool {
        false
    }
    fn read10(&mut self, _lba: u32, _offset: u32, _buf: &mut [u8]) -> i32 {
        -1
    }
    fn write10(&mut self, _lba: u32, _offset: u32, _buf: &[u8]) -> i32 {
        -1
    }
}

/// Register the disk + console the USB callbacks serve. Call once at boot,
/// before [`TinyUsb::init`], with owners that live for the program ('static).
///
/// # Safety
/// `storage` and `console` must remain valid and exclusively owned by the USB
/// core for the rest of the program.
pub unsafe fn register(storage: *mut (dyn Storage + 'static), console: *mut Console) {
    STORAGE = storage;
    CONSOLE = console;
    DESC = Some(Descriptors::new());
}

fn storage() -> Option<&'static mut (dyn Storage + 'static)> {
    // SAFETY: set once at boot via `register`; single-core access from the loop.
    unsafe { STORAGE.as_mut() }
}

fn console() -> Option<&'static mut Console> {
    // SAFETY: as above.
    unsafe { CONSOLE.as_mut() }
}

// The public `tusb_init` / `tud_task` / `tud_cdc_*` names are header inline
// wrappers; we call the underlying exported symbols directly. `tud_cdc_*`
// operate on CDC interface 0.
extern "C" {
    fn tusb_rhport_init(rhport: u8, rh_init: *const c_void) -> bool;
    fn tud_task_ext(timeout_ms: u32, in_isr: bool);
    fn tud_mounted() -> bool;
    fn tud_cdc_n_available(itf: u8) -> u32;
    fn tud_cdc_n_read(itf: u8, buffer: *mut c_void, bufsize: u32) -> u32;
    fn tud_cdc_n_write(itf: u8, buffer: *const c_void, bufsize: u32) -> u32;
    fn tud_cdc_n_write_flush(itf: u8) -> u32;
}

/// The TinyUSB-backed [`UsbStack`].
pub struct TinyUsb {
    _priv: (),
}

impl Default for TinyUsb {
    fn default() -> Self {
        Self::new()
    }
}

impl TinyUsb {
    pub fn new() -> Self {
        TinyUsb { _priv: () }
    }
}

impl UsbStack for TinyUsb {
    fn init(&mut self) {
        // SAFETY: TinyUSB init for rhport 0; mode comes from tusb_config.h
        // (CFG_TUSB_RHPORT0_MODE), so a null rh_init is correct.
        unsafe {
            tusb_rhport_init(0, ptr::null());
        }
    }

    fn poll(&mut self) {
        // SAFETY: cooperative single call; pumps the device task then CDC bytes.
        unsafe {
            tud_task_ext(0, false);
            if let Some(con) = console() {
                // Host -> device: pull available bytes into the rx ring.
                let mut byte = 0u8;
                while tud_cdc_n_available(0) > 0 {
                    if tud_cdc_n_read(0, &mut byte as *mut u8 as *mut c_void, 1) == 1 {
                        con.push_rx(byte);
                    } else {
                        break;
                    }
                }
                // Device -> host: drain the tx ring to the endpoint.
                let mut wrote = false;
                while let Some(b) = con.pop_tx() {
                    if tud_cdc_n_write(0, &b as *const u8 as *const c_void, 1) == 1 {
                        wrote = true;
                    } else {
                        break;
                    }
                }
                if wrote {
                    tud_cdc_n_write_flush(0);
                }
            }
        }
    }

    fn mounted(&self) -> bool {
        // SAFETY: pure query into TinyUSB.
        unsafe { tud_mounted() }
    }
}

// ----- TinyUSB callbacks (C ABI) ---------------------------------------------

#[no_mangle]
pub extern "C" fn tud_descriptor_device_cb() -> *const u8 {
    // SAFETY: DESC is set in `register` before enumeration; addr_of! avoids
    // forming a reference to the mutable static.
    unsafe {
        match (*ptr::addr_of!(DESC)).as_ref() {
            Some(d) => d.device().as_ptr(),
            None => ptr::null(),
        }
    }
}

#[no_mangle]
pub extern "C" fn tud_descriptor_configuration_cb(_index: u8) -> *const u8 {
    // SAFETY: as above.
    unsafe {
        match (*ptr::addr_of!(DESC)).as_ref() {
            Some(d) => d.config().as_ptr(),
            None => ptr::null(),
        }
    }
}

#[no_mangle]
pub extern "C" fn tud_descriptor_string_cb(index: u8, _langid: u16) -> *const u16 {
    // SAFETY: single-core scratch accessed via a raw pointer (no reference to
    // the mutable static); length bounded by STRBUF_LEN.
    unsafe {
        let buf = ptr::addr_of_mut!(STRBUF) as *mut u16;
        if index == 0 {
            // Language ID descriptor (English-US).
            *buf = (0x03 << 8) | 4;
            *buf.add(1) = 0x0409;
            return buf as *const u16;
        }
        let text: &[u8] = match index {
            1 => b"MTSC",
            2 => b"MTSC-1",
            3 => b"MTSC1-0001",
            _ => return ptr::null(),
        };
        let n = text.len().min(STRBUF_LEN - 1);
        for (i, &c) in text[..n].iter().enumerate() {
            *buf.add(i + 1) = c as u16;
        }
        // First u16: bLength (bytes) in low byte, descriptor type 0x03 in high.
        *buf = (0x03 << 8) | ((n as u16 + 1) * 2);
        buf as *const u16
    }
}

#[no_mangle]
pub extern "C" fn tud_msc_test_unit_ready_cb(_lun: u8) -> bool {
    storage().map(|s| s.ready()).unwrap_or(false)
}

#[no_mangle]
pub extern "C" fn tud_msc_capacity_cb(_lun: u8, block_count: *mut u32, block_size: *mut u16) {
    if let Some(s) = storage() {
        // SAFETY: TinyUSB passes valid out-pointers.
        unsafe {
            *block_count = s.block_count();
            *block_size = s.block_size() as u16;
        }
    }
}

#[no_mangle]
pub extern "C" fn tud_msc_inquiry_cb(
    _lun: u8,
    vendor_id: *mut u8,
    product_id: *mut u8,
    product_rev: *mut u8,
) {
    fn fill(dst: *mut u8, src: &[u8], n: usize) {
        // SAFETY: TinyUSB-owned fixed buffers (8/16/4); we write exactly n.
        unsafe {
            for i in 0..n {
                *dst.add(i) = if i < src.len() { src[i] } else { b' ' };
            }
        }
    }
    fill(vendor_id, b"MTSC", 8);
    fill(product_id, b"MTSC-1 Drive", 16);
    fill(product_rev, b"1.0", 4);
}

#[no_mangle]
pub extern "C" fn tud_msc_read10_cb(
    _lun: u8,
    lba: u32,
    offset: u32,
    buffer: *mut c_void,
    bufsize: u32,
) -> i32 {
    match storage() {
        // SAFETY: TinyUSB buffer is valid for `bufsize`.
        Some(s) => {
            let buf =
                unsafe { core::slice::from_raw_parts_mut(buffer as *mut u8, bufsize as usize) };
            s.read10(lba, offset, buf)
        }
        None => -1,
    }
}

#[no_mangle]
pub extern "C" fn tud_msc_write10_cb(
    _lun: u8,
    lba: u32,
    offset: u32,
    buffer: *mut u8,
    bufsize: u32,
) -> i32 {
    match storage() {
        // SAFETY: TinyUSB buffer is valid for `bufsize`.
        Some(s) => {
            let buf = unsafe { core::slice::from_raw_parts(buffer, bufsize as usize) };
            s.write10(lba, offset, buf)
        }
        None => -1,
    }
}

#[no_mangle]
pub extern "C" fn tud_msc_scsi_cb(
    _lun: u8,
    _scsi_cmd: *const u8,
    _buffer: *mut c_void,
    _bufsize: u16,
) -> i32 {
    // No vendor commands; TinyUSB handles the mandatory SCSI set itself.
    0
}
