CARGO ?= cargo
PYTHON ?= python3

.PHONY: test clean package companion check

test:
	$(CARGO) test --manifest-path Cargo.toml --no-default-features --lib
	$(PYTHON) tools/test_protocol.py
	$(PYTHON) tools/test_icons.py
	$(CARGO) test --manifest-path companion/Cargo.toml --lib

check:
	CANOPUS_TARGET_ID=xiaomi-band-10-pro-3.101.043 $(CARGO) check --target thumbv8m.main-none-eabi --no-default-features --features device

package:
	canopus package --manifest Canopus.toml --build

companion:
	$(CARGO) build --manifest-path companion/Cargo.toml --release --target wasm32-wasip2
	$(PYTHON) tools/package_companion.py

clean:
	rm -rf build dist target companion/target
