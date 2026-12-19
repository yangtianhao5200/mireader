CC ?= cc
CFLAGS ?= -std=c11 -O2 -Wall -Wextra -Werror -Iinclude
CORE = src/mr_text.c src/mr_protocol.c

.PHONY: test clean package companion
companion:
	cargo build --manifest-path companion/Cargo.toml --release --target wasm32-wasip2
	python3 tools/package_companion.py
test:
	mkdir -p build
	$(CC) $(CFLAGS) -fsanitize=undefined -fno-sanitize-recover=all $(CORE) tests/test_core.c -o build/test_core
	./build/test_core
	$(CC) $(CFLAGS) -fsanitize=undefined -fno-sanitize-recover=all -Iinclude -Itests/stub tests/test_mireader.c $(CORE) -o build/test_mireader
	./build/test_mireader
	python3 tools/test_protocol.py
	python3 tools/test_icons.py
	cargo test --manifest-path companion/Cargo.toml --lib

package:
	canopus package --manifest Canopus.toml --build

clean:
	rm -rf build dist companion/target
