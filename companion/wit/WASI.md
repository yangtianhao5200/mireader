# Standard WASI imports

`deps/wasi-sockets.wit` and `deps/wasi-clocks.wit` are unchanged WASI 0.3.0 definitions from `wasmtime-wasi` 51.0.1 (`src/p3/wit/deps/`). Their license is in `WASI-LICENSE`. `psys-world-v5-sockets` is a convenience world for AstroBox components that use them; base v5 plugins do not have to import sockets.
