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
	  awk 'BEGIN{FS=":.*?## "}{printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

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

.PHONY: reflash
reflash: uf2 ## Buttonless: reboot the board to BOOTSEL, then flash the new firmware
	-python3 tools/devrun.py --port $(PORT) --reboot
	@echo "waiting for BOOTSEL..."; \
	for i in $$(seq 1 15); do \
	  if [ -d "$(RPI_MOUNT)" ]; then break; fi; sleep 1; \
	done
	cp $(UF2) "$(RPI_MOUNT)/" && sync
	@echo "reflashed"

# ---- aggregate -----------------------------------------------------------

.PHONY: ci
ci: fmt-check lint spell deps test firmware uf2 ## Full CI gate
	@echo "CI OK"
