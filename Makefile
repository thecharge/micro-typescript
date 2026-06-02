# MTSC-1 developer & CI commands (HANDBOOK §4, §7).
# `make ci` is the full pre-push gate; individual targets mirror it.

BOARD_DIR := ports/raspberrypi/boards/pico
BOARD_BIN := mtsc-board-pico
TARGET    := thumbv6m-none-eabi
ELF       := $(BOARD_DIR)/target/$(TARGET)/release/$(BOARD_BIN)
UF2       := target/$(BOARD_BIN).uf2
FAMILY    := e48bff56
RPI_MOUNT := /media/$(USER)/RPI-RP2
MTSCPY_MOUNT := /media/$(USER)/MTSCPY
EX        ?= examples/sum.ts
PORT      ?= /dev/ttyACM0

.DEFAULT_GOAL := help

.PHONY: help
help: ## Show this help
	@grep -hE '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | \
	  awk 'BEGIN{FS=":.*?## "}{printf "  \033[36m%-22s\033[0m %s\n", $$1, $$2}'

.PHONY: devices
devices: ## Show which boards are plugged in (USB id, DFU, drive, serial)
	@echo "USB:";    lsusb 2>/dev/null | grep -iE "16c0:27dd|2e8a:0003|$(DFU_ID)" || echo "  (no MTSC boards seen)"
	@echo "DFU:";    dfu-util -l 2>/dev/null | grep -q "$(DFU_ID)" && echo "  STM32 in DFU ($(DFU_ID))" || echo "  (no board in DFU)"
	@echo "Drives:"; ls /media/$(USER)/ 2>/dev/null | grep -iE "MTSC|RPI-RP2" | sed 's/^/  /' || echo "  (none mounted)"
	@echo "Serial:"; ls /dev/ttyACM* 2>/dev/null | sed 's/^/  /' || echo "  (no /dev/ttyACM*)"

.PHONY: debug-tools
debug-tools: ## Install the ST-Link/SWD debug tool (probe-rs); run once before make *-debug
	cargo install probe-rs-tools --locked
	@echo "installed probe-rs; you may also need udev rules: https://probe.rs/docs/getting-started/probe-setup/"

# ---- quality gates -------------------------------------------------------

.PHONY: fmt
fmt: ## Format all Rust code
	cargo fmt --all

.PHONY: fmt-check
fmt-check: ## Check formatting (CI)
	cargo fmt --all --check

.PHONY: lint
lint: ## Clippy with warnings denied
	cargo clippy --workspace --all-targets --all-features -- -D warnings

.PHONY: spell
spell: ## Spellcheck (typos)
	cargo run -q -p xtask -- spell

.PHONY: deps
deps: ## Enforce crate dependency direction
	cargo run -q -p xtask -- deps

.PHONY: test
test: ## Run the host test suite
	cargo test --workspace

.PHONY: build
build: ## Build all host/shared crates
	cargo build --workspace

# ---- emulator & examples -------------------------------------------------

.PHONY: emu
emu: ## Run a TypeScript file on the emulator: make emu EX=examples/sum.ts
	cargo run -q -p mtsc-emu -- $(EX)

.PHONY: examples
examples: ## Run every example through the emulator
	@for f in examples/*.ts; do \
	  echo "=== $$f ==="; \
	  cargo run -q -p mtsc-emu -- "$$f" || exit 1; \
	done

# ---- device (RP2040) -----------------------------------------------------

.PHONY: firmware
firmware: ## Build the RP2040 firmware (release ELF)
	cd $(BOARD_DIR) && cargo build --release

.PHONY: uf2
uf2: firmware ## Convert the firmware ELF to a UF2 image
	@mkdir -p target
	cargo run -q -p xtask -- uf2 $(ELF) $(UF2) $(FAMILY)

.PHONY: flash
flash: uf2 ## Flash the UF2 to a board in BOOTSEL (mounted at RPI-RP2)
	@test -d "$(RPI_MOUNT)" || { echo "RPI-RP2 not mounted; hold BOOTSEL and replug"; exit 1; }
	cp $(UF2) "$(RPI_MOUNT)/" && sync
	@echo "flashed; the board will reboot into firmware"

.PHONY: monitor
monitor: ## Read the board's USB-CDC serial output (SECONDS=N)
	python3 tools/devrun.py --port $(PORT) --watch --seconds $(or $(SECONDS),3600)

.PHONY: push
push: ## Copy a TS file to the drive as MAIN.TS (triggers a run): make push SRC=examples/sum.ts
	python3 tools/devrun.py --drive "$(MTSCPY_MOUNT)" --push $(SRC)

.PHONY: dev-run
dev-run: ## Push a TS file to the board's drive and watch the result: make dev-run SRC=examples/sum.ts
	python3 tools/devrun.py --port $(PORT) --drive "$(MTSCPY_MOUNT)" --run $(SRC) --seconds 6

.PHONY: device-reboot
device-reboot: ## Reboot the running board into BOOTSEL (buttonless)
	python3 tools/devrun.py --port $(PORT) --reboot

.PHONY: pico-debug
pico-debug: firmware ## Flash + run the Pico via SWD/ST-Link with crash catching (probe-rs)
	probe-rs run --chip RP2040 --catch-hardfault $(ELF)

.PHONY: reflash
reflash: uf2 ## Buttonless: reboot the board to BOOTSEL, then flash the new firmware
	-python3 tools/devrun.py --port $(PORT) --reboot
	@echo "waiting for BOOTSEL..."; \
	for i in $$(seq 1 15); do \
	  if [ -d "$(RPI_MOUNT)" ]; then break; fi; sleep 1; \
	done
	cp $(UF2) "$(RPI_MOUNT)/" && sync
	@echo "reflashed"

# ---- device (STM32F411 Black Pill) ---------------------------------------

BP_DIR     := ports/stm32/boards/blackpill
BP_BIN     := mtsc-board-blackpill
BP_TARGET  := thumbv7em-none-eabihf
BP_ELF     := $(BP_DIR)/target/$(BP_TARGET)/release/$(BP_BIN)
BP_RAW     := target/$(BP_BIN).bin
BP_CDC_RAW := target/$(BP_BIN)-cdc.bin
BP_ADDR    := 0x08000000
BP_MOUNT   := /media/$(USER)/MTSCBP
# Select the Black Pill's DFU device explicitly so a co-present DFU gadget
# (e.g. a webcam at 04f2:xxxx) cannot break dfu-util's auto-selection.
DFU_ID     := 0483:df11
# Chip id for ST-Link / probe-rs (SWD debugging + flashing).
STLINK_CHIP := STM32F411CEUx
OBJCOPY    := $(shell rustc --print sysroot)/lib/rustlib/$(shell rustc -vV | sed -n 's/host: //p')/bin/llvm-objcopy

.PHONY: blackpill-disk
blackpill-disk: ## Rebuild the Black Pill USB drive image (FAT12)
	python3 tools/mkfatimg.py --board blackpill

.PHONY: blackpill-firmware
blackpill-firmware: blackpill-disk ## Build the STM32F411 firmware (release ELF)
	cd $(BP_DIR) && cargo build --release

.PHONY: blackpill-bin
blackpill-bin: blackpill-firmware ## Convert the firmware ELF to a raw .bin
	@mkdir -p target
	$(OBJCOPY) -O binary $(BP_ELF) $(BP_RAW)
	@echo "wrote $(BP_RAW)"

.PHONY: blackpill-flash
blackpill-flash: blackpill-bin ## Flash the MSC (drive) firmware over USB DFU (hold BOOT0, tap NRST first)
	@dfu-util -l 2>/dev/null | grep -q "$(DFU_ID)" || { echo "No DFU device. Hold BOOT0, tap NRST, then run again."; exit 1; }
	dfu-util -d $(DFU_ID) -a 0 -s $(BP_ADDR):leave -D $(BP_RAW)
	@echo "flashed; now tap NRST once for a clean USB reset"

.PHONY: blackpill-firmware-cdc
blackpill-firmware-cdc: blackpill-disk ## Build the CDC-serial-only firmware (no drive; for bring-up/debug)
	cd $(BP_DIR) && cargo build --release --features cdc-only

.PHONY: blackpill-flash-cdc
blackpill-flash-cdc: blackpill-firmware-cdc ## Flash the CDC-serial-only firmware over USB DFU (one command)
	@mkdir -p target
	$(OBJCOPY) -O binary $(BP_ELF) $(BP_CDC_RAW)
	@dfu-util -l 2>/dev/null | grep -q "$(DFU_ID)" || { echo "No DFU device. Hold BOOT0, tap NRST, then run again."; exit 1; }
	dfu-util -d $(DFU_ID) -a 0 -s $(BP_ADDR):leave -D $(BP_CDC_RAW)
	@echo "flashed CDC build; tap NRST once, then: make blackpill-monitor"

.PHONY: blackpill-flash-stlink
blackpill-flash-stlink: blackpill-firmware ## Flash + run via ST-Link/SWD (probe-rs), no DFU button needed
	probe-rs run --chip $(STLINK_CHIP) $(BP_ELF)

.PHONY: blackpill-debug
blackpill-debug: blackpill-firmware ## Flash via ST-Link and watch for crashes/RTT logs (probe-rs)
	probe-rs run --chip $(STLINK_CHIP) --catch-hardfault --catch-reset $(BP_ELF)

.PHONY: blackpill-monitor
blackpill-monitor: ## Read the Black Pill's USB-CDC serial output (SECONDS=N)
	python3 tools/devrun.py --port $(PORT) --watch --seconds $(or $(SECONDS),3600)

.PHONY: blackpill-push
blackpill-push: ## Copy a TS file to the drive as MAIN.TS: make blackpill-push SRC=examples/board/blackpill-main.ts
	python3 tools/devrun.py --drive "$(BP_MOUNT)" --push $(SRC)

# ---- device (ESP32-C6/C61 DevKitC-1) -------------------------------------
# Console + program I/O is UART0 over the board's USB-to-UART (CP210x) port.
# The toolchain (Rust riscv + espflash) is containerized with Podman so builds
# are reproducible and don't depend on host-installed tools; the `*-podman`
# targets are the canonical path. Host targets remain for quick local iteration.

C6_DIR    := ports/esp32/boards/esp32c6-devkitc
C6_ELF    := $(C6_DIR)/target/riscv32imac-unknown-none-elf/release/mtsc-board-esp32c6
C6_PORT   ?= /dev/ttyUSB0
PODMAN    ?= podman
ESP_IMAGE ?= mtsc-esp
# Run the esp image over the mounted repo; pass the UART device through and keep
# the host's dialout group so the container can open the serial port.
C6_RUN     = $(PODMAN) run --rm -v $(CURDIR):/work:Z -w /work $(ESP_IMAGE) bash -c
C6_RUN_DEV = $(PODMAN) run --rm -v $(CURDIR):/work:Z -w /work --device $(C6_PORT) --group-add keep-groups $(ESP_IMAGE) bash -c

.PHONY: esp32c6-image
esp32c6-image: ## Build the Podman image with the esp32 (riscv + espflash) toolchain
	$(PODMAN) build -t $(ESP_IMAGE) -f ports/esp32/Containerfile .

.PHONY: esp32c6-build
esp32c6-build: ## Build the firmware in the Podman container (reproducible)
	$(C6_RUN) "cd $(C6_DIR) && cargo build --release"

.PHONY: esp32c6-flash
esp32c6-flash: esp32c6-build ## Flash over the UART (CP210x) from the container
	$(C6_RUN_DEV) "espflash flash --port $(C6_PORT) $(C6_ELF)"

.PHONY: esp32c6-monitor
esp32c6-monitor: ## Open the UART console (espflash monitor; Ctrl-R reset, Ctrl-C exit)
	$(C6_RUN_DEV) "espflash monitor --port $(C6_PORT)"

.PHONY: esp32c6-push
esp32c6-push: ## Upload a TS file over the UART and run it: make esp32c6-push SRC=examples/main.ts
	python3 tools/esp32c6_push.py --port $(C6_PORT) $(SRC)

# --- host fallbacks (no container; quick iteration) ---
.PHONY: esp32c6-firmware-host
esp32c6-firmware-host: ## Build the firmware with host cargo (no Podman)
	cd $(C6_DIR) && cargo build --release

.PHONY: esp32c6-flash-host
esp32c6-flash-host: esp32c6-firmware-host ## Flash with host espflash (no Podman)
	espflash flash --port $(C6_PORT) $(C6_ELF)

# --- radio profile: WiFi SoftAP + hosted webpage (--features radio) ---
.PHONY: esp32c6-radio
esp32c6-radio: ## Build + flash the WiFi SoftAP firmware (open AP `MTSC-C61`, page at http://192.168.2.1/)
	$(C6_RUN_DEV) "cd $(C6_DIR) && cargo build --release --features radio && espflash flash --port $(C6_PORT) $(C6_ELF)"

.PHONY: esp32c6-radio-host
esp32c6-radio-host: ## Build + flash the radio firmware with host tools (no Podman)
	cd $(C6_DIR) && cargo build --release --features radio
	espflash flash --port $(C6_PORT) $(C6_ELF)

# --- debugging: capture + symbolicate crashes ---
.PHONY: esp32c6-debug
esp32c6-debug: ## Monitor with panic/backtrace symbolication (espflash --elf)
	espflash monitor --port $(C6_PORT) --elf $(C6_ELF)

.PHONY: esp32c6-capture
esp32c6-capture: ## Capture the UART and decode any crash backtrace (trigger the crash while it runs)
	python3 tools/esp32c6_capture.py --port $(C6_PORT) --elf $(C6_ELF) --seconds $(or $(SECONDS),120)

# ---- aggregate -----------------------------------------------------------

.PHONY: ci
ci: fmt-check lint spell deps test firmware uf2 ## Full CI gate
	@echo "CI OK"
