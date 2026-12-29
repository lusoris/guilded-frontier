# Test the Godot connection

The headless client joins a fresh Rust zone as Kestrel. It requests a deed at the pier, harvests a crystal and crafts a tonic. The server must confirm the maker’s mark. This test exercises the network and inventory path. It opens no window and measures no rendering performance.

From the repository root on x86-64 Linux, use Godot 4.8 and the Rust toolchain pinned in this repository.

```sh
cargo build --locked -p gf-server
cargo build --locked --manifest-path clients/client-godot/bridge/Cargo.toml --target-dir clients/client-godot/bridge/target
GODOT=/path/to/godot python3 tools/godot_smoke.py
```

If the executable is named `godot` on your PATH, omit the `GODOT` setting. The bridge uses the Godot 4.7 API. It sends the same framed intents as the [terminal client](../client-tui/) and checks replies against the [Rust protocol](../../crates/gf-proto/). The temporary zone and project close when the test ends.

## Third-party notices and source

Guilded Frontier code remains under [EUPL-1.2](../../LICENSE). This prototype uses unmodified [godot-rust bindings](https://github.com/godot-rust/gdext/tree/a139167c33195f2e002dc29defb4a5b3216b74d8) under the [Mozilla Public License 2.0](MPL-2.0.txt).

Copyright (c) godot-rust; Bromeon and contributors.

The following links download the source archives that match [Cargo.lock](bridge/Cargo.lock). Keep the upstream notices, this list and the MPL text with redistributed builds.

- [gdextension-api 0.5.2](https://static.crates.io/crates/gdextension-api/gdextension-api-0.5.2.crate)
- [godot 0.5.6](https://static.crates.io/crates/godot/godot-0.5.6.crate)
- [godot-bindings 0.5.6](https://static.crates.io/crates/godot-bindings/godot-bindings-0.5.6.crate)
- [godot-cell 0.5.6](https://static.crates.io/crates/godot-cell/godot-cell-0.5.6.crate)
- [godot-codegen 0.5.6](https://static.crates.io/crates/godot-codegen/godot-codegen-0.5.6.crate)
- [godot-core 0.5.6](https://static.crates.io/crates/godot-core/godot-core-0.5.6.crate)
- [godot-ffi 0.5.6](https://static.crates.io/crates/godot-ffi/godot-ffi-0.5.6.crate)
- [godot-macros 0.5.6](https://static.crates.io/crates/godot-macros/godot-macros-0.5.6.crate)
