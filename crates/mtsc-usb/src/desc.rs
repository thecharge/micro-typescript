//! USB descriptors for the composite MSC + CDC device.
//!
//! Layout (matches TinyUSB's `cdc_msc` topology so the bundled stack and these
//! bytes agree): a Misc/IAD device descriptor, then a configuration of three
//! interfaces — CDC communication (ITF 0) + CDC data (ITF 1) + MSC (ITF 2) —
//! wrapped by an Interface Association Descriptor so the host binds the two CDC
//! interfaces as one function. Built here in Rust so the byte layout is
//! reviewable and unit-tested independently of the C transport.

use alloc::vec::Vec;

use crate::{PID, VID};

// Descriptor types.
const DESC_DEVICE: u8 = 0x01;
const DESC_CONFIG: u8 = 0x02;
const DESC_IAD: u8 = 0x0B;
const DESC_INTERFACE: u8 = 0x04;
const DESC_ENDPOINT: u8 = 0x05;
const DESC_CS_INTERFACE: u8 = 0x24;

// Endpoint addresses (IN = 0x80 bit). One notification + two bulk pairs.
const EP_CDC_NOTIF: u8 = 0x81;
const EP_CDC_OUT: u8 = 0x02;
const EP_CDC_IN: u8 = 0x82;
const EP_MSC_OUT: u8 = 0x03;
const EP_MSC_IN: u8 = 0x83;

const EP_BULK: u8 = 0x02;
const EP_INTERRUPT: u8 = 0x03;
const FS_BULK_MPS: u16 = 64;
const NOTIF_MPS: u16 = 8;

/// Total length of the configuration descriptor (config + CDC + MSC).
pub const CONFIG_TOTAL_LEN: usize = 9 + 66 + 23;
/// Device descriptor length.
pub const DEVICE_LEN: usize = 18;

/// The descriptor set, assembled once at construction.
pub struct Descriptors {
    device: [u8; DEVICE_LEN],
    config: Vec<u8>,
}

impl Default for Descriptors {
    fn default() -> Self {
        Self::new()
    }
}

impl Descriptors {
    pub fn new() -> Self {
        Descriptors { device: device_descriptor(), config: config_descriptor() }
    }

    /// The 18-byte device descriptor.
    pub fn device(&self) -> &[u8] {
        &self.device
    }

    /// The full configuration descriptor (config + interfaces + endpoints).
    pub fn config(&self) -> &[u8] {
        &self.config
    }
}

fn device_descriptor() -> [u8; DEVICE_LEN] {
    let [vid_lo, vid_hi] = VID.to_le_bytes();
    let [pid_lo, pid_hi] = PID.to_le_bytes();
    [
        18, // bLength
        DESC_DEVICE,
        0x00,
        0x02, // bcdUSB 2.00
        0xEF, // bDeviceClass = Misc
        0x02, // bDeviceSubClass = Common
        0x01, // bDeviceProtocol = IAD
        64,   // bMaxPacketSize0
        vid_lo,
        vid_hi,
        pid_lo,
        pid_hi,
        0x00,
        0x01, // bcdDevice 1.00
        0x01, // iManufacturer
        0x02, // iProduct
        0x03, // iSerialNumber
        0x01, // bNumConfigurations
    ]
}

fn config_descriptor() -> Vec<u8> {
    let mut d = Vec::with_capacity(CONFIG_TOTAL_LEN);
    let total = CONFIG_TOTAL_LEN as u16;
    let [tot_lo, tot_hi] = total.to_le_bytes();

    // Configuration descriptor.
    d.extend_from_slice(&[
        9,
        DESC_CONFIG,
        tot_lo,
        tot_hi,
        3,    // bNumInterfaces (CDC comm + CDC data + MSC)
        1,    // bConfigurationValue
        0,    // iConfiguration
        0x80, // bmAttributes: bus-powered
        50,   // bMaxPower = 100 mA
    ]);

    // --- CDC function (IAD binds ITF 0 + 1) ---
    d.extend_from_slice(&[
        8, DESC_IAD, 0,    // bFirstInterface
        2,    // bInterfaceCount
        0x02, // bFunctionClass = CDC
        0x02, // bFunctionSubClass = ACM
        0x00, // bFunctionProtocol
        0,    // iFunction
    ]);
    // CDC communication interface (ITF 0).
    d.extend_from_slice(&[9, DESC_INTERFACE, 0, 0, 1, 0x02, 0x02, 0x00, 4]);
    // CDC header functional descriptor.
    d.extend_from_slice(&[5, DESC_CS_INTERFACE, 0x00, 0x10, 0x01]);
    // CDC call-management functional descriptor.
    d.extend_from_slice(&[5, DESC_CS_INTERFACE, 0x01, 0x00, 1]);
    // CDC ACM functional descriptor.
    d.extend_from_slice(&[4, DESC_CS_INTERFACE, 0x02, 0x02]);
    // CDC union functional descriptor (control ITF 0, data ITF 1).
    d.extend_from_slice(&[5, DESC_CS_INTERFACE, 0x06, 0, 1]);
    // Notification endpoint.
    endpoint(&mut d, EP_CDC_NOTIF, EP_INTERRUPT, NOTIF_MPS, 16);
    // CDC data interface (ITF 1).
    d.extend_from_slice(&[9, DESC_INTERFACE, 1, 0, 2, 0x0A, 0x00, 0x00, 0]);
    endpoint(&mut d, EP_CDC_OUT, EP_BULK, FS_BULK_MPS, 0);
    endpoint(&mut d, EP_CDC_IN, EP_BULK, FS_BULK_MPS, 0);

    // --- MSC function (ITF 2): SCSI over Bulk-Only Transport ---
    d.extend_from_slice(&[9, DESC_INTERFACE, 2, 0, 2, 0x08, 0x06, 0x50, 5]);
    endpoint(&mut d, EP_MSC_OUT, EP_BULK, FS_BULK_MPS, 0);
    endpoint(&mut d, EP_MSC_IN, EP_BULK, FS_BULK_MPS, 0);

    d
}

fn endpoint(d: &mut Vec<u8>, addr: u8, attr: u8, mps: u16, interval: u8) {
    let [lo, hi] = mps.to_le_bytes();
    d.extend_from_slice(&[7, DESC_ENDPOINT, addr, attr, lo, hi, interval]);
}
