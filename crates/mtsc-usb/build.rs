//! Build the bundled TinyUSB C stack when the `tinyusb` feature is enabled.
//!
//! Inputs (env vars the board firmware sets, e.g. via its `.cargo/config.toml`):
//!   TINYUSB_PATH    — path to a tinyusb checkout (the `src/` tree).
//!   TUSB_CONFIG_DIR — dir containing the board's `tusb_config.h`.
//!   MTSC_USB_DCD    — device controller driver: "dwc2" (STM32F4) or "rp2040".
//!   TUSB_INCLUDE    — optional ':'-separated extra include dirs (e.g. the ST
//!                     CMSIS device + CMSIS core headers the dwc2 port needs).
//!   TUSB_DEFINES    — optional ','-separated `NAME` or `NAME=VALUE` defines
//!                     (e.g. `STM32F411xE` to select the ST device header).
//!
//! Host builds (no `tinyusb` feature) skip all of this and just compile the
//! pure-Rust core, which is what the unit tests exercise.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for v in ["TINYUSB_PATH", "TUSB_CONFIG_DIR", "MTSC_USB_DCD", "TUSB_INCLUDE", "TUSB_DEFINES"] {
        println!("cargo:rerun-if-env-changed={v}");
    }

    #[cfg(feature = "tinyusb")]
    build_tinyusb();
}

#[cfg(feature = "tinyusb")]
fn build_tinyusb() {
    use std::path::PathBuf;

    let tusb = std::env::var("TINYUSB_PATH").unwrap_or_else(|_| {
        panic!(
            "the `tinyusb` feature needs TINYUSB_PATH set to a tinyusb checkout.\n\
             Fetch it once with:\n  \
             git -C <circuitpython> submodule update --init lib/tinyusb\n\
             and point TINYUSB_PATH at <circuitpython>/lib/tinyusb"
        )
    });
    let src = PathBuf::from(&tusb).join("src");
    assert!(
        src.join("tusb.c").exists(),
        "TINYUSB_PATH={tusb} has no src/tusb.c — is the checkout populated?"
    );

    let cfg_dir = std::env::var("TUSB_CONFIG_DIR")
        .expect("the `tinyusb` feature needs TUSB_CONFIG_DIR (dir with tusb_config.h)");

    let dcd = std::env::var("MTSC_USB_DCD").unwrap_or_else(|_| "dwc2".to_string());
    let (dcd_file, needs_dwc2_common) = match dcd.as_str() {
        "dwc2" => ("portable/synopsys/dwc2/dcd_dwc2.c", true),
        "rp2040" => ("portable/raspberrypi/rp2040/dcd_rp2040.c", false),
        other => panic!("unknown MTSC_USB_DCD={other} (expected dwc2 | rp2040)"),
    };

    let mut build = cc::Build::new();
    build
        .include(&src)
        .include(&cfg_dir)
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-cast-align")
        .flag_if_supported("-Wno-strict-aliasing");

    // Extra include dirs (CMSIS device + core for the dwc2 / ST port).
    if let Ok(inc) = std::env::var("TUSB_INCLUDE") {
        for dir in inc.split(':').filter(|s| !s.is_empty()) {
            build.include(dir);
        }
    }
    // Extra preprocessor defines (e.g. the ST device selector).
    if let Ok(defs) = std::env::var("TUSB_DEFINES") {
        for d in defs.split(',').filter(|s| !s.is_empty()) {
            match d.split_once('=') {
                Some((k, v)) => build.define(k, v),
                None => build.define(d, None),
            };
        }
    }

    let mut files: Vec<PathBuf> = [
        "tusb.c",
        "common/tusb_fifo.c",
        "device/usbd.c",
        "device/usbd_control.c",
        "class/cdc/cdc_device.c",
        "class/msc/msc_device.c",
        dcd_file,
    ]
    .iter()
    .map(|f| src.join(f))
    .collect();
    // The dwc2 port shares a common init/IRQ file across vendors.
    if needs_dwc2_common {
        files.push(src.join("portable/synopsys/dwc2/dwc2_common.c"));
    }
    build.files(files);
    build.compile("tinyusb");
}
