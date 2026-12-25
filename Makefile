.PHONY: all build release run test fmt fmt-check lint check install uninstall clean

ARGS ?= .
PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
BIN := cm

all: check

build:
	cargo build

release:
	cargo build --release

run:
	cargo run --release -- $(ARGS)

test:
	cargo test

fmt:
	cargo fmt

fmt-check:
	cargo fmt --check

lint:
	cargo clippy --all-targets -- -D warnings

check: fmt-check lint test

install: release
	install -d $(BINDIR)
	install -m 755 target/release/$(BIN) $(BINDIR)/$(BIN)

uninstall:
	rm -f $(BINDIR)/$(BIN)

clean:
	cargo clean
