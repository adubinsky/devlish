# Contributor tooling stays here; installed users run only devlish.
CARGO ?= cargo
PREFIX ?= $(HOME)/.local
DESTDIR ?=
MANIFEST := crates/devlish_core/Cargo.toml
BINARY := crates/devlish_core/target/release/devlish-core

.PHONY: all build install test check-boundary install-hooks
all: build

build:
	@echo "Building Devlish..."
	@$(CARGO) build --locked --release --manifest-path $(MANIFEST)

install: build
	@install -d "$(DESTDIR)$(PREFIX)/bin"
	@install -m 755 "$(BINARY)" "$(DESTDIR)$(PREFIX)/bin/devlish"
	@echo "Installed $(DESTDIR)$(PREFIX)/bin/devlish"
	@echo "Run devlish, devlish --run FILE, or devlish --server."

test:
	@$(CARGO) test --locked --manifest-path $(MANIFEST)

check-boundary:
	@python3 scripts/check_execution_boundary.py
	@python3 -m unittest discover -s scripts/tests

install-hooks:
	@scripts/install_git_hooks.sh
	@scripts/install-loop-hook.sh

# Only the publisher needs Swift. Link the bridge into the existing CLI.
.PHONY: macos-publisher
macos-publisher:
	@mkdir -p crates/devlish_core/target/publisher
	xcrun swiftc -parse-as-library -O -emit-object macos/ReleaseKey.swift \
		-module-cache-path crates/devlish_core/target/publisher/modules \
		-o crates/devlish_core/target/publisher/ReleaseKey.o
	$(CARGO) rustc --locked --manifest-path $(MANIFEST) --bin devlish-core $(PUBLISHER_FLAGS) -- \
		--cfg devlish_keychain -C link-arg="$(CURDIR)/crates/devlish_core/target/publisher/ReleaseKey.o" \
		-C link-arg=-L/usr/lib/swift -C link-arg=-L$$(xcrun --show-sdk-path)/usr/lib/swift \
		-C metadata=$$(shasum -a 256 crates/devlish_core/target/publisher/ReleaseKey.o | cut -c1-16)
	@cp crates/devlish_core/target/$(if $(findstring --release,$(PUBLISHER_FLAGS)),release,debug)/devlish-core crates/devlish_core/target/publisher/devlish-core
