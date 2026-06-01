// TinyUSB device configuration for the WeAct STM32F411 Black Pill (OTG-FS,
// full speed). Composite CDC + MSC; no host, no OS. Consumed by the mtsc-usb
// `tinyusb` build (build.rs sets the include paths and the STM32F411xE define).
#ifndef _TUSB_CONFIG_H_
#define _TUSB_CONFIG_H_

#include "tusb_option.h"

// --- MCU / mode -------------------------------------------------------------
#define CFG_TUSB_MCU            OPT_MCU_STM32F4
#define CFG_TUSB_OS             OPT_OS_NONE
#define BOARD_TUD_RHPORT        0
#define BOARD_TUD_MAX_SPEED     OPT_MODE_FULL_SPEED
#define CFG_TUSB_RHPORT0_MODE   (OPT_MODE_DEVICE | OPT_MODE_FULL_SPEED)

#ifndef CFG_TUSB_MEM_SECTION
#define CFG_TUSB_MEM_SECTION
#endif
#ifndef CFG_TUSB_MEM_ALIGN
#define CFG_TUSB_MEM_ALIGN      __attribute__((aligned(4)))
#endif

// --- Device stack -----------------------------------------------------------
#define CFG_TUD_ENABLED         1
#define CFG_TUD_ENDPOINT0_SIZE  64

#define CFG_TUD_CDC             1
#define CFG_TUD_MSC             1
#define CFG_TUD_HID             0
#define CFG_TUD_MIDI            0
#define CFG_TUD_VENDOR          0

// CDC FIFO sizes (host<->device) and the bulk endpoint buffer.
#define CFG_TUD_CDC_RX_BUFSIZE  256
#define CFG_TUD_CDC_TX_BUFSIZE  256
#define CFG_TUD_CDC_EP_BUFSIZE  64

// MSC services one 512-byte logical block per transfer.
#define CFG_TUD_MSC_EP_BUFSIZE  512

#endif // _TUSB_CONFIG_H_
