.PHONY: all build release run test fmt fmt-check lint check install clean

ARGS ?= .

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

install:
	cargo install --path .

clean:
	cargo clean
